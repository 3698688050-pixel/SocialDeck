use super::*;

impl Manager {
    pub(super) fn workspace(&mut self, action: Action) -> Result<State, &'static str> {
        let switching = matches!(action, Action::Switch { .. });
        if switching {
            self.control
                .pending
                .switching
                .store(true, Ordering::Release);
            if self.control.pending.choice.lock().unwrap().is_some() {
                self.control
                    .pending
                    .switching
                    .store(false, Ordering::Release);
                return Err("selection_pending");
            }
        }
        let answer = self.process_action(action);
        if switching {
            self.control
                .pending
                .switching
                .store(false, Ordering::Release);
        }
        answer
    }

    fn process_action(&mut self, action: Action) -> Result<State, &'static str> {
        if !matches!(action, Action::List) {
            self.flush_selection_on_exit();
            if self.selection.failed() {
                return Err("save_failed");
            }
        }
        let mut languages = self.host.state::<SettingsStore>().current()?.languages;
        let mut next = self.index.clone();
        let mut affected = vec![];
        let mut reload_failed = vec![];
        let mut released = vec![];
        let mut retained = vec![];
        let change = match action {
            Action::List => None,
            Action::AutoRelease { id, enabled } => {
                if id != next.active || self.panel != Panel::Settings {
                    return Err("stale_workspace");
                }
                next.find_mut(&id)?.auto_release = enabled;
                next.save(&self.root).map_err(|_| "save_failed")?;
                self.index = next.clone();
                if enabled {
                    let now = Instant::now();
                    for tab in self
                        .tabs
                        .iter_mut()
                        .flatten()
                        .filter(|t| t.bounds.is_none())
                    {
                        tab.hidden_since = Some(now);
                    }
                }
                None
            }
            Action::ReleaseBackground { id } => {
                if id != next.active || self.panel != Panel::Settings {
                    return Err("stale_workspace");
                }
                for site in Site::ALL {
                    if self.off_deck(site) {
                        if self.release_background(site) {
                            released.push(site);
                        } else {
                            retained.push(site);
                        }
                    }
                }
                None
            }
            Action::Languages {
                languages: proposal,
                apply,
            } => {
                languages = proposal;
                Some((apply, None))
            }
            Action::Override {
                id,
                site,
                value,
                apply,
            } => {
                if id != next.active {
                    return Err("stale_workspace");
                }
                next.find_mut(&id)?.overrides[site as usize] = value;
                Some((apply, Some(site)))
            }
            edit => {
                next.edit(edit)?;
                if next.active != self.index.active {
                    self.switch_to(next.clone())?;
                } else {
                    next.save(&self.root).map_err(|_| "save_failed")?;
                    for space in &next.spaces {
                        self.applied
                            .entry(space.id.clone())
                            .or_insert([self.startup_languages.header(None); Site::COUNT]);
                    }
                    self.index = next.clone();
                }
                None
            }
        };
        if let Some((apply, only)) = change {
            for site in Site::ALL {
                let i = site as usize;
                if only.is_none_or(|s| s == site)
                    && self.applied[&next.active][i]
                        != languages.header(next.current().overrides[i])
                {
                    affected.push(site);
                }
            }
            if apply != Apply::Preview {
                if only.is_some() {
                    next.save(&self.root).map_err(|_| "save_failed")?;
                    self.index = next;
                } else {
                    self.host
                        .state::<SettingsStore>()
                        .change(|p| p.languages = languages)?;
                }
                if apply == Apply::ReloadNow {
                    if only.is_none() {
                        self.startup_languages = languages;
                        if let Some(webmail) = self
                            .embedded_webmail
                            .as_ref()
                            .filter(|w| w.workspace == self.index.active)
                        {
                            *webmail.header.lock().unwrap() = languages.header(None);
                            let _ = webmail.view.reload();
                        }
                    }
                    for space in &self.index.spaces {
                        if only.is_some() && space.id != self.index.active {
                            continue;
                        }
                        let live = self.applied.get_mut(&space.id).unwrap();
                        for site in Site::ALL {
                            if only.is_some_and(|s| s != site) {
                                continue;
                            }
                            let i = site as usize;
                            let wanted = languages.header(space.overrides[i]);
                            if live[i] == wanted {
                                continue;
                            }
                            if let Some(tab) = self.tabs[i]
                                .as_mut()
                                .filter(|_| space.id == self.index.active)
                            {
                                tab.wake_for_reload();
                                *tab.header.lock().unwrap() = wanted;
                                if tab.view.reload().is_err() {
                                    *tab.header.lock().unwrap() = live[i];
                                    reload_failed.push(site);
                                    continue;
                                }
                            }
                            live[i] = wanted;
                        }
                    }
                }
            }
        }
        let languages = self.host.state::<SettingsStore>().current()?.languages;
        let pending = Site::ALL
            .into_iter()
            .filter(|site| {
                let i = *site as usize;
                self.applied[&self.index.active][i]
                    != languages.header(self.index.current().overrides[i])
            })
            .collect();
        let mut index = self.index.clone();
        if self.active.is_some() {
            self.deck.store(index.find_mut(&self.index.active)?);
        }
        Ok(State {
            index,
            languages,
            affected,
            pending,
            reload_failed,
            released,
            retained,
        })
    }

    pub(super) fn snippets(
        &mut self,
        workspace: WorkspaceId,
        action: crate::snippets::Action,
    ) -> Result<crate::snippets::State, &'static str> {
        if workspace != self.index.active {
            return Err("stale_workspace");
        }
        let space = self.index.current().clone();
        let snippets = crate::snippets::apply(&space.id.base(&self.root), action)?;
        Ok(crate::snippets::State {
            workspace: space.id,
            workspace_name: space.name,
            snippets,
        })
    }
}
