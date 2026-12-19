use crate::{
    model::{Layout, Panel, Phase, Site, Snapshot},
    native::{self, Signal},
    scheduling::{LastSite, IDLE_DELAY, LOAD_TIMEOUT},
    Choice, Control, Event, Host, Updates, View,
};
use std::{
    fs,
    path::PathBuf,
    sync::{
        atomic::Ordering,
        mpsc::{self, Receiver, RecvTimeoutError},
    },
    time::{Duration, Instant},
};
use tauri::{
    webview::{NewWindowResponse, WebviewBuilder},
    Manager as _, PhysicalPosition, PhysicalSize, WebviewUrl,
};

pub(crate) struct Tab {
    pub view: View,
    pub instance: u64,
    pub phase: Phase,
    pub host: String,
    pub blocked: Option<String>,
    pub http: i32,
    pub error: i32,
    pub low_memory: bool,
    bounds: Option<Layout>,
    navigation: Option<u64>,
    since: Instant,
}
impl Tab {
    fn foreground(&mut self) {
        if self.low_memory && native::background(&self.view, false) {
            self.low_memory = false;
        }
    }
    fn observe(&mut self, site: Site, signal: Signal) {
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

pub(crate) struct Manager {
    pub host: Host,
    pub shell: View,
    pub tabs: [Option<Tab>; 4],
    pub active: Option<Site>,
    pub panel: Panel,
    root: PathBuf,
    control: Control,
    updates: Option<Updates>,
    next_instance: u64,
    issue: Option<(Site, Phase)>,
    selection: LastSite,
    idle_at: Option<Instant>,
    restore_on_resize: bool,
    published: Option<Snapshot>,
}

impl Manager {
    pub fn new(host: Host, shell: View, root: PathBuf, control: Control) -> Self {
        Self {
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
            idle_at: None,
            restore_on_resize: false,
            published: None,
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
    fn layout(&self) -> Option<Layout> {
        if self.host.is_minimized().unwrap_or(true) {
            return None;
        }
        Layout::new(self.host.inner_size().ok()?, self.host.scale_factor().ok()?)
    }
    fn resize(&mut self) {
        let Some(layout) = self.layout() else {
            self.idle_at = Some(Instant::now() + IDLE_DELAY);
            self.restore_on_resize = true;
            return;
        };
        if self.panel == Panel::Settings {
            let _ = self.shell.set_bounds(layout.full());
            return;
        }
        let _ = self.shell.set_bounds(layout.bounds(true));
        if let Some(tab) = self.active.and_then(|s| self.tabs[s as usize].as_mut()) {
            tab.foreground();
            if tab.bounds != Some(layout) && tab.view.set_bounds(layout.bounds(false)).is_ok() {
                tab.bounds = Some(layout);
            }
            if self.restore_on_resize && tab.view.show().is_ok() {
                self.restore_on_resize = false;
            }
        }
    }
    fn show_settings(&mut self) -> Result<(), &'static str> {
        if self.panel == Panel::Settings {
            return Ok(());
        }
        if self.issue.is_none() && self.active.is_none() {
            return Err("not_ready");
        }
        let active = self.active;
        if let Some(tab) = active.and_then(|site| self.tab(site)) {
            tab.view.hide().map_err(|_| "show_settings_failed")?;
            if native::visible(&tab.view) != Ok(false) {
                let _ = tab.view.show();
                return Err("show_settings_failed");
            }
        }
        self.panel = Panel::Settings;
        self.idle_at = Some(Instant::now() + IDLE_DELAY);
        if let Some(layout) = self.layout() {
            if self.shell.set_bounds(layout.full()).is_err() {
                self.panel = Panel::Rail;
                if let Some(tab) = active.and_then(|site| self.tab(site)) {
                    let _ = tab.view.show();
                }
                return Err("show_settings_failed");
            }
        }
        if self.host.is_focused().unwrap_or(false) {
            let _ = self.shell.set_focus();
        }
        Ok(())
    }
    fn show_rail(&mut self) -> Result<(), &'static str> {
        if self.panel == Panel::Rail {
            return Ok(());
        }
        let Some(layout) = self.layout() else {
            self.panel = Panel::Rail;
            self.restore_on_resize = true;
            return Ok(());
        };
        let active = self.active;
        let target = active
            .and_then(|site| self.tabs[site as usize].as_mut())
            .map(|tab| {
                tab.foreground();
                // A full-width settings layout may have changed since the last selection.
                tab.bounds = None;
                tab.view.clone()
            });
        if let Some(view) = &target {
            if view.set_bounds(layout.bounds(false)).is_err() {
                return Err("show_rail_failed");
            }
        }
        if self.shell.set_bounds(layout.bounds(true)).is_err() {
            let _ = self.shell.set_bounds(layout.full());
            return Err("show_rail_failed");
        }
        if let Some(view) = &target {
            if view.show().is_err() || !matches!(native::visible(view), Ok(true)) {
                let _ = view.hide();
                let _ = self.shell.set_bounds(layout.full());
                let _ = self.shell.set_focus();
                return Err("show_rail_failed");
            }
        }
        self.panel = Panel::Rail;
        if self.host.is_focused().unwrap_or(false) {
            if let Some(view) = &target {
                let _ = view.set_focus();
            } else {
                let _ = self.shell.set_focus();
            }
        }
        Ok(())
    }
    fn create(&mut self, site: Site) -> Result<Tab, Phase> {
        let dir = self.root.join("profiles").join(site.label());
        fs::create_dir_all(&dir).map_err(|_| Phase::Storage)?;
        self.next_instance += 1;
        let instance = self.next_instance;
        let tx = self.control.tx.clone();
        let block = move |url: &tauri::Url| {
            let host = url.host_str().unwrap_or("非网页链接").to_string();
            let _ = tx.send(Event::Browser(site, instance, Signal::Blocked(host)));
        };
        let popup = block.clone();
        // Attach native completion callbacks before starting the first HTTPS request.
        let builder = WebviewBuilder::new(
            site.label(),
            WebviewUrl::External("about:blank".parse().unwrap()),
        )
        .data_directory(dir)
        .focused(false)
        .on_navigation(move |url| {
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
        let x = self.host.inner_size().map_err(|_| Phase::Display)?.width as i32;
        let view = self
            .host
            .add_child(
                builder,
                PhysicalPosition::new(x, 0),
                PhysicalSize::new(1u32, 1u32),
            )
            .map_err(|_| Phase::Display)?;
        if view.hide().is_err()
            || native::attach(&view, site, instance, self.control.tx.clone()).is_err()
            || view.navigate(site.home()).is_err()
        {
            let _ = view.close();
            return Err(Phase::Failed);
        }
        Ok(Tab {
            view,
            instance,
            low_memory: false,
            bounds: None,
            phase: Phase::Loading,
            host: String::new(),
            blocked: None,
            http: 0,
            error: 0,
            navigation: None,
            since: Instant::now(),
        })
    }
    fn select(&mut self, Choice { site, retry }: Choice) -> Result<(), Phase> {
        if self.panel == Panel::Settings {
            self.show_rail().map_err(|_| Phase::Display)?;
        }
        self.issue = None;
        if retry {
            if let Some(tab) = self.tab(site) {
                tab.view.close().map_err(|_| Phase::Display)?;
            }
            self.tabs[site as usize] = None;
            if self.active == Some(site) {
                self.active = None;
            }
        }
        if self.tab(site).is_none() {
            self.issue = Some((site, Phase::Creating));
            self.publish();
            let tab = self.create(site)?;
            self.tabs[site as usize] = Some(tab);
            self.issue = None;
        }
        if self.control.superseded(site) {
            return Ok(());
        }
        let tab = self.tabs[site as usize].as_mut().unwrap();
        tab.foreground();
        let previous_bounds = tab.bounds;
        let target = tab.view.clone();
        let old = self
            .active
            .filter(|s| *s != site)
            .and_then(|s| self.tab(s))
            .map(|t| t.view.clone());
        let same = self.active == Some(site);
        let host = self.host.clone();
        let control = self.control.clone();
        let (tx, rx) = mpsc::channel();
        // Only switch existing views here. Creation still happens on the manager thread.
        // Group layout, visibility checks and focus in one UI dispatch.
        self.host
            .run_on_main_thread(move || {
                let transition = || -> Result<Option<Layout>, Phase> {
                    if host.is_minimized().map_err(|_| Phase::Display)? {
                        return Ok(None);
                    }
                    let Some(layout) = Layout::new(
                        host.inner_size().map_err(|_| Phase::Display)?,
                        host.scale_factor().map_err(|_| Phase::Display)?,
                    ) else {
                        return Ok(None);
                    };
                    if previous_bounds != Some(layout) {
                        target
                            .set_bounds(layout.bounds(false))
                            .map_err(|_| Phase::Display)?;
                    }
                    if let Some(view) = &old {
                        view.hide().map_err(|_| Phase::Display)?;
                        if native::visible_now(view) != Ok(false) {
                            return Err(Phase::Display);
                        }
                    }
                    if !same {
                        target.show().map_err(|_| Phase::Display)?;
                    }
                    if native::visible_now(&target) != Ok(true) {
                        return Err(Phase::Display);
                    }
                    if host.is_focused().unwrap_or(false) {
                        let _ = target.set_focus();
                    }
                    Ok(Some(layout))
                };
                let result = transition();
                let stale = control.superseded(site);
                if result.is_err() || stale {
                    if !same {
                        let _ = target.hide();
                    }
                    if let Some(view) = old {
                        let _ = view.show();
                    }
                }
                let _ = tx.send((result, stale));
            })
            .map_err(|_| Phase::Display)?;
        let (result, stale) = rx.recv().map_err(|_| Phase::Display)?;
        if stale {
            self.tabs[site as usize].as_mut().unwrap().bounds = None;
            return Ok(());
        }
        let Some(layout) = result? else {
            self.issue = Some((site, Phase::Creating));
            return Ok(());
        };
        self.tabs[site as usize].as_mut().unwrap().bounds = Some(layout);
        let now = Instant::now();
        self.idle_at = Some(now + IDLE_DELAY);
        self.selection.select(site, now);
        self.active = Some(site);
        self.restore_on_resize = false;
        Ok(())
    }
    fn flush_selection(&mut self) {
        self.selection.flush(|site| site.save(&self.root).is_ok());
    }
    fn flush_selection_on_exit(&mut self) {
        self.selection
            .flush_on_exit(|site| site.save(&self.root).is_ok());
    }
    fn next_deadline(&self) -> Option<Instant> {
        self.tabs
            .iter()
            .flatten()
            .filter(|tab| tab.phase == Phase::Loading)
            .map(|tab| tab.since + LOAD_TIMEOUT)
            .chain(self.idle_at)
            .chain(self.selection.deadline())
            .min()
    }
    fn service_timers(&mut self, now: Instant) {
        let mut changed = false;
        if self.selection.deadline().is_some_and(|due| due <= now) {
            let failed = self.selection.failed();
            self.flush_selection();
            changed = failed != self.selection.failed();
        }
        if self.idle_at.is_some_and(|due| due <= now) {
            self.idle_at = None;
            let foreground = self.active.filter(|_| {
                self.panel == Panel::Rail && !self.host.is_minimized().unwrap_or(false)
            });
            for site in Site::ALL {
                if let Some(tab) = &mut self.tabs[site as usize] {
                    if Some(site) == foreground {
                        tab.foreground();
                    } else if !tab.low_memory && tab.phase != Phase::Loading {
                        tab.low_memory = native::background(&tab.view, true);
                    }
                }
            }
        }
        for tab in self.tabs.iter_mut().flatten() {
            if tab.phase == Phase::Loading && now >= tab.since + LOAD_TIMEOUT {
                tab.phase = if tab.host.is_empty() {
                    Phase::Timeout
                } else {
                    Phase::Partial
                };
                self.idle_at.get_or_insert(now + IDLE_DELAY);
                changed = true;
            }
        }
        if changed {
            self.publish();
        }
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
                        let _ = self.control.choose(Site::restore(&self.root), false);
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
                Event::Browser(site, id, signal) => {
                    let Some(tab) = self.tabs[site as usize]
                        .as_mut()
                        .filter(|t| t.instance == id)
                    else {
                        continue;
                    };
                    tab.observe(site, signal);
                    if self.active != Some(site) && tab.phase != Phase::Loading && !tab.low_memory {
                        self.idle_at = Some(Instant::now() + IDLE_DELAY);
                    }
                    if self.active != Some(site) {
                        continue;
                    }
                }
                Event::Resize => {
                    self.control
                        .pending
                        .resizing
                        .store(false, Ordering::Release);
                    self.resize();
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
