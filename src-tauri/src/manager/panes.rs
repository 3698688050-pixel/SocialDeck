use super::*;
use crate::deck::Action as Command;

struct Move {
    view: View,
    before: Option<Frame>,
    after: Option<Frame>,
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
    let mut failed = false;
    for m in changes.iter().filter(|m| frame(m).is_none()) {
        if m.view.hide().is_err() || native::visible_now(&m.view) != Ok(false) {
            failed = true;
        }
    }
    if failed && !rollback {
        return Err(Phase::Display);
    }
    for m in changes {
        if let Some(rect) = frame(m) {
            if m.view.set_bounds(rect.rect()).is_err() {
                failed = true;
                continue;
            }
            if (rollback || m.before.is_none()) && m.view.show().is_err() {
                failed = true;
            }
            if native::visible_now(&m.view) != Ok(true) {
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

fn close_all(tabs: [Option<Tab>; 4]) {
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
        let mut frames = [None; 4];
        for site in Site::ALL {
            let i = site as usize;
            if let Some(tab) = self.tabs[i].as_mut() {
                let after = layout
                    .filter(|_| panel == Panel::Rail)
                    .and_then(|l| l.frame(deck, site));
                if after.is_some() {
                    tab.foreground();
                }
                frames[i] = after;
                if after != tab.bounds {
                    changes.push(Move {
                        view: tab.view.clone(),
                        before: tab.bounds,
                        after,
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
        if let Some(webmail) = self.embedded_webmail.as_ref() {
            if embedded_after != webmail.bounds {
                changes.push(Move {
                    view: webmail.view.clone(),
                    before: webmail.bounds,
                    after: embedded_after,
                });
            }
        }
        let host = self.host.clone();
        let shell = self.shell.clone();
        let control = self.control.clone();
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
                    let _ = tx.send(Ok(false));
                    return;
                }
                let result = position(&changes, false);
                if result.is_err() || stale() {
                    let _ = position(&changes, true);
                    let _ = tx.send(result.map(|_| false));
                    return;
                }
                if focus && layout.is_some() && host.is_focused().unwrap_or(false) {
                    if let Some(view) = focus_view {
                        let _ = view.set_focus();
                    }
                }
                let _ = tx.send(Ok(true));
            })
            .map_err(|_| Phase::Display)?;
        let outcome = rx.recv().map_err(|_| Phase::Display)?;
        let committed = match outcome {
            Ok(value) => value,
            Err(err) => {
                self.sync_visibility_timers(Instant::now());
                return Err(err);
            }
        };
        if !committed {
            self.sync_visibility_timers(Instant::now());
            return Ok(false);
        }
        for (tab, frame) in self.tabs.iter_mut().zip(frames) {
            if let Some(t) = tab {
                t.bounds = frame;
            }
        }
        if let Some(webmail) = self.embedded_webmail.as_mut() {
            webmail.bounds = embedded_after;
        }
        self.collapsed = layout.is_some_and(|l| l.collapsed(deck));
        self.panel = panel;
        self.sync_visibility_timers(Instant::now());
        Ok(true)
    }

    fn sync_visibility_timers(&mut self, now: Instant) {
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
    fn ensure(&mut self, site: Site) -> Result<(), Phase> {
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
            self.publish();
            self.ensure(site)?;
            self.issue = None;
        }
        if self.control.superseded(site) {
            return Ok(());
        }
        // Restore the peer on startup. Its failure must not discard the usable side.
        if next.split {
            for peer in next.sites().filter(|s| *s != site) {
                if let Err(reason) = self.ensure(peer) {
                    self.issue = Some((peer, reason));
                }
            }
        }
        if self.place(next, Panel::Rail, true, Some(site))? {
            self.remember(next);
        }
        Ok(())
    }
    pub(super) fn deck_action(&mut self, action: Command) -> Result<(), &'static str> {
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
