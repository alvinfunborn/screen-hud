use super::*;

type Change = (u64, u64, Result<Plugin, String>);

#[derive(Default)]
pub(super) struct Watch {
    pub ids: HashSet<u64>,
    pending: Option<mpsc::Receiver<Vec<Change>>>,
    next: u64,
}

impl Host {
    pub(super) fn watch_instance(&mut self, id: u64, enabled: bool) -> Result<()> {
        if enabled {
            let s = self
                .sessions
                .get(&id)
                .ok_or_else(|| anyhow::anyhow!("Start the instance first"))?;
            ensure!(
                self.desktop.developer
                    && s.plugin.digest.is_none()
                    && s.plugin.spec.api == 1
                    && self.approved.contains(&id),
                "Hot reload requires an approved local API 1 plugin"
            );
            self.watch.ids.insert(id);
        } else {
            self.watch.ids.remove(&id);
        }
        self.revision += 1;
        Ok(())
    }

    pub(super) fn reload_tick(&mut self, now: u64) {
        if let Some(rx) = self.watch.pending.take() {
            match rx.try_recv() {
                Ok(changes) => self.apply_changes(changes, now),
                Err(TryRecvError::Empty) => {
                    self.watch.pending = Some(rx);
                    return;
                }
                Err(TryRecvError::Disconnected) => {}
            }
        }
        if self.watch.ids.is_empty() || now < self.watch.next {
            return;
        }
        self.watch.next = now + 900;
        let work: Vec<_> = self
            .watch
            .ids
            .iter()
            .filter_map(|&id| {
                let s = self.sessions.get(&id)?;
                Some((id, s.id, s.plugin.clone()))
            })
            .collect();
        if work.is_empty() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.watch.pending = Some(rx);
        // Disk access stays off the frame scheduler. Results are scoped to the
        // original session so a late write cannot restart a stopped instance.
        thread::spawn(move || {
            let changes = work
                .into_iter()
                .filter_map(|(id, generation, original)| {
                    if matches!(original.unchanged(), Ok(true)) {
                        return None;
                    }
                    let next = Plugin::read(&original.path).map_err(|e| e.to_string());
                    Some((id, generation, next))
                })
                .collect();
            let _ = tx.send(changes);
        });
    }
    fn apply_changes(&mut self, changes: Vec<Change>, now: u64) {
        for (id, session, change) in changes {
            let Some(s) = self.sessions.get(&id) else {
                continue;
            };
            if s.id != session || !self.watch.ids.contains(&id) || !self.approved.contains(&id) {
                continue;
            }
            let hidden = s.hidden;
            let Ok(next) = change else {
                self.fail(id, "Plugin unreadable. Check files and rescan.");
                continue;
            };
            if next.path != s.plugin.path
                || next.spec != s.plugin.spec
                || next.name != s.plugin.name
            {
                self.fail(id, "Manifest changed. Rescan and review before restarting.");
                continue;
            }
            self.retire(id, "stopped", None, false);
            // Other instances did not consent to live code changes. Leave their
            // running workers alone, but never auto-resume them on the new code.
            let siblings: Vec<_> = self
                .lib
                .current()
                .iter()
                .filter(|c| c.id != id && c.plugin == next.name && !self.watch.ids.contains(&c.id))
                .map(|c| c.id)
                .collect();
            for other in siblings {
                self.approved.remove(&other);
                self.parked.remove(&other);
                if self.armed.contains(&other) {
                    self.retire(
                        other,
                        "paused",
                        Some("Plugin changed. Review before restarting."),
                        false,
                    );
                }
            }
            self.plugins.insert(next.name.clone(), next);
            match self.start(id, now) {
                Ok(()) => {
                    self.watch.ids.insert(id);
                    if let Some(s) = self.sessions.get_mut(&id) {
                        s.hidden = hidden
                    } else if hidden {
                        self.waiting_hidden.insert(id);
                    }
                }
                Err(e) => self.fail(id, &e.to_string()),
            }
        }
    }
}
