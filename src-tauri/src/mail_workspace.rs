//! Workspace-scoped mail reader & embedded webmail commands for the main Mail view.
//! Message bodies are fetched on demand, sanitized in Rust, and never written to disk.

use crate::{
    mail::{
        AccountScope, MailAccountId, MailBody, MailCapabilities, MailConnection, MailConnector,
        MailError, MailFolder, MailMessage, MailMessageAction, MailWorkspaceId, RemoteMessageId,
    },
    mail_accounts::{open_production_index, AccountOauth},
    mail_client::Client,
    mail_credentials::CredentialStore,
};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const DEFAULT_MAIL_TOP_BAR_PX: u32 = 88;

#[derive(Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Action {
    ListFolders {
        account_id: MailAccountId,
    },
    SyncFolder {
        account_id: MailAccountId,
        folder: String,
        #[serde(default)]
        limit: Option<usize>,
    },
    ListMessages {
        account_id: MailAccountId,
        folder: String,
        #[serde(default)]
        limit: Option<usize>,
        #[serde(default)]
        offset: Option<usize>,
    },
    ReadMessage {
        account_id: MailAccountId,
        remote_id: RemoteMessageId,
        #[serde(default)]
        allow_remote_images: bool,
    },
    ApplyMessageAction {
        account_id: MailAccountId,
        remote_id: RemoteMessageId,
        action: MailMessageAction,
        #[serde(default)]
        target_folder: Option<String>,
        confirmed: bool,
    },
    OpenEmbeddedWebmail {
        account_id: MailAccountId,
        #[serde(default)]
        top_bar_px: Option<u32>,
    },
    CloseEmbeddedWebmail,
    DetachWebmail {
        account_id: MailAccountId,
    },
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Response {
    pub workspace: String,
    pub account_id: Option<MailAccountId>,
    pub folder: Option<String>,
    pub folders: Option<Vec<MailFolder>>,
    pub messages: Option<Vec<MailMessage>>,
    pub has_more: Option<bool>,
    pub body: Option<MailBody>,
    pub embedded_webmail_account_id: Option<MailAccountId>,
    pub capabilities: Option<MailCapabilities>,
}

impl Response {
    pub fn empty(workspace: &str) -> Self {
        Self {
            workspace: workspace.to_owned(),
            account_id: None,
            folder: None,
            folders: None,
            messages: None,
            has_more: None,
            body: None,
            embedded_webmail_account_id: None,
            capabilities: None,
        }
    }
}

fn clean_folder(folder: &str) -> Result<String, MailError> {
    let trimmed = folder.trim();
    if trimmed.is_empty() || trimmed.len() > 1024 || trimmed.chars().any(char::is_control) {
        return Err(MailError::InvalidConfiguration);
    }
    if trimmed.eq_ignore_ascii_case("INBOX") {
        Ok("INBOX".to_owned())
    } else {
        Ok(trimmed.to_owned())
    }
}

pub fn is_remote(action: &Action) -> bool {
    matches!(
        action,
        Action::ListFolders { .. }
            | Action::SyncFolder { .. }
            | Action::ReadMessage { .. }
            | Action::ApplyMessageAction { .. }
    )
}

pub fn apply_local(
    root: &Path,
    workspace_id: &str,
    action: &Action,
) -> Result<Response, MailError> {
    let ws: MailWorkspaceId = workspace_id.to_owned().try_into()?;
    let index = open_production_index(root)?;
    match action {
        Action::ListMessages {
            account_id,
            folder,
            limit,
            offset,
        } => {
            let folder = clean_folder(folder)?;
            let scope = AccountScope {
                workspace_id: ws.clone(),
                account_id: account_id.clone(),
            };
            let Some(account) = index.get_account(&scope)? else {
                return Err(MailError::InvalidConfiguration);
            };
            if matches!(account.connection, MailConnection::Web { .. }) {
                return Err(MailError::Unsupported);
            }
            let messages = index.list_messages(
                &scope,
                &folder,
                limit.unwrap_or(50).clamp(1, 100),
                offset.unwrap_or(0),
            )?;
            let mut res = Response::empty(ws.as_str());
            res.account_id = Some(account_id.clone());
            res.folder = Some(folder);
            res.messages = Some(messages);
            let caps = index
                .capabilities_map(&ws)?
                .get(account_id)
                .copied()
                .unwrap_or_default();
            res.capabilities = Some(account.capabilities(Some(caps)));
            Ok(res)
        }
        _ => Err(MailError::Unsupported),
    }
}

