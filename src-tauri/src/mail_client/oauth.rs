//! Small HTTPS OAuth token client. It deliberately supports only the token
//! endpoint subset SocialDeck needs and never logs request or response bodies.
use super::*;
use crate::mail::OAuthClientConfig;
use std::{collections::BTreeMap, num::NonZeroU16};
use zeroize::Zeroizing;

#[derive(Clone, PartialEq, Eq)]
pub struct OAuthTokenSet {
    pub access_token: Zeroizing<String>,
    pub refresh_token: Option<Zeroizing<String>>,
    pub expires_at_ms: i64,
}

pub trait TokenTransport {
    fn post_form(&mut self, endpoint: &str, form: &[(String, String)])
        -> Result<Zeroizing<String>>;
}

pub fn exchange_code<T: TokenTransport>(
    config: &OAuthClientConfig,
    code: &str,
    verifier: &str,
    redirect_uri: &str,
    now_ms: i64,
    transport: &mut T,
) -> Result<OAuthTokenSet> {
    config.validate()?;
    if code.is_empty() || verifier.is_empty() {
        return Err(InvalidConfiguration);
    }
    let body = transport.post_form(
        &config.token_endpoint,
        &[
            ("grant_type".into(), "authorization_code".into()),
            ("code".into(), code.into()),
            ("code_verifier".into(), verifier.into()),
            ("client_id".into(), config.client_id.clone()),
            ("redirect_uri".into(), redirect_uri.into()),
        ],
    )?;
    parse_token_response(&body, now_ms)
}

pub fn refresh<T: TokenTransport>(
    config: &OAuthClientConfig,
    refresh_token: &str,
    now_ms: i64,
    transport: &mut T,
) -> Result<OAuthTokenSet> {
    config.validate()?;
    if refresh_token.is_empty() {
        return Err(ReauthorizationRequired);
    }
    let body = transport.post_form(
        &config.token_endpoint,
        &[
            ("grant_type".into(), "refresh_token".into()),
            ("refresh_token".into(), refresh_token.into()),
            ("client_id".into(), config.client_id.clone()),
        ],
    )?;
    let mut tokens = parse_token_response(&body, now_ms)?;
    if tokens.refresh_token.is_none() {
        tokens.refresh_token = Some(Zeroizing::new(refresh_token.to_owned()));
    }
    Ok(tokens)
}

#[derive(serde::Deserialize)]
struct RawTokenResponse {
    access_token: Option<String>,
    refresh_token: Option<String>,
    expires_in: Option<u64>,
    error: Option<String>,
}

fn parse_token_response(body: &str, now_ms: i64) -> Result<OAuthTokenSet> {
    let raw: RawTokenResponse = serde_json::from_str(body).map_err(|_| OperationFailed)?;
    if raw.error.is_some() {
        return Err(AuthenticationFailed);
    }
    let access_token = raw
        .access_token
        .filter(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_graphic()))
        .ok_or(AuthenticationFailed)?;
    let refresh_token = raw
        .refresh_token
        .filter(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_graphic()))
        .map(Zeroizing::new);
    let expires_in = raw.expires_in.unwrap_or(3600).clamp(1, 2_592_000);
    Ok(OAuthTokenSet {
        access_token: Zeroizing::new(access_token),
        refresh_token,
        expires_at_ms: now_ms.saturating_add((expires_in as i64).saturating_mul(1000)),
    })
}

pub struct RustlsTokenTransport;

