mod panes;
mod spaces;
use crate::{
    deck::{self, Deck, Frame},
    memory,
    model::{Layout, Panel, Phase, Site, Snapshot},
    native::{self, Signal},
    scheduling::{
        next_memory_step, LastSite, MemoryStage, COMPACT_DELAY, LOAD_TIMEOUT, RECHECK_DELAY,
        RELEASE_DELAY,
    },
    settings::{Languages, SettingsStore},
    workspace::{Action, Apply, Index, State, Workspace, WorkspaceId},
    Choice, Control, Event, Host, Updates, View,
};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError},
        Arc,
    },
    time::{Duration, Instant},
};
use tauri::{
    webview::{NewWindowResponse, WebviewBuilder},
    Manager as _, PhysicalPosition, PhysicalSize, WebviewUrl,
};

pub(crate) struct Tab {
    gate: crate::notifications::web::Gate,
    header: native::LanguageHeader,
    _profile: crate::storage::Profile,
    pub view: View,
    pub instance: u64,
    pub phase: Phase,
    pub host: String,
    pub blocked: Option<String>,
    pub http: i32,
    pub error: i32,
    pub low_memory: bool,
    stage: MemoryStage,
    hidden_since: Option<Instant>,
    defer_until: Option<Instant>,
    downloads: Arc<AtomicUsize>,
    bounds: Option<Frame>,
    last_frame: Option<Frame>,
    history: (bool, bool),
    navigation: Option<u64>,
    since: Instant,
}
impl Tab {
    /// State part of `foreground()`. `place()` uses this alone and batches the
    /// WebView2 memory calls into its own UI dispatch.
    pub(super) fn prepare_foreground(&mut self) {
        self.hidden_since = None;
        self.defer_until = None;
        self.stage = MemoryStage::LowerTarget;
    }
    pub(super) fn foreground(&mut self) {
        self.prepare_foreground();
        let _ = memory::resume(&self.view);
        if self.low_memory && memory::target(&self.view, false) {
            self.low_memory = false;
        }
    }
    pub(super) fn wake_for_reload(&mut self) {
        let now = Instant::now();
        self.foreground();
        if self.bounds.is_none() {
            self.reset_hidden_timer(now);
        }
    }
    pub(super) fn mark_hidden(&mut self, now: Instant) {
        if self.hidden_since.is_none() {
            self.reset_hidden_timer(now);
        }
    }
    fn reset_hidden_timer(&mut self, now: Instant) {
        self.hidden_since = Some(now);
        self.defer_until = None;
        self.stage = MemoryStage::LowerTarget;
    }
    fn is_downloading(&self) -> bool {
        self.downloads.load(Ordering::Acquire) > 0
    }
    fn memory_step(&self, release_after: Option<Duration>) -> Option<(Instant, MemoryStage)> {
        let loading = matches!(self.phase, Phase::Loading | Phase::Creating);
        next_memory_step(
            self.hidden_since,
            self.defer_until,
            loading,
            release_after.filter(|_| self.phase == Phase::Ready && self.navigation.is_none()),
            self.stage,
        )
    }
    fn observe(&mut self, site: Site, signal: Signal) {
        if let Signal::History(back, forward) = signal {
            self.history = (back, forward);
            return;
        }
        let url = match &signal {
            Signal::Document(id) | Signal::Completed(id, ..) if self.navigation == Some(*id) => {
                self.view.url().ok()
            }
            _ => None,
        };
        self.observe_with_url(site, signal, url);
    }
    fn observe_with_url(&mut self, site: Site, signal: Signal, current_url: Option<tauri::Url>) {
        observe_signal(
            site,
            signal,
            current_url,
            &mut self.phase,
            &mut self.host,
            &mut self.blocked,
            &mut self.http,
            &mut self.error,
            &mut self.navigation,
            &mut self.since,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn observe_signal(
    site: Site,
    signal: Signal,
    current_url: Option<tauri::Url>,
    phase: &mut Phase,
    host: &mut String,
    blocked: &mut Option<String>,
    http: &mut i32,
    error: &mut i32,
    navigation: &mut Option<u64>,
    since: &mut Instant,
) {
    match signal {
        Signal::Started(id) => {
            *navigation = Some(id);
            *phase = Phase::Loading;
            *since = Instant::now();
            host.clear();
            *blocked = None;
            *http = 0;
            *error = 0;
        }
        Signal::Document(id) => {
            if *navigation == Some(id) && current_url.as_ref().is_some_and(|url| site.allows(url)) {
                *host = site.host().to_owned();
                if *phase == Phase::Timeout {
                    *phase = Phase::Partial;
                }
            }
        }
        Signal::Completed(id, success, code, err) if *navigation == Some(id) => {
            *navigation = None;
            *http = code;
            *error = err;
            let actual = current_url.filter(|u| site.allows(u));
            *host = actual
                .as_ref()
                .and_then(|u| u.host_str())
                .unwrap_or_default()
                .to_owned();
            *phase = if success && actual.is_some() && code < 400 {
                Phase::Ready
            } else {
                Phase::Failed
            };
        }
        Signal::Completed(..) => {}
        Signal::Blocked(target) => *blocked = Some(target),
        Signal::Focus
        | Signal::Shortcut(_)
        | Signal::OpenMail
        | Signal::Command(_)
        | Signal::History(..)
        | Signal::External(_) => {}
        Signal::Gone => {
            *navigation = None;
            *phase = Phase::Crashed;
        }
        Signal::Unresponsive => {
            *navigation = None;
            *phase = Phase::Unresponsive;
        }
    }
}

pub(crate) struct EmbeddedWebmail {
    pub workspace: WorkspaceId,
    pub account_id: crate::mail::MailAccountId,
    pub instance: u64,
    pub loading: bool,
    pub view: View,
    pub header: native::LanguageHeader,
    pub top_bar: u32,
    pub bounds: Option<Frame>,
    last_frame: Option<Frame>,
    navigation: Option<u64>,
    startup_trim_due: Option<Instant>,
    hidden_since: Option<Instant>,
    stage: MemoryStage,
    low_memory: bool,
    _profile: crate::storage::Profile,
}

impl EmbeddedWebmail {
    fn memory_step(&self) -> Option<(Instant, MemoryStage)> {
        // Mail may contain a draft. Never schedule an automatic close or suspension.
        next_memory_step(self.hidden_since, None, self.loading, None, self.stage)
    }

    fn service_memory(&mut self, now: Instant) {
        if self.startup_trim_due.is_some_and(|due| due <= now) {
            self.startup_trim_due = None;
            if !self.loading && self.bounds.is_some() {
                memory::trim_startup_services(&self.view);
            }
        }
        let Some((due, step)) = self.memory_step() else {
            return;
        };
        if due > now || self.bounds.is_some() {
            return;
        }
        match step {
            MemoryStage::LowerTarget => {
                self.low_memory = memory::target(&self.view, true);
                self.stage = MemoryStage::Trim;
            }
            MemoryStage::Trim => {
                if memory::quiet_and_hidden(&self.view) {
                    memory::trim_hidden(&self.view);
                }
                self.stage = MemoryStage::Release;
            }
            MemoryStage::Release => {}
        }
    }
}

pub(crate) struct Manager {
    glass: crate::transition::Mode,
    notifications: crate::notifications::Hub,
    mail_epoch: u64,
    webmail_windows: std::collections::HashMap<String, (Host, crate::storage::Profile)>,
    pub(crate) embedded_webmail: Option<EmbeddedWebmail>,
    pub deck: Deck,
    pub collapsed: bool,
    pub index: Index,
    applied: std::collections::HashMap<WorkspaceId, [Option<&'static str>; 4]>,
    startup_languages: Languages,
    pub host: Host,
    pub shell: View,
    pub tabs: [Option<Tab>; 4],
    pub active: Option<Site>,
    pub panel: Panel,
    root: PathBuf,
    control: Control,
    updates: Option<Updates>,
    next_instance: u64,
    pub(crate) issue: Option<(Site, Phase)>,
    selection: LastSite,
    published: Option<Snapshot>,
    startup_site: Site,
    startup_instance: Option<u64>,
    recovery_generation: u64,
    deferred_init_due: Option<Instant>,
    shell_trim_due: Option<Instant>,
    // Window metrics change only on Resize/ScaleFactorChanged; cache the UI-thread
    // read per generation so hot switches do not queue an extra main-thread round trip.
    layout_generation: u64,
    layout_cache: Option<(u64, Option<Layout>)>,
    compact: bool,
    deferred_initialized: bool,
}

#[cfg(feature = "smoke")]
fn perf_mark(stage: &str) {
    crate::smoke::mark_startup(stage);
}

#[cfg(not(feature = "smoke"))]
fn perf_mark(_: &str) {}

const GMAIL_ACCOUNT: &str = "00000000-0000-4000-8000-000000000005";
const GMAIL_HOME: &str = "https://mail.google.com/mail/";

fn mail_entry_mode() -> &'static str {
    // Read once: this is consulted on every snapshot publish and every mail switch.
    static MODE: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();
    MODE.get_or_init(|| match std::env::var("SOCIALDECK_MAIL_ENTRY_MODE").as_deref() {
        Ok("workspace") => "workspace",
        Ok("gmail-primary") => "gmail-primary",
        _ if cfg!(feature = "smoke") => "workspace",
        _ => "gmail-primary",
    })
}

pub(crate) fn allows_gmail_url(url: &tauri::Url) -> bool {
    if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some() {
        return false;
    }
    matches!(
        url.host_str(),
        Some(
            "mail.google.com"
                | "accounts.google.com"
                | "myaccount.google.com"
                | "accounts.youtube.com"
        )
    ) || url.host_str().is_some_and(|h| {
        h.ends_with(".google.com")
            || h.ends_with(".gstatic.com")
            || h.ends_with(".googleusercontent.com")
    })
}

impl Manager {
    pub fn new(host: Host, shell: View, root: PathBuf, control: Control, index: Index) -> Self {
        let startup_languages = host
            .state::<SettingsStore>()
            .current()
            .unwrap_or_default()
            .languages;
        let applied = index
            .spaces
            .iter()
            .map(|s| {
                (
                    s.id.clone(),
                    s.overrides.map(|o| startup_languages.header(o)),
                )
            })
            .collect();
        let deck = Deck::restore(index.current());
        let startup_site = deck.focused();
        Self {
            glass: crate::transition::Mode::current(),
            notifications: crate::notifications::Hub::new(&root, &index.active, control.tx.clone()),
            mail_epoch: 0,
            webmail_windows: std::collections::HashMap::new(),
            embedded_webmail: None,
            deck,
            collapsed: false,
            index,
            applied,
            startup_languages,
            host,
            shell,
            root,
            control,
            tabs: Default::default(),
            active: None,
            panel: Panel::Rail,
            updates: None,
            next_instance: 0,
            issue: None,
            selection: LastSite::default(),
            published: None,
            startup_site,
            startup_instance: None,
            recovery_generation: 0,
            deferred_init_due: None,
            shell_trim_due: None,
            layout_generation: 0,
            layout_cache: None,
            compact: std::env::var("SOCIALDECK_COMPACT").as_deref() == Ok("1"),
            deferred_initialized: false,
        }
    }
    fn tab(&self, site: Site) -> Option<&Tab> {
        self.tabs[site as usize].as_ref()
    }
    fn publish(&mut self) {
        let Some(updates) = &self.updates else { return };
        let Some(target) = self.issue.map(|i| i.0).or(self.active) else {
            return;
        };
        let tab = self.tab(target);
        let next = Snapshot {
            glass_transition: self.glass,
            mail_entry_mode: mail_entry_mode(),
            deck: self.deck_snapshot(),
            workspace: self.index.active.clone(),
            active: self.active,
            target,
            phase: self
                .issue
                .map(|i| i.1)
                .or_else(|| tab.map(|t| t.phase))
                .unwrap_or(Phase::Creating),
            host: tab.map(|t| t.host.clone()).unwrap_or_default(),
            blocked: tab.and_then(|t| t.blocked.clone()),
            saved: !self.selection.failed(),
            panel: self.panel,
        };
        if self.published.as_ref() != Some(&next) && updates.send(next.clone()).is_ok() {
            self.published = Some(next);
        }
    }
    fn layout(&mut self) -> Option<Layout> {
        if let Some((generation, layout)) = self.layout_cache {
            if generation == self.layout_generation {
                return layout;
            }
        }
        let layout = self.read_layout();
        self.layout_cache = Some((self.layout_generation, layout));
        layout
    }
    fn read_layout(&self) -> Option<Layout> {
        // Read all window metrics in one UI turn, including across a DPI change.
        let host = self.host.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.host
            .run_on_main_thread(move || {
                let read = || {
                    if host.is_minimized().unwrap_or(true) {
                        return None;
                    }
                    Layout::new(host.inner_size().ok()?, host.scale_factor().ok()?)
                };
                let _ = tx.send(read());
            })
            .ok()?;
        rx.recv().ok()?
    }
    fn create(&mut self, site: Site, space: &Workspace) -> Result<Tab, Phase> {
        let profile = crate::storage::profile(&self.root, &space.id.base(&self.root), site.label())
            .map_err(|_| Phase::Storage)?;
        // Opt-in shared environment: one browser process group, one Named Profile
        // per workspace × site for cookie / storage isolation.
        let shared = crate::shared_env::environment();
        let shared_name =
            crate::shared_env::profile_name(&format!("site:{}:{}", space.id.as_str(), site.label()));
        self.next_instance += 1;
        let instance = self.next_instance;
        let tx = self.control.tx.clone();
        let workspace = space.id.clone();
        let header: native::LanguageHeader = std::sync::Arc::new(std::sync::Mutex::new(
            self.applied[&space.id][site as usize],
        ));
        let block = move |url: &tauri::Url| {
            let host = url.host_str().unwrap_or("非网页链接").to_string();
            let _ = tx.send(Event::Browser(
                workspace.clone(),
                site,
                instance,
                Signal::Blocked(host),
            ));
        };
        let popup = block.clone();
        let dir = profile.path.clone();
        #[cfg(feature = "smoke")]
        let dir = if std::env::args().any(|a| a == "mismatch") {
            self.root.join("deliberate-mismatch")
        } else {
            dir
        };
        // Attach native completion callbacks before starting the first HTTPS request.
        let builder = WebviewBuilder::new(
            format!("{}-{instance}", site.label()),
            WebviewUrl::External("about:blank".parse().unwrap()),
        )
        .data_directory(dir)
        .additional_browser_args(memory::browser_args())
        .focused(false)
        .on_navigation(move |url| {
            #[cfg(feature = "smoke")]
            if std::env::args().any(|a| a == "mismatch") && url.scheme() != "about" {
                std::process::exit(3);
            }
            let ok = site.allows(url);
            if !ok {
                block(url);
            }
            ok
        })
        .on_new_window(move |url, _| {
            popup(&url);
            NewWindowResponse::Deny
        });
        // In shared mode reuse the single environment; wry then skips creating a
        // new browser/gpu/network process group for this view.
        let builder = match shared.clone() {
            Some(env) => builder.with_environment(env),
            None => builder,
        };
        let x = self.host.inner_size().map_err(|_| Phase::Display)?.width as i32;
        if shared.is_some() {
            tauri_runtime_wry::set_next_profile_name(Some(shared_name.clone()));
        }
        let view = self
            .host
            .add_child(
                builder,
                PhysicalPosition::new(x, 0),
                PhysicalSize::new(1u32, 1u32),
            )
            .map_err(|_| Phase::Display)?;
        let verified = match shared.is_some() {
            true => crate::shared_env::identity()
                .is_some_and(|id| native::verified_shared(&view, id, &shared_name)),
            false => native::verified(&view, profile.id, false),
        };
        if !verified {
            let _ = view.close();
            return Err(Phase::Storage);
        }
        let home = site.home();
        #[cfg(feature = "smoke")]
        let home = crate::smoke::local_url(site).unwrap_or(home);
        let downloads = Arc::new(AtomicUsize::new(0));
        let gate =
            crate::notifications::web::Gate::new(self.notifications.permission(&space.id, site));
        if view.hide().is_err()
            || crate::transfers::install(&view, downloads.clone()).is_err()
            || native::attach(
                &view,
                space.id.clone(),
                site,
                instance,
                self.control.tx.clone(),
                header.clone(),
                gate.clone(),
            )
            .is_err()
            || view.navigate(home).is_err()
        {
            let _ = view.close();
            return Err(Phase::Failed);
        }
        if self.startup_instance.is_none() && site == self.startup_site {
            self.startup_instance = Some(instance);
            perf_mark("first_site_created");
        }
        let now = Instant::now();
        Ok(Tab {
            gate,
            history: (false, false),
            header,
            _profile: profile,
            view,
            instance,
            low_memory: false,
            stage: MemoryStage::LowerTarget,
            hidden_since: Some(now),
            defer_until: None,
            downloads,
            bounds: None,
            last_frame: None,
            phase: Phase::Loading,
            host: String::new(),
            blocked: None,
            http: 0,
            error: 0,
            navigation: None,
            since: now,
        })
    }
    fn flush_selection(&mut self) {
        self.selection
            .flush(|site| self.index.persist_selection(&self.root, site, self.deck));
    }
    fn flush_selection_on_exit(&mut self) {
        self.selection
            .flush_on_exit(|site| self.index.persist_selection(&self.root, site, self.deck));
    }
    fn off_deck(&self, site: Site) -> bool {
        self.active != Some(site)
            && !self.deck.contains(site)
            && self.tab(site).is_some_and(|tab| tab.bounds.is_none())
    }

    fn release_after(&self, site: Site) -> Option<Duration> {
        if !self.off_deck(site) {
            return None;
        }
        if self.compact {
            Some(COMPACT_DELAY)
        } else {
            self.index.current().auto_release.then_some(RELEASE_DELAY)
        }
    }

    fn release_background(&mut self, site: Site) -> bool {
        if !self.off_deck(site) || self.control.closed() {
            return false;
        }
        let i = site as usize;
        let Some(tab) = &self.tabs[i] else {
            return false;
        };
        if tab.phase != Phase::Ready
            || tab.navigation.is_some()
            || tab.is_downloading()
            || !memory::quiet_and_hidden(&tab.view)
            || tab.is_downloading()
            || self
                .control
                .pending
                .choice
                .lock()
                .unwrap()
                .is_some_and(|choice| choice.site == site)
            || tab.view.close().is_err()
        {
            return false;
        }
        self.tabs[i] = None;
        true
    }

    fn next_deadline(&self) -> Option<Instant> {
        Site::ALL
            .into_iter()
            .filter_map(|site| {
                let tab = self.tabs[site as usize].as_ref()?;
                let load_due = (tab.phase == Phase::Loading).then_some(tab.since + LOAD_TIMEOUT);
                let mem_due = tab
                    .memory_step(self.release_after(site))
                    .map(|(due, _)| due);
                match (load_due, mem_due) {
                    (Some(a), Some(b)) => Some(a.min(b)),
                    (a, b) => a.or(b),
                }
            })
            .chain(self.selection.deadline())
            .chain(self.notifications.deadline())
            .chain(self.deferred_init_due)
            .chain(self.shell_trim_due)
            .chain(
                self.embedded_webmail
                    .as_ref()
                    .and_then(|w| w.startup_trim_due),
            )
            .chain(
                self.embedded_webmail
                    .as_ref()
                    .and_then(|w| w.memory_step())
                    .map(|(due, _)| due),
            )
            .min()
    }
    fn service_timers(&mut self, now: Instant) {
        if self.shell_trim_due.is_some_and(|due| due <= now) {
            self.shell_trim_due = None;
            memory::trim_startup_shell(&self.shell);
            for tab in self.tabs.iter().flatten() {
                if tab.bounds.is_some() && tab.phase == Phase::Ready && !tab.is_downloading() {
                    memory::trim_startup_services(&tab.view);
                }
            }
        }
        if let Some(mail) = self.embedded_webmail.as_mut() {
            mail.service_memory(now);
        }
        if self.deferred_init_due.is_some_and(|due| due <= now) {
            self.deferred_init_due = None;
            self.initialize_notifications();
        }
        self.notifications.service(now);
        let mut changed = false;
        if self.selection.deadline().is_some_and(|due| due <= now) {
            let failed = self.selection.failed();
            self.flush_selection();
            changed = failed != self.selection.failed();
        }
        for tab in self.tabs.iter_mut().flatten() {
            if tab.phase == Phase::Loading && now >= tab.since + LOAD_TIMEOUT {
                tab.phase = if tab.host.is_empty() {
                    Phase::Timeout
                } else {
                    Phase::Partial
                };
                if tab.bounds.is_none() {
                    tab.reset_hidden_timer(now);
                }
                changed = true;
            }
        }
        for site in Site::ALL {
            let i = site as usize;
            let eligible = self.release_after(site);
            let Some(tab) = &mut self.tabs[i] else {
                continue;
            };
            let Some((due, step)) = tab.memory_step(eligible) else {
                continue;
            };
            if due > now {
                continue;
            }
            tab.defer_until = None;
            match step {
                MemoryStage::LowerTarget => {
                    tab.low_memory = memory::target(&tab.view, true);
                    tab.stage = MemoryStage::Trim;
                }
                MemoryStage::Trim => {
                    if !tab.is_downloading() && memory::quiet_and_hidden(&tab.view) {
                        // Freeze hidden JS/timers first, only then release the pages they
                        // would otherwise fault straight back in.
                        memory::suspend_hidden(&tab.view);
                        memory::trim_hidden(&tab.view);
                    }
                    tab.stage = MemoryStage::Release;
                }
                MemoryStage::Release => {
                    tab.defer_until = Some(now + RECHECK_DELAY);
                    self.release_background(site);
                }
            }
        }
        if changed {
            self.publish();
        }
    }
    fn update_gates(&self) {
        for site in Site::ALL {
            if let Some(tab) = self.tab(site) {
                tab.gate
                    .change(self.notifications.permission(&self.index.active, site));
            }
        }
    }
    fn maybe_mark_deferred_initialized(&mut self) {
        if !self.deferred_initialized && self.notifications.is_open() {
            self.deferred_initialized = true;
            self.update_gates();
            perf_mark("deferred_init");
        }
    }
    fn initialize_notifications(&mut self) {
        if !self.root.join("mail/index.sqlite3").exists() {
            return;
        }
        let _ = self.notifications.ensure_open();
        self.maybe_mark_deferred_initialized();
    }
    fn schedule_deferred_notifications(&mut self) {
        if self.root.join("mail/index.sqlite3").exists()
            && !self.notifications.is_open()
            && self.deferred_init_due.is_none()
        {
            self.deferred_init_due = Some(Instant::now() + Duration::from_secs(3));
        }
    }
    fn mail_allowed(&self, workspace: &WorkspaceId) -> bool {
        *workspace == self.index.active
            && matches!(self.panel, Panel::Settings | Panel::Mail)
            && !self.index.current().archived
    }
    fn close_webmail_windows(&mut self) {
        for (_, (win, _profile)) in self.webmail_windows.drain() {
            let _ = win.close();
        }
    }
    pub(super) fn close_embedded_webmail(&mut self) {
        if let Some(webmail) = self.embedded_webmail.take() {
            let _ = webmail.view.close();
        }
    }
    fn resolve_embedded_webmail_url(&self, raw_url: &str) -> Result<tauri::Url, &'static str> {
        if let Ok(url) = crate::mail_accounts::validate_webmail_url(raw_url) {
            return Ok(url);
        }
        #[cfg(feature = "smoke")]
        if let Some(port) = std::env::var("SOCIALDECK_LOCAL_PORT")
            .ok()
            .and_then(|v| v.parse::<u16>().ok())
        {
            let trimmed = raw_url.trim();
            if !trimmed.chars().any(char::is_control) {
                if let Ok(url) = tauri::Url::parse(trimmed) {
                    if url.scheme() == "http"
                        && url.host_str() == Some("127.0.0.1")
                        && url.port() == Some(port)
                        && url.username().is_empty()
                        && url.password().is_none()
                    {
                        return Ok(url);
                    }
                }
            }
        }
        Err("invalid_webmail_url")
    }
    fn open_gmail(&mut self) -> Result<(), &'static str> {
        // Reuse the live document, including unsaved edits and navigation history.
        if self.embedded_webmail.as_ref().is_some_and(|w| {
            w.workspace == self.index.active && w.account_id.as_str() == GMAIL_ACCOUNT
        }) {
            self.place(self.deck, Panel::Mail, true, None)
                .map_err(|_| "webmail_display_failed")?;
            return Ok(());
        }
        let scope = crate::mail::AccountScope {
            workspace_id: self
                .index
                .active
                .as_str()
                .to_owned()
                .try_into()
                .map_err(|_| "stale_workspace")?,
            account_id: GMAIL_ACCOUNT
                .to_owned()
                .try_into()
                .map_err(|_| "gmail_init_failed")?,
        };
        self.open_embedded_webmail(&scope, GMAIL_HOME, 52)
    }

    fn open_embedded_webmail(
        &mut self,
        scope: &crate::mail::AccountScope,
        raw_url: &str,
        top_bar: u32,
    ) -> Result<(), &'static str> {
        if scope.workspace_id.as_str() != self.index.active.as_str() {
            return Err("stale_workspace");
        }
        let url = self.resolve_embedded_webmail_url(raw_url)?;
        let top_bar = top_bar.clamp(36, 160);
        if let Some(existing) = self.embedded_webmail.as_mut() {
            if existing.workspace == self.index.active && existing.account_id == scope.account_id {
                existing.top_bar = top_bar;
                self.place(self.deck, Panel::Mail, true, None)
                    .map_err(|_| "webmail_display_failed")?;
                return Ok(());
            }
        }
        self.close_embedded_webmail();
        let profile = crate::mail_accounts::webmail_profile(&self.root, scope)
            .map_err(|_| "webmail_storage")?;
        let shared = crate::shared_env::environment();
        let shared_name = crate::shared_env::profile_name(&format!(
            "mail:{}:{}",
            scope.workspace_id.as_str(),
            scope.account_id.as_str()
        ));
        self.next_instance += 1;
        let instance = self.next_instance;
        let gmail_mode = mail_entry_mode() == "gmail-primary" && allows_gmail_url(&url);
        #[cfg(feature = "smoke")]
        let url = if gmail_mode && std::env::args().any(|a| matches!(a.as_str(), "gmail-perf" | "gmail-theme")) {
            crate::smoke::local_url(Site::X)
                .unwrap()
                .join("/gmail")
                .unwrap()
        } else {
            url
        };
        let allowed_origin = url.origin();
        let allowed_scheme = url.scheme().to_owned();
        let builder = WebviewBuilder::new(
            format!("mail-web-{instance}"),
            WebviewUrl::External("about:blank".parse().unwrap()),
        )
        .data_directory(profile.path.clone())
        .additional_browser_args(memory::webmail_browser_args(gmail_mode))
        .focused(false)
        .on_navigation(move |target| {
            target.scheme() == "about"
                || (gmail_mode && allows_gmail_url(target))
                || (target.scheme() == allowed_scheme
                    && target.username().is_empty()
                    && target.password().is_none()
                    && target.origin() == allowed_origin)
        })
        .on_new_window(|_, _| NewWindowResponse::Deny);
        let builder = match shared.clone() {
            Some(env) => builder.with_environment(env),
            None => builder,
        };
        let x = self
            .host
            .inner_size()
            .map_err(|_| "webmail_display_failed")?
            .width as i32;
        if shared.is_some() {
            tauri_runtime_wry::set_next_profile_name(Some(shared_name.clone()));
        }
        let view = self
            .host
            .add_child(
                builder,
                PhysicalPosition::new(x, 0),
                PhysicalSize::new(1u32, 1u32),
            )
            .map_err(|_| "webmail_window_failed")?;
        let verified = match shared.is_some() {
            true => crate::shared_env::identity()
                .is_some_and(|id| native::verified_shared(&view, id, &shared_name)),
            false => native::verified(&view, profile.id, false),
        };
        if !verified {
            let _ = view.close();
            return Err("webmail_storage");
        }
        if gmail_mode && scope.account_id.as_str() == GMAIL_ACCOUNT {
            crate::gmail_theme::sync(&self.host, &view);
        }
        let lang = self
            .host
            .state::<SettingsStore>()
            .current()
            .unwrap_or_default()
            .languages
            .header(None);
        let header: native::LanguageHeader = std::sync::Arc::new(std::sync::Mutex::new(lang));
        if view.hide().is_err()
            || native::attach_webmail(
                &view,
                self.index.active.clone(),
                instance,
                self.control.tx.clone(),
                header.clone(),
                url.clone(),
                gmail_mode,
            )
            .is_err()
            || view.navigate(url).is_err()
        {
            let _ = view.close();
            return Err("webmail_navigation_failed");
        }
        self.embedded_webmail = Some(EmbeddedWebmail {
            workspace: self.index.active.clone(),
            account_id: scope.account_id.clone(),
            instance,
            loading: true,
            view,
            header,
            top_bar,
            bounds: None,
            last_frame: None,
            navigation: None,
            startup_trim_due: Some(Instant::now() + Duration::from_secs(8)),
            hidden_since: None,
            stage: MemoryStage::LowerTarget,
            low_memory: false,
            _profile: profile,
        });
        if self.place(self.deck, Panel::Mail, true, None).is_err() {
            self.close_embedded_webmail();
            return Err("webmail_display_failed");
        }
        Ok(())
    }
    #[cfg(not(any(test, feature = "smoke")))]
    fn open_webmail_window(
        &mut self,
        account: &crate::mail::MailAccount,
        raw_url: &str,
    ) -> Result<(), &'static str> {
        let url = crate::mail_accounts::validate_webmail_url(raw_url)
            .map_err(|_| "invalid_webmail_url")?;
        let profile = crate::mail_accounts::webmail_profile(&self.root, &account.scope)
            .map_err(|_| "webmail_storage")?;
        let label = format!(
            "webmail-{}-{}",
            account.scope.workspace_id.as_str(),
            account.scope.account_id.as_str()
        );
        if let Some((existing, _)) = self.webmail_windows.get(&label) {
            if existing.is_visible().is_ok() {
                let _ = existing.unminimize();
                let _ = existing.show();
                let _ = existing.set_focus();
                return Ok(());
            }
            self.webmail_windows.remove(&label);
        }
        let app = self.host.app_handle();
        let title = format!("SocialDeck · {}", account.display_name);
        let win = tauri::window::WindowBuilder::new(app, &label)
            .title(title)
            .inner_size(1100., 760.)
            .min_inner_size(720., 520.)
            .center()
            .build()
            .map_err(|_| "webmail_window_failed")?;
        native::set_taskbar_icon(&win);
        let size = win.inner_size().map_err(|_| "webmail_window_failed")?;
        let allowed_origin = url.origin();
        let view_label = format!("{label}-view");
        let builder = WebviewBuilder::new(
            view_label,
            WebviewUrl::External("about:blank".parse().unwrap()),
        )
        .data_directory(profile.path.clone())
        .additional_browser_args(memory::browser_args())
        .on_navigation(move |target| {
            target.scheme() == "about"
                || (target.scheme() == "https"
                    && target.username().is_empty()
                    && target.password().is_none()
                    && target.origin() == allowed_origin)
        })
        .on_new_window(|_, _| NewWindowResponse::Deny);
        let view = win
            .add_child(builder, PhysicalPosition::new(0, 0), size)
            .map_err(|_| {
                let _ = win.close();
                "webmail_window_failed"
            })?;
        if !native::verified(&view, profile.id, false) {
            let _ = view.close();
            let _ = win.close();
            return Err("webmail_storage");
        }
        let resized_view = view.clone();
        let resized_win = win.clone();
        win.on_window_event(move |ev| {
            if matches!(
                ev,
                tauri::WindowEvent::Resized(_) | tauri::WindowEvent::ScaleFactorChanged { .. }
            ) {
                if let Ok(next) = resized_win.inner_size() {
                    let _ = resized_view.set_bounds(tauri::Rect {
                        position: PhysicalPosition::new(0, 0).into(),
                        size: next.into(),
                    });
                }
            }
        });
        if view.navigate(url).is_err() {
            let _ = view.close();
            let _ = win.close();
            return Err("webmail_navigation_failed");
        }
        self.webmail_windows.insert(label, (win, profile));
        Ok(())
    }
    #[cfg(any(test, feature = "smoke"))]
    fn open_webmail_window(
        &mut self,
        account: &crate::mail::MailAccount,
        raw_url: &str,
    ) -> Result<(), &'static str> {
        let _ = crate::mail_accounts::validate_webmail_url(raw_url)
            .map_err(|_| "invalid_webmail_url")?;
        let _ = crate::mail_accounts::webmail_profile(&self.root, &account.scope)
            .map_err(|_| "webmail_storage")?;
        Ok(())
    }
    pub fn run(mut self, rx: Receiver<Event>) {
        while !self.control.closed() {
            let event = if let Some(due) = self.next_deadline() {
                let now = Instant::now();
                if due <= now {
                    self.service_timers(now);
                    continue;
                }
                match rx.recv_timeout(due - now) {
                    Ok(e) => e,
                    Err(RecvTimeoutError::Timeout) => continue,
                    Err(_) => break,
                }
            } else {
                let Ok(e) = rx.recv() else { break };
                e
            };
            match event {
                Event::Connect(updates) => {
                    let initial = self.updates.is_none();
                    self.published = None;
                    self.updates = Some(updates);
                    if initial {
                        self.shell_trim_due = Some(Instant::now() + Duration::from_secs(8));
                        let _ = self.control.choose(self.deck.focused(), false);
                    }
                }
                Event::Select => {
                    let pending = self.control.pending.choice.lock().unwrap().take();
                    if let Some(choice) = pending {
                        if let Err(reason) = self.select(choice) {
                            self.issue = Some((choice.site, reason));
                        }
                    }
                }
                Event::RestorePeer(workspace, site, generation) => {
                    if workspace != self.index.active
                        || generation != self.recovery_generation
                        || !self.deck.split
                        || !self.deck.contains(site)
                        || self.control.superseded(site)
                    {
                        continue;
                    }
                    if self.tab(site).is_none() {
                        if let Err(reason) = self.ensure(site) {
                            self.issue = Some((site, reason));
                        } else if self.place(self.deck, self.panel, false, None).is_ok() {
                            perf_mark("split_peer_ready");
                        }
                    }
                }
                Event::Deck(workspace, active, action, reply) => {
                    let result = if workspace != self.index.active {
                        Err("stale_deck")
                    } else if self.panel == Panel::Mail {
                        if let Some(webmail) = self.embedded_webmail.as_ref() {
                            if matches!(
                                action,
                                deck::Action::Back
                                    | deck::Action::Forward
                                    | deck::Action::Reload
                                    | deck::Action::Home
                            ) {
                                let home = GMAIL_HOME.parse().unwrap();
                                native::navigate_raw(&webmail.view, action, home)
                                    .map_err(|_| "navigation_failed")
                            } else {
                                Err("stale_deck")
                            }
                        } else {
                            Err("stale_deck")
                        }
                    } else if self.panel != Panel::Rail || self.active != active {
                        Err("stale_deck")
                    } else {
                        self.deck_action(action)
                    };
                    self.publish();
                    let _ = reply.send(result);
                    continue;
                }
                Event::Workspace(action, reply) => {
                    let old = self.index.active.clone();
                    let result = self.workspace(action);
                    if self.index.active != old {
                        self.mail_epoch += 1;
                        self.close_webmail_windows();
                        self.close_embedded_webmail();
                        self.notifications = crate::notifications::Hub::new(
                            &self.root,
                            &self.index.active,
                            self.control.tx.clone(),
                        );
                        self.deferred_init_due = None;
                        self.deferred_initialized = false;
                        self.update_gates();
                    }
                    self.publish();
                    let _ = reply.send(result);
                    continue;
                }
                Event::WebNotice(workspace, site, id, event) => {
                    if workspace == self.index.active
                        && self
                            .tab(site)
                            .is_some_and(|tab| tab.instance == id && tab.gate.accepts(&event))
                    {
                        self.notifications.web_event(site, event);
                    }
                    continue;
                }
                Event::MailProgress(progress) => {
                    self.notifications.progress(progress);
                    continue;
                }
                Event::Notifications(workspace, action, reply) => {
                    if !self.mail_allowed(&workspace) {
                        let _ = reply.send(Err("stale_workspace"));
                        continue;
                    }
                    let mut result = self.notifications.action(action);
                    self.update_gates();
                    self.maybe_mark_deferred_initialized();
                    if let Ok(status) = &mut result {
                        for site in Site::ALL {
                            if let Some(tab) = self.tab(site) {
                                status.web[site as usize] = tab.gate.state();
                            }
                        }
                    }
                    let _ = reply.send(result);
                    continue;
                }
                Event::MailAccounts(workspace, action, reply) => {
                    use crate::mail_accounts::{self, Action};
                    if !self.mail_allowed(&workspace) {
                        let _ = reply.send(Err("stale_workspace"));
                        continue;
                    }
                    if matches!(
                        *action,
                        Action::Discover { .. }
                            | Action::TestConnection { .. }
                            | Action::OAuthStart { .. }
                            | Action::OAuthReauthorize { .. }
                    ) {
                        let tx = self.control.tx.clone();
                        let root = self.root.clone();
                        let epoch = self.mail_epoch;
                        std::thread::spawn(move || {
                            let result = mail_accounts::apply(&root, workspace.as_str(), *action)
                                .map_err(|_| "mail_action_failed");
                            let _ = tx.send(Event::MailResult(
                                workspace,
                                epoch,
                                Box::new(result),
                                reply,
                            ));
                        });
                    } else {
                        let open_id = if let Action::OpenWebmail { account_id } = &*action {
                            Some(account_id.clone())
                        } else {
                            None
                        };
                        if let Action::Delete {
                            account_id,
                            confirmed: true,
                        } = &*action
                        {
                            self.notifications.stop_account(account_id);
                            if self
                                .embedded_webmail
                                .as_ref()
                                .is_some_and(|w| w.account_id == *account_id)
                            {
                                self.close_embedded_webmail();
                            }
                            let key =
                                format!("webmail-{}-{}", workspace.as_str(), account_id.as_str());
                            if let Some((win, _)) = self.webmail_windows.remove(&key) {
                                let _ = win.close();
                            }
                        }
                        let changed = !matches!(*action, Action::List | Action::OpenWebmail { .. });
                        let result = mail_accounts::apply(&self.root, workspace.as_str(), *action)
                            .map_err(|_| "mail_action_failed");
                        let result = match (result, open_id) {
                            (Ok(state), Some(target_id)) => {
                                let target = state
                                    .accounts
                                    .iter()
                                    .find(|a| a.scope.account_id == target_id);
                                match target {
                                    Some(acc) => match &acc.connection {
                                        crate::mail::MailConnection::Web { url: Some(raw) } => {
                                            self.open_webmail_window(acc, raw).map(|()| state)
                                        }
                                        _ => Err("invalid_webmail_url"),
                                    },
                                    None => Err("mail_action_failed"),
                                }
                            }
                            (other, _) => other,
                        };
                        if changed {
                            self.notifications.accounts_changed();
                        }
                        let _ = reply.send(result);
                    }
                    continue;
                }
                Event::MailResult(workspace, epoch, result, reply) => {
                    let _ = reply.send(
                        if self.mail_allowed(&workspace) && self.mail_epoch == epoch {
                            *result
                        } else {
                            Err("stale_workspace")
                        },
                    );
                    self.notifications.accounts_changed();
                    continue;
                }
                Event::MailWorkspace(workspace, action, reply) => {
                    use crate::mail_workspace::{self, Action};
                    if !self.mail_allowed(&workspace) {
                        let _ = reply.send(Err("stale_workspace"));
                        continue;
                    }
                    match *action {
                        Action::CloseEmbeddedWebmail => {
                            self.close_embedded_webmail();
                            let _ =
                                reply.send(Ok(mail_workspace::Response::empty(workspace.as_str())));
                        }
                        Action::OpenEmbeddedWebmail {
                            account_id,
                            top_bar_px,
                        } => {
                            let result = (|| -> Result<mail_workspace::Response, &'static str> {
                                if self.panel != Panel::Mail {
                                    return Err("mail_panel_required");
                                }
                                let ws: crate::mail::MailWorkspaceId = workspace
                                    .as_str()
                                    .to_owned()
                                    .try_into()
                                    .map_err(|_| "stale_workspace")?;
                                let scope = crate::mail::AccountScope {
                                    workspace_id: ws,
                                    account_id: account_id.clone(),
                                };
                                let index = crate::mail_accounts::open_production_index(&self.root)
                                    .map_err(|_| "mail_action_failed")?;
                                let acc = index
                                    .get_account(&scope)
                                    .map_err(|_| "mail_action_failed")?
                                    .ok_or("mail_action_failed")?;
                                let crate::mail::MailConnection::Web { url: Some(raw) } =
                                    &acc.connection
                                else {
                                    return Err("invalid_webmail_url");
                                };
                                self.open_embedded_webmail(
                                    &acc.scope,
                                    raw,
                                    top_bar_px.unwrap_or(mail_workspace::DEFAULT_MAIL_TOP_BAR_PX),
                                )?;
                                let mut res = mail_workspace::Response::empty(workspace.as_str());
                                res.account_id = Some(account_id.clone());
                                res.embedded_webmail_account_id = Some(account_id);
                                Ok(res)
                            })();
                            let _ = reply.send(result);
                        }
                        Action::DetachWebmail { account_id } => {
                            let result = (|| -> Result<mail_workspace::Response, &'static str> {
                                let ws: crate::mail::MailWorkspaceId = workspace
                                    .as_str()
                                    .to_owned()
                                    .try_into()
                                    .map_err(|_| "stale_workspace")?;
                                let scope = crate::mail::AccountScope {
                                    workspace_id: ws,
                                    account_id: account_id.clone(),
                                };
                                let index = crate::mail_accounts::open_production_index(&self.root)
                                    .map_err(|_| "mail_action_failed")?;
                                let acc = index
                                    .get_account(&scope)
                                    .map_err(|_| "mail_action_failed")?
                                    .ok_or("mail_action_failed")?;
                                let crate::mail::MailConnection::Web { url: Some(raw) } =
                                    &acc.connection
                                else {
                                    return Err("invalid_webmail_url");
                                };
                                if self
                                    .embedded_webmail
                                    .as_ref()
                                    .is_some_and(|w| w.account_id == account_id)
                                {
                                    self.close_embedded_webmail();
                                }
                                self.open_webmail_window(&acc, raw)?;
                                let mut res = mail_workspace::Response::empty(workspace.as_str());
                                res.account_id = Some(account_id);
                                Ok(res)
                            })();
                            let _ = reply.send(result);
                        }
                        action if mail_workspace::is_remote(&action) => {
                            let tx = self.control.tx.clone();
                            let root = self.root.clone();
                            let epoch = self.mail_epoch;
                            std::thread::spawn(move || {
                                let result =
                                    mail_workspace::apply_remote(&root, workspace.as_str(), action)
                                        .map_err(|_| "mail_action_failed");
                                let _ = tx.send(Event::MailWorkspaceResult(
                                    workspace,
                                    epoch,
                                    Box::new(result),
                                    reply,
                                ));
                            });
                        }
                        action => {
                            let result = mail_workspace::apply_local(
                                &self.root,
                                workspace.as_str(),
                                &action,
                            )
                            .map_err(|_| "mail_action_failed");
                            let _ = reply.send(result);
                        }
                    }
                    continue;
                }
                Event::MailWorkspaceResult(workspace, epoch, result, reply) => {
                    let _ = reply.send(
                        if self.mail_allowed(&workspace) && self.mail_epoch == epoch {
                            *result
                        } else {
                            Err("stale_workspace")
                        },
                    );
                    continue;
                }
                Event::WebmailShortcut(site) => {
                    if self.panel == Panel::Mail {
                        let _ = self.control.choose(site, false);
                    }
                    continue;
                }
                Event::RefreshGmailTheme => {
                    if let Some(mail) = self.embedded_webmail.as_ref().filter(|mail| {
                        mail_entry_mode() == "gmail-primary"
                            && mail.workspace == self.index.active
                            && mail.account_id.as_str() == GMAIL_ACCOUNT
                    }) {
                        crate::gmail_theme::sync(&self.host, &mail.view);
                    }
                    continue;
                }
                Event::WebmailExternal(url) => {
                    crate::transfers::external(&self.host, &url);
                    continue;
                }
                Event::WebmailSignal(workspace, instance, signal) => {
                    if self.index.active != workspace {
                        continue;
                    }
                    let Some(webmail) = self
                        .embedded_webmail
                        .as_mut()
                        .filter(|w| w.workspace == workspace && w.instance == instance)
                    else {
                        continue;
                    };
                    match signal {
                        Signal::Started(id) => {
                            webmail.navigation = Some(id);
                            webmail.loading = true;
                        }
                        Signal::Completed(id, ..) if webmail.navigation == Some(id) => {
                            webmail.navigation = None;
                            webmail.loading = false;
                            // Reapply to a new renderer after a sign-in redirect.
                            if mail_entry_mode() == "gmail-primary"
                                && webmail.account_id.as_str() == GMAIL_ACCOUNT
                            {
                                crate::gmail_theme::sync(&self.host, &webmail.view);
                            }
                            if self.panel == Panel::Mail {
                                let _ = self
                                    .host
                                    .run_on_main_thread(crate::transition::finish_loading);
                            }
                        }
                        Signal::Gone => {
                            webmail.loading = false;
                            if self.panel == Panel::Mail {
                                let _ = self.host.run_on_main_thread(crate::transition::cancel);
                            }
                            eprintln!("webmail process exited");
                        }
                        Signal::Unresponsive => {
                            webmail.loading = false;
                            if self.panel == Panel::Mail {
                                let _ = self.host.run_on_main_thread(crate::transition::cancel);
                            }
                            eprintln!("webmail renderer unresponsive");
                        }
                        _ => {}
                    }
                    continue;
                }
                Event::ExternalLink(url) => {
                    crate::transfers::external(&self.host, &url);
                    continue;
                }
                Event::Snippets(workspace, action, reply) => {
                    let result = self.snippets(workspace, action);
                    let _ = reply.send(result);
                    continue;
                }
                Event::Browser(workspace, site, id, signal) => {
                    if self.index.active != workspace {
                        continue;
                    }
                    let Some(tab) = self.tabs[site as usize]
                        .as_mut()
                        .filter(|t| t.instance == id)
                    else {
                        continue;
                    };
                    let startup = site == self.startup_site && self.startup_instance == Some(id);
                    let schedule_deferred = startup && matches!(&signal, Signal::Completed(..));
                    if startup {
                        match &signal {
                            Signal::Started(_) => perf_mark("first_site_nav_start"),
                            Signal::Document(_) => perf_mark("first_site_dom_ready"),
                            Signal::Completed(..) => perf_mark("first_site_completed"),
                            _ => {}
                        }
                    }
                    match signal {
                        Signal::Focus
                        | Signal::Shortcut(_)
                        | Signal::OpenMail
                        | Signal::Command(_)
                        | Signal::External(_) => {
                            if self.panel != Panel::Rail || tab.bounds.is_none() {
                                continue;
                            }
                            self.browser_action(site, signal);
                            self.publish();
                            continue;
                        }
                        _ => {
                            let was_loading = tab.phase == Phase::Loading;
                            tab.observe(site, signal);
                            if was_loading && tab.phase != Phase::Loading && tab.bounds.is_none() {
                                tab.reset_hidden_timer(Instant::now());
                            }
                            if was_loading
                                && tab.phase != Phase::Loading
                                && self.panel == Panel::Rail
                                && self.active == Some(site)
                            {
                                let _ = self
                                    .host
                                    .run_on_main_thread(crate::transition::finish_loading);
                            }
                        }
                    }
                    if schedule_deferred {
                        self.schedule_deferred_notifications();
                    }
                    if !self.deck.contains(site) {
                        continue;
                    }
                }
                Event::Resize => {
                    self.control
                        .pending
                        .resizing
                        .store(false, Ordering::Release);
                    // Window metrics may have changed (size, DPI or minimize state).
                    self.layout_generation = self.layout_generation.wrapping_add(1);
                    self.resize();
                    self.publish();
                    if self.panel == Panel::Rail {
                        if let Some((site, Phase::Creating)) = self.issue {
                            if self.layout().is_some() && !self.control.superseded(site) {
                                let _ = self.control.choose(site, false);
                            }
                        }
                    }
                    continue;
                }
                Event::OpenSettings(reply) => {
                    let result = self.show_settings();
                    let succeeded = result.is_ok();
                    let _ = reply.send(result);
                    if succeeded {
                        self.publish();
                    }
                    continue;
                }
                Event::CloseSettings(reply) => {
                    self.mail_epoch += 1;
                    let result = self.show_rail();
                    let succeeded = result.is_ok();
                    let _ = reply.send(result);
                    if succeeded {
                        self.publish();
                    }
                    continue;
                }
                Event::OpenMail(reply) => {
                    let result = self.show_mail();
                    if mail_entry_mode() != "gmail-primary" {
                        self.initialize_notifications();
                    }
                    let succeeded = result.is_ok();
                    let _ = reply.send(result);
                    if succeeded {
                        self.publish();
                    }
                    continue;
                }
                Event::CloseMail(reply) => {
                    self.mail_epoch += 1;
                    let result = self.show_rail();
                    let succeeded = result.is_ok();
                    let _ = reply.send(result);
                    if succeeded {
                        self.publish();
                    }
                    continue;
                }
                Event::Quit => break,
                #[cfg(feature = "smoke")]
                Event::Inspect(reply) => {
                    let _ = reply.send(crate::smoke::inspect(&self));
                    continue;
                }
            }
            self.publish();
        }
        self.flush_selection_on_exit();
        self.close_webmail_windows();
        self.close_embedded_webmail();
        for tab in self.tabs.into_iter().flatten() {
            let _ = tab.view.close();
        }
        let _ = self.shell.close();
        let (tx, rx) = mpsc::channel();
        if self
            .host
            .run_on_main_thread(move || {
                let _ = tx.send(());
            })
            .is_ok()
        {
            let _ = rx.recv_timeout(Duration::from_secs(4));
        }
        self.host.app_handle().exit(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unresponsive_and_gone_transition_from_loading_or_ready() {
        let mut phase = Phase::Loading;
        let mut host = String::new();
        let mut blocked = None;
        let mut http = 0;
        let mut error = 0;
        let mut navigation = None;
        let mut since = Instant::now();

        observe_signal(
            Site::X,
            Signal::Started(7),
            None,
            &mut phase,
            &mut host,
            &mut blocked,
            &mut http,
            &mut error,
            &mut navigation,
            &mut since,
        );
        observe_signal(
            Site::X,
            Signal::Completed(7, true, 200, 0),
            Some(Site::X.home()),
            &mut phase,
            &mut host,
            &mut blocked,
            &mut http,
            &mut error,
            &mut navigation,
            &mut since,
        );
        assert_eq!(phase, Phase::Ready);

        observe_signal(
            Site::X,
            Signal::Unresponsive,
            None,
            &mut phase,
            &mut host,
            &mut blocked,
            &mut http,
            &mut error,
            &mut navigation,
            &mut since,
        );
        assert_eq!(phase, Phase::Unresponsive);
        assert_eq!(navigation, None);

        observe_signal(
            Site::X,
            Signal::Started(8),
            None,
            &mut phase,
            &mut host,
            &mut blocked,
            &mut http,
            &mut error,
            &mut navigation,
            &mut since,
        );
        assert_eq!(phase, Phase::Loading);
        observe_signal(
            Site::X,
            Signal::Unresponsive,
            None,
            &mut phase,
            &mut host,
            &mut blocked,
            &mut http,
            &mut error,
            &mut navigation,
            &mut since,
        );
        assert_eq!(phase, Phase::Unresponsive);
        assert_eq!(navigation, None);

        observe_signal(
            Site::X,
            Signal::Gone,
            None,
            &mut phase,
            &mut host,
            &mut blocked,
            &mut http,
            &mut error,
            &mut navigation,
            &mut since,
        );
        assert_eq!(phase, Phase::Crashed);
    }
}