pub fn apply_remote(
    root: &Path,
    workspace_id: &str,
    action: Action,
) -> Result<Response, MailError> {
    #[cfg(any(test, feature = "smoke"))]
    {
        let _ = (root, workspace_id, action);
        Err(MailError::Unsupported)
    }
    #[cfg(not(any(test, feature = "smoke")))]
    {
        let store = crate::mail_credentials::WindowsCredentialStore;
        apply_remote_with_store(root, workspace_id, action, &store)
    }
}

pub fn apply_remote_with_store(
    root: &Path,
    workspace_id: &str,
    action: Action,
    store: &dyn CredentialStore,
) -> Result<Response, MailError> {
    let ws: MailWorkspaceId = workspace_id.to_owned().try_into()?;
    let mut index = open_production_index(root)?;
    match action {
        Action::ListFolders { account_id } => {
            let scope = AccountScope {
                workspace_id: ws.clone(),
                account_id: account_id.clone(),
            };
            let account = index
                .get_account(&scope)?
                .ok_or(MailError::InvalidConfiguration)?;
            let login = index
                .get_login(&scope)?
                .ok_or(MailError::InvalidConfiguration)?;
            let oauth = AccountOauth::new(store, account.oauth.as_ref());
            let client = Client::new(&account, &login, store, Some(&oauth))?;
            let folders = client.list_folders()?;
            let mut res = Response::empty(ws.as_str());
            let caps = index
                .capabilities_map(&ws)?
                .get(&account_id)
                .copied()
                .unwrap_or_default();
            res.account_id = Some(account_id);
            res.folders = Some(folders);
            res.capabilities = Some(account.capabilities(Some(caps)));
            Ok(res)
        }
        Action::SyncFolder {
            account_id,
            folder,
            limit,
        } => {
            let folder = clean_folder(&folder)?;
            let scope = AccountScope {
                workspace_id: ws.clone(),
                account_id: account_id.clone(),
            };
            let account = index
                .get_account(&scope)?
                .ok_or(MailError::InvalidConfiguration)?;
            let login = index
                .get_login(&scope)?
                .ok_or(MailError::InvalidConfiguration)?;
            let oauth = AccountOauth::new(store, account.oauth.as_ref());
            let client = Client::new(&account, &login, store, Some(&oauth))?;
            let mut mailbox = client.mailbox(&folder)?;
            let previous = index.cursor(&scope, &folder)?;
            let page_limit = limit.unwrap_or(50).clamp(1, 100);
            let batch = mailbox.sync(previous.as_ref(), page_limit)?;
            let has_more = batch.has_more;
            index.commit_batch(previous.as_ref(), &batch)?;
            let mut caps = index
                .capabilities_map(&ws)?
                .get(&account_id)
                .copied()
                .unwrap_or_default();
            if let Ok(probed) = mailbox.probe_writable() {
                let _ = index.set_capabilities(&scope, probed);
                caps = probed;
            }
            let messages = index.list_messages(&scope, &folder, page_limit, 0)?;
            let mut res = Response::empty(ws.as_str());
            res.account_id = Some(account_id);
            res.folder = Some(folder);
            res.messages = Some(messages);
            res.has_more = Some(has_more);
            res.capabilities = Some(account.capabilities(Some(caps)));
            Ok(res)
        }
        Action::ReadMessage {
            account_id,
            remote_id,
            allow_remote_images,
        } => {
            let folder = clean_folder(&remote_id.folder)?;
            let scope = AccountScope {
                workspace_id: ws.clone(),
                account_id: account_id.clone(),
            };
            let account = index
                .get_account(&scope)?
                .ok_or(MailError::InvalidConfiguration)?;
            let login = index
                .get_login(&scope)?
                .ok_or(MailError::InvalidConfiguration)?;
            let oauth = AccountOauth::new(store, account.oauth.as_ref());
            let client = Client::new(&account, &login, store, Some(&oauth))?;
            let mut mailbox = client.mailbox(&folder)?;
            let body = mailbox.fetch_body(&remote_id, allow_remote_images)?;
            let mut res = Response::empty(ws.as_str());
            let caps = index
                .capabilities_map(&ws)?
                .get(&account_id)
                .copied()
                .unwrap_or_default();
            res.account_id = Some(account_id);
            res.folder = Some(folder);
            res.body = Some(body);
            res.capabilities = Some(account.capabilities(Some(caps)));
            Ok(res)
        }
        Action::ApplyMessageAction {
            account_id,
            remote_id,
            action,
            target_folder,
            confirmed,
        } => {
            if action.requires_confirmation() && !confirmed {
                return Err(MailError::InvalidConfiguration);
            }
            let folder = clean_folder(&remote_id.folder)?;
            let target = match target_folder {
                Some(raw) => Some(clean_folder(&raw)?),
                None => None,
            };
            let scope = AccountScope {
                workspace_id: ws.clone(),
                account_id: account_id.clone(),
            };
            let account = index
                .get_account(&scope)?
                .ok_or(MailError::InvalidConfiguration)?;
            if matches!(account.connection, MailConnection::Web { .. }) {
                return Err(MailError::Unsupported);
            }
            let login = index
                .get_login(&scope)?
                .ok_or(MailError::InvalidConfiguration)?;
            let oauth = AccountOauth::new(store, account.oauth.as_ref());
            let client = Client::new(&account, &login, store, Some(&oauth))?;
            let mailbox = client.mailbox(&folder)?;
            let mut caps = index
                .capabilities_map(&ws)?
                .get(&account_id)
                .copied()
                .unwrap_or_default();
            if caps == MailCapabilities::default() {
                caps = mailbox.probe_writable()?;
                let _ = index.set_capabilities(&scope, caps);
            }
            let effective = account.capabilities(Some(caps));
            if !action.allowed_by(effective) {
                return Err(MailError::ServerCapabilityMissing);
            }
            let cursor_before = index.cursor(&scope, &folder)?;
            mailbox.apply_action(&remote_id, action, target.as_deref())?;
            if let Err(error) = index.apply_local_action(&scope, &remote_id, action) {
                if let Some(old) = cursor_before.as_ref() {
                    let _ = index.invalidate(old);
                }
                return Err(error);
            }
            let messages = index.list_messages(&scope, &folder, 50, 0)?;
            let mut res = Response::empty(ws.as_str());
            res.account_id = Some(account_id);
            res.folder = Some(folder);
            res.messages = Some(messages);
            res.capabilities = Some(effective);
            Ok(res)
        }
        _ => Err(MailError::Unsupported),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mail::{MailAccount, MailAuthMethod, MailEndpoint, TlsMode};
    use std::{fs, num::NonZeroU16};

    #[test]
    fn local_list_messages_rejects_web_accounts_and_unknown_scopes() {
        let root = std::env::temp_dir().join(format!("SocialDeck-mw-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let mut index = open_production_index(&root).unwrap();
        let ws: MailWorkspaceId = "default".to_owned().try_into().unwrap();
        let web_acc = MailAccount {
            scope: AccountScope {
                workspace_id: ws.clone(),
                account_id: MailAccountId::generate(),
            },
            display_name: "Web".into(),
            address: "w@example.invalid".into(),
            connection: MailConnection::Web {
                url: Some("https://mail.example.invalid/".into()),
            },
            created_at_ms: 1,
            oauth: None,
            bridge: None,
        };
        index.register_web(&web_acc).unwrap();
        let std_acc = MailAccount {
            scope: AccountScope {
                workspace_id: ws.clone(),
                account_id: MailAccountId::generate(),
            },
            display_name: "Std".into(),
            address: "s@example.invalid".into(),
            connection: MailConnection::Standard {
                imap: MailEndpoint {
                    host: "imap.example.invalid".into(),
                    port: NonZeroU16::new(993).unwrap(),
                    tls: TlsMode::Implicit,
                    auth: MailAuthMethod::AppPassword,
                },
                smtp: None,
            },
            created_at_ms: 2,
            oauth: None,
            bridge: None,
        };
        index.register(&std_acc).unwrap();

        assert_eq!(
            apply_local(
                &root,
                "default",
                &Action::ListMessages {
                    account_id: web_acc.scope.account_id.clone(),
                    folder: "INBOX".into(),
                    limit: None,
                    offset: None,
                }
            )
            .err(),
            Some(MailError::Unsupported)
        );
        let res = apply_local(
            &root,
            "default",
            &Action::ListMessages {
                account_id: std_acc.scope.account_id.clone(),
                folder: "inbox".into(),
                limit: Some(20),
                offset: Some(0),
            },
        )
        .unwrap();
        assert_eq!(res.folder.as_deref(), Some("INBOX"));
        assert!(res.messages.unwrap().is_empty());
        let _ = fs::remove_dir_all(&root);
    }
}