impl TokenTransport for RustlsTokenTransport {
    fn post_form(
        &mut self,
        endpoint: &str,
        form: &[(String, String)],
    ) -> Result<Zeroizing<String>> {
        let url = tauri::Url::parse(endpoint.trim()).map_err(|_| InvalidConfiguration)?;
        if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some() {
            return Err(InsecureTransport);
        }
        let host = url
            .host_str()
            .filter(|h| !h.is_empty())
            .ok_or(InvalidConfiguration)?;
        let port = NonZeroU16::new(url.port().unwrap_or(443)).ok_or(InvalidConfiguration)?;
        let endpoint = MailEndpoint {
            host: host.to_owned(),
            port,
            tls: TlsMode::Implicit,
            auth: MailAuthMethod::Password,
        };
        let roots =
            rustls::RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        let mut wire = wire::Wire::connect(&endpoint, wire::config(roots)?)?;
        let encoded = Zeroizing::new(
            form.iter()
                .map(|(k, v)| format!("{}={}", encode(k), encode(v)))
                .collect::<Vec<_>>()
                .join("&"),
        );
        let path = if url.path().is_empty() {
            "/"
        } else {
            url.path()
        };
        let path = match url.query() {
            Some(query) => format!("{path}?{query}"),
            None => path.to_owned(),
        };
        let host_header = match url.port() {
            Some(port) => format!("{host}:{port}"),
            None => host.to_owned(),
        };
        for line in [
            format!("POST {path} HTTP/1.1"),
            format!("Host: {host_header}"),
            "Content-Type: application/x-www-form-urlencoded".to_owned(),
            format!("Content-Length: {}", encoded.len()),
            "Connection: close".to_owned(),
            String::new(),
        ] {
            wire.send(&line)?;
        }
        wire.send(&encoded)?;
        let mut headers = BTreeMap::new();
        let mut status = None;
        for _ in 0..64 {
            let line = wire.text()?;
            if status.is_none() {
                let mut fields = line.split_ascii_whitespace();
                let version = fields.next();
                if version != Some("HTTP/1.1") && version != Some("HTTP/1.0") {
                    return Err(OperationFailed);
                }
                status = fields.next().and_then(|v| v.parse::<u16>().ok());
                continue;
            }
            if line.is_empty() {
                break;
            }
            let Some((key, value)) = line.split_once(':') else {
                return Err(OperationFailed);
            };
            headers.insert(key.trim().to_ascii_lowercase(), value.trim().to_owned());
        }
        if status != Some(200) {
            return Err(match status {
                Some(400 | 401 | 403) => AuthenticationFailed,
                Some(429) => ServerUnavailable,
                _ => OperationFailed,
            });
        }
        let length = headers
            .get("content-length")
            .and_then(|v| v.parse::<usize>().ok())
            .filter(|v| *v <= 64 * 1024)
            .ok_or(OperationFailed)?;
        String::from_utf8(wire.literal(length)?)
            .map(Zeroizing::new)
            .map_err(|_| OperationFailed)
    }
}

fn encode(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push('%');
            out.push(char::from(b"0123456789ABCDEF"[(byte >> 4) as usize]));
            out.push(char::from(b"0123456789ABCDEF"[(byte & 15) as usize]));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        requests: Vec<Vec<(String, String)>>,
        response: String,
    }
    impl TokenTransport for Mock {
        fn post_form(&mut self, _: &str, form: &[(String, String)]) -> Result<Zeroizing<String>> {
            self.requests.push(form.to_vec());
            Ok(Zeroizing::new(self.response.clone()))
        }
    }
    fn config() -> OAuthClientConfig {
        OAuthClientConfig {
            authorization_endpoint: "https://accounts.example.invalid/authorize".into(),
            token_endpoint: "https://accounts.example.invalid/token".into(),
            client_id: "desktop-client".into(),
            scope: "openid email".into(),
        }
    }
    #[test]
    fn exchange_and_refresh_are_form_encoded_without_client_secret() {
        let mut mock = Mock {
            response: r#"{"access_token":"a-token","refresh_token":"r-token","expires_in":60}"#
                .into(),
            ..Default::default()
        };
        let tokens = exchange_code(
            &config(),
            "code",
            "verifier",
            "http://127.0.0.1:4567/oauth/callback",
            1000,
            &mut mock,
        )
        .unwrap();
        assert_eq!(&*tokens.access_token, "a-token");
        assert_eq!(
            mock.requests[0][0],
            ("grant_type".into(), "authorization_code".into())
        );
        assert!(!mock.requests[0].iter().any(|(k, _)| k == "client_secret"));
        assert!(mock.requests[0]
            .iter()
            .any(|(k, v)| k == "redirect_uri" && v == "http://127.0.0.1:4567/oauth/callback"));
        mock.response = r#"{"access_token":"new-token","expires_in":30}"#.into();
        let refreshed = refresh(&config(), "r-token", 2000, &mut mock).unwrap();
        assert_eq!(&*refreshed.access_token, "new-token");
        assert_eq!(&*refreshed.refresh_token.unwrap(), "r-token");
    }
}
