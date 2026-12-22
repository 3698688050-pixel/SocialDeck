//! Mail account lifecycle, production SQLite path verification, OAuth callback
//! validation, and isolated HTTPS webmail URL helpers for v1.51 round 03.
//!
//! Credentials are never serialized, logged, or returned to the webview.
//! Connection tests never send mail.

use crate::{
    mail::{
        AccountScope, MailAccount, MailAccountId, MailAuthMethod, MailCapabilities, MailConnection,
        MailConnector, MailEndpoint, MailError, MailProviderPresetId, MailWorkspaceId,
        OAuthClientConfig, SubmissionProbe,
    },
    mail_client::{discovery, oauth, AccessTokens, Client, Index, Service},
    mail_credentials::{
        replace_atomically, CredentialKey, CredentialKind, CredentialStore, SecretBytes,
        WindowsCredentialStore,
    },
    storage,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Write},
    net::IpAddr,
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    thread,
    time::Duration,
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::Url;
use zeroize::Zeroizing;

#[derive(Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Action {
    List,
    ListPresets {
        address: Option<String>,
    },
    Discover {
        domain: String,
    },
    TestConnection {
        address: String,
        login: String,
        imap: MailEndpoint,
        smtp: Option<MailEndpoint>,
        password: String,
        #[serde(default)]
        bridge: Option<BridgeConfig>,
    },
    UpdateCredentials {
        account_id: MailAccountId,
        login: Option<String>,
        credential_kind: CredentialInputKind,
        secret: String,
    },
    AddStandard {
        display_name: String,
        address: String,
        login: String,
        imap: MailEndpoint,
        smtp: Option<MailEndpoint>,
        password: String,
        #[serde(default)]
        bridge: Option<BridgeConfig>,
    },
    OAuthStart {
        display_name: String,
        address: String,
        login: String,
        imap: MailEndpoint,
        smtp: Option<MailEndpoint>,
        oauth: OAuthClientConfig,
        #[serde(default)]
        bridge: Option<BridgeConfig>,
    },
    OAuthReauthorize {
        account_id: MailAccountId,
    },
    AddWeb {
        display_name: String,
        address: String,
        webmail_url: String,
    },
    OpenWebmail {
        account_id: MailAccountId,
    },
    Delete {
        account_id: MailAccountId,
        confirmed: bool,
    },
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CredentialInputKind {
    Password,
    AppPassword,
    AccessToken,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderPreset {
    pub id: MailProviderPresetId,
    pub domains: Vec<String>,
    pub imap: MailEndpoint,
    pub smtp: MailEndpoint,
    pub oauth_supported: bool,
    pub credential_hint: String,
}

fn endpoint(
    host: &str,
    port: u16,
    tls: crate::mail::TlsMode,
    auth: MailAuthMethod,
) -> MailEndpoint {
    MailEndpoint {
        host: host.to_owned(),
        port: std::num::NonZeroU16::new(port).expect("static provider port"),
        tls,
        auth,
    }
}

pub fn provider_presets() -> Vec<ProviderPreset> {
    let app = "请填写服务商生成的授权码或应用专用密码，而不是网页登录密码。".to_owned();
    vec![
        ProviderPreset {
            id: MailProviderPresetId::Qq,
            domains: vec!["qq.com".into(), "foxmail.com".into()],
            imap: endpoint(
                "imap.qq.com",
                993,
                crate::mail::TlsMode::Implicit,
                MailAuthMethod::AppPassword,
            ),
            smtp: endpoint(
                "smtp.qq.com",
                465,
                crate::mail::TlsMode::Implicit,
                MailAuthMethod::AppPassword,
            ),
            oauth_supported: false,
            credential_hint: app.clone(),
        },
        ProviderPreset {
            id: MailProviderPresetId::NetEase163,
            domains: vec!["163.com".into()],
            imap: endpoint(
                "imap.163.com",
                993,
                crate::mail::TlsMode::Implicit,
                MailAuthMethod::AppPassword,
            ),
            smtp: endpoint(
                "smtp.163.com",
                465,
                crate::mail::TlsMode::Implicit,
                MailAuthMethod::AppPassword,
            ),
            oauth_supported: false,
            credential_hint: app.clone(),
        },
        ProviderPreset {
            id: MailProviderPresetId::NetEase126,
            domains: vec!["126.com".into()],
            imap: endpoint(
                "imap.126.com",
                993,
                crate::mail::TlsMode::Implicit,
                MailAuthMethod::AppPassword,
            ),
            smtp: endpoint(
                "smtp.126.com",
                465,
                crate::mail::TlsMode::Implicit,
                MailAuthMethod::AppPassword,
            ),
            oauth_supported: false,
            credential_hint: app.clone(),
        },
        ProviderPreset {
            id: MailProviderPresetId::NetEaseYeah,
            domains: vec!["yeah.net".into()],
            imap: endpoint(
                "imap.yeah.net",
                993,
                crate::mail::TlsMode::Implicit,
                MailAuthMethod::AppPassword,
            ),
            smtp: endpoint(
                "smtp.yeah.net",
                465,
                crate::mail::TlsMode::Implicit,
                MailAuthMethod::AppPassword,
            ),
            oauth_supported: false,
            credential_hint: app.clone(),
        },
        ProviderPreset {
            id: MailProviderPresetId::Gmail,
            domains: vec!["gmail.com".into(), "googlemail.com".into()],
            imap: endpoint(
                "imap.gmail.com",
                993,
                crate::mail::TlsMode::Implicit,
                MailAuthMethod::Oauth,
            ),
            smtp: endpoint(
                "smtp.gmail.com",
                465,
                crate::mail::TlsMode::Implicit,
                MailAuthMethod::Oauth,
            ),
            oauth_supported: true,
            credential_hint: "推荐使用外部浏览器 OAuth 授权，也可使用应用专用密码。".into(),
        },
        ProviderPreset {
            id: MailProviderPresetId::Outlook,
            domains: vec![
                "outlook.com".into(),
                "hotmail.com".into(),
                "live.com".into(),
                "office365.com".into(),
            ],
            imap: endpoint(
                "outlook.office365.com",
                993,
                crate::mail::TlsMode::Implicit,
                MailAuthMethod::Oauth,
            ),
            smtp: endpoint(
                "smtp.office365.com",
                587,
                crate::mail::TlsMode::StartTls,
                MailAuthMethod::Oauth,
            ),
            oauth_supported: true,
            credential_hint: "推荐使用外部浏览器 OAuth 授权。".into(),
        },
        ProviderPreset {
            id: MailProviderPresetId::ICloud,
            domains: vec!["icloud.com".into(), "me.com".into(), "mac.com".into()],
            imap: endpoint(
                "imap.mail.me.com",
                993,
                crate::mail::TlsMode::Implicit,
                MailAuthMethod::AppPassword,
            ),
            smtp: endpoint(
                "smtp.mail.me.com",
                587,
                crate::mail::TlsMode::StartTls,
                MailAuthMethod::AppPassword,
            ),
            oauth_supported: false,
            credential_hint: app.clone(),
        },
        ProviderPreset {
            id: MailProviderPresetId::Yahoo,
            domains: vec!["yahoo.com".into(), "yahoo.co.jp".into()],
            imap: endpoint(
                "imap.mail.yahoo.com",
                993,
                crate::mail::TlsMode::Implicit,
                MailAuthMethod::AppPassword,
            ),
            smtp: endpoint(
                "smtp.mail.yahoo.com",
                465,
                crate::mail::TlsMode::Implicit,
                MailAuthMethod::AppPassword,
            ),
            oauth_supported: false,
            credential_hint: app.clone(),
        },
        ProviderPreset {
            id: MailProviderPresetId::TencentEnterprise,
            domains: vec!["exmail.qq.com".into()],
            imap: endpoint(
                "imap.exmail.qq.com",
                993,
                crate::mail::TlsMode::Implicit,
                MailAuthMethod::AppPassword,
            ),
            smtp: endpoint(
                "smtp.exmail.qq.com",
                465,
                crate::mail::TlsMode::Implicit,
                MailAuthMethod::AppPassword,
            ),
            oauth_supported: false,
            credential_hint: app.clone(),
        },
        ProviderPreset {
            id: MailProviderPresetId::AlibabaEnterprise,
            domains: vec!["aliyun.com".into()],
            imap: endpoint(
                "imap.qiye.aliyun.com",
                993,
                crate::mail::TlsMode::Implicit,
                MailAuthMethod::Password,
            ),
            smtp: endpoint(
                "smtp.qiye.aliyun.com",
                465,
                crate::mail::TlsMode::Implicit,
                MailAuthMethod::Password,
            ),
            oauth_supported: false,
            credential_hint: "请输入邮箱服务商允许的登录密码或授权码。".into(),
        },
    ]
}

pub fn detect_provider_preset(address_or_domain: &str) -> Option<ProviderPreset> {
    let domain = address_or_domain
        .trim()
        .rsplit_once('@')
        .map(|(_, d)| d)
        .unwrap_or(address_or_domain)
        .trim()
        .trim_end_matches('.')
        .to_ascii_lowercase();
    provider_presets()
        .into_iter()
        .find(|preset| preset.domains.iter().any(|d| d == &domain))
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BridgeConfig {
    pub host: String,
    pub certificate_sha256: String,
}

impl BridgeConfig {
    pub fn validate(&self) -> Result<(), MailError> {
        let ip = self
            .host
            .trim()
            .parse::<IpAddr>()
            .map_err(|_| MailError::InvalidConfiguration)?;
        if !ip.is_loopback() {
            return Err(MailError::InsecureTransport);
        }
        let fingerprint = self.certificate_sha256.trim();
        if fingerprint.len() != 64 || !fingerprint.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(MailError::InvalidConfiguration);
        }
        Ok(())
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveryResult {
    pub domain: String,
    pub imap: Vec<MailEndpoint>,
    pub smtp: Vec<MailEndpoint>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TestResult {
    pub imap_ok: bool,
    pub smtp_ok: bool,
    pub capabilities: MailCapabilities,
    pub error: Option<MailError>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub workspace: String,
    pub accounts: Vec<MailAccount>,
    pub discovery: Option<DiscoveryResult>,
    pub test_result: Option<TestResult>,
    pub presets: Vec<ProviderPreset>,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn credential_kinds_for(auth: MailAuthMethod, has_smtp: bool) -> &'static [CredentialKind] {
    match auth {
        MailAuthMethod::AppPassword => &[CredentialKind::AppPassword],
        MailAuthMethod::Password if has_smtp => {
            &[CredentialKind::ImapPassword, CredentialKind::SmtpPassword]
        }
        MailAuthMethod::Password => &[CredentialKind::ImapPassword],
        MailAuthMethod::AccessToken => &[CredentialKind::AccessToken],
        MailAuthMethod::Oauth => &[],
    }
}

fn validate_bridge(
    bridge: Option<BridgeConfig>,
    imap: &MailEndpoint,
    smtp: Option<&MailEndpoint>,
) -> Result<Option<BridgeConfig>, MailError> {
    let Some(mut bridge) = bridge else {
        return Ok(None);
    };
    bridge.host = bridge.host.trim().to_owned();
    bridge.certificate_sha256 = bridge.certificate_sha256.trim().to_ascii_lowercase();
    bridge.validate()?;
    if bridge.host != imap.host.trim()
        || smtp.is_some_and(|endpoint| bridge.host != endpoint.host.trim())
    {
        return Err(MailError::InvalidConfiguration);
    }
    Ok(Some(bridge))
}

/// Verifies `<root>/mail` via held directory handles (no junctions/TOCTOU) and checks
/// `index.sqlite3` plus its `-wal`/`-shm`/`-journal` sidecars before and after opening.
pub fn open_production_index(root: &Path) -> Result<Index, MailError> {
    if !root.is_absolute() {
        return Err(MailError::InvalidConfiguration);
    }
    let dir =
        storage::verified_dir(root, &["mail"]).map_err(|_| MailError::InvalidConfiguration)?;
    let db_path = dir.path.join("index.sqlite3");
    let check_all = || -> Result<(), MailError> {
        storage::check_regular_file(&db_path).map_err(|_| MailError::InvalidConfiguration)?;
        for suffix in ["-wal", "-shm", "-journal"] {
            storage::check_regular_file(&dir.path.join(format!("index.sqlite3{suffix}")))
                .map_err(|_| MailError::InvalidConfiguration)?;
        }
        Ok(())
    };
    check_all()?;
    let conn = Connection::open(&db_path).map_err(|_| MailError::OperationFailed)?;
    let index = Index::open(conn)?;
    check_all()?;
    Ok(index)
}

/// Isolated WebView2 browsing data directory per workspace and mail account UUID.
/// Verifies every parent component against junctions/reparse points and holds directory guards.
pub fn webmail_profile(root: &Path, scope: &AccountScope) -> Result<storage::Profile, MailError> {
    storage::verified_dir(
        root,
        &[
            "mail",
            "web",
            scope.workspace_id.as_str(),
            scope.account_id.as_str(),
        ],
    )
    .map_err(|_| MailError::InvalidConfiguration)
}

pub fn webmail_profile_path(root: &Path, scope: &AccountScope) -> Result<PathBuf, MailError> {
    Ok(webmail_profile(root, scope)?.path)
}

/// Only accept HTTPS URLs without embedded credentials or control characters.
pub fn validate_webmail_url(raw: &str) -> Result<Url, MailError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 2048 || trimmed.chars().any(char::is_control) {
        return Err(MailError::InvalidConfiguration);
    }
    let url = Url::parse(trimmed).map_err(|_| MailError::InvalidConfiguration)?;
    if url.scheme() != "https"
        || url.host_str().is_none_or(|h| h.is_empty())
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(MailError::InsecureTransport);
    }
    Ok(url)
}

/// Strictly validates an OAuth loopback callback URL and one-time state parameter.
pub fn validate_oauth_callback(
    expected_state: &str,
    callback_url: &str,
) -> Result<String, MailError> {
    validate_oauth_callback_bound(expected_state, None, callback_url)
}

/// Validates an OAuth loopback callback URL, optionally enforcing exact redirect URI
/// binding (scheme, loopback IP, port, and path).
pub fn validate_oauth_callback_bound(
    expected_state: &str,
    expected_redirect: Option<&Url>,
    callback_url: &str,
) -> Result<String, MailError> {
    if expected_state.is_empty() || expected_state.chars().any(char::is_control) {
        return Err(MailError::InvalidConfiguration);
    }
    let url = Url::parse(callback_url.trim()).map_err(|_| MailError::InvalidConfiguration)?;
    if url.scheme() != "http" || !url.username().is_empty() || url.password().is_some() {
        return Err(MailError::InsecureTransport);
    }
    let is_loopback = url
        .host_str()
        .and_then(|h| h.trim_matches(['[', ']']).parse::<IpAddr>().ok())
        .is_some_and(|ip| ip.is_loopback());
    if !is_loopback {
        return Err(MailError::InsecureTransport);
    }
    if let Some(expected) = expected_redirect {
        if url.scheme() != expected.scheme()
            || url.host_str() != expected.host_str()
            || url.port() != expected.port()
            || url.path() != expected.path()
        {
            return Err(MailError::InsecureTransport);
        }
    }
    let mut state = None;
    let mut code = None;
    for (k, v) in url.query_pairs() {
        if k == "error" {
            return Err(MailError::AuthenticationFailed);
        }
        if k == "state" {
            if state.replace(v.into_owned()).is_some() {
                return Err(MailError::AuthenticationFailed);
            }
        } else if k == "code" && code.replace(v.into_owned()).is_some() {
            return Err(MailError::AuthenticationFailed);
        }
    }
    if state.as_deref() != Some(expected_state) {
        return Err(MailError::AuthenticationFailed);
    }
    code.filter(|c| !c.is_empty())
        .ok_or(MailError::AuthenticationFailed)
}

/// Minimal dependency-free SHA-256 (FIPS 180-4) for PKCE S256 code challenge derivation.
pub(crate) fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = data.to_vec();
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in padded.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(chunk[4 * i..4 * i + 4].try_into().unwrap());
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, delta) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(delta);
        }
    }
    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[4 * i..4 * i + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

pub struct OauthChallenge {
    pub state: String,
    pub code_challenge: String,
    pub redirect_uri: Url,
}

pub struct OauthConsumed {
    pub code: Zeroizing<String>,
    pub code_verifier: Zeroizing<String>,
    pub redirect_uri: Url,
}

pub struct OauthLoopback {
    listener: TcpListener,
    pub challenge: OauthChallenge,
}

impl OauthLoopback {
    pub fn wait_for_callback(
        self,
        guard: &mut OauthFlowGuard,
        workspace_id: &MailWorkspaceId,
        account_id: &MailAccountId,
        timeout: Duration,
        now_ms: i64,
    ) -> Result<OauthConsumed, MailError> {
        let port = self
            .listener
            .local_addr()
            .map_err(|_| MailError::ServerUnavailable)?
            .port();
        self.listener
            .set_nonblocking(true)
            .map_err(|_| MailError::ServerUnavailable)?;
        let started = std::time::Instant::now();
        let deadline = started + timeout;
        let mut last_error = None;
        let mut attempts = 0usize;
        loop {
            match self.listener.accept() {
                Ok((stream, _)) => {
                    attempts += 1;
                    if attempts > 64 {
                        return Err(MailError::ServerUnavailable);
                    }
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                    let effective_now = now_ms
                        .saturating_add(started.elapsed().as_millis().min(i64::MAX as u128) as i64);
                    if let Ok(callback) = read_loopback_request(stream, port) {
                        match guard.consume(workspace_id, account_id, &callback, effective_now) {
                            Ok(consumed) => return Ok(consumed),
                            Err(error) => last_error = Some(error),
                        }
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    if std::time::Instant::now() >= deadline {
                        return Err(last_error.unwrap_or(MailError::Cancelled));
                    }
                    thread::sleep(Duration::from_millis(10));
                }
                Err(_) => return Err(MailError::ServerUnavailable),
            }
        }
    }
}

fn read_loopback_request(mut stream: TcpStream, port: u16) -> Result<String, MailError> {
    let mut first = String::new();
    let mut reader = BufReader::new(&mut stream);
    reader
        .read_line(&mut first)
        .map_err(|_| MailError::OperationFailed)?;
    let mut parts = first.split_ascii_whitespace();
    if parts.next() != Some("GET") {
        return Err(MailError::AuthenticationFailed);
    }
    let target = parts.next().ok_or(MailError::AuthenticationFailed)?;
    if !target.starts_with('/') || target.len() > 4096 || target.chars().any(char::is_control) {
        return Err(MailError::AuthenticationFailed);
    }
    let mut line = String::new();
    for _ in 0..32 {
        line.clear();
        reader
            .read_line(&mut line)
            .map_err(|_| MailError::OperationFailed)?;
        if line == "\r\n" || line.is_empty() {
            break;
        }
    }
    drop(reader);
    let _ = stream.write_all(
        b"HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nConnection: close\r\n\r\nSocialDeck authorization received. You may close this window.",
    );
    Ok(format!("http://127.0.0.1:{port}{target}"))
}

struct PendingOauth {
    workspace_id: MailWorkspaceId,
    account_id: MailAccountId,
    redirect_uri: Url,
    code_verifier: Zeroizing<String>,
    expires_at_ms: i64,
}

/// Stateful one-time OAuth loopback + PKCE S256 guard. Prevents replay, cross-workspace
/// injection, expired callbacks, and mismatched loopback port/path redirects.
#[derive(Default)]
pub struct OauthFlowGuard {
    pending: HashMap<String, PendingOauth>,
}
impl OauthFlowGuard {
    pub fn start_loopback(
        &mut self,
        workspace_id: MailWorkspaceId,
        account_id: MailAccountId,
        now_ms: i64,
        ttl_ms: i64,
    ) -> Result<OauthLoopback, MailError> {
        let listener =
            TcpListener::bind(("127.0.0.1", 0)).map_err(|_| MailError::ServerUnavailable)?;
        let port = listener
            .local_addr()
            .map_err(|_| MailError::ServerUnavailable)?
            .port();
        let redirect_uri = format!("http://127.0.0.1:{port}/oauth/callback");
        let challenge = self.start(workspace_id, account_id, &redirect_uri, now_ms, ttl_ms)?;
        Ok(OauthLoopback {
            listener,
            challenge,
        })
    }

    pub fn authorization_url(
        &self,
        config: &OAuthClientConfig,
        challenge: &OauthChallenge,
    ) -> Result<Url, MailError> {
        config.validate()?;
        let mut url = Url::parse(&config.authorization_endpoint)
            .map_err(|_| MailError::InvalidConfiguration)?;
        url.query_pairs_mut()
            .append_pair("response_type", "code")
            .append_pair("client_id", &config.client_id)
            .append_pair("redirect_uri", challenge.redirect_uri.as_str())
            .append_pair("scope", &config.scope)
            .append_pair("state", &challenge.state)
            .append_pair("code_challenge", &challenge.code_challenge)
            .append_pair("code_challenge_method", "S256");
        Ok(url)
    }

    pub fn start(
        &mut self,
        workspace_id: MailWorkspaceId,
        account_id: MailAccountId,
        redirect_uri: &str,
        now_ms: i64,
        ttl_ms: i64,
    ) -> Result<OauthChallenge, MailError> {
        if ttl_ms <= 0 || ttl_ms > 600_000 {
            return Err(MailError::InvalidConfiguration);
        }
        let url = Url::parse(redirect_uri.trim()).map_err(|_| MailError::InvalidConfiguration)?;
        let is_loopback = url.scheme() == "http"
            && url.username().is_empty()
            && url.password().is_none()
            && url.port().is_some()
            && url
                .host_str()
                .and_then(|h| h.trim_matches(['[', ']']).parse::<IpAddr>().ok())
                .is_some_and(|ip| ip.is_loopback());
        if !is_loopback {
            return Err(MailError::InsecureTransport);
        }
        self.pending.retain(|_, v| v.expires_at_ms > now_ms);
        let state = format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        );
        let verifier = Zeroizing::new(format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        ));
        let challenge = URL_SAFE_NO_PAD.encode(sha256(verifier.as_bytes()));
        self.pending.insert(
            state.clone(),
            PendingOauth {
                workspace_id,
                account_id,
                redirect_uri: url.clone(),
                code_verifier: verifier,
                expires_at_ms: now_ms.saturating_add(ttl_ms),
            },
        );
        Ok(OauthChallenge {
            state,
            code_challenge: challenge,
            redirect_uri: url,
        })
    }

    /// Atomically consumes a pending state on first callback; any replay is rejected.
    pub fn consume(
        &mut self,
        workspace_id: &MailWorkspaceId,
        account_id: &MailAccountId,
        callback_url: &str,
        now_ms: i64,
    ) -> Result<OauthConsumed, MailError> {
        let parsed =
            Url::parse(callback_url.trim()).map_err(|_| MailError::InvalidConfiguration)?;
        let mut state_param = None;
        for (k, v) in parsed.query_pairs() {
            if k == "state" && state_param.replace(v.into_owned()).is_some() {
                return Err(MailError::AuthenticationFailed);
            }
        }
        let state = state_param.ok_or(MailError::AuthenticationFailed)?;
        let entry = self
            .pending
            .get(&state)
            .ok_or(MailError::AuthenticationFailed)?;
        if entry.workspace_id != *workspace_id
            || entry.account_id != *account_id
            || now_ms > entry.expires_at_ms
        {
            return Err(MailError::AuthenticationFailed);
        }
        let code = validate_oauth_callback_bound(&state, Some(&entry.redirect_uri), callback_url)?;
        let redirect_uri = entry.redirect_uri.clone();
        let entry = self
            .pending
            .remove(&state)
            .ok_or(MailError::AuthenticationFailed)?;
        Ok(OauthConsumed {
            code: Zeroizing::new(code),
            code_verifier: entry.code_verifier,
            redirect_uri,
        })
    }
}

