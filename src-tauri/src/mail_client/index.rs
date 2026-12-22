//! The native owner supplies an isolated, already path-checked connection.
use super::*;
use crate::mail_storage::migration;
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use std::collections::HashMap;

pub struct Index(pub(crate) Connection);
fn db_error(_: rusqlite::Error) -> MailError {
    OperationFailed
}
fn lookup(db: &Connection, scope: &AccountScope, folder: &str) -> Result<Option<SyncCursor>> {
    db.query_row(
        "SELECT uid_validity,last_uid FROM mail_sync_state
         WHERE workspace_id=? AND account_id=? AND folder=?",
        params![
            scope.workspace_id.as_str(),
            scope.account_id.as_str(),
            folder
        ],
        |r| {
            Ok(SyncCursor {
                scope: scope.clone(),
                folder: folder.into(),
                uid_validity: r.get(0)?,
                last_uid: r.get(1)?,
            })
        },
    )
    .optional()
    .map_err(db_error)
}
fn tls(e: &MailEndpoint) -> &'static str {
    match e.tls {
        TlsMode::Implicit => "implicit",
        TlsMode::StartTls => "startTls",
    }
}
fn auth(e: &MailEndpoint) -> &'static str {
    match e.auth {
        MailAuthMethod::AppPassword => "appPassword",
        MailAuthMethod::Password => "password",
        MailAuthMethod::Oauth => "oauth",
        MailAuthMethod::AccessToken => "accessToken",
    }
}
fn legacy_auth(e: &MailEndpoint) -> &'static str {
    if e.auth == MailAuthMethod::AccessToken {
        "oauth"
    } else {
        auth(e)
    }
}
fn auth_mode(e: &MailEndpoint) -> Option<&'static str> {
    (e.auth == MailAuthMethod::AccessToken).then_some("accessToken")
}
impl Index {
    pub fn open(db: Connection) -> Result<Self> {
        if !db.is_autocommit() {
            return Err(InvalidConfiguration);
        }
        db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA trusted_schema=OFF;")
            .map_err(db_error)?;
        // WAL + tuned read pragmas. journal_mode persists in the database file.
        let _ = db.query_row("PRAGMA journal_mode=WAL", [], |r| r.get::<_, String>(0));
        db.execute_batch(
            "PRAGMA synchronous=NORMAL; PRAGMA temp_store=MEMORY; \
             PRAGMA cache_size=-16384; PRAGMA mmap_size=67108864;",
        )
        .map_err(db_error)?;
        let scalar = |sql: &str| {
            db.query_row(sql, [], |r| r.get::<_, u32>(0))
                .map_err(db_error)
        };
        if scalar("PRAGMA foreign_keys")? != 1 {
            return Err(OperationFailed);
        }
        db.busy_timeout(std::time::Duration::from_millis(750))
            .map_err(db_error)?;
        let mut migrated = false;
        loop {
            let tables = scalar("SELECT count(*) FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'")?;
            let Some(init) = migration(
                scalar("PRAGMA application_id")?,
                scalar("PRAGMA user_version")?,
                tables as usize,
            )
            .map_err(|_| InvalidConfiguration)?
            else {
                break;
            };
            migrated = true;
            if db.execute_batch(init).is_err() {
                let _ = db.execute_batch("ROLLBACK");
                return Err(OperationFailed);
            }
        }
        // Full integrity scan is O(db). Run it only after a schema change; the
        // normal open path already verified the schema and its version.
        if migrated
            && (scalar("SELECT count(*) FROM pragma_foreign_key_check")? != 0
                || scalar("SELECT quick_check='ok' FROM pragma_quick_check")? != 1)
        {
            return Err(OperationFailed);
        }
        for query in [
            "SELECT workspace_id,account_id,mode,imap_host,imap_port,imap_tls,imap_auth FROM mail_accounts",
            "SELECT workspace_id,account_id,folder,uid_validity,last_uid FROM mail_sync_state",
            "SELECT workspace_id,account_id,folder,uid_validity,uid,subject,sender,received_at_ms,flags,notification_state FROM mail_messages",
            "SELECT workspace_id,account_id,source,remote_key,dedupe_key,attempts,retry_at_ms,silent FROM notification_events",
            "SELECT workspace_id,preferences,mail_since_ms FROM notification_settings",
            "SELECT login_name,webmail_url,capabilities,imap_auth_mode,smtp_auth_mode,provider_preset,bridge_mode,bridge_cert_sha256,oauth_authorization_endpoint,oauth_token_endpoint,oauth_client_id,oauth_scope FROM mail_accounts",
            "SELECT id,settings FROM sound_settings",
            "SELECT sound_id,ext,created_at_ms FROM imported_sounds",
        ] {db.prepare(query).map_err(db_error)?;}
        Ok(Self(db))
    }
    /// Register a confirmed account once. Never silently repoint an old cursor at a new host.
    pub fn register(&mut self, account: &MailAccount) -> Result<()> {
        self.register_login(account, &account.address)
    }
    pub(crate) fn register_login(&mut self, account: &MailAccount, login: &str) -> Result<()> {
        let MailConnection::Standard { imap, smtp } = &account.connection else {
            return Err(Unsupported);
        };
        let smtp = smtp.as_ref();
        for ep in std::iter::once(imap).chain(smtp) {
            discovery::validate_host(&ep.host)?;
        }
        let (oauth_authorization, oauth_token, oauth_client, oauth_scope) = match &account.oauth {
            Some(config) => (
                Some(config.authorization_endpoint.as_str()),
                Some(config.token_endpoint.as_str()),
                Some(config.client_id.as_str()),
                Some(config.scope.as_str()),
            ),
            None => (None, None, None, None),
        };
        let (bridge_mode, bridge_pin) = match &account.bridge {
            Some(bridge) => {
                if bridge.host != imap.host {
                    return Err(InvalidConfiguration);
                }
                bridge.validate()?;
                (1_i64, Some(bridge.certificate_sha256.as_str()))
            }
            None => (0_i64, None),
        };
        self.0
            .execute(
                "INSERT INTO mail_accounts (workspace_id,account_id,display_name,address,mode,
             imap_host,imap_port,imap_tls,imap_auth,imap_auth_mode,
             smtp_host,smtp_port,smtp_tls,smtp_auth,smtp_auth_mode,created_at_ms,login_name,
             bridge_mode,bridge_cert_sha256,
             oauth_authorization_endpoint,oauth_token_endpoint,oauth_client_id,oauth_scope)
             VALUES (?,?,?,?,'standard',?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
                params![
                    account.scope.workspace_id.as_str(),
                    account.scope.account_id.as_str(),
                    account.display_name,
                    account.address,
                    imap.host,
                    imap.port.get(),
                    tls(imap),
                    legacy_auth(imap),
                    auth_mode(imap),
                    smtp.map(|e| &e.host),
                    smtp.map(|e| e.port.get()),
                    smtp.map(tls),
                    smtp.map(legacy_auth),
                    smtp.and_then(auth_mode),
                    account.created_at_ms,
                    login,
                    bridge_mode,
                    bridge_pin,
                    oauth_authorization,
                    oauth_token,
                    oauth_client,
                    oauth_scope
                ],
            )
            .map_err(db_error)?;
        Ok(())
    }
    pub fn register_web(&mut self, account: &MailAccount) -> Result<()> {
        let MailConnection::Web { url } = &account.connection else {
            return Err(Unsupported);
        };
        self.0
            .execute(
                "INSERT INTO mail_accounts (workspace_id,account_id,display_name,address,mode,created_at_ms,webmail_url)
                 VALUES (?,?,?,?,'web',?,?)",
                params![
                    account.scope.workspace_id.as_str(),
                    account.scope.account_id.as_str(),
                    account.display_name,
                    account.address,
                    account.created_at_ms,
                    url.as_deref()
                ],
            )
            .map_err(db_error)?;
        Ok(())
    }
    pub fn set_capabilities(&self, scope: &AccountScope, caps: MailCapabilities) -> Result<()> {
        let json = serde_json::to_string(&caps).map_err(|_| OperationFailed)?;
        self.0
            .execute(
                "UPDATE mail_accounts SET capabilities=? WHERE workspace_id=? AND account_id=? AND mode<>'web'",
                params![json, scope.workspace_id.as_str(), scope.account_id.as_str()],
            )
            .map_err(db_error)?;
        Ok(())
    }
    pub fn capabilities_map(
        &self,
        workspace_id: &MailWorkspaceId,
    ) -> Result<HashMap<MailAccountId, MailCapabilities>> {
        let mut stmt = self
            .0
            .prepare("SELECT account_id,mode,capabilities FROM mail_accounts WHERE workspace_id=?")
            .map_err(db_error)?;
        let rows = stmt
            .query_map(params![workspace_id.as_str()], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                ))
            })
            .map_err(db_error)?;
        let mut map = HashMap::new();
        for row in rows {
            let (id_str, mode, caps_json) = row.map_err(db_error)?;
            let id: MailAccountId = id_str.try_into()?;
            let caps = if mode == "web" {
                MailCapabilities::default()
            } else {
                caps_json
                    .and_then(|raw| serde_json::from_str::<MailCapabilities>(&raw).ok())
                    .unwrap_or_default()
            };
            map.insert(id, caps);
        }
        Ok(map)
    }
    pub fn get_login(&self, scope: &AccountScope) -> Result<Option<String>> {
        self.0
            .query_row(
                "SELECT coalesce(login_name,address) FROM mail_accounts WHERE workspace_id=? AND account_id=?",
                params![scope.workspace_id.as_str(), scope.account_id.as_str()],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_error)
    }
    pub fn set_login(&self, scope: &AccountScope, login: &str) -> Result<()> {
        let trimmed = login.trim();
        if trimmed.is_empty() || trimmed.len() > 320 || trimmed.chars().any(char::is_control) {
            return Err(InvalidConfiguration);
        }
        let changed = self
            .0
            .execute(
                "UPDATE mail_accounts SET login_name=? WHERE workspace_id=? AND account_id=? AND mode='standard'",
                params![trimmed, scope.workspace_id.as_str(), scope.account_id.as_str()],
            )
            .map_err(db_error)?;
        if changed == 1 {
            Ok(())
        } else {
            Err(InvalidConfiguration)
        }
    }
    pub fn list(&self, workspace_id: &MailWorkspaceId) -> Result<Vec<MailAccount>> {
        let mut stmt = self
            .0
            .prepare(
                "SELECT account_id,display_name,address,mode,provider,
                        imap_host,imap_port,imap_tls,imap_auth,imap_auth_mode,
                        smtp_host,smtp_port,smtp_tls,smtp_auth,smtp_auth_mode,created_at_ms,webmail_url,
                        oauth_authorization_endpoint,oauth_token_endpoint,oauth_client_id,oauth_scope,
                        bridge_mode,bridge_cert_sha256
                 FROM mail_accounts WHERE workspace_id=? ORDER BY created_at_ms ASC",
            )
            .map_err(db_error)?;
        let rows = stmt
            .query_map(params![workspace_id.as_str()], |r| {
                let account_id: String = r.get(0)?;
                let display_name: String = r.get(1)?;
                let address: String = r.get(2)?;
                let mode: String = r.get(3)?;
                let provider: Option<String> = r.get(4)?;
                let imap_host: Option<String> = r.get(5)?;
                let imap_port: Option<u16> = r.get(6)?;
                let imap_tls: Option<String> = r.get(7)?;
                let imap_auth: Option<String> = r.get(8)?;
                let imap_auth_mode: Option<String> = r.get(9)?;
                let smtp_host: Option<String> = r.get(10)?;
                let smtp_port: Option<u16> = r.get(11)?;
                let smtp_tls: Option<String> = r.get(12)?;
                let smtp_auth: Option<String> = r.get(13)?;
                let smtp_auth_mode: Option<String> = r.get(14)?;
                let created_at_ms: i64 = r.get(15)?;
                let webmail_url: Option<String> = r.get(16)?;
                let oauth_authorization_endpoint: Option<String> = r.get(17)?;
                let oauth_token_endpoint: Option<String> = r.get(18)?;
                let oauth_client_id: Option<String> = r.get(19)?;
                let oauth_scope: Option<String> = r.get(20)?;
                let bridge_mode: i64 = r.get(21)?;
                let bridge_cert_sha256: Option<String> = r.get(22)?;
                Ok((
                    account_id,
                    display_name,
                    address,
                    mode,
                    provider,
                    imap_host,
                    imap_port,
                    imap_tls,
                    imap_auth,
                    imap_auth_mode,
                    smtp_host,
                    smtp_port,
                    smtp_tls,
                    smtp_auth,
                    smtp_auth_mode,
                    created_at_ms,
                    webmail_url,
                    oauth_authorization_endpoint,
                    oauth_token_endpoint,
                    oauth_client_id,
                    oauth_scope,
                    bridge_mode,
                    bridge_cert_sha256,
                ))
            })
            .map_err(db_error)?;
        let parse_tls = |s: &str| match s {
            "implicit" => Ok(TlsMode::Implicit),
            "startTls" => Ok(TlsMode::StartTls),
            _ => Err(InvalidConfiguration),
        };
        let parse_auth = |s: &str| match s {
            "password" => Ok(MailAuthMethod::Password),
            "appPassword" => Ok(MailAuthMethod::AppPassword),
            "oauth" => Ok(MailAuthMethod::Oauth),
            "accessToken" => Ok(MailAuthMethod::AccessToken),
            _ => Err(InvalidConfiguration),
        };
        let mut accounts = Vec::new();
        for row in rows {
            let (
                account_id,
                display_name,
                address,
                mode,
                provider,
                imap_host,
                imap_port,
                imap_tls,
                imap_auth,
                imap_auth_mode,
                smtp_host,
                smtp_port,
                smtp_tls,
                smtp_auth,
                smtp_auth_mode,
                created_at_ms,
                webmail_url,
                oauth_authorization_endpoint,
                oauth_token_endpoint,
                oauth_client_id,
                oauth_scope,
                bridge_mode,
                bridge_cert_sha256,
            ) = row.map_err(db_error)?;
            let scope = AccountScope {
                workspace_id: workspace_id.clone(),
                account_id: account_id.try_into()?,
            };
            let connection = match mode.as_str() {
                "web" => MailConnection::Web { url: webmail_url },
                "officialAuthorization" => MailConnection::OfficialAuthorization {
                    provider: provider.ok_or(InvalidConfiguration)?,
                },
                "standard" => {
                    let imap = MailEndpoint {
                        host: imap_host.ok_or(InvalidConfiguration)?,
                        port: imap_port
                            .and_then(std::num::NonZeroU16::new)
                            .ok_or(InvalidConfiguration)?,
                        tls: parse_tls(&imap_tls.ok_or(InvalidConfiguration)?)?,
                        auth: parse_auth(
                            &imap_auth_mode.or(imap_auth).ok_or(InvalidConfiguration)?,
                        )?,
                    };
                    let smtp = match (smtp_host, smtp_port, smtp_tls, smtp_auth, smtp_auth_mode) {
                        (Some(host), Some(port), Some(t), Some(a), mode) => Some(MailEndpoint {
                            host,
                            port: std::num::NonZeroU16::new(port).ok_or(InvalidConfiguration)?,
                            tls: parse_tls(&t)?,
                            auth: parse_auth(&mode.or(Some(a)).ok_or(InvalidConfiguration)?)?,
                        }),
                        (None, None, None, None, None) => None,
                        _ => return Err(InvalidConfiguration),
                    };
                    MailConnection::Standard { imap, smtp }
                }
                _ => return Err(InvalidConfiguration),
            };
            let oauth = match (
                oauth_authorization_endpoint,
                oauth_token_endpoint,
                oauth_client_id,
                oauth_scope,
            ) {
                (
                    Some(authorization_endpoint),
                    Some(token_endpoint),
                    Some(client_id),
                    Some(scope),
                ) => Some(OAuthClientConfig {
                    authorization_endpoint,
                    token_endpoint,
                    client_id,
                    scope,
                }),
                (None, None, None, None) => None,
                _ => return Err(InvalidConfiguration),
            };
            if let Some(config) = &oauth {
                config.validate()?;
            }
            let bridge = match (bridge_mode, bridge_cert_sha256) {
                (0, None) => None,
                (1, Some(certificate_sha256)) => {
                    let MailConnection::Standard { imap, .. } = &connection else {
                        return Err(InvalidConfiguration);
                    };
                    let bridge = crate::mail_accounts::BridgeConfig {
                        host: imap.host.clone(),
                        certificate_sha256,
                    };
                    bridge.validate()?;
                    Some(bridge)
                }
                _ => return Err(InvalidConfiguration),
            };
            if !matches!(connection, MailConnection::Standard { .. })
                && (oauth.is_some() || bridge.is_some())
            {
                return Err(InvalidConfiguration);
            }
            accounts.push(MailAccount {
                scope,
                display_name,
                address,
                connection,
                created_at_ms,
                oauth,
                bridge,
            });
        }
        Ok(accounts)
    }
    pub fn delete(&mut self, scope: &AccountScope) -> Result<bool> {
        let changed = self
            .0
            .execute(
                "DELETE FROM mail_accounts WHERE workspace_id=? AND account_id=?",
                params![scope.workspace_id.as_str(), scope.account_id.as_str()],
            )
            .map_err(db_error)?;
        Ok(changed > 0)
    }
    pub fn cursor(&self, scope: &AccountScope, folder: &str) -> Result<Option<SyncCursor>> {
        lookup(&self.0, scope, folder)
    }
    pub fn get_account(&self, scope: &AccountScope) -> Result<Option<MailAccount>> {
        Ok(self
            .list(&scope.workspace_id)?
            .into_iter()
            .find(|a| a.scope == *scope))
    }
    pub fn list_messages(
        &self,
        scope: &AccountScope,
        folder: &str,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<MailMessage>> {
        if folder.is_empty() || folder.len() > 1024 || folder.chars().any(char::is_control) {
            return Err(InvalidConfiguration);
        }
        let limit = limit.clamp(1, 100) as i64;
        let offset = offset.min(100_000) as i64;
        let mut stmt = self
            .0
            .prepare(
                "SELECT uid_validity,uid,subject,sender,received_at_ms,flags,notification_state
                 FROM mail_messages
                 WHERE workspace_id=? AND account_id=? AND folder=?
                 ORDER BY received_at_ms DESC, uid DESC
                 LIMIT ? OFFSET ?",
            )
            .map_err(db_error)?;
        let rows = stmt
            .query_map(
                params![
                    scope.workspace_id.as_str(),
                    scope.account_id.as_str(),
                    folder,
                    limit,
                    offset
                ],
                |r| {
                    Ok((
                        r.get::<_, u32>(0)?,
                        r.get::<_, u32>(1)?,
                        r.get::<_, Option<String>>(2)?,
                        r.get::<_, Option<String>>(3)?,
                        r.get::<_, i64>(4)?,
                        r.get::<_, u8>(5)?,
                        r.get::<_, String>(6)?,
                    ))
                },
            )
            .map_err(db_error)?;
        let mut out = Vec::new();
        for row in rows {
            let (uv, uid, subject, sender, received_at_ms, flags_bits, state_str) =
                row.map_err(db_error)?;
            let uid_validity = std::num::NonZeroU32::new(uv).ok_or(OperationFailed)?;
            let uid = std::num::NonZeroU32::new(uid).ok_or(OperationFailed)?;
            let notification_state = match state_str.as_str() {
                "pending" => NotificationState::Pending,
                "shown" => NotificationState::Shown,
                "dismissed" => NotificationState::Dismissed,
                "muted" => NotificationState::Muted,
                _ => NotificationState::Pending,
            };
            out.push(MailMessage {
                scope: scope.clone(),
                remote_id: RemoteMessageId {
                    folder: folder.to_owned(),
                    uid_validity,
                    uid,
                },
                subject,
                sender,
                received_at_ms,
                flags: MailFlags {
                    seen: (flags_bits & 1) != 0,
                    flagged: (flags_bits & 2) != 0,
                    answered: (flags_bits & 4) != 0,
                    deleted: (flags_bits & 8) != 0,
                },
                notification_state,
            });
        }
        Ok(out)
    }
    pub fn apply_local_action(
        &mut self,
        scope: &AccountScope,
        remote_id: &RemoteMessageId,
        action: MailMessageAction,
    ) -> Result<()> {
        let space = scope.workspace_id.as_str();
        let account = scope.account_id.as_str();
        match action {
            MailMessageAction::MarkRead => {
                self.0
                    .execute(
                        "UPDATE mail_messages SET flags=(flags | 1)
                         WHERE workspace_id=? AND account_id=? AND folder=? AND uid_validity=? AND uid=?",
                        params![space, account, remote_id.folder, remote_id.uid_validity.get(), remote_id.uid.get()],
                    )
                    .map_err(db_error)?;
            }
            MailMessageAction::MarkUnread => {
                self.0
                    .execute(
                        "UPDATE mail_messages SET flags=(flags & ~1)
                         WHERE workspace_id=? AND account_id=? AND folder=? AND uid_validity=? AND uid=?",
                        params![space, account, remote_id.folder, remote_id.uid_validity.get(), remote_id.uid.get()],
                    )
                    .map_err(db_error)?;
            }
            MailMessageAction::Star => {
                self.0
                    .execute(
                        "UPDATE mail_messages SET flags=(flags | 2)
                         WHERE workspace_id=? AND account_id=? AND folder=? AND uid_validity=? AND uid=?",
                        params![space, account, remote_id.folder, remote_id.uid_validity.get(), remote_id.uid.get()],
                    )
                    .map_err(db_error)?;
            }
            MailMessageAction::Unstar => {
                self.0
                    .execute(
                        "UPDATE mail_messages SET flags=(flags & ~2)
                         WHERE workspace_id=? AND account_id=? AND folder=? AND uid_validity=? AND uid=?",
                        params![space, account, remote_id.folder, remote_id.uid_validity.get(), remote_id.uid.get()],
                    )
                    .map_err(db_error)?;
            }
            MailMessageAction::MoveMessages
            | MailMessageAction::ArchiveMessages
            | MailMessageAction::DeleteMessages => {
                self.0
                    .execute(
                        "DELETE FROM mail_messages
                         WHERE workspace_id=? AND account_id=? AND folder=? AND uid_validity=? AND uid=?",
                        params![space, account, remote_id.folder, remote_id.uid_validity.get(), remote_id.uid.get()],
                    )
                    .map_err(db_error)?;
            }
        }
        Ok(())
    }
    pub fn commit_batch(&mut self, previous: Option<&SyncCursor>, batch: &SyncBatch) -> Result<()> {
        self.commit(previous, batch)
    }
    pub(super) fn verify(&self, account: &MailAccount) -> Result<()> {
        let MailConnection::Standard { imap, .. } = &account.connection else {
            return Err(Unsupported);
        };
        let ok:bool=self.0.query_row(
            "SELECT EXISTS(SELECT 1 FROM mail_accounts WHERE workspace_id=? AND account_id=?
             AND mode='standard' AND address=? AND imap_host=? AND imap_port=? AND imap_tls=? AND coalesce(imap_auth_mode, imap_auth)=?)",
            params![account.scope.workspace_id.as_str(),account.scope.account_id.as_str(),
                    account.address,imap.host,imap.port.get(),tls(imap),auth(imap)],
            |r|r.get(0),
        ).map_err(db_error)?;
        if ok {
            Ok(())
        } else {
            Err(SyncConflict)
        }
    }
    pub(super) fn commit(
        &mut self,
        previous: Option<&SyncCursor>,
        batch: &SyncBatch,
    ) -> Result<()> {
        let c = &batch.next_cursor;
        let space = c.scope.workspace_id.as_str();
        let account = c.scope.account_id.as_str();
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(db_error)?;
        if lookup(&tx, &c.scope, &c.folder)?.as_ref() != previous
            || previous
                .is_some_and(|old| old.uid_validity != c.uid_validity || old.last_uid > c.last_uid)
        {
            return Err(SyncConflict);
        }
        if batch.messages.is_empty() && previous == Some(c) {
            return Ok(());
        }
        if batch
            .messages
            .last()
            .map(|m| m.remote_id.uid)
            .or(previous.and_then(|old| old.last_uid))
            != c.last_uid
        {
            return Err(SyncConflict);
        }
        tx.execute(
            "INSERT INTO mail_sync_state(workspace_id,account_id,folder,uid_validity,last_uid)
             VALUES(?,?,?,?,?) ON CONFLICT(workspace_id,account_id,folder) DO UPDATE SET last_uid=excluded.last_uid",
            params![space,account,c.folder,c.uid_validity,c.last_uid],
        ).map_err(db_error)?;
        for m in &batch.messages {
            let id = &m.remote_id;
            if m.scope != c.scope
                || id.folder != c.folder
                || id.uid_validity != c.uid_validity
                || Some(id.uid) > c.last_uid
            {
                return Err(SyncConflict);
            }
            let flags = u8::from(m.flags.seen)
                | u8::from(m.flags.flagged) << 1
                | u8::from(m.flags.answered) << 2
                | u8::from(m.flags.deleted) << 3;
            tx.execute(
                "INSERT INTO mail_messages(workspace_id,account_id,folder,uid_validity,uid,
                 subject,sender,received_at_ms,flags,notification_state) VALUES(?,?,?,?,?,?,?,?,?,'pending')
                 ON CONFLICT(workspace_id,account_id,folder,uid_validity,uid) DO UPDATE SET flags=excluded.flags",
                params![space,account,c.folder,c.uid_validity,id.uid,m.subject,m.sender,m.received_at_ms,flags],
            ).map_err(db_error)?;
        }
        crate::notifications::queue::mail_page(&tx, space, &batch.messages)
            .map_err(|_| OperationFailed)?;
        tx.commit().map_err(db_error)
    }
    /// Explicit recovery after SyncConflict. The old epoch must still be current.
    /// Remove only this folder's local headers, never remote mail or another folder.
    pub fn invalidate(&mut self, old: &SyncCursor) -> Result<()> {
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(db_error)?;
        if lookup(&tx, &old.scope, &old.folder)?.as_ref() != Some(old) {
            return Err(SyncConflict);
        }
        let key = params![
            old.scope.workspace_id.as_str(),
            old.scope.account_id.as_str(),
            old.folder,
            old.uid_validity
        ];
        tx.execute(
            "DELETE FROM notification_events WHERE workspace_id=?1 AND account_id=?2
            AND source='mail' AND json_extract(remote_key,'$.folder')=?3
            AND json_extract(remote_key,'$.uidValidity')=?4",
            key,
        )
        .map_err(db_error)?;
        tx.execute(
            "DELETE FROM mail_sync_state WHERE workspace_id=?1 AND account_id=?2
            AND folder=?3 AND uid_validity=?4",
            key,
        )
        .map_err(db_error)?;
        tx.commit().map_err(db_error)
    }
}
