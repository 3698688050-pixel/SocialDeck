//! One dispatcher per active workspace on the manager thread. No remote IPC inputs.
pub(crate) mod queue;
pub mod sound;
#[cfg(test)]
mod tests;
mod toast;
pub(crate) mod web;
use crate::{
    mail::{
        AccountScope, MailAccount, MailAccountId, MailCapabilities, MailConnection, MailError,
        MailMessageAction, MailWorkspaceId, NotificationEvent, NotificationKind,
        NotificationOrigin,
    },
    mail_client::{Index, Update},
    model::Site,
    workspace::WorkspaceId,
    Event,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use queue::Delivery;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::mpsc::{self, Sender},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Copy)]
struct Clock {
    ms: i64,
    minute: u16,
}
impl Clock {
    fn local() -> Self {
        // SAFETY: GetLocalTime returns an initialized local SYSTEMTIME by value.
        let local = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        Self {
            ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as i64,
            minute: 60 * local.wHour + local.wMinute,
        }
    }
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Permission {
    #[default]
    Unset,
    Allow,
    Deny,
    Revoked,
}
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Preferences {
    enabled: bool,
    mail_sync: bool,
    quiet: Option<[u16; 2]>,
    muted: Vec<String>,
    pub web: [Permission; Site::SOCIAL.len()],
}
impl Preferences {
    fn permission(&self, site: Site) -> Permission {
        self.web
            .get(site as usize)
            .copied()
            .unwrap_or(Permission::Deny)
    }
    fn valid_source(source: &str) -> bool {
        matches!(source, "mail" | "application")
            || Site::SOCIAL.iter().any(|site| site.label() == source)
    }
    fn validate(&self) -> Result<(), ()> {
        if self.muted.len() > Site::SOCIAL.len() + 2
            || self.muted.iter().any(|s| !Self::valid_source(s))
            || self
                .quiet
                .is_some_and(|[a, b]| a >= 1440 || b >= 1440 || a == b)
        {
            return Err(());
        }
        Ok(())
    }
    fn suppressed(&self, source: &str, minute: u16) -> bool {
        self.is_source_suppressed(source) || self.is_quiet(minute)
    }
    pub(super) fn is_source_suppressed(&self, source: &str) -> bool {
        let allowed = match source {
            "mail" => self.mail_sync,
            "application" => true,
            label => Site::SOCIAL
                .into_iter()
                .any(|s| s.label() == label && self.web[s as usize] == Permission::Allow),
        };
        !allowed || !self.enabled || self.muted.iter().any(|s| s == source)
    }
    pub(super) fn is_quiet(&self, minute: u16) -> bool {
        self.quiet.is_some_and(|[a, b]| {
            if a < b {
                (a..b).contains(&minute)
            } else {
                minute >= a || minute < b
            }
        })
    }
    /// If `now` falls inside configured quiet hours, returns the UTC ms timestamp when quiet hours end.
    fn quiet_until_ms(&self, now: Clock) -> Option<i64> {
        let [a, b] = self.quiet?;
        if !self.is_quiet(now.minute) {
            return None;
        }
        let delta_min = if a < b {
            b.saturating_sub(now.minute)
        } else if now.minute >= a {
            (1440 - now.minute) + b
        } else {
            b.saturating_sub(now.minute)
        };
        Some(now.ms.saturating_add(i64::from(delta_min.max(1)) * 60_000))
    }
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewAudio {
    pub skipped: bool,
    pub sound_id: String,
    pub volume: u8,
    pub mime: Option<&'static str>,
    pub data_base64: Option<String>,
}
#[derive(Deserialize)]
#[allow(clippy::enum_variant_names)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Action {
    Status,
    Save {
        preferences: Preferences,
    },
    Test,
    Reconnect,
    ListEvents,
    SetEventsRead {
        event_ids: Vec<String>,
        unread: bool,
    },
    SetSourceMuted {
        source: String,
        muted: bool,
    },
    DismissEvents {
        event_ids: Vec<String>,
    },
    ResolveConflict {
        account_id: MailAccountId,
        folder: String,
        confirmed: bool,
    },
    MailAction {
        event_ids: Vec<String>,
        action: MailMessageAction,
        target_folder: Option<String>,
        confirmed: bool,
    },
    SaveSoundSettings {
        settings: sound::SoundSettings,
    },
    ImportAudio {
        file_name: String,
        bytes_base64: String,
    },
    PreviewSound {
        source: String,
    },
}
#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Link {
    Connecting,
    Syncing,
    Online,
    Polling,
    Disconnected,
    Reauthorize,
    Failed,
    Conflict,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    workspace: MailWorkspaceId,
    preferences: Preferences,
    delivery: Delivery,
    pending: u32,
    pub web: [web::State; Site::SOCIAL.len()],
    links: HashMap<MailAccountId, Link>,
    events: Vec<NotificationEvent>,
    accounts: Vec<MailAccount>,
    capabilities: HashMap<MailAccountId, MailCapabilities>,
    sound_settings: sound::SoundSettings,
    imported_sounds: Vec<String>,
    preview: Option<PreviewAudio>,
}
struct Worker {
    generation: uuid::Uuid,
    stop: Sender<()>,
    link: Link,
}
impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.stop.send(());
    }
}
pub struct Progress {
    account: MailAccountId,
    generation: uuid::Uuid,
    update: Result<Update, MailError>,
}
pub struct Hub {
    ws: MailWorkspaceId,
    root: PathBuf,
    tx: Sender<Event>,
    index: Option<Index>,
    prefs: Preferences,
    since: i64,
    sound: sound::SoundSettings,
    imported_sounds: Vec<String>,
    workers: HashMap<MailAccountId, Worker>,
    delivery: Delivery,
    due: Option<Instant>,
}
impl Hub {
    pub fn new(root: &Path, space: &WorkspaceId, tx: Sender<Event>) -> Self {
        let ws = space
            .as_str()
            .to_owned()
            .try_into()
            .expect("validated workspace index");
        Self {
            ws,
            root: root.into(),
            tx,
            index: None,
            prefs: Preferences::default(),
            since: 0,
            sound: sound::SoundSettings::default(),
            imported_sounds: Vec::new(),
            workers: HashMap::new(),
            delivery: Delivery::Ready,
            due: None,
        }
    }
    pub fn is_open(&self) -> bool {
        self.index.is_some()
    }
    pub fn ensure_open(&mut self) -> Result<(), ()> {
        if self.index.is_some() {
            return Ok(());
        }
        match self.open() {
            Ok(()) => Ok(()),
            Err(()) => {
                self.delivery = Delivery::Unavailable;
                Err(())
            }
        }
    }
    fn open(&mut self) -> Result<(), ()> {
        if self.index.is_some() {
            return Ok(());
        }
        let index = crate::mail_accounts::open_production_index(&self.root).map_err(|_| ())?;
        (self.prefs, self.since) = queue::load(&index.0, self.ws.as_str())?;
        self.sound = sound::load_settings(&index.0)?;
        self.imported_sounds = sound::list_imported(&index.0)?;
        self.index = Some(index);
        self.due = Some(Instant::now());
        self.refresh_workers()
    }
    pub fn permission(&self, space: &WorkspaceId, site: Site) -> Permission {
        if space.as_str() == self.ws.as_str() {
            self.prefs.permission(site)
        } else {
            Permission::Unset
        }
    }
    pub fn deadline(&self) -> Option<Instant> {
        self.due
    }
    pub fn service(&mut self, now: Instant) {
        if !self.due.is_some_and(|due| due <= now) {
            return;
        }
        self.due = None;
        let Some(index) = &mut self.index else { return };
        let clock = Clock::local();
        let result = queue::dispatch(
            &mut index.0,
            self.ws.as_str(),
            &self.prefs,
            &self.sound,
            clock,
            toast::show,
        );
        match result {
            Ok(Some(state)) => self.delivery = state,
            Ok(None) => (),
            Err(()) => {
                self.delivery = Delivery::Unavailable;
                self.due = Some(now + Duration::from_secs(30));
                return;
            }
        }
        match queue::pending(&index.0, self.ws.as_str()) {
            Ok((_, Some(due))) => {
                self.due =
                    Some(now + Duration::from_millis((due - clock.ms).clamp(1000, 120000) as u64))
            }
            Err(()) => {
                self.delivery = Delivery::Unavailable;
                self.due = Some(now + Duration::from_secs(30));
            }
            _ => (),
        }
    }
    pub fn action(&mut self, action: Action) -> Result<Status, &'static str> {
        self.ensure_open().map_err(|_| "notification_storage")?;
        let mut preview = None;
        let mut include_events = false;
        match action {
            Action::Save { preferences } => {
                let since = if preferences.mail_sync && !self.prefs.mail_sync {
                    Clock::local().ms
                } else {
                    self.since
                };
                queue::save(
                    &self.index.as_ref().unwrap().0,
                    self.ws.as_str(),
                    &preferences,
                    since,
                )
                .map_err(|_| "notification_save")?;
                self.prefs = preferences;
                self.since = since;
                self.due = Some(Instant::now());
                self.refresh_workers().map_err(|_| "notification_workers")?;
            }
            Action::Test => {
                let now = Clock::local();
                let rule = self.sound.resolve(self.ws.as_str(), "application");
                self.delivery = if self.prefs.suppressed("application", now.minute) {
                    Delivery::Muted
                } else {
                    toast::show(&queue::Request {
                        id: uuid::Uuid::new_v4().to_string(),
                        source: "application".into(),
                        kind: "test".into(),
                        silent: rule.muted || rule.volume == 0,
                    })
                };
            }
            Action::Reconnect => {
                self.workers.clear();
                self.refresh_workers().map_err(|_| "notification_workers")?;
            }
            Action::Status => (),
            Action::ListEvents => {
                include_events = true;
            }
            Action::SetEventsRead { event_ids, unread } => {
                include_events = true;
                queue::set_events_read(
                    &mut self.index.as_mut().unwrap().0,
                    self.ws.as_str(),
                    &event_ids,
                    unread,
                )
                .map_err(|_| "notification_storage")?;
            }
            Action::SetSourceMuted { source, muted } => {
                include_events = true;
                if !Preferences::valid_source(&source) {
                    return Err("invalid_notification_source");
                }
                let mut next = self.prefs.clone();
                next.muted.retain(|s| s != &source);
                if muted {
                    next.muted.push(source);
                }
                queue::save(
                    &self.index.as_ref().unwrap().0,
                    self.ws.as_str(),
                    &next,
                    self.since,
                )
                .map_err(|_| "notification_save")?;
                self.prefs = next;
            }
            Action::DismissEvents { event_ids } => {
                include_events = true;
                queue::dismiss_events(
                    &mut self.index.as_mut().unwrap().0,
                    self.ws.as_str(),
                    &event_ids,
                )
                .map_err(|_| "notification_storage")?;
            }
            Action::ResolveConflict {
                account_id,
                folder,
                confirmed,
            } => {
                include_events = true;
                if !confirmed || folder.trim().is_empty() || folder.chars().any(char::is_control) {
                    return Err("confirmation_required");
                }
                self.stop_account(&account_id);
                let scope = AccountScope {
                    workspace_id: self.ws.clone(),
                    account_id,
                };
                let index = self.index.as_mut().unwrap();
                if let Some(old) = index
                    .cursor(&scope, folder.trim())
                    .map_err(|_| "notification_storage")?
                {
                    index
                        .invalidate(&old)
                        .map_err(|_| "conflict_recovery_failed")?;
                }
                self.refresh_workers().map_err(|_| "notification_workers")?;
            }
            Action::MailAction {
                event_ids,
                action,
                target_folder,
                confirmed,
            } => {
                include_events = true;
                if action.requires_confirmation() && !confirmed {
                    return Err("confirmation_required");
                }
                let cleaned_target = match target_folder {
                    Some(raw) => {
                        let trimmed = raw.trim();
                        if trimmed.is_empty()
                            || trimmed.len() > 1024
                            || trimmed.chars().any(char::is_control)
                        {
                            return Err("invalid_target_folder");
                        }
                        Some(trimmed.to_owned())
                    }
                    None => None,
                };
                if action == MailMessageAction::MoveMessages && cleaned_target.is_none() {
                    return Err("invalid_target_folder");
                }
                let index = self.index.as_mut().unwrap();
                let items = queue::resolve_mail_events(&index.0, self.ws.as_str(), &event_ids)?;
                let accounts = index.list(&self.ws).map_err(|_| "notification_storage")?;
                let caps_map = index
                    .capabilities_map(&self.ws)
                    .map_err(|_| "notification_storage")?;
                for (_, account_id, _) in &items {
                    let Some(account) = accounts.iter().find(|a| &a.scope.account_id == account_id)
                    else {
                        return Err("mail_action_not_allowed");
                    };
                    let effective = account.capabilities(caps_map.get(account_id).copied());
                    if !action.allowed_by(effective) {
                        return Err("mail_capability_missing");
                    }
                }
                for (_, account_id, remote) in &items {
                    let account = accounts
                        .iter()
                        .find(|a| &a.scope.account_id == account_id)
                        .ok_or("mail_action_not_allowed")?;
                    let login = index
                        .get_login(&account.scope)
                        .map_err(|_| "notification_storage")?
                        .unwrap_or_else(|| account.address.clone());
                    execute_remote_mail_action(
                        account,
                        &login,
                        remote,
                        action,
                        cleaned_target.as_deref(),
                    )?;
                }
                queue::apply_local_mail_action(&mut index.0, self.ws.as_str(), &items, action)
                    .map_err(|_| "notification_storage")?;
            }
            Action::SaveSoundSettings { settings } => {
                sound::save_settings(&self.index.as_ref().unwrap().0, &settings)?;
                self.sound = settings;
            }
            Action::ImportAudio {
                file_name,
                bytes_base64,
            } => {
                let max_b64 = ((sound::MAX_AUDIO_BYTES as usize) * 4) / 3 + 16;
                if bytes_base64.len() > max_b64 {
                    return Err("invalid_audio_size");
                }
                let bytes = STANDARD
                    .decode(bytes_base64.as_bytes())
                    .map_err(|_| "invalid_audio_format")?;
                let (sound_id, _) = sound::import_audio(&self.root, &file_name, &bytes)?;
                let ext = if sound_id.ends_with(".wav") {
                    "wav"
                } else {
                    "mp3"
                };
                sound::record_imported(
                    &self.index.as_ref().unwrap().0,
                    &sound_id,
                    ext,
                    Clock::local().ms,
                )?;
                self.imported_sounds = sound::list_imported(&self.index.as_ref().unwrap().0)
                    .map_err(|_| "notification_storage")?;
            }
            Action::PreviewSound { source } => {
                if !Preferences::valid_source(&source) {
                    return Err("invalid_sound_source");
                }
                let rule = self.sound.resolve(self.ws.as_str(), &source);
                let sound_id = rule.sound_id.unwrap_or_else(|| "system".into());
                if rule.muted || rule.volume == 0 {
                    preview = Some(PreviewAudio {
                        skipped: true,
                        sound_id,
                        volume: rule.volume,
                        mime: None,
                        data_base64: None,
                    });
                } else if sound_id == "system" {
                    preview = Some(PreviewAudio {
                        skipped: false,
                        sound_id,
                        volume: rule.volume,
                        mime: None,
                        data_base64: None,
                    });
                } else {
                    let (mime, bytes) = sound::read_audio(&self.root, &sound_id)?;
                    preview = Some(PreviewAudio {
                        skipped: false,
                        sound_id,
                        volume: rule.volume,
                        mime: Some(mime),
                        data_base64: Some(STANDARD.encode(bytes)),
                    });
                }
            }
        }
        let index = self.index.as_ref().unwrap();
        let (pending, _) =
            queue::pending(&index.0, self.ws.as_str()).map_err(|_| "notification_storage")?;
        let accounts = index.list(&self.ws).map_err(|_| "notification_storage")?;
        let capabilities = index
            .capabilities_map(&self.ws)
            .map_err(|_| "notification_storage")?;
        let events = if include_events {
            queue::list_events(&index.0, &self.ws).map_err(|_| "notification_storage")?
        } else {
            Vec::new()
        };
        Ok(Status {
            workspace: self.ws.clone(),
            preferences: self.prefs.clone(),
            delivery: self.delivery,
            pending,
            web: [web::State::NotLoaded; Site::SOCIAL.len()],
            links: self
                .workers
                .iter()
                .map(|(id, w)| (id.clone(), w.link))
                .collect(),
            events,
            accounts,
            capabilities,
            sound_settings: self.sound.clone(),
            imported_sounds: self.imported_sounds.clone(),
            preview,
        })
    }
    pub fn web_event(&mut self, site: Site, event: web::Notice) {
        if self.prefs.permission(site) != Permission::Allow {
            return;
        }
        let Some(index) = &self.index else { return };
        let origin = NotificationOrigin::Social {
            platform: site,
            event_id: event.key,
        };
        if queue::push(
            &index.0,
            &self.ws,
            origin,
            NotificationKind::WebNotification,
            &self.prefs,
            event.silent,
        )
        .is_err()
        {
            self.delivery = Delivery::Unavailable;
        }
        self.due = Some(Instant::now());
    }
    pub fn stop_account(&mut self, id: &MailAccountId) {
        self.workers.remove(id);
    }
    pub fn accounts_changed(&mut self) {
        if self.refresh_workers().is_err() {
            self.delivery = Delivery::Unavailable;
        }
    }
    fn refresh_workers(&mut self) -> Result<(), ()> {
        if !self.prefs.mail_sync {
            self.workers.clear();
            return Ok(());
        }
        let index = self.index.as_ref().ok_or(())?;
        let accounts = index.list(&self.ws).map_err(|_| ())?;
        self.workers
            .retain(|id, _| accounts.iter().any(|a| &a.scope.account_id == id));
        for account in accounts {
            let id = account.scope.account_id.clone();
            if !matches!(account.connection, MailConnection::Standard { .. })
                || self.workers.contains_key(&id)
            {
                continue;
            }
            let login:String=index.0.query_row("SELECT coalesce(login_name,address) FROM mail_accounts WHERE workspace_id=? AND account_id=?",[self.ws.as_str(),id.as_str()],|r|r.get(0)).map_err(|_|())?;
            let generation = uuid::Uuid::new_v4();
            let (stop, cancel) = mpsc::channel();
            let tx = self.tx.clone();
            let root = self.root.clone();
            let account_id = id.clone();
            std::thread::Builder::new()
                .name("mail-notifications".into())
                .spawn(move || {
                    let report = |update| {
                        let _ = tx.send(Event::MailProgress(Progress {
                            account: account_id.clone(),
                            generation,
                            update,
                        }));
                    };
                    let result = monitor(&root, &account, &login, &cancel, |u| report(Ok(u)));
                    if let Err(err) = result {
                        if err != MailError::Cancelled {
                            report(Err(err));
                        }
                    }
                })
                .map_err(|_| ())?;
            self.workers.insert(
                id,
                Worker {
                    generation,
                    stop,
                    link: Link::Connecting,
                },
            );
        }
        Ok(())
    }
    pub fn progress(&mut self, msg: Progress) {
        let Some(worker) = self
            .workers
            .get_mut(&msg.account)
            .filter(|w| w.generation == msg.generation)
        else {
            return;
        };
        let previous = worker.link;
        let (link, issue) = match msg.update {
            Ok(Update::Synced { has_more, .. }) => (
                if has_more {
                    Link::Syncing
                } else {
                    Link::Online
                },
                None,
            ),
            Ok(Update::Polling(_)) => (Link::Polling, None),
            Ok(Update::Reconnecting { .. }) => (
                Link::Disconnected,
                Some(("offline", NotificationKind::ConnectionChanged)),
            ),
            Err(MailError::AuthenticationFailed | MailError::ReauthorizationRequired) => (
                Link::Reauthorize,
                Some(("auth", NotificationKind::ReauthorizationRequired)),
            ),
            Err(MailError::SyncConflict) => (
                Link::Conflict,
                Some(("conflict", NotificationKind::SyncFailed)),
            ),
            Err(_) => (Link::Failed, Some(("failed", NotificationKind::SyncFailed))),
        };
        worker.link = link;
        let issue =
            if previous == Link::Disconnected && matches!(link, Link::Online | Link::Syncing) {
                Some(("restored", NotificationKind::ConnectionChanged))
            } else {
                issue
            };
        if let (Some(index), Some((key, kind))) = (&self.index, issue.filter(|_| previous != link))
        {
            let origin = NotificationOrigin::Application {
                account_id: Some(msg.account),
                event_id: key.into(),
            };
            if queue::push(&index.0, &self.ws, origin, kind, &self.prefs, false).is_err() {
                self.delivery = Delivery::Unavailable;
            }
        }
        self.due = Some(Instant::now());
    }
}