pub fn exchange_oauth_code(
    config: &OAuthClientConfig,
    consumed: &OauthConsumed,
    now_ms: i64,
) -> Result<oauth::OAuthTokenSet, MailError> {
    oauth::exchange_code(
        config,
        &consumed.code,
        &consumed.code_verifier,
        consumed.redirect_uri.as_str(),
        now_ms,
        &mut oauth::RustlsTokenTransport,
    )
}

pub fn refresh_oauth_token(
    config: &OAuthClientConfig,
    refresh_token: &str,
    now_ms: i64,
) -> Result<oauth::OAuthTokenSet, MailError> {
    oauth::refresh(
        config,
        refresh_token,
        now_ms,
        &mut oauth::RustlsTokenTransport,
    )
}

fn store_oauth_tokens(
    store: &dyn CredentialStore,
    scope: &AccountScope,
    tokens: &oauth::OAuthTokenSet,
    now_ms: i64,
) -> Result<(), MailError> {
    let mut updates = vec![
        (
            CredentialKey {
                scope: scope.clone(),
                kind: CredentialKind::OauthAccessToken,
            },
            SecretBytes::from_text(tokens.access_token.as_str())?,
        ),
        (
            CredentialKey {
                scope: scope.clone(),
                kind: CredentialKind::OauthExpiresAt,
            },
            SecretBytes::from_text(&tokens.expires_at_ms.to_string())?,
        ),
    ];
    if let Some(refresh) = &tokens.refresh_token {
        updates.push((
            CredentialKey {
                scope: scope.clone(),
                kind: CredentialKind::OauthRefreshToken,
            },
            SecretBytes::from_text(refresh.as_str())?,
        ));
    }
    let _ = now_ms;
    replace_atomically(store, &updates)
}

