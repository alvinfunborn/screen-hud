use super::*;

impl Host {
    pub(super) fn apply_scan(&mut self, catalog: ScanResult) {
        if self.follow.is_some() {
            self.stop_all();
        }
        // A rescan for a new plugin should not disable unrelated live developer
        // sessions. Never transfer authorization to another entry or source.
        let retained: HashSet<_> = self
            .sessions
            .iter()
            .filter_map(|(&id, s)| {
                let p = catalog.0.get(&s.plugin.name)?;
                (self.watch.ids.contains(&id)
                    && self.approved.contains(&id)
                    && !self.armed.contains(&id)
                    && s.plugin.same_local_source(p))
                .then_some(id)
            })
            .collect();
        self.watch = Default::default();
        self.watch.ids = retained;
        (self.plugins, self.issues) = catalog;
        for id in self.armed.clone() {
            self.retire(id, "paused", Some("Review after scan"), false);
        }
        self.approved.retain(|id| self.watch.ids.contains(id));
        self.parked.clear();
        self.revision += 1;
    }
    pub(super) fn snapshot(&self, now: u64, agent: bool) -> Value {
        self.snapshot_for(now, agent, None)
    }
    fn snapshot_for(&self, now: u64, agent: bool, known: Option<u64>) -> Value {
        let mut states = self.status.clone();
        for (&id, s) in &self.sessions {
            states.insert(id, s.status());
        }
        let mut result = json!({"revision":self.revision,"now":now,
            "hiddenAll":self.hidden_all,"states":states,"counts":self.counts,"approved":self.approved,"bridge":self.bridge.is_some()});
        result["telemetry"] = json!(self.telemetry);
        if !agent {
            result["rendering"] = json!(self
                .surfaces
                .iter()
                .map(|(key, s)| (key, json!({"submitted":s.submitted,"reused":s.reused})))
                .collect::<BTreeMap<_, _>>());
            result["recentExclusive"] = json!(now < self.fullscreen_hint_until);
        }
        if !agent && known == Some(self.revision) {
            result["partial"] = json!(true);
            return result;
        }
        result["events"] = json!(self.events);
        result["displays"] = json!(self.displays);
        result["dropped"] = json!(self.dropped);
        if agent {
            result["instances"] = json!(self
                .lib
                .current()
                .iter()
                .map(|c| json!({"id":c.id,"name":c.name,"plugin":c.plugin,"trigger":c.trigger}))
                .collect::<Vec<_>>());
        } else {
            let setup: HashSet<_> = self
                .plugins
                .values()
                .filter(|p| plugin::runtime::needs_setup(p))
                .map(|p| p.name.as_str())
                .collect();
            result["needsSetup"] = json!(setup);
            let blocked: BTreeMap<_, _> = self
                .lib
                .current()
                .iter()
                .filter_map(|c| {
                    let reason = match self.plugins.get(&c.plugin) {
                        None => format!("Missing plugin · {}", c.plugin),
                        Some(p) if self.revoked(p) => {
                            "Release revoked. Update or uninstall.".into()
                        }
                        Some(p) if setup.contains(p.name.as_str()) => {
                            "Prepare managed Python in Settings".into()
                        }
                        Some(p) => c.validate(&p.spec, &self.displays).err()?.to_string(),
                    };
                    Some((c.id, reason))
                })
                .collect();
            result["watching"] = json!(self.watch.ids);
            result["following"] = json!(self.follow.is_some());
            if self.desktop.developer {
                result["developerFolder"] = json!(plugin::primary_directory());
            }
            result["desktop"] = json!(self.desktop);
            result["lastSync"] = json!(std::fs::metadata(
                self.file.with_file_name("registry-checked")
            )
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs()));
            result["policyInvalid"] = json!(self.policy_invalid);
            result["revoked"] = json!(self.policy.revoked);
            result["blocked"] = json!(blocked);
            result["recovery"] = json!(self.recovery);
            result["issues"] = json!(self.issues);
            result["library"] = json!(self.lib);
            result["plugins"] = json!(self.plugins.values().collect::<Vec<_>>());
            result["defaultScale"] = json!(
                crate::config::get_config()
                    .and_then(|c| c.monitoring)
                    .and_then(|c| c.capture_scale)
                    .unwrap_or(1.)
                    .clamp(0.1, 1.)
                    * 100.
            );
        }
        result
    }
    fn commit(&mut self, lib: Library) -> Result<()> {
        lib.save(&self.file)?;
        self.lib = lib;
        self.recovery = None;
        self.revision += 1;
        Ok(())
    }
    fn select(&mut self, lib: Library) -> Result<()> {
        self.commit(lib)?;
        self.hidden_all = false;
        self.clear_scene();
        Ok(())
    }
    pub(super) fn clear_scene(&mut self) {
        self.anchor = None;
        self.watch = Default::default();
        self.armed.clear();
        self.waiting_hidden.clear();
        self.sessions.clear();
        self.status.clear();
        self.parked.clear();
        self.surfaces.clear();
        self.captures.clear();
        self.events.clear();
        self.approved.clear();
        self.note = None;
    }
    pub(super) fn command(&mut self, v: Value, now: u64, agent: bool) -> Result<Value> {
        let op = v["op"].as_str().unwrap_or("");
        let id = v["id"].as_u64().unwrap_or(0);
        if agent {
            ensure!(
                self.bridge.is_some()
                    && matches!(
                        op,
                        "snapshot"
                            | "start"
                            | "pause"
                            | "stop"
                            | "trigger"
                            | "visibility"
                            | "annotate"
                    ),
                "Action unavailable"
            );
            if op != "snapshot" && op != "annotate" {
                ensure!(self.approved.contains(&id), "Instance not approved");
            }
        }
        if self.follow.is_some() {
            ensure!(
                matches!(
                    op,
                    "snapshot"
                        | "stop_all"
                        | "stop"
                        | "trigger"
                        | "visibility"
                        | "ready"
                        | "page_status"
                        | "toggle_layers"
                        | "applications"
                        | "catalog"
                        | "preview"
                        | "inspect"
                        | "policy"
                        | "runtime_done"
                        | "desktop"
                ),
                "Stop automatic scene switching before making changes"
            );
        }
        match op {
            "follow" => {
                ensure!(
                    v["approve"] == true && v["revision"] == self.revision,
                    "Review the current scenes first"
                );
                self.enable_routes(now)?;
            }
            "watch" => self.watch_instance(id, v["enabled"] == true)?,
            "applications" => return Ok(json!(focus::apps())),
            "runtime_done" => {
                self.preparing = false;
                self.revision += 1;
                return Ok(Value::Null);
            }
            "references" => {
                let p = self
                    .plugins
                    .get(v["plugin"].as_str().unwrap_or(""))
                    .ok_or_else(|| anyhow::anyhow!("Unknown plugin"))?;
                ensure!(
                    plugin::assets::allows_images(p) && p.digest.as_deref() == v["digest"].as_str(),
                    "Review plugin version"
                );
                if let Some(images) = v.get("images") {
                    ensure!(
                        !self.preparing
                            && !self.revoked(p)
                            && !self.sessions.values().any(|s| s.plugin.name == p.name)
                            && !self
                                .lib
                                .current()
                                .iter()
                                .any(|c| c.plugin == p.name && self.armed.contains(&c.id)),
                        "Stop this plugin before changing reference images"
                    );
                    plugin::assets::replace(p, serde_json::from_value(images.clone())?)?;
                    self.parked.clear();
                    self.revision += 1;
                }
                return Ok(json!(plugin::assets::references(p)?.len()));
            }
            "runtime_check" => {
                ensure!(
                    !self.preparing
                        && !self
                            .sessions
                            .values()
                            .any(|s| s.plugin.digest.is_some() && s.worker.is_some()),
                    "Stop packaged Python workers before runtime changes"
                );
                if v["action"] == "prepare" {
                    let p = self
                        .plugins
                        .get(v["plugin"].as_str().unwrap_or(""))
                        .ok_or_else(|| anyhow::anyhow!("Unknown plugin"))?;
                    ensure!(
                        !self.revoked(p)
                            && p.digest.is_some()
                            && p.digest.as_deref() == v["digest"].as_str(),
                        "Package changed or revoked"
                    );
                }
                self.parked.clear();
                self.preparing = true;
                return Ok(Value::Null);
            }
            "begin_anchor" => {
                let c = self.lib.get(id)?;
                ensure!(
                    self.anchor.is_none()
                        && c.target.is_some()
                        && c.target.as_deref() == v["key"].as_str(),
                    "Check display binding"
                );
                self.anchor = Some((v["token"].as_str().unwrap_or("").to_owned(), id, c.x, c.y));
                return Ok(Value::Null);
            }
            "anchor" | "end_anchor" => {
                let token = v["token"].as_str().unwrap_or("");
                ensure!(
                    self.anchor
                        .as_ref()
                        .is_some_and(|a| a.0 == token && a.1 == id),
                    "Position editor closed"
                );
                if op == "end_anchor" {
                    self.anchor = None
                } else {
                    let x = v["x"].as_u64().unwrap_or(101);
                    let y = v["y"].as_u64().unwrap_or(101);
                    ensure!(x <= 100 && y <= 100, "Invalid anchor");
                    self.anchor = Some((token.into(), id, x as u32, y as u32));
                }
                self.dirty();
                return Ok(Value::Null);
            }
            "toggle_layers" => {
                self.hidden_all = !self.hidden_all;
                self.dirty();
                self.revision += 1;
            }
            "next_scene" => {
                if self.lib.scenes.len() > 1 {
                    let mut lib = self.lib.clone();
                    lib.active = (lib.active + 1) % lib.scenes.len();
                    self.select(lib)?;
                }
            }
            "policy" => {
                let policy = plugin::registry::policy(v["index"].as_str().unwrap_or(""))?;
                if !self.policy_invalid
                    && self.policy.sequence == policy.sequence
                    && self.policy.revoked == policy.revoked
                {
                    std::fs::write(self.file.with_file_name("registry-checked"), b"")?;
                    self.revision += 1;
                    return Ok(Value::Null);
                }
                ensure!(
                    policy.sequence > self.policy.sequence
                        && self.policy.revoked.is_subset(&policy.revoked),
                    "Outdated registry or missing revocation"
                );
                let file = self.file.with_file_name("registry-policy.json");
                let tmp = file.with_extension("tmp");
                std::fs::write(&tmp, serde_json::to_vec(&json!({"index":v["index"]}))?)?;
                std::fs::rename(tmp, file)?;
                // New catalog entries alone do not invalidate scene consent.
                if self.follow.is_some()
                    && self
                        .lib
                        .scenes
                        .iter()
                        .filter(|scene| scene.application.is_some())
                        .flat_map(|scene| &scene.instances)
                        .filter_map(|c| self.plugins.get(&c.plugin)?.digest.as_ref())
                        .any(|digest| policy.revoked.contains(digest))
                {
                    self.stop_all();
                }
                self.policy = policy;
                let _ = std::fs::write(self.file.with_file_name("registry-checked"), b"");
                self.policy_invalid = false;
                let ids: Vec<_> = self
                    .lib
                    .current()
                    .iter()
                    .filter(|c| {
                        self.plugins.get(&c.plugin).is_some_and(|p| self.revoked(p))
                            || self
                                .sessions
                                .get(&c.id)
                                .is_some_and(|s| self.revoked(&s.plugin))
                    })
                    .map(|c| c.id)
                    .collect();
                for id in ids {
                    self.fail(id, "Release revoked. Update or uninstall.");
                }
                self.revision += 1;
                return Ok(Value::Null);
            }
            "page_status" => {
                let key = self
                    .surfaces
                    .iter()
                    .find(|(_, surface)| {
                        v["label"] == surface.label && surface.known.contains_key(&id)
                    })
                    .map(|(key, _)| key);
                if let Some(s) = self.sessions.values_mut().find(|s| {
                    key.is_some() && s.target.as_ref() == key && s.id == id && s.html.is_some()
                }) {
                    if s.page_state != Some("error") {
                        s.page_state = match v["state"].as_str() {
                            Some("frame") => Some("frame"),
                            Some("error") => Some("error"),
                            Some("timeout") => Some("timeout"),
                            _ => bail!("Invalid page state"),
                        };
                    }
                }
                return Ok(Value::Null);
            }
            "ready" => {
                let Some(surface) = self.surfaces.values_mut().find(|s| v["label"] == s.label)
                else {
                    bail!("Expired surface")
                };
                surface.ready = true;
                surface.dirty = true;
                surface.known.clear();
                return Ok(Value::Null);
            }
            "snapshot" => return Ok(self.snapshot_for(now, agent, v["known"].as_u64())),
            "catalog" => {
                let dir = self.file.with_file_name("packages");
                let entries = plugin::packages::catalog()?
                    .into_iter()
                    .map(|p| p.inspect(&dir))
                    .collect::<Result<Vec<_>>>()?;
                let mut catalog = Vec::new();
                for p in entries {
                    if self.revoked(&p) {
                        continue;
                    }

                    let mut item = json!(p);
                    item["preview"] = json!(p.page()?);
                    catalog.push(item);
                }
                return Ok(json!(catalog));
            }
            "preview" => {
                let p = self
                    .plugins
                    .get(v["plugin"].as_str().unwrap_or(""))
                    .ok_or_else(|| anyhow::anyhow!("Missing plugin"))?;
                ensure!(
                    !self.revoked(p) && p.spec.runtime == "html" && p.unchanged()?,
                    "Preview unavailable. Refresh the plugins."
                );
                return Ok(json!(p.page()?));
            }
            "inspect" | "install" | "uninstall" | "rollback" => {
                let dir = self.file.with_file_name("packages");
                ensure!(
                    !self.policy_invalid || op == "uninstall",
                    "Reconnect to the official registry to repair the local policy"
                );
                ensure!(!self.preparing, "Wait for runtime setup");
                let pkg = if matches!(op, "inspect" | "install") {
                    if let Some(raw) = v["package"].as_str() {
                        Some(plugin::packages::Package::parse(raw)?)
                    } else {
                        let selected = v["bundled"].as_str().unwrap_or("");
                        Some(
                            plugin::packages::catalog()?
                                .into_iter()
                                .find(|pkg| pkg.inspect(&dir).is_ok_and(|p| p.name == selected))
                                .ok_or_else(|| anyhow::anyhow!("Unknown catalog entry"))?,
                        )
                    }
                } else {
                    None
                };
                if op == "inspect" {
                    let p = pkg.unwrap().inspect(&dir)?;
                    ensure!(!self.revoked(&p), "Release revoked");
                    return Ok(json!(p));
                }
                let name = v["plugin"].as_str().unwrap_or("");
                let current = self.plugins.get(name);
                ensure!(
                    !current.is_some_and(|p| p.digest.is_none()),
                    "A local plugin already uses this ID"
                );
                ensure!(
                    current.and_then(|p| p.digest.as_deref()) == v["expected"].as_str(),
                    "Installation changed. Refresh the library."
                );
                if let Some(candidate) = &pkg {
                    let p = candidate.inspect(&dir)?;
                    ensure!(
                        v["digest"] == p.digest.as_deref().unwrap(),
                        "Review this package before installing"
                    );
                    if p.spec.runtime != "html" {
                        ensure!(v["trustPython"] == true, "Confirm Python access first");
                    }
                }
                let ids: Vec<_> = self
                    .lib
                    .current()
                    .iter()
                    .filter(|i| i.plugin == name)
                    .map(|i| i.id)
                    .collect();
                ensure!(
                    !ids.iter().any(|id| self.armed.contains(id)
                        || self.sessions.contains_key(id)
                        || self.status.get(id).is_some_and(|s| s["state"] == "paused")),
                    "Stop this plugin's instances first."
                );
                let next = plugin::packages::change(
                    &dir,
                    name,
                    op,
                    pkg,
                    v["expected"].as_str(),
                    &self.policy.revoked,
                )?;
                for id in ids {
                    self.approved.remove(&id);
                    self.parked.remove(&id);
                    self.status.remove(&id);
                }
                if let Some(p) = next {
                    self.plugins.insert(name.to_string(), p);
                } else {
                    self.plugins.remove(name);
                }
                self.revision += 1;
            }
            "desktop" => {
                let next: Desktop = serde_json::from_value(v["desktop"].clone())?;
                ensure!(
                    matches!(next.budget.as_str(), "eco" | "balanced" | "fast"),
                    "Invalid performance mode"
                );
                let path = self.file.with_file_name("desktop.json");
                let tmp = path.with_extension("tmp");
                std::fs::write(&tmp, serde_json::to_vec(&next)?)?;
                let change_capture = next.exclude != self.desktop.exclude
                    && next.developer == self.desktop.developer;
                if change_capture {
                    // Keep live layers and the bridge intact. Never leave mixed protection
                    // across monitors if Windows refuses one of the changes.
                    if let Err(e) = self
                        .surfaces
                        .values()
                        .try_for_each(|s| s.set_excluded(next.exclude))
                    {
                        self.stop_all();
                        return Err(e);
                    }
                }
                if let Err(e) = std::fs::rename(tmp, path) {
                    if change_capture
                        && self
                            .surfaces
                            .values()
                            .any(|s| s.set_excluded(self.desktop.exclude).is_err())
                    {
                        self.stop_all();
                    }
                    return Err(e.into());
                }
                if next.developer != self.desktop.developer {
                    self.stop_all();
                    (self.plugins, self.issues) =
                        plugin::scan(&self.file.with_file_name("packages"), next.developer);
                }
                self.desktop = next;
                self.revision += 1;
            }
            "quarantine" => {
                let id = v["plugin"].as_str().unwrap_or("");
                ensure!(
                    !self.sessions.values().any(|s| s.plugin.name == id),
                    "Stop the plugin before repair"
                );
                let dir = self.file.with_file_name("packages");
                plugin::packages::quarantine(&dir, id)?;
                return self.command(json!({"op":"scan"}), now, false);
            }
            "scan" => {
                self.apply_scan(plugin::scan(
                    &self.file.with_file_name("packages"),
                    self.desktop.developer,
                ));
            }
            "save" => {
                let mut c: Instance = serde_json::from_value(v["config"].clone())?;
                let p = self
                    .plugins
                    .get(&c.plugin)
                    .ok_or_else(|| anyhow::anyhow!("Unknown plugin"))?;
                c.validate(&p.spec, &self.displays)?;
                let mut lib = self.lib.clone();
                if c.id == 0 {
                    ensure!(lib.next < 9_007_199_254_740_991, "Instance limit reached");
                    c.id = lib.next;
                    lib.next += 1;
                    lib.edit().push(c.clone());
                } else {
                    ensure!(
                        lib.get(c.id)?.plugin == c.plugin,
                        "Cannot replace an instance with another plugin"
                    );
                    *lib.edit()
                        .iter_mut()
                        .find(|entry| entry.id == c.id)
                        .unwrap() = c.clone();
                }
                let apply = v["start"] == true
                    && p.spec.runtime == "html"
                    && self.sessions.get(&c.id).is_some_and(|s| {
                        s.plugin.name == c.plugin
                            && s.plugin.spec == p.spec
                            && s.plugin.digest == p.digest
                            && c.application.is_none()
                            && !self.armed.contains(&c.id)
                            && s.target == c.target
                            && s.html == p.page().ok()
                    });
                self.commit(lib)?;
                if apply {
                    let session = self.sessions.get_mut(&c.id).unwrap();
                    session.serial += 1;
                    session.dirty = true;
                    return Ok(self.snapshot(now, agent));
                }
                self.retire(c.id, "stopped", None, false);
                self.approved.remove(&c.id);
                if v["start"] == true {
                    self.approved.insert(c.id);
                    if let Err(e) = self.start(c.id, now) {
                        self.fail(c.id, &e.to_string())
                    }
                }
            }
            "remove" => {
                self.lib.get(id)?;
                let mut lib = self.lib.clone();
                lib.edit().retain(|c| c.id != id);
                self.commit(lib)?;
                self.retire(id, "stopped", None, false);
                self.approved.remove(&id);
                self.status.remove(&id);
            }
            "move" => {
                let mut lib = self.lib.clone();
                let pos = lib
                    .edit()
                    .iter()
                    .position(|c| c.id == id)
                    .ok_or_else(|| anyhow::anyhow!("Unknown instance"))?;
                let index = v["index"].as_u64().unwrap_or(pos as u64) as usize;
                ensure!(index < lib.current().len(), "Invalid layer order");
                let mut c = lib.edit().remove(pos);
                if let (Some(x), Some(y)) = (v["x"].as_u64(), v["y"].as_u64()) {
                    ensure!(x <= 100 && y <= 100, "Invalid location");
                    c.x = x as u32;
                    c.y = y as u32;
                }
                if let Some(value) = v.get("zoom") {
                    let zoom = value.as_u64().unwrap_or_default();
                    ensure!((25..=300).contains(&zoom), "Invalid layer zoom");
                    c.zoom = zoom as u32;
                }
                lib.edit().insert(index, c);
                self.commit(lib)?;
                self.dirty();
            }
            "scene" => {
                let mut lib = self.lib.clone();
                let name = v["name"].as_str().unwrap_or("").trim().to_string();
                match v["action"].as_str() {
                    Some("bind") => {
                        let app: Option<String> = serde_json::from_value(v["application"].clone())?;
                        if let Some(path) = &app {
                            ensure!(focus::apps().contains(path), "Choose a running application");
                            ensure!(
                                !lib.scenes.iter().enumerate().any(|(i, s)| i != lib.active
                                    && s.application
                                        .as_ref()
                                        .is_some_and(|p| p.eq_ignore_ascii_case(path))),
                                "Application already belongs to another scene"
                            );
                        }
                        lib.scenes[lib.active].application = app;
                        self.commit(lib)?;
                        return Ok(self.snapshot(now, agent));
                    }
                    Some("select") => {
                        let index = v["index"]
                            .as_u64()
                            .ok_or_else(|| anyhow::anyhow!("Missing index"))?
                            as usize;
                        ensure!(index < lib.scenes.len(), "Unknown scene");
                        lib.active = index;
                    }
                    Some("delete") => {
                        ensure!(lib.scenes.len() > 1, "Keep at least one scene");
                        lib.scenes.remove(lib.active);
                        lib.active = 0;
                    }
                    Some("create" | "rename") => {
                        ensure!(
                            !name.is_empty()
                                && name.chars().count() <= 48
                                && !lib.scenes.iter().any(|s| s.name == name),
                            "Enter a unique scene name"
                        );
                        if v["action"] == "rename" {
                            lib.scenes[lib.active].name = name;
                            self.commit(lib)?;
                            return Ok(self.snapshot(now, agent));
                        }
                        lib.active = lib.scenes.len();
                        lib.scenes.push(model::Scene {
                            application: None,
                            name,
                            instances: vec![],
                        });
                    }
                    _ => bail!("Unknown scene operation"),
                }
                self.select(lib)?;
            }
            "start" | "pause" | "stop" | "trigger" | "visibility" => {
                self.lib.get(id)?;
                match op {
                    "start" => {
                        if !agent && v["approve"] == true {
                            self.approved.insert(id);
                        }
                        if let Err(e) = self.start(id, now) {
                            self.fail(id, &e.to_string());
                            return Err(e);
                        }
                    }
                    "pause" => {
                        ensure!(
                            self.sessions.contains_key(&id) || self.armed.contains(&id),
                            "Not running"
                        );
                        self.retire(id, "paused", None, true)
                    }
                    "stop" => {
                        self.disable_route_instance(id);
                        self.retire(id, "stopped", None, false);
                        self.approved.remove(&id);
                    }
                    "trigger" => self
                        .sessions
                        .get_mut(&id)
                        .ok_or_else(|| anyhow::anyhow!("Not running"))?
                        .trigger(now)?,
                    _ => {
                        let s = self
                            .sessions
                            .get_mut(&id)
                            .ok_or_else(|| anyhow::anyhow!("Not running"))?;
                        s.hidden = v["hidden"]
                            .as_bool()
                            .ok_or_else(|| anyhow::anyhow!("Specify visibility"))?;
                        s.dirty = true;
                    }
                }
                self.revision += 1;
            }
            "stop_all" => self.stop_all(),
            "start_all" => {
                ensure!(v["approve"] == true, "Review scene first");
                let selected: Option<HashSet<u64>> = serde_json::from_value(v["ids"].clone())?;
                for c in self.lib.current().to_vec() {
                    if selected.as_ref().is_some_and(|ids| !ids.contains(&c.id))
                        || self.sessions.contains_key(&c.id)
                    {
                        continue;
                    }
                    self.approved.insert(c.id);
                    if let Err(e) = self.start(c.id, now) {
                        self.fail(c.id, &e.to_string())
                    }
                }
            }
            "bridge" => {
                self.bridge = None;
                self.note = None;
                self.dirty();
                if v["enabled"] == true {
                    self.bridge = Some(Bridge::open(&self.file.with_file_name("bridge"))?)
                }
                self.revision += 1;
            }
            "annotate" => {
                ensure!(agent, "Use local bridge");
                let target = v["target"].as_str().unwrap_or("");
                let text = v["text"].as_str().unwrap_or("");
                ensure!(!text.is_empty() && text.len() <= 1024, "Invalid annotation");
                self.surface(target)?;
                let percent = |k: &str| v[k].as_u64().unwrap_or(50).min(100);
                self.note = Some((
                    target.into(),
                    now + v["ttl_ms"].as_u64().unwrap_or(5000).clamp(100, 60000),
                    json!({"id":0,"serial":now,"x":percent("x"),"y":percent("y"),"rect":[0,0,100,100],"items":[{"kind":"text","text":text}]}),
                ));
                self.dirty();
            }
            _ => bail!("Unknown host operation"),
        }
        Ok(self.snapshot(now, agent))
    }
}
