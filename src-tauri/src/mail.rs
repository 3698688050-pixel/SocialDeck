//! Header-only contracts. No Tauri command, network client or credential payload.
pub use crate::model::Site;
use serde::{Deserialize, Serialize};
use std::{
    fmt,
    num::{NonZeroU16, NonZeroU32},
    time::Duration,
};
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct MailAccountId(String);

impl MailAccountId {
    pub fn generate() -> Self {
        Self(Uuid::new_v4().to_string())
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
impl TryFrom<String> for MailAccountId {
    type Error = MailError;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        let id = Uuid::parse_str(&value).map_err(|_| MailError::InvalidConfiguration)?;
        if id.to_string() != value
            || id.get_version_num() != 4
            || id.get_variant() != uuid::Variant::RFC4122
        {
            return Err(MailError::InvalidConfiguration);
        }
        Ok(Self(value))
    }
}
impl From<MailAccountId> for String {
    fn from(value: MailAccountId) -> Self {
        value.0
    }
}

/// Matches the 1.5 index syntax. The manager must also check active membership.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct MailWorkspaceId(String);
impl TryFrom<String> for MailWorkspaceId {
    type Error = MailError;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        if value == "default" || Uuid::parse_str(&value).is_ok_and(|id| id.to_string() == value) {
            Ok(Self(value))
        } else {
            Err(MailError::InvalidConfiguration)
        }
    }
}
impl MailWorkspaceId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
impl From<MailWorkspaceId> for String {
    fn from(value: MailWorkspaceId) -> Self {
        value.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountScope {
    pub workspace_id: MailWorkspaceId,
    pub account_id: MailAccountId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MailAuthMethod {
    Password,
    AppPassword,
    Oauth,
    AccessToken,
}

/// A user-visible provider preset. Presets only supply public connection
/// proposals. They never contain credentials or provider client secrets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MailProviderPresetId {
    Qq,
    NetEase163,
    NetEase126,
    NetEaseYeah,
    Gmail,
    Outlook,
    ICloud,
    Yahoo,
    TencentEnterprise,
    AlibabaEnterprise,
    Custom,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OAuthClientConfig {
    pub authorization_endpoint: String,
    pub token_endpoint: String,
    pub client_id: String,
    pub scope: String,
}

impl OAuthClientConfig {
    pub fn validate(&self) -> Result<(), MailError> {
        for raw in [&self.authorization_endpoint, &self.token_endpoint] {
            let url = tauri::Url::parse(raw.trim()).map_err(|_| MailError::InvalidConfiguration)?;
            if url.scheme() != "https"
                || !url.username().is_empty()
                || url.password().is_some()
                || url.host_str().is_none_or(str::is_empty)
            {
                return Err(MailError::InsecureTransport);
            }
        }
        if self.client_id.trim().is_empty()
            || self.client_id.len() > 256
            || self.client_id.chars().any(char::is_control)
            || self.scope.trim().is_empty()
            || self.scope.len() > 2048
            || self.scope.chars().any(char::is_control)
        {
            return Err(MailError::InvalidConfiguration);
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TlsMode {
    Implicit,
    StartTls,
}
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MailEndpoint {
    pub host: String,
    pub port: NonZeroU16,
    pub tls: TlsMode,
    pub auth: MailAuthMethod,
}
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "camelCase", deny_unknown_fields)]
pub enum MailConnection {
    Web {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        url: Option<String>,
    },
    Standard {
        imap: MailEndpoint,
        smtp: Option<MailEndpoint>,
    },
    OfficialAuthorization {
        provider: String,
    },
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MailCapabilities {
    pub read: bool,
    pub idle: bool,
    pub incremental_sync: bool,
    pub mark_read: bool,
    pub star: bool,
    pub move_messages: bool,
    pub archive_messages: bool,
    pub delete_messages: bool,
    pub smtp_submission: bool,
}
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MailAccount {
    pub scope: AccountScope,
    pub display_name: String,
    pub address: String,
    pub connection: MailConnection,
    pub created_at_ms: i64,
    /// Optional user-supplied OAuth client configuration (public client, no secret).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oauth: Option<OAuthClientConfig>,
    /// Optional explicit loopback bridge certificate pin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bridge: Option<crate::mail_accounts::BridgeConfig>,
}
impl MailAccount {
    /// Never grant native mail operations from a web session or unprobed account.
    pub fn capabilities(&self, probed: Option<MailCapabilities>) -> MailCapabilities {
        let mut caps = probed.unwrap_or_default();
        match self.connection {
            MailConnection::Web { .. } => return MailCapabilities::default(),
            MailConnection::Standard { smtp: Some(_), .. } => (),
            _ => caps.smtp_submission = false,
        }
        caps
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MailMessageAction {
    MarkRead,
    MarkUnread,
    Star,
    Unstar,
    MoveMessages,
    ArchiveMessages,
    DeleteMessages,
}
impl MailMessageAction {
    pub fn requires_confirmation(self) -> bool {
        matches!(
            self,
            Self::MoveMessages | Self::ArchiveMessages | Self::DeleteMessages
        )
    }
    pub fn allowed_by(self, caps: MailCapabilities) -> bool {
        match self {
            Self::MarkRead | Self::MarkUnread => caps.mark_read,
            Self::Star | Self::Unstar => caps.star,
            Self::MoveMessages => caps.move_messages,
            Self::ArchiveMessages => caps.archive_messages,
            Self::DeleteMessages => caps.delete_messages,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SyncCursor {
    pub scope: AccountScope,
    pub folder: String,
    pub uid_validity: NonZeroU32,
    pub last_uid: Option<NonZeroU32>,
}
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemoteMessageId {
    pub folder: String,
    pub uid_validity: NonZeroU32,
    pub uid: NonZeroU32,
}
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MailMessage {
    pub scope: AccountScope,
    pub remote_id: RemoteMessageId,
    pub subject: Option<String>,
    pub sender: Option<String>,
    pub received_at_ms: i64,
    pub flags: MailFlags,
    pub notification_state: NotificationState,
}
/// Hard byte ceiling for on-demand single message body fetches (2 MiB).
pub const MAX_MAIL_BODY_BYTES: usize = 2 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MailFolder {
    pub name: String,
    pub delimiter: Option<String>,
    pub special_use: Option<String>,
    pub selectable: bool,
}

/// On-demand decoded & sanitized message body. Never persisted to SQLite or disk cache.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MailBody {
    pub scope: AccountScope,
    pub remote_id: RemoteMessageId,
    pub subject: Option<String>,
    pub sender: Option<String>,
    pub received_at_ms: i64,
    pub text: Option<String>,
    pub sanitized_html: Option<String>,
    pub blocked_remote_images: usize,
    pub remote_images_allowed: bool,
    pub truncated: bool,
    pub raw_bytes: usize,
}
impl fmt::Debug for MailBody {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MailBody")
            .field("scope", &self.scope)
            .field("blocked_remote_images", &self.blocked_remote_images)
            .field("remote_images_allowed", &self.remote_images_allowed)
            .field("truncated", &self.truncated)
            .field("raw_bytes", &self.raw_bytes)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MailFlags {
    pub seen: bool,
    pub flagged: bool,
    pub answered: bool,
    pub deleted: bool,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "source",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum NotificationOrigin {
    Mail {
        account_id: MailAccountId,
        remote_id: RemoteMessageId,
    },
    Social {
        platform: Site,
        event_id: String,
    },
    Application {
        account_id: Option<MailAccountId>,
        event_id: String,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NotificationKind {
    NewMail,
    ConnectionChanged,
    SyncFailed,
    ReauthorizationRequired,
    WebNotification,
    WebNotificationPermission,
    LocalTask,
}
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NotificationEvent {
    pub id: String,
    pub workspace_id: MailWorkspaceId,
    pub origin: NotificationOrigin,
    pub kind: NotificationKind,
    pub title: String,
    pub sender: Option<String>,
    pub occurred_at_ms: i64,
    pub unread: bool,
    pub state: NotificationState,
}
impl NotificationEvent {
    /// Use the original event time, never the poll time. Local id and display text are excluded.
    pub fn dedupe_key(&self) -> Result<String, MailError> {
        serde_json::to_string(&(
            &self.workspace_id,
            &self.origin,
            self.kind,
            self.occurred_at_ms.div_euclid(300_000),
        ))
        .map_err(|_| MailError::InvalidConfiguration)
    }
    pub fn remote_actions(
        &self,
        account: &MailAccount,
        probed: Option<MailCapabilities>,
    ) -> MailCapabilities {
        match &self.origin {
            NotificationOrigin::Mail { account_id, .. }
                if self.workspace_id == account.scope.workspace_id
                    && account_id == &account.scope.account_id =>
            {
                account.capabilities(probed)
            }
            _ => MailCapabilities::default(),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NotificationState {
    Pending,
    Shown,
    Dismissed,
    Muted,
}

pub struct SyncBatch {
    pub messages: Vec<MailMessage>,
    pub next_cursor: SyncCursor,
    pub has_more: bool,
}
pub trait MailConnector {
    fn probe(&mut self) -> Result<MailCapabilities, MailError>;
    fn sync(&mut self, cursor: Option<&SyncCursor>, limit: usize) -> Result<SyncBatch, MailError>;
    fn wait_for_idle(&mut self, timeout: Duration) -> Result<bool, MailError>;
}
/// Connection checks have no recipient, content or send operation.
pub trait SubmissionProbe {
    fn check_submission(&mut self) -> Result<(), MailError>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MailError {
    InvalidConfiguration,
    InsecureTransport,
    CertificateMismatch,
    AuthenticationFailed,
    ServerUnavailable,
    ServerCapabilityMissing,
    SyncConflict,
    CredentialStore,
    IdleDisconnected,
    OperationFailed,
    Unsupported,
    Cancelled,
    ReauthorizationRequired,
}
impl fmt::Display for MailError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let code = serde_json::to_value(self).map_err(|_| fmt::Error)?;
        f.write_str(code.as_str().ok_or(fmt::Error)?)
    }
}
impl std::error::Error for MailError {}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn ids_and_endpoints_are_strict() {
        for bad in ["", "../mail", "mock@example.invalid", "A", "..", "mail\0a"] {
            assert!(serde_json::from_value::<MailAccountId>(json!(bad)).is_err());
            assert!(serde_json::from_value::<MailWorkspaceId>(json!(bad)).is_err());
        }
        let mut endpoint =
            json!({"host":"test.invalid","port":993,"tls":"implicit","auth":"oauth"});
        assert!(serde_json::from_value::<MailEndpoint>(endpoint.clone()).is_ok());
        endpoint["tls"] = json!("plaintext");
        assert!(serde_json::from_value::<MailEndpoint>(endpoint).is_err());
        assert_eq!(
            MailError::AuthenticationFailed.to_string(),
            "authentication_failed"
        );
    }
    #[test]
    fn actions_require_probed_account_and_matching_origin() {
        let scope = AccountScope {
            workspace_id: "default".to_owned().try_into().unwrap(),
            account_id: MailAccountId::generate(),
        };
        let mut account = MailAccount {
            scope: scope.clone(),
            display_name: String::new(),
            address: String::new(),
            connection: MailConnection::Web { url: None },
            created_at_ms: 1,
            oauth: None,
            bridge: None,
        };
        let caps = Some(MailCapabilities {
            delete_messages: true,
            ..Default::default()
        });
        assert!(!account.capabilities(caps).delete_messages);
        account.connection = MailConnection::OfficialAuthorization {
            provider: "mock".into(),
        };
        let mut event = NotificationEvent {
            id: "1".into(),
            workspace_id: scope.workspace_id,
            origin: NotificationOrigin::Mail {
                account_id: scope.account_id,
                remote_id: RemoteMessageId {
                    folder: "INBOX".into(),
                    uid_validity: NonZeroU32::MIN,
                    uid: NonZeroU32::MIN,
                },
            },
            kind: NotificationKind::NewMail,
            title: "synthetic".into(),
            sender: None,
            occurred_at_ms: 1,
            unread: true,
            state: NotificationState::Pending,
        };
        assert!(!event.remote_actions(&account, None).delete_messages);
        assert!(event.remote_actions(&account, caps).delete_messages);
        let key = event.dedupe_key().unwrap();
        event.id = "retry".into();
        event.occurred_at_ms += 1;
        assert_eq!(key, event.dedupe_key().unwrap());
        assert!(!key.contains("synthetic"));
        event.occurred_at_ms += 300_000;
        assert_ne!(key, event.dedupe_key().unwrap());
        event.workspace_id = Uuid::new_v4().to_string().try_into().unwrap();
        assert!(!event.remote_actions(&account, caps).delete_messages);
        event.workspace_id = account.scope.workspace_id.clone();
        event.origin = NotificationOrigin::Social {
            platform: Site::X,
            event_id: "local".into(),
        };
        assert!(!event.remote_actions(&account, caps).delete_messages);
        let mut value = serde_json::to_value(account).unwrap();
        value["password"] = json!(null);
        assert!(serde_json::from_value::<MailAccount>(value).is_err());
    }
}