#[cfg(not(any(test, feature = "smoke")))]
fn monitor(
    root: &Path,
    account: &crate::mail::MailAccount,
    login: &str,
    cancel: &mpsc::Receiver<()>,
    report: impl FnMut(Update),
) -> Result<(), MailError> {
    use crate::mail::MailConnector;
    let mut db = crate::mail_accounts::open_production_index(root)?;
    let store = crate::mail_credentials::WindowsCredentialStore;
    let oauth = crate::mail_accounts::AccountOauth::new(&store, account.oauth.as_ref());
    let client = crate::mail_client::Client::new(account, login, &store, Some(&oauth))?;
    let mut mailbox = client.mailbox("INBOX")?;
    if let Ok(caps) = mailbox.probe_writable().or_else(|_| mailbox.probe()) {
        let _ = db.set_capabilities(&account.scope, caps);
    }
    crate::mail_client::Monitor::new(mailbox, Duration::from_secs(90)).run(&mut db, cancel, report)
}
#[cfg(any(test, feature = "smoke"))]
fn monitor(
    _: &Path,
    _: &crate::mail::MailAccount,
    _: &str,
    _: &mpsc::Receiver<()>,
    _: impl FnMut(Update),
) -> Result<(), MailError> {
    Err(MailError::Unsupported)
}

#[cfg(not(any(test, feature = "smoke")))]
fn execute_remote_mail_action(
    account: &MailAccount,
    login: &str,
    remote: &crate::mail::RemoteMessageId,
    action: MailMessageAction,
    target_folder: Option<&str>,
) -> Result<(), &'static str> {
    let store = crate::mail_credentials::WindowsCredentialStore;
    let oauth = crate::mail_accounts::AccountOauth::new(&store, account.oauth.as_ref());
    let client = crate::mail_client::Client::new(account, login, &store, Some(&oauth))
        .map_err(|_| "mail_action_failed")?;
    let mailbox = client
        .mailbox(&remote.folder)
        .map_err(|_| "mail_action_failed")?;
    mailbox
        .apply_action(remote, action, target_folder)
        .map_err(|e| match e {
            MailError::SyncConflict => "sync_conflict",
            MailError::ServerCapabilityMissing => "mail_capability_missing",
            _ => "mail_action_failed",
        })
}

#[cfg(any(test, feature = "smoke"))]
fn execute_remote_mail_action(
    _: &MailAccount,
    _: &str,
    _: &crate::mail::RemoteMessageId,
    _: MailMessageAction,
    _: Option<&str>,
) -> Result<(), &'static str> {
    Ok(())
}
