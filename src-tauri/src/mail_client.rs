//! Blocking worker API. No automatic startup, IPC exposure or background submission.
use crate::{
    mail::*,
    mail_credentials::{CredentialKey, CredentialKind, CredentialStore, SecretBytes},
};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{sync::Arc, time::Duration};
use zeroize::Zeroizing;

pub mod discovery;
mod imap;
mod index;
pub mod oauth;
pub mod sanitize;
mod smtp;
#[cfg(test)]
mod tests;
mod wire;
mod worker;

pub use imap::Imap;
pub use index::Index;
pub use smtp::TestSend;
use wire::Wire;
pub use worker::{Monitor, Update};
use MailError::*;
type Result<T> = std::result::Result<T, MailError>;
const IO_TIMEOUT: Duration = Duration::from_secs(15);

/// Build a pinned TLS configuration only for an explicitly selected loopback
/// bridge. Public hosts always use the regular WebPKI configuration.
pub fn bridge_tls_config(host: &str, pin_sha256: &str) -> Result<Arc<rustls::ClientConfig>> {
    let ip = host
        .trim()
        .parse::<std::net::IpAddr>()
        .map_err(|_| InvalidConfiguration)?;
    if !ip.is_loopback() {
        return Err(InsecureTransport);
    }
    let roots = rustls::RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    wire::config_with_pin(roots, pin_sha256)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Service {
    Imap,
    Submission,
}

/// Provider owns issuer/audience, refresh and expiry checks. Never use a refresh token as a bearer.
pub trait AccessTokens: Send + Sync {
    fn access_token(
        &self,
        scope: &AccountScope,
        service: Service,
    ) -> std::result::Result<SecretBytes, MailError>;
}

/// Construct only with native, confirmed settings for the active account. Login is
/// separate from the display address. Private TLS configuration cannot be set by IPC.
pub struct Client<'a> {
    account: &'a MailAccount,
    login: &'a str,
    store: &'a dyn CredentialStore,
    oauth: Option<&'a dyn AccessTokens>,
    tls: Arc<rustls::ClientConfig>,
}
impl<'a> Client<'a> {
    pub fn new(
        account: &'a MailAccount,
        login: &'a str,
        store: &'a dyn CredentialStore,
        oauth: Option<&'a dyn AccessTokens>,
    ) -> Result<Self> {
        let MailConnection::Standard { imap, smtp } = &account.connection else {
            return Err(Unsupported);
        };
        if login.trim().is_empty() || login.len() > 320 || login.chars().any(char::is_control) {
            return Err(InvalidConfiguration);
        }
        for endpoint in std::iter::once(imap).chain(smtp) {
            discovery::validate_host(&endpoint.host)?;
        }
        let tls = match &account.bridge {
            Some(bridge) => {
                bridge.validate()?;
                if bridge.host.trim() != imap.host.trim()
                    || smtp
                        .as_ref()
                        .is_some_and(|endpoint| endpoint.host.trim() != bridge.host.trim())
                {
                    return Err(InvalidConfiguration);
                }
                bridge_tls_config(&bridge.host, &bridge.certificate_sha256)?
            }
            None => {
                let roots = rustls::RootCertStore::from_iter(
                    webpki_roots::TLS_SERVER_ROOTS.iter().cloned(),
                );
                wire::config(roots)?
            }
        };
        Ok(Self {
            account,
            login,
            store,
            oauth,
            tls,
        })
    }
    fn endpoint(&self, service: Service) -> Result<&MailEndpoint> {
        match (&self.account.connection, service) {
            (MailConnection::Standard { imap, .. }, Service::Imap) => Ok(imap),
            (
                MailConnection::Standard {
                    smtp: Some(smtp), ..
                },
                Service::Submission,
            ) => Ok(smtp),
            _ => Err(Unsupported),
        }
    }
    pub fn mailbox(&self, folder: &str) -> Result<Imap<'_>> {
        Imap::new(self, folder)
    }

    fn mechanism(&self, service: Service) -> Result<&'static str> {
        Ok(match self.endpoint(service)?.auth {
            MailAuthMethod::Oauth | MailAuthMethod::AccessToken => "XOAUTH2",
            _ => "PLAIN",
        })
    }

    /// Called after verified TLS and a fresh capability check only.
    fn sasl(&self, service: Service) -> Result<Zeroizing<String>> {
        let scope = &self.account.scope;
        let auth = self.endpoint(service)?.auth;
        let secret = if auth == MailAuthMethod::Oauth {
            self.oauth
                .ok_or(ReauthorizationRequired)?
                .access_token(scope, service)?
        } else {
            let kind = match (auth, service) {
                (MailAuthMethod::AppPassword, _) => CredentialKind::AppPassword,
                (MailAuthMethod::AccessToken, _) => CredentialKind::AccessToken,
                (_, Service::Imap) => CredentialKind::ImapPassword,
                (_, Service::Submission) => CredentialKind::SmtpPassword,
            };
            self.store
                .read(&CredentialKey {
                    scope: scope.clone(),
                    kind,
                })?
                .ok_or(ReauthorizationRequired)?
        };
        let bytes = secret.as_bytes();
        if bytes.contains(&0)
            || ((auth == MailAuthMethod::Oauth || auth == MailAuthMethod::AccessToken)
                && !bytes.iter().all(u8::is_ascii_graphic))
        {
            return Err(AuthenticationFailed);
        }
        let mut raw = Zeroizing::new(Vec::with_capacity(self.login.len() + bytes.len() + 32));
        if matches!(auth, MailAuthMethod::Oauth | MailAuthMethod::AccessToken) {
            raw.extend_from_slice(b"user=");
            raw.extend_from_slice(self.login.as_bytes());
            raw.extend_from_slice(b"\x01auth=Bearer ");
            raw.extend_from_slice(bytes);
            raw.extend_from_slice(b"\x01\x01");
        } else {
            raw.push(0);
            raw.extend_from_slice(self.login.as_bytes());
            raw.push(0);
            raw.extend_from_slice(bytes);
        }
        Ok(Zeroizing::new(STANDARD.encode(&*raw)))
    }
}