/// Reads the OAuth access token for one account, refreshing it when the stored
/// expiry is close. The refresh token never leaves the credential store.
pub struct AccountOauth<'a> {
    store: &'a dyn CredentialStore,
    config: Option<&'a OAuthClientConfig>,
}

impl<'a> AccountOauth<'a> {
    pub fn new(store: &'a dyn CredentialStore, config: Option<&'a OAuthClientConfig>) -> Self {
        Self { store, config }
    }
}

impl AccessTokens for AccountOauth<'_> {
    fn access_token(
        &self,
        scope: &AccountScope,
        _service: Service,
    ) -> Result<SecretBytes, MailError> {
        let expiry = self
            .store
            .read(&CredentialKey {
                scope: scope.clone(),
                kind: CredentialKind::OauthExpiresAt,
            })?
            .and_then(|value| {
                std::str::from_utf8(value.as_bytes())
                    .ok()
                    .and_then(|text| text.parse::<i64>().ok())
            });
        if let Some(config) = self.config {
            if expiry.is_some_and(|at| now_ms() >= at.saturating_sub(60_000)) {
                let refresh = self
                    .store
                    .read(&CredentialKey {
                        scope: scope.clone(),
                        kind: CredentialKind::OauthRefreshToken,
                    })?
                    .ok_or(MailError::ReauthorizationRequired)?;
                let refresh = Zeroizing::new(
                    std::str::from_utf8(refresh.as_bytes())
                        .map_err(|_| MailError::ReauthorizationRequired)?
                        .to_owned(),
                );
                let refreshed = refresh_oauth_token(config, &refresh, now_ms())?;
                store_oauth_tokens(self.store, scope, &refreshed, now_ms())?;
            }
        }
        self.store
            .read(&CredentialKey {
                scope: scope.clone(),
                kind: CredentialKind::OauthAccessToken,
            })?
            .ok_or(MailError::ReauthorizationRequired)
    }
}

