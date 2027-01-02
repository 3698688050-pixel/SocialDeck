use super::*;
use crate::deck::Action as Command;
use crate::transition::{self, Mode};

struct Move {
    view: View,
    before: Option<Frame>,
    after: Option<Frame>,
    last_frame: Option<Frame>,
}

/// Result of the single UI-thread dispatch in `place()`: the committed transition
/// mode plus which views actually had their low-memory target restored.
struct Placed {
    effective: Mode,
    cleared: Vec<usize>,
    webmail_cleared: bool,
}

/// A successful resize placement proves the display works again. Only the
/// Display error is recovered; unrelated site errors stay visible.
fn next_resize_issue(
    issue: Option<(Site, Phase)>,
    placed: bool,
    focused: Site,
) -> Option<(Site, Phase)> {
    if !placed {
        return Some((focused, Phase::Display));
    }
    issue.filter(|(_, phase)| *phase != Phase::Display)
}

// Called inside one UI dispatch. First remove outgoing pages, then resize all
// destinations before showing any. A failed transition retains the old layout.
fn position(changes: &[Move], rollback: bool) -> Result<(), Phase> {
    let frame = |m: &Move| if rollback { m.before } else { m.after };
    let verify = std::env::var_os("SOCIALDECK_VERIFY_VISIBLE").is_some();
    let mut failed = false;
    for m in changes.iter().filter(|m| frame(m).is_none()) {
        if m.view.hide().is_err() || (verify && native::visible_now(&m.view) != Ok(false)) {
            failed = true;
        }
    }
    if failed && !rollback {
        return Err(Phase::Display);
    }
    for m in changes {
        if let Some(rect) = frame(m) {
            // Hiding a controller preserves its physical bounds. Rollback always
            // reapplies them because a partially completed move may have resized it.
            if (rollback || m.last_frame != Some(rect)) && m.view.set_bounds(rect.rect()).is_err() {
                failed = true;
                continue;
            }
            if (rollback || m.before.is_none()) && m.view.show().is_err() {
                failed = true;
            }
            if verify && native::visible_now(&m.view) != Ok(true) {
                failed = true;
            }
        }
    }
    if failed {
        Err(Phase::Display)
    } else {
        Ok(())
    }
}

fn close_all(tabs: [Option<Tab>; Site::COUNT]) {
    for tab in tabs.into_iter().flatten() {
        let _ = tab.view.close();
    }
}

