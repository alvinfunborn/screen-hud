use super::*;

// Only the mapping is persisted. Consent and the foreground selection never go to disk.
pub(super) struct Routes {
    pub home: usize,
    active: Option<usize>,
    disabled: HashSet<u64>,
}

impl Host {
    pub(super) fn enable_routes(&mut self, now: u64) -> Result<()> {
        ensure!(!self.preparing, "Wait for runtime setup to finish");
        let mut paths = HashSet::new();
        for scene in &self.lib.scenes {
            let Some(app) = &scene.application else {
                continue;
            };
            ensure!(
                paths.insert(app.to_ascii_lowercase())
                    && PathBuf::from(app).is_absolute()
                    && app.to_ascii_lowercase().ends_with(".exe"),
                "Check scene applications"
            );
            ensure!(!scene.instances.is_empty(), "Empty scene: {}", scene.name);
            for c in &scene.instances {
                ensure!(
                    c.application
                        .as_ref()
                        .is_none_or(|a| a.eq_ignore_ascii_case(app)),
                    "Conflicting app binding: {}",
                    c.name
                );
                let p = self
                    .plugins
                    .get(&c.plugin)
                    .ok_or_else(|| anyhow::anyhow!("Missing plugin: {}", c.plugin))?;
                c.validate(&p.spec, &self.displays)?;
                ensure!(
                    !self.revoked(p) && p.unchanged()?,
                    "Review plugin: {}",
                    c.plugin
                );
            }
        }
        ensure!(!paths.is_empty(), "Bind a scene to an application first");
        self.stop_all();
        self.clear_scene();
        self.front = None;
        self.stable_since = now;
        self.follow = Some(Routes {
            home: self.lib.active,
            active: None,
            disabled: HashSet::new(),
        });
        Ok(())
    }
    pub(super) fn route(&mut self, now: u64) {
        let Some(routes) = self.follow.as_ref() else {
            return;
        };
        let target = self.front.as_ref().and_then(|path| {
            self.lib.scenes.iter().position(|scene| {
                scene
                    .application
                    .as_ref()
                    .is_some_and(|app| app.eq_ignore_ascii_case(path))
            })
        });
        let home = routes.home;
        if routes.active == target {
            return;
        }
        // Revoke immediately on focus loss. Never start the next scene during Alt+Tab.
        if routes.active.is_some() {
            self.clear_scene();
            self.lib.active = home;
            self.follow.as_mut().unwrap().active = None;
            self.revision += 1;
        }
        let Some(index) = target else { return };
        if now < self.stable_since + 180 {
            return;
        }
        self.lib.active = index;
        self.follow.as_mut().unwrap().active = Some(index);
        self.revision += 1;
        for c in self.lib.current().to_vec() {
            if self.follow.as_ref().unwrap().disabled.contains(&c.id) {
                continue;
            }
            self.approved.insert(c.id);
            if let Err(e) = self.start(c.id, now) {
                self.fail(c.id, &e.to_string())
            }
        }
    }
    pub(super) fn disable_route_instance(&mut self, id: u64) {
        if let Some(r) = &mut self.follow {
            r.disabled.insert(id);
        }
    }
}