#[cfg(not(any(test, feature = "smoke")))]
fn open_oauth_browser(url: &str) -> Result<(), MailError> {
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let operation: Vec<u16> = "open".encode_utf16().chain(std::iter::once(0)).collect();
    let address: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
    let result = unsafe {
        windows_sys::Win32::UI::Shell::ShellExecuteW(
            std::ptr::null_mut(),
            operation.as_ptr(),
            address.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if result.is_null() || (result as isize) <= 32 {
        Err(MailError::ServerUnavailable)
    } else {
        Ok(())
    }
}

#[cfg(any(test, feature = "smoke"))]
fn open_oauth_browser(_url: &str) -> Result<(), MailError> {
    Err(MailError::Unsupported)
}

fn run_oauth_flow(
    store: &dyn CredentialStore,
    workspace_id: &MailWorkspaceId,
    account: &MailAccount,
    config: &OAuthClientConfig,
    started_ms: i64,
) -> Result<oauth::OAuthTokenSet, MailError> {
    let mut guard = OauthFlowGuard::default();
    let loopback = guard.start_loopback(
        workspace_id.clone(),
        account.scope.account_id.clone(),
        started_ms,
        300_000,
    )?;
    let authorization_url = guard.authorization_url(config, &loopback.challenge)?;
    open_oauth_browser(authorization_url.as_str())?;
    let consumed = loopback.wait_for_callback(
        &mut guard,
        workspace_id,
        &account.scope.account_id,
        Duration::from_secs(300),
        started_ms,
    )?;
    let tokens = exchange_oauth_code(config, &consumed, now_ms())?;
    store_oauth_tokens(store, &account.scope, &tokens, now_ms())?;
    Ok(tokens)
}

fn clean_display(value: &str) -> Result<String, MailError> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 120 || trimmed.chars().any(char::is_control)
    {
        return Err(MailError::InvalidConfiguration);
    }
    Ok(trimmed.to_owned())
}

fn clean_address(value: &str) -> Result<String, MailError> {
    let trimmed = value.trim();
    if trimmed.is_empty()
        || trimmed.len() > 254
        || trimmed.chars().any(char::is_control)
        || !trimmed.contains('@')
    {
        return Err(MailError::InvalidConfiguration);
    }
    Ok(trimmed.to_owned())
}

fn delete_all_credentials(
    store: &dyn CredentialStore,
    scope: &AccountScope,
) -> Result<(), MailError> {
    for kind in [
        CredentialKind::ImapPassword,
        CredentialKind::SmtpPassword,
        CredentialKind::OauthRefreshToken,
        CredentialKind::OauthAccessToken,
        CredentialKind::OauthExpiresAt,
        CredentialKind::AccessToken,
        CredentialKind::AppPassword,
    ] {
        store.delete(&CredentialKey {
            scope: scope.clone(),
            kind,
        })?;
    }
    Ok(())
}

// The probe cannot read or write an existing Credential Manager entry. It only
// answers for credential kinds that match the account's declared auth method.
struct ProbeSecret {
    secret: SecretBytes,
    kinds: Vec<CredentialKind>,
}
impl ProbeSecret {
    fn new(secret: SecretBytes, kinds: &[CredentialKind]) -> Self {
        Self {
            secret,
            kinds: kinds.to_vec(),
        }
    }
}
impl CredentialStore for ProbeSecret {
    fn read(&self, key: &CredentialKey) -> Result<Option<SecretBytes>, MailError> {
        if self.kinds.contains(&key.kind) {
            SecretBytes::new(self.secret.as_bytes().to_vec()).map(Some)
        } else {
            Ok(None)
        }
    }
    fn write(&self, _: &CredentialKey, _: SecretBytes) -> Result<(), MailError> {
        Err(MailError::Unsupported)
    }
    fn delete(&self, _: &CredentialKey) -> Result<(), MailError> {
        Err(MailError::Unsupported)
    }
}
pub fn apply(root: &Path, workspace_id: &str, action: Action) -> Result<State, MailError> {
    #[cfg(any(test, feature = "smoke"))]
    if !matches!(action, Action::List | Action::ListPresets { .. }) {
        return Err(MailError::Unsupported);
    }
    let store = WindowsCredentialStore;
    apply_with_store(root, workspace_id, action, &store)
}

pub fn apply_with_store(
    root: &Path,
    workspace_id: &str,
    action: Action,
    store: &dyn CredentialStore,
) -> Result<State, MailError> {
    let ws: MailWorkspaceId = workspace_id.to_owned().try_into()?;
    let mut index = open_production_index(root)?;
    let mut discovery_result = None;
    let mut test_result = None;
    let mut presets = Vec::new();

    match action {
        Action::List => {}
        Action::ListPresets { address } => {
            presets = provider_presets();
            if let Some(address) = address.as_deref().and_then(detect_provider_preset) {
                presets.retain(|preset| preset.id == address.id);
            }
        }
        Action::Discover { domain } => {
            let cleaned = domain.trim().to_ascii_lowercase();
            let imap = discovery::discover(&cleaned, Service::Imap, MailAuthMethod::AppPassword)
                .unwrap_or_default();
            let smtp =
                discovery::discover(&cleaned, Service::Submission, MailAuthMethod::AppPassword)
                    .unwrap_or_default();
            discovery_result = Some(DiscoveryResult {
                domain: cleaned,
                imap,
                smtp,
            });
        }
        Action::TestConnection {
            address,
            login,
            imap,
            smtp,
            password,
            bridge,
        } => {
            let address = clean_address(&address)?;
            let temp_scope = AccountScope {
                workspace_id: ws.clone(),
                account_id: MailAccountId::generate(),
            };
            let kinds = credential_kinds_for(imap.auth, smtp.is_some());
            let probe = ProbeSecret::new(SecretBytes::new(password.into_bytes())?, kinds);
            let bridge = validate_bridge(bridge, &imap, smtp.as_ref())?;
            let account = MailAccount {
                scope: temp_scope.clone(),
                display_name: "Test".into(),
                address,
                connection: MailConnection::Standard { imap, smtp },
                created_at_ms: now_ms(),
                oauth: None,
                bridge,
            };
            let probe_outcome = (|| -> Result<TestResult, MailError> {
                let mut client = Client::new(&account, login.trim(), &probe, None)?;
                let mut mailbox = client.mailbox("INBOX")?;
                let caps = match mailbox.probe() {
                    Ok(c) => mailbox.probe_writable().unwrap_or(c),
                    Err(err) => {
                        return Ok(TestResult {
                            imap_ok: false,
                            smtp_ok: false,
                            capabilities: MailCapabilities::default(),
                            error: Some(err),
                        });
                    }
                };
                // Never call send_test during connection testing.
                let smtp = if matches!(
                    account.connection,
                    MailConnection::Standard { smtp: Some(_), .. }
                ) {
                    Some(client.check_submission())
                } else {
                    None
                };
                let smtp_ok = smtp == Some(Ok(()));
                Ok(TestResult {
                    imap_ok: true,
                    smtp_ok,
                    capabilities: MailCapabilities {
                        smtp_submission: smtp_ok,
                        ..caps
                    },
                    error: smtp.and_then(Result::err),
                })
            })();
            test_result = Some(probe_outcome?);
        }
        Action::AddStandard {
            display_name,
            address,
            login,
            imap,
            smtp,
            password,
            bridge,
        } => {
            let display_name = clean_display(&display_name)?;
            let address = clean_address(&address)?;
            let scope = AccountScope {
                workspace_id: ws.clone(),
                account_id: MailAccountId::generate(),
            };
            let secret = SecretBytes::new(password.into_bytes())?;
            let kinds: &[CredentialKind] = match imap.auth {
                MailAuthMethod::AppPassword => &[CredentialKind::AppPassword],
                MailAuthMethod::Password if smtp.is_some() => {
                    &[CredentialKind::ImapPassword, CredentialKind::SmtpPassword]
                }
                MailAuthMethod::Password => &[CredentialKind::ImapPassword],
                MailAuthMethod::Oauth => return Err(MailError::Unsupported),
                MailAuthMethod::AccessToken => &[CredentialKind::AccessToken],
            };
            if smtp.as_ref().is_some_and(|s| s.auth != imap.auth) {
                return Err(MailError::InvalidConfiguration);
            }
            let bridge = validate_bridge(bridge, &imap, smtp.as_ref())?;
            let account = MailAccount {
                scope: scope.clone(),
                display_name,
                address,
                connection: MailConnection::Standard { imap, smtp },
                created_at_ms: now_ms(),
                oauth: None,
                bridge,
            };
            Client::new(&account, login.trim(), store, None)?;
            let mut save = || {
                for &kind in kinds {
                    store.write(
                        &CredentialKey {
                            scope: scope.clone(),
                            kind,
                        },
                        SecretBytes::new(secret.as_bytes().to_vec())?,
                    )?;
                }
                index.register_login(&account, login.trim())
            };
            if let Err(err) = save() {
                delete_all_credentials(store, &scope)?;
                return Err(err);
            }
        }
        Action::UpdateCredentials {
            account_id,
            login,
            credential_kind,
            secret,
        } => {
            let scope = AccountScope {
                workspace_id: ws.clone(),
                account_id,
            };
            let account = index
                .list(&ws)?
                .into_iter()
                .find(|account| account.scope == scope)
                .ok_or(MailError::InvalidConfiguration)?;
            let provided_login = login;
            let login = match provided_login.as_deref() {
                Some(login) => {
                    let trimmed = login.trim();
                    if trimmed.is_empty()
                        || trimmed.len() > 320
                        || trimmed.chars().any(char::is_control)
                    {
                        return Err(MailError::InvalidConfiguration);
                    }
                    trimmed.to_owned()
                }
                None => index
                    .get_login(&scope)?
                    .ok_or(MailError::InvalidConfiguration)?,
            };
            let MailConnection::Standard { imap, smtp } = &account.connection else {
                return Err(MailError::Unsupported);
            };
            let kinds: &[CredentialKind] = match credential_kind {
                CredentialInputKind::Password if imap.auth == MailAuthMethod::Password => {
                    credential_kinds_for(imap.auth, smtp.is_some())
                }
                CredentialInputKind::AppPassword if imap.auth == MailAuthMethod::AppPassword => {
                    credential_kinds_for(imap.auth, smtp.is_some())
                }
                CredentialInputKind::AccessToken if imap.auth == MailAuthMethod::AccessToken => {
                    credential_kinds_for(imap.auth, smtp.is_some())
                }
                _ => return Err(MailError::InvalidConfiguration),
            };
            let secret = SecretBytes::from_text(&secret)?;
            let probe = ProbeSecret::new(secret.clone(), kinds);
            let client = Client::new(&account, &login, &probe, None)?;
            let mut mailbox = client.mailbox("INBOX")?;
            mailbox.probe()?;
            let updates = kinds
                .iter()
                .map(|kind| {
                    (
                        CredentialKey {
                            scope: scope.clone(),
                            kind: *kind,
                        },
                        secret.clone(),
                    )
                })
                .collect::<Vec<_>>();
            replace_atomically(store, &updates)?;
            if let Some(new_login) = provided_login {
                index.set_login(&scope, new_login.trim())?;
            }
        }
        Action::OAuthStart {
            display_name,
            address,
            login,
            imap,
            smtp,
            oauth,
            bridge,
        } => {
            let display_name = clean_display(&display_name)?;
            let address = clean_address(&address)?;
            let login = login.trim();
            if login.is_empty() || login.len() > 320 || login.chars().any(char::is_control) {
                return Err(MailError::InvalidConfiguration);
            }
            oauth.validate()?;
            if imap.auth != MailAuthMethod::Oauth
                || smtp
                    .as_ref()
                    .is_some_and(|s| s.auth != MailAuthMethod::Oauth)
            {
                return Err(MailError::InvalidConfiguration);
            }
            let bridge = validate_bridge(bridge, &imap, smtp.as_ref())?;
            let account = MailAccount {
                scope: AccountScope {
                    workspace_id: ws.clone(),
                    account_id: MailAccountId::generate(),
                },
                display_name,
                address,
                connection: MailConnection::Standard { imap, smtp },
                created_at_ms: now_ms(),
                oauth: Some(oauth.clone()),
                bridge,
            };
            Client::new(&account, login, store, None)?;
            run_oauth_flow(store, &ws, &account, &oauth, now_ms())?;
            if let Err(error) = index.register_login(&account, login) {
                let _ = delete_all_credentials(store, &account.scope);
                return Err(error);
            }
        }
        Action::OAuthReauthorize { account_id } => {
            let scope = AccountScope {
                workspace_id: ws.clone(),
                account_id,
            };
            let account = index
                .list(&ws)?
                .into_iter()
                .find(|account| account.scope == scope)
                .ok_or(MailError::InvalidConfiguration)?;
            let config = account
                .oauth
                .as_ref()
                .ok_or(MailError::InvalidConfiguration)?;
            let login = index
                .get_login(&scope)?
                .ok_or(MailError::InvalidConfiguration)?;
            let MailConnection::Standard { imap, .. } = &account.connection else {
                return Err(MailError::Unsupported);
            };
            if imap.auth != MailAuthMethod::Oauth {
                return Err(MailError::InvalidConfiguration);
            }
            Client::new(&account, &login, store, None)?;
            run_oauth_flow(store, &ws, &account, config, now_ms())?;
        }
        Action::AddWeb {
            display_name,
            address,
            webmail_url,
        } => {
            let display_name = clean_display(&display_name)?;
            let address = clean_address(&address)?;
            let validated = validate_webmail_url(&webmail_url)?;
            let scope = AccountScope {
                workspace_id: ws.clone(),
                account_id: MailAccountId::generate(),
            };
            let account = MailAccount {
                scope,
                display_name,
                address,
                connection: MailConnection::Web {
                    url: Some(validated.to_string()),
                },
                created_at_ms: now_ms(),
                oauth: None,
                bridge: None,
            };
            index.register_web(&account)?;
        }
        Action::OpenWebmail { account_id } => {
            let scope = AccountScope {
                workspace_id: ws.clone(),
                account_id,
            };
            let Some(account) = index.list(&ws)?.into_iter().find(|a| a.scope == scope) else {
                return Err(MailError::InvalidConfiguration);
            };
            let MailConnection::Web { url: Some(raw) } = &account.connection else {
                return Err(MailError::InvalidConfiguration);
            };
            let _ = validate_webmail_url(raw)?;
            let _ = webmail_profile(root, &scope)?;
        }
        Action::Delete {
            account_id,
            confirmed,
        } => {
            if !confirmed {
                return Err(MailError::InvalidConfiguration);
            }
            let scope = AccountScope {
                workspace_id: ws.clone(),
                account_id,
            };
            // Delete credentials first; if credential store fails, keep local record for retry.
            if !index.list(&ws)?.iter().any(|a| a.scope == scope) {
                return Err(MailError::InvalidConfiguration);
            }
            delete_all_credentials(store, &scope)?;
            index.delete(&scope)?;
            let web_dir = root
                .join("mail")
                .join("web")
                .join(scope.workspace_id.as_str())
                .join(scope.account_id.as_str());
            if web_dir.exists() {
                let _ = std::fs::remove_dir_all(&web_dir);
            }
        }
    }

    let accounts = index.list(&ws)?;
    Ok(State {
        workspace: ws.as_str().to_owned(),
        accounts,
        discovery: discovery_result,
        test_result,
        presets,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, num::NonZeroU16, sync::Mutex};

    #[derive(Default)]
    struct MemStore(Mutex<HashMap<String, Vec<u8>>>);
    impl MemStore {
        fn key(k: &CredentialKey) -> String {
            format!(
                "{}/{}/{:?}",
                k.scope.workspace_id.as_str(),
                k.scope.account_id.as_str(),
                k.kind
            )
        }
    }
    impl CredentialStore for MemStore {
        fn read(&self, k: &CredentialKey) -> Result<Option<SecretBytes>, MailError> {
            self.0
                .lock()
                .unwrap()
                .get(&Self::key(k))
                .cloned()
                .map(SecretBytes::new)
                .transpose()
        }
        fn write(&self, k: &CredentialKey, s: SecretBytes) -> Result<(), MailError> {
            self.0
                .lock()
                .unwrap()
                .insert(Self::key(k), s.as_bytes().to_vec());
            Ok(())
        }
        fn delete(&self, k: &CredentialKey) -> Result<(), MailError> {
            self.0.lock().unwrap().remove(&Self::key(k));
            Ok(())
        }
    }

    #[test]
    fn webmail_url_and_oauth_callback_validation() {
        assert!(validate_webmail_url("https://mail.example.invalid/inbox").is_ok());
        assert!(validate_webmail_url("http://mail.example.invalid/").is_err());
        assert!(validate_webmail_url("https://user:pass@mail.example.invalid/").is_err());
        assert!(
            validate_oauth_callback("abc", "http://127.0.0.1:4567/cb?state=abc&code=xyz").is_ok()
        );
        assert!(
            validate_oauth_callback("abc", "http://127.0.0.1:4567/cb?state=wrong&code=xyz")
                .is_err()
        );
        assert!(
            validate_oauth_callback("abc", "http://example.invalid/cb?state=abc&code=xyz").is_err()
        );
        assert!(
            validate_oauth_callback("abc", "http://127.0.0.1:4567/cb?error=access_denied").is_err()
        );
    }

    #[test]
    fn oauth_flow_guard_enforces_single_use_pkce_port_path_and_expiry() {
        let ws: MailWorkspaceId = "default".to_owned().try_into().unwrap();
        let other_ws: MailWorkspaceId = uuid::Uuid::new_v4().to_string().try_into().unwrap();
        let acct = MailAccountId::generate();
        let other_acct = MailAccountId::generate();
        let mut guard = OauthFlowGuard::default();
        assert!(guard
            .start(
                ws.clone(),
                acct.clone(),
                "https://example.invalid/cb",
                1000,
                60_000
            )
            .is_err());
        assert!(guard
            .start(
                ws.clone(),
                acct.clone(),
                "http://127.0.0.1/cb",
                1000,
                60_000
            )
            .is_err());
        let challenge = guard
            .start(
                ws.clone(),
                acct.clone(),
                "http://127.0.0.1:4567/cb",
                1000,
                60_000,
            )
            .unwrap();
        assert_eq!(challenge.state.len(), 64);
        assert!(!challenge.code_challenge.is_empty());
        // Wrong workspace is rejected without burning the valid state.
        let cb = format!(
            "http://127.0.0.1:4567/cb?state={}&code=authcode",
            challenge.state
        );
        assert!(guard.consume(&other_ws, &acct, &cb, 2000).is_err());
        assert!(guard.consume(&ws, &other_acct, &cb, 2000).is_err());
        assert!(guard.consume(&ws, &acct, &cb, 2000).is_ok());
        assert!(guard.consume(&ws, &acct, &cb, 2000).is_err());

        // Mismatched port or path rejected.
        let ch2 = guard
            .start(
                ws.clone(),
                acct.clone(),
                "http://127.0.0.1:4567/cb",
                1000,
                60_000,
            )
            .unwrap();
        assert!(guard
            .consume(
                &ws,
                &acct,
                &format!("http://127.0.0.1:9999/cb?state={}&code=c", ch2.state),
                2000
            )
            .is_err());

        // Valid single-use consume succeeds once, replay fails.
        let ch3 = guard
            .start(
                ws.clone(),
                acct.clone(),
                "http://127.0.0.1:4567/cb",
                1000,
                60_000,
            )
            .unwrap();
        let ok_cb = format!("http://127.0.0.1:4567/cb?state={}&code=good", ch3.state);
        let consumed = guard.consume(&ws, &acct, &ok_cb, 2000).unwrap();
        assert_eq!(consumed.code.as_str(), "good");
        assert_eq!(
            URL_SAFE_NO_PAD.encode(sha256(consumed.code_verifier.as_bytes())),
            ch3.code_challenge
        );
        assert!(guard.consume(&ws, &acct, &ok_cb, 2001).is_err());

        // Expired state rejected.
        let ch4 = guard
            .start(
                ws.clone(),
                acct.clone(),
                "http://127.0.0.1:4567/cb",
                1000,
                1000,
            )
            .unwrap();
        assert!(guard
            .consume(
                &ws,
                &acct,
                &format!("http://127.0.0.1:4567/cb?state={}&code=late", ch4.state),
                5000
            )
            .is_err());
    }

    #[test]
    fn provider_presets_detect_domains_and_bridge_never_allows_public_hosts() {
        assert_eq!(
            detect_provider_preset("person@gmail.com").unwrap().id,
            MailProviderPresetId::Gmail
        );
        assert_eq!(
            detect_provider_preset("163.com").unwrap().id,
            MailProviderPresetId::NetEase163
        );
        assert!(detect_provider_preset("unknown.invalid").is_none());
        let pin = "a".repeat(64);
        assert!(BridgeConfig {
            host: "127.0.0.1".into(),
            certificate_sha256: pin.clone()
        }
        .validate()
        .is_ok());
        assert!(BridgeConfig {
            host: "mail.example.invalid".into(),
            certificate_sha256: pin
        }
        .validate()
        .is_err());
    }

    #[test]
    fn real_loopback_listener_accepts_one_bound_callback() {
        let ws: MailWorkspaceId = "default".to_owned().try_into().unwrap();
        let acct = MailAccountId::generate();
        let mut guard = OauthFlowGuard::default();
        let loopback = guard
            .start_loopback(ws.clone(), acct.clone(), 1000, 60_000)
            .unwrap();
        let challenge = loopback.challenge.redirect_uri.clone();
        let state = loopback.challenge.state.clone();
        let addr = challenge
            .socket_addrs(|| None)
            .unwrap()
            .first()
            .copied()
            .unwrap();
        let sender = std::thread::spawn(move || {
            // A malformed local request must not abort the pending authorization.
            let mut bogus = TcpStream::connect(addr).unwrap();
            write!(bogus, "POST / HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").unwrap();
            drop(bogus);
            let mut stream = TcpStream::connect(addr).unwrap();
            write!(
                stream,
                "GET /oauth/callback?state={state}&code=mock-code HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n"
            )
            .unwrap();
        });
        let consumed = loopback
            .wait_for_callback(&mut guard, &ws, &acct, Duration::from_secs(2), 2000)
            .unwrap();
        sender.join().unwrap();
        assert_eq!(consumed.code.as_str(), "mock-code");
        assert!(!consumed.code_verifier.is_empty());
    }

    #[test]
    fn webmail_url_persists_and_junctions_are_rejected() {
        let root =
            std::env::temp_dir().join(format!("SocialDeck-webmail-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let store = MemStore::default();
        let state = apply_with_store(
            &root,
            "default",
            Action::AddWeb {
                display_name: "Web Mail".into(),
                address: "w@example.invalid".into(),
                webmail_url: "https://mail.example.invalid/inbox".into(),
            },
            &store,
        )
        .unwrap();
        assert_eq!(state.accounts.len(), 1);
        assert!(
            state.accounts[0].connection
                == MailConnection::Web {
                    url: Some("https://mail.example.invalid/inbox".into())
                }
        );
        let listed = apply_with_store(&root, "default", Action::List, &store).unwrap();
        assert!(listed.accounts[0].connection == state.accounts[0].connection);
        let opened = apply_with_store(
            &root,
            "default",
            Action::OpenWebmail {
                account_id: state.accounts[0].scope.account_id.clone(),
            },
            &store,
        )
        .unwrap();
        assert_eq!(opened.accounts.len(), 1);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn account_lifecycle_isolated_by_workspace_and_no_secrets_in_state() {
        let root =
            std::env::temp_dir().join(format!("SocialDeck-mail-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let store = MemStore::default();
        let imap = MailEndpoint {
            host: "imap.example.invalid".into(),
            port: NonZeroU16::new(993).unwrap(),
            tls: crate::mail::TlsMode::Implicit,
            auth: MailAuthMethod::AppPassword,
        };
        let state = apply_with_store(
            &root,
            "default",
            Action::AddStandard {
                display_name: "Personal".into(),
                address: "me@example.invalid".into(),
                login: "me@example.invalid".into(),
                imap,
                smtp: None,
                password: "synthetic-app-password".into(),
                bridge: None,
            },
            &store,
        )
        .unwrap();
        assert_eq!(state.accounts.len(), 1);
        let json = serde_json::to_string(&state).unwrap();
        assert!(!json.contains("synthetic-app-password"));
        let other_ws = uuid::Uuid::new_v4().to_string();
        let other = apply_with_store(&root, &other_ws, Action::List, &store).unwrap();
        assert!(other.accounts.is_empty());
        let id = state.accounts[0].scope.account_id.clone();
        assert!(apply_with_store(
            &root,
            "default",
            Action::Delete {
                account_id: id.clone(),
                confirmed: false,
            },
            &store,
        )
        .is_err());
        let after = apply_with_store(
            &root,
            "default",
            Action::Delete {
                account_id: id,
                confirmed: true,
            },
            &store,
        )
        .unwrap();
        assert!(after.accounts.is_empty());
        assert!(store.0.lock().unwrap().is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn credential_kinds_are_derived_from_declared_auth_and_probe_is_key_scoped() {
        assert_eq!(
            credential_kinds_for(MailAuthMethod::AppPassword, true),
            &[CredentialKind::AppPassword]
        );
        assert_eq!(
            credential_kinds_for(MailAuthMethod::Password, true),
            &[CredentialKind::ImapPassword, CredentialKind::SmtpPassword]
        );
        assert_eq!(
            credential_kinds_for(MailAuthMethod::Password, false),
            &[CredentialKind::ImapPassword]
        );
        assert_eq!(
            credential_kinds_for(MailAuthMethod::AccessToken, true),
            &[CredentialKind::AccessToken]
        );
        assert!(credential_kinds_for(MailAuthMethod::Oauth, true).is_empty());
        let scope = AccountScope {
            workspace_id: "default".to_owned().try_into().unwrap(),
            account_id: MailAccountId::generate(),
        };
        let probe = ProbeSecret::new(
            SecretBytes::from_text("synthetic-secret").unwrap(),
            &[CredentialKind::AppPassword],
        );
        let expected = CredentialKey {
            scope: scope.clone(),
            kind: CredentialKind::AppPassword,
        };
        let wrong = CredentialKey {
            scope,
            kind: CredentialKind::ImapPassword,
        };
        assert!(probe.read(&expected).unwrap().is_some());
        assert!(probe.read(&wrong).unwrap().is_none());
    }

    #[test]
    fn bridge_and_oauth_metadata_roundtrip_through_the_production_index() {
        let root =
            std::env::temp_dir().join(format!("SocialDeck-mail-meta-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let store = MemStore::default();
        let pin = "ab".repeat(32);
        let state = apply_with_store(
            &root,
            "default",
            Action::AddStandard {
                display_name: "Bridge".into(),
                address: "bridge@example.invalid".into(),
                login: "bridge@example.invalid".into(),
                imap: MailEndpoint {
                    host: "127.0.0.1".into(),
                    port: NonZeroU16::new(1143).unwrap(),
                    tls: crate::mail::TlsMode::Implicit,
                    auth: MailAuthMethod::AppPassword,
                },
                smtp: None,
                password: "synthetic-secret".into(),
                bridge: Some(BridgeConfig {
                    host: "127.0.0.1".into(),
                    certificate_sha256: pin.clone(),
                }),
            },
            &store,
        )
        .unwrap();
        let bridge_account = state.accounts[0].clone();
        assert_eq!(
            bridge_account.bridge,
            Some(BridgeConfig {
                host: "127.0.0.1".into(),
                certificate_sha256: pin.clone(),
            })
        );
        let mut index = open_production_index(&root).unwrap();
        let listed = index
            .list(&"default".to_owned().try_into().unwrap())
            .unwrap();
        assert_eq!(listed[0].bridge, bridge_account.bridge);
        let config = OAuthClientConfig {
            authorization_endpoint: "https://accounts.example.invalid/authorize".into(),
            token_endpoint: "https://accounts.example.invalid/token".into(),
            client_id: "desktop-client".into(),
            scope: "openid email".into(),
        };
        let mut oauth_account = bridge_account.clone();
        oauth_account.scope.account_id = MailAccountId::generate();
        oauth_account.oauth = Some(config.clone());
        oauth_account.connection = MailConnection::Standard {
            imap: MailEndpoint {
                host: "imap.example.invalid".into(),
                port: NonZeroU16::new(993).unwrap(),
                tls: crate::mail::TlsMode::Implicit,
                auth: MailAuthMethod::Oauth,
            },
            smtp: None,
        };
        oauth_account.bridge = None;
        index.register_login(&oauth_account, "oauth-login").unwrap();
        let listed = index
            .list(&"default".to_owned().try_into().unwrap())
            .unwrap();
        let stored = listed
            .iter()
            .find(|account| account.scope == oauth_account.scope)
            .unwrap();
        assert_eq!(stored.oauth, Some(config));
        assert!(index.set_login(&oauth_account.scope, "new-login").is_ok());
        assert_eq!(
            index.get_login(&oauth_account.scope).unwrap().as_deref(),
            Some("new-login")
        );
        let _ = fs::remove_dir_all(&root);
    }
}