impl Manager {
    pub(super) fn deck_snapshot(&self) -> deck::State {
        let panes = self
            .deck
            .sites()
            .map(|site| {
                let tab = self.tab(site);
                let (can_back, can_forward) = tab.map(|t| t.history).unwrap_or_default();
                deck::PaneState {
                    site,
                    can_back,
                    can_forward,
                    host: tab
                        .map(|t| t.host.clone())
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| site.host().to_owned()),
                    phase: self
                        .issue
                        .filter(|(s, _)| *s == site)
                        .map(|(_, p)| p)
                        .or_else(|| tab.map(|t| t.phase))
                        .unwrap_or(Phase::Creating),
                }
            })
            .collect();
        deck::State {
            split: self.deck.split,
            collapsed: self.collapsed,
            focus: self.deck.focus,
            ratio: self.deck.ratio,
            panes,
        }
    }

    pub(super) fn place(
        &mut self,
        deck: Deck,
        panel: Panel,
        focus: bool,
        choice: Option<Site>,
    ) -> Result<bool, Phase> {
        let layout = self.layout();
        let mut changes = Vec::new();
        let mut frames = [None; Site::COUNT];
        // Views that become visible now: their memory target / suspension is restored
        // inside the same UI dispatch as the show() below (one round trip, not three).
        let mut waking: Vec<(usize, View, bool)> = Vec::new();
        let can_suspend = memory::suspension_enabled();
        for site in Site::ALL {
            let i = site as usize;
            if let Some(tab) = self.tabs[i].as_mut() {
                let after = layout
                    .filter(|_| panel == Panel::Rail)
                    .and_then(|l| l.frame(deck, site));
                if after.is_some() && (tab.bounds.is_none() || tab.low_memory) {
                    tab.prepare_foreground();
                    if tab.low_memory || can_suspend {
                        waking.push((i, tab.view.clone(), tab.low_memory));
                    }
                }
                frames[i] = after;
                if after != tab.bounds {
                    changes.push(Move {
                        view: tab.view.clone(),
                        before: tab.bounds,
                        after,
                        last_frame: tab.last_frame,
                    });
                }
            }
        }
        let embedded_after = layout.filter(|_| panel == Panel::Mail).and_then(|l| {
            self.embedded_webmail
                .as_ref()
                .filter(|w| w.workspace == self.index.active)
                .and_then(|w| l.mail_frame(w.top_bar))
        });
        let mut webmail_wake: Option<View> = None;
        if let Some(webmail) = self.embedded_webmail.as_mut() {
            if embedded_after.is_some() && webmail.low_memory {
                webmail_wake = Some(webmail.view.clone());
            }
            if embedded_after != webmail.bounds {
                changes.push(Move {
                    view: webmail.view.clone(),
                    before: webmail.bounds,
                    after: embedded_after,
                    last_frame: webmail.last_frame,
                });
            }
        }
        let host = self.host.clone();
        let shell = self.shell.clone();
        let control = self.control.clone();
        let target = match panel {
            Panel::Rail => frames[deck.focused() as usize],
            Panel::Mail => embedded_after,
            Panel::Settings => None,
        };
        // A focus change between two already visible panes must not wash out either.
        let entering = self.active.is_some()
            && focus
            && changes
                .iter()
                .any(|m| m.before.is_none() && m.after.is_some() && m.after == target);
        let rescale = !focus && self.panel == panel && self.deck == deck;
        // The Gmail renderer needs the UI thread during startup and editor creation.
        // Never compete with it by compositing a full-window bitmap every 28 ms.
        let mode = if panel == Panel::Mail
            && self
                .embedded_webmail
                .as_ref()
                .is_some_and(|w| w.account_id.as_str() == GMAIL_ACCOUNT)
        {
            Mode::Off
        } else {
            Mode::current()
        };
        let hold_until_loaded = match panel {
            Panel::Rail => self
                .tab(deck.focused())
                .is_some_and(|t| matches!(t.phase, Phase::Creating | Phase::Loading)),
            Panel::Mail => self
                .embedded_webmail
                .as_ref()
                .is_some_and(|w| w.workspace == self.index.active && w.loading),
            Panel::Settings => false,
        };
        let focus_view = match panel {
            Panel::Settings => Some(shell.clone()),
            Panel::Mail => self
                .embedded_webmail
                .as_ref()
                .filter(|w| w.workspace == self.index.active && embedded_after.is_some())
                .map(|w| w.view.clone())
                .or_else(|| Some(shell.clone())),
            Panel::Rail => self.tab(deck.focused()).map(|t| t.view.clone()),
        };
        let (tx, rx) = mpsc::channel();
        self.host
            .run_on_main_thread(move || {
                let stale = || choice.is_some_and(|s| control.superseded(s));
                if stale() {
                    let _ = tx.send(Ok(None));
                    return;
                }
                // `with_webview` runs inline when already on the UI thread, so the
                // memory-target restore below costs no extra cross-thread round trip.
                let mut cleared = Vec::new();
                for (index, view, was_low) in &waking {
                    let _ = memory::resume(view);
                    if *was_low && memory::target(view, false) {
                        cleared.push(*index);
                    }
                }
                let webmail_cleared = webmail_wake
                    .as_ref()
                    .is_some_and(|view| memory::target(view, false));
                let effective = mode.apply(&host, target, entering, rescale, hold_until_loaded);
                let result = position(&changes, false);
                if result.is_err() || stale() {
                    transition::cancel();
                    let _ = position(&changes, true);
                    let _ = tx.send(result.map(|_| None));
                    return;
                }
                if focus && layout.is_some() && host.is_focused().unwrap_or(false) {
                    if let Some(view) = focus_view {
                        let _ = view.set_focus();
                    }
                }
                let _ = tx.send(Ok(Some(Placed {
                    effective,
                    cleared,
                    webmail_cleared,
                })));
            })
            .map_err(|_| Phase::Display)?;
        let outcome = rx.recv().map_err(|_| Phase::Display)?;
        let committed = match outcome {
            Ok(value) => value,
            Err(err) => {
                self.invalidate_frames();
                self.sync_visibility_timers(Instant::now());
                return Err(err);
            }
        };
        let Some(placed) = committed else {
            self.invalidate_frames();
            self.sync_visibility_timers(Instant::now());
            return Ok(false);
        };
        for index in &placed.cleared {
            if let Some(tab) = self.tabs[*index].as_mut() {
                tab.low_memory = false;
            }
        }
        if placed.webmail_cleared {
            if let Some(webmail) = self.embedded_webmail.as_mut() {
                webmail.low_memory = false;
                webmail.hidden_since = None;
            }
        }
        self.glass = placed.effective;
        for (tab, frame) in self.tabs.iter_mut().zip(frames) {
            if let Some(t) = tab {
                t.bounds = frame;
                t.last_frame = frame.or(t.last_frame);
            }
        }
        if let Some(webmail) = self.embedded_webmail.as_mut() {
            webmail.bounds = embedded_after;
            webmail.last_frame = embedded_after.or(webmail.last_frame);
        }
        self.collapsed = layout.is_some_and(|l| l.collapsed(deck));
        self.panel = panel;
        self.sync_visibility_timers(Instant::now());
        Ok(true)
    }

    fn invalidate_frames(&mut self) {
        for tab in self.tabs.iter_mut().flatten() {
            tab.last_frame = None;
        }
        if let Some(mail) = self.embedded_webmail.as_mut() {
            mail.last_frame = None;
        }
    }

    fn sync_visibility_timers(&mut self, now: Instant) {
        if let Some(mail) = self.embedded_webmail.as_mut() {
            if mail.bounds.is_some() {
                mail.hidden_since = None;
            } else if mail.hidden_since.is_none() {
                mail.hidden_since = Some(now);
                mail.stage = MemoryStage::LowerTarget;
            }
        }
        for tab in self.tabs.iter_mut().flatten() {
            if tab.bounds.is_none() {
                tab.mark_hidden(now);
            }
        }
    }

    pub(super) fn resize(&mut self) {
        if let Some(layout) = self.layout() {
            let _ = self.shell.set_bounds(layout.full());
        }
        let placed = self.place(self.deck, self.panel, false, None).is_ok();
        self.issue = next_resize_issue(self.issue, placed, self.deck.focused());
    }
    pub(super) fn show_settings(&mut self) -> Result<(), &'static str> {
        if self.active.is_none() && self.issue.is_none() {
            return Err("not_ready");
        }
        self.place(self.deck, Panel::Settings, true, None)
            .map_err(|_| "show_settings_failed")?;
        Ok(())
    }
    pub(super) fn show_mail(&mut self) -> Result<(), &'static str> {
        if self.active.is_none() && self.issue.is_none() {
            return Err("not_ready");
        }
        if mail_entry_mode() == "gmail-primary" {
            return self.open_gmail();
        }
        self.place(self.deck, Panel::Mail, true, None)
            .map_err(|_| "show_mail_failed")?;
        Ok(())
    }
    pub(super) fn show_rail(&mut self) -> Result<(), &'static str> {
        self.place(self.deck, Panel::Rail, true, None)
            .map_err(|_| "show_rail_failed")?;
        Ok(())
    }
    fn remember(&mut self, next: Deck) {
        self.recovery_generation = self.recovery_generation.wrapping_add(1);
        let site = next.focused();
        let now = Instant::now();
        // Time spent behind settings or in a collapsed split pane is protected.
        // Begin the release grace period when a pane actually leaves the deck.
        for previous in self.deck.sites().filter(|s| !next.contains(*s)) {
            if let Some(tab) = &mut self.tabs[previous as usize] {
                tab.hidden_since = Some(now);
                tab.defer_until = None;
            }
        }
        if (self.deck.split || next.split) && next != self.deck {
            self.selection.changed(site, now);
        } else {
            self.selection.select(site, now);
        }
        self.deck = next;
        self.active = Some(site);
    }
    pub(super) fn ensure(&mut self, site: Site) -> Result<(), Phase> {
        if self.tab(site).is_none() {
            let tab = self.create(site, &self.index.current().clone())?;
            self.tabs[site as usize] = Some(tab);
        }
        Ok(())
    }
    pub(super) fn select(&mut self, Choice { site, retry }: Choice) -> Result<(), Phase> {
        let mut next = self.deck;
        if !retry || !next.contains(site) {
            next.pick(site);
        }
        self.issue = None;
        if retry {
            if let Some(old) = self.tab(site) {
                old.view.close().map_err(|_| Phase::Display)?;
            }
            self.tabs[site as usize] = None;
            if self.active == Some(site) {
                self.active = None;
            }
        }
        if self.tab(site).is_none() {
            self.issue = Some((site, Phase::Creating));
            // Cold controller creation can block the UI pump past the previous fade.
            let _ = self.host.run_on_main_thread(transition::cancel);
            self.publish();
            self.ensure(site)?;
            self.issue = None;
        }
        if self.control.superseded(site) {
            return Ok(());
        }
        if self.place(next, Panel::Rail, true, Some(site))? {
            self.remember(next);
            if self.deck.split {
                let generation = self.recovery_generation;
                let workspace = self.index.active.clone();
                for peer in self.deck.sites().filter(|s| *s != site) {
                    if self.tab(peer).is_none() {
                        self.control
                            .send(Event::RestorePeer(workspace.clone(), peer, generation))
                            .map_err(|_| Phase::Display)?;
                    }
                }
            }
        }
        Ok(())
    }
    pub(super) fn deck_action(&mut self, action: Command) -> Result<(), &'static str> {
        self.recovery_generation = self.recovery_generation.wrapping_add(1);
        let mut next = self.deck;
        match action {
            Command::Back | Command::Forward | Command::Reload | Command::Home => {
                let site = self.active.ok_or("not_ready")?;
                let tab = self
                    .tab(site)
                    .filter(|t| t.bounds.is_some())
                    .ok_or("not_visible")?;
                if (action == Command::Back && !tab.history.0)
                    || (action == Command::Forward && !tab.history.1)
                {
                    return Ok(());
                }
                native::navigate(&tab.view, site, action).map_err(|_| "navigation_failed")?;
                if self.host.is_focused().unwrap_or(false) {
                    let _ = tab.view.set_focus();
                }
                return Ok(());
            }
            Command::Retry { site } if next.contains(site) => {
                return self.control.choose(site, true)
            }
            _ => next.change(action)?,
        }
        if let Command::Split { site } = action {
            if let Err(reason) = self.ensure(site) {
                self.issue = Some((site, reason));
                return Err("create_failed");
            }
        }
        let focus = !matches!(action, Command::Ratio { .. });
        self.place(next, Panel::Rail, focus, None)
            .map_err(|_| "display_failed")?;
        self.issue = None;
        self.remember(next);
        Ok(())
    }
    pub(super) fn browser_action(&mut self, site: Site, signal: Signal) {
        // Showing a sibling controller can emit GotFocus while the host is hidden
        // or in the background. Only a foreground window can change keyboard focus.
        if signal == Signal::Focus
            && !self.host.hwnd().is_ok_and(|hwnd| {
                // Resize can raise GotFocus for a newly shown sibling before
                // activation settles. A hidden or minimized host cannot own input.
                // SAFETY: only inspect the application's own window.
                unsafe {
                    use windows_sys::Win32::UI::WindowsAndMessaging::{
                        GetForegroundWindow, IsIconic, IsWindowVisible,
                    };
                    IsWindowVisible(hwnd.0) != 0
                        && IsIconic(hwnd.0) == 0
                        && GetForegroundWindow() == hwnd.0
                }
            })
        {
            return;
        }
        if matches!(
            signal,
            Signal::Focus | Signal::Shortcut(_) | Signal::Command(_)
        ) && self.active != Some(site)
        {
            let mut next = self.deck;
            next.pick(site);
            self.remember(next);
        }
        match signal {
            Signal::Shortcut(target) => {
                let _ = self.control.choose(target, false);
            }
            Signal::OpenMail => {
                let _ = self.show_mail();
            }
            Signal::Command(action) => {
                let _ = self.deck_action(action);
            }
            Signal::External(url) => crate::transfers::external(&self.host, &url),
            _ => {}
        }
    }

    pub(super) fn switch_to(&mut self, next: Index) -> Result<(), &'static str> {
        self.recovery_generation = self.recovery_generation.wrapping_add(1);
        let panel = self.panel;
        let old = self.deck;
        let target = Deck::restore(next.current());
        self.close_embedded_webmail();
        self.place(old, Panel::Settings, false, None)
            .map_err(|_| "hide_failed")?;
        let previous = std::mem::take(&mut self.tabs);
        let result = (|| {
            for site in target.sites() {
                let tab = self.create(site, next.current()).map_err(|e| {
                    if e == Phase::Storage {
                        "storage"
                    } else {
                        "create_failed"
                    }
                })?;
                self.tabs[site as usize] = Some(tab);
            }
            if self.control.closed() {
                return Err("closing");
            }
            self.place(target, panel, true, None)
                .map_err(|_| "display_failed")?;
            next.save(&self.root).map_err(|_| "save_failed")
        })();
        if let Err(reason) = result {
            close_all(std::mem::replace(&mut self.tabs, previous));
            self.place(old, panel, true, None)
                .map_err(|_| "restore_failed")?;
            return Err(reason);
        }
        self.index = next;
        self.deck = target;
        self.active = Some(target.focused());
        self.issue = None;
        self.selection = LastSite::default();
        close_all(previous);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn successful_resize_clears_only_the_display_issue() {
        let display = Some((Site::X, Phase::Display));
        assert_eq!(next_resize_issue(display, true, Site::X), None);
        assert_eq!(
            next_resize_issue(display, false, Site::Whatsapp),
            Some((Site::Whatsapp, Phase::Display))
        );
        assert_eq!(
            next_resize_issue(Some((Site::X, Phase::Storage)), true, Site::X),
            Some((Site::X, Phase::Storage))
        );
        assert_eq!(next_resize_issue(None, true, Site::X), None);
    }
}
