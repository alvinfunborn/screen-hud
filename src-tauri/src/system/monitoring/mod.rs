mod bridge;
mod capture;
mod control;
mod focus;
mod model;
mod reload;
mod routing;
mod session;
use crate::{
    monitor::{monitor, MonitorInfo},
    overlay::Surface,
    plugin::{self, Plugin, Worker},
};
use anyhow::{bail, ensure, Result};
use bridge::Bridge;
use capture::{Batch, Capture, Request};
use model::{Instance, Library};
use serde_json::{json, Value};
use session::Session;
use std::{
    collections::{BTreeMap, HashMap, HashSet, VecDeque},
    path::PathBuf,
    sync::{
        mpsc::{self, Sender, TryRecvError},
        OnceLock,
    },
    thread,
    time::{Duration, Instant},
};
use tokio::sync::oneshot;

type Response = Result<Value, String>;
type ScanResult = (BTreeMap<String, Plugin>, Vec<plugin::ScanIssue>);
type PendingScan = (mpsc::Receiver<ScanResult>, oneshot::Sender<Response>);
type Message = (Value, oneshot::Sender<Response>);
// Stop wins over subsequent capture work even when a slower command is ahead of it.
static STOP_PENDING: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
use std::sync::atomic::Ordering;

static HOST: OnceLock<Sender<Message>> = OnceLock::new();

pub async fn request(value: Value) -> Response {
    let (tx, rx) = oneshot::channel();
    let host = HOST.get().ok_or("Host not ready")?;
    if value["op"] == "stop_all" {
        STOP_PENDING.fetch_add(1, Ordering::SeqCst);
    }
    host.send((value, tx)).map_err(|_| "Host offline")?;
    rx.await.map_err(|_| "Host closed")?
}

pub fn stop_all_monitoring() {
    if let Some(tx) = HOST.get() {
        let _ = tx.send((json!({"op":"shutdown"}), oneshot::channel().0));
    }
}

pub fn data_dir() -> PathBuf {
    std::env::var_os("SCREENHUD_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("ScreenHUD")
        })
}
pub fn initialize() -> Result<(), Box<dyn std::error::Error>> {
    let dir = data_dir();
    std::fs::create_dir_all(&dir)?;
    let (tx, rx) = mpsc::channel::<Message>();
    let mut host = Host::load(dir.join("scenes.json"))?;
    HOST.set(tx).map_err(|_| "Host already started")?;
    thread::Builder::new()
        .name("screenhud-host".into())
        .spawn(move || {
            let start = Instant::now();
            let mut refresh = 0;
            let mut bridge_poll = 0;
            let mut scan: Option<PendingScan> = None;
            loop {
                let delay = host.wake_delay(start.elapsed().as_millis() as u64);
                let message = rx.recv_timeout(Duration::from_millis(delay));
                let now = start.elapsed().as_millis() as u64;
                if now >= refresh {
                    if !host.hidden_all && !host.surfaces.is_empty() && focus::exclusive_d3d() {
                        // Leave the hint visible after switching back to the host.
                        host.fullscreen_hint_until = now + 60_000;
                    }
                    if let Ok(displays) = monitor::list_monitors() {
                        host.refresh(displays)
                    }
                    refresh = now + 1000;
                }
                if let Ok((value, reply)) = message {
                    if value["op"] == "shutdown" {
                        host.stop_all();
                        break;
                    }
                    if value["op"] == "scan" {
                        if scan.is_some() {
                            let _ = reply.send(Err("Plugin scan in progress".into()));
                        } else {
                            let path = host.file.with_file_name("packages");
                            let developer = host.desktop.developer;
                            let (tx, rx) = mpsc::channel();
                            thread::spawn(move || {
                                let _ = tx.send(plugin::scan(&path, developer));
                            });
                            scan = Some((rx, reply));
                        }
                    } else {
                        // Never apply an obsolete catalog over an install, removal or mode change.
                        if matches!(
                            value["op"].as_str(),
                            Some("install" | "uninstall" | "rollback" | "desktop" | "quarantine")
                        ) {
                            if let Some((_, reply)) = scan.take() {
                                let _ = reply.send(Err("Library changed during scan".into()));
                            }
                        }
                        let stopping = value["op"] == "stop_all";
                        let result = host.command(value, now, false).map_err(|e| e.to_string());
                        if stopping {
                            STOP_PENDING.fetch_sub(1, Ordering::SeqCst);
                        }
                        let _ = reply.send(result);
                    }
                }
                if let Some((rx, reply)) = scan.take() {
                    match rx.try_recv() {
                        Ok(catalog) => {
                            host.apply_scan(catalog);
                            let _ = reply.send(Ok(host.snapshot(now, false)));
                        }
                        Err(TryRecvError::Empty) => scan = Some((rx, reply)),
                        Err(TryRecvError::Disconnected) => {
                            let _ = reply.send(Err("Plugin scan interrupted".into()));
                        }
                    }
                }
                if STOP_PENDING.load(Ordering::SeqCst) > 0 {
                    host.stop_all();
                    continue;
                }
                if now >= bridge_poll {
                    if let Some(bridge) = &host.bridge {
                        for (path, command) in bridge.poll() {
                            Bridge::respond(path, host.command(command, now, true));
                        }
                    }
                    bridge_poll = now + 100;
                }
                host.tick(now);
                host.paint(now);
            }
        })?;
    Ok(())
}

#[derive(serde::Serialize, serde::Deserialize, Clone, PartialEq)]
#[serde(default, deny_unknown_fields)]
struct Desktop {
    developer: bool,
    budget: String,
    exclude: bool,
    sync: bool,
    updates: bool,
}
impl Default for Desktop {
    fn default() -> Self {
        Self {
            developer: cfg!(test),
            budget: "balanced".into(),
            exclude: true,
            sync: false,
            updates: false,
        }
    }
}
struct Host {
    desktop: Desktop,
    preparing: bool,
    armed: HashSet<u64>,
    waiting_hidden: HashSet<u64>,
    front: Option<String>,
    watch: reload::Watch,
    follow: Option<routing::Routes>,
    stable_since: u64,
    fullscreen_hint_until: u64,
    telemetry: HashMap<String, Value>,
    capturing: bool,
    file: PathBuf,
    recovery: Option<String>,
    policy: plugin::registry::Policy,
    policy_invalid: bool,
    hidden_all: bool,
    anchor: Option<(String, u64, u32, u32)>,
    lib: Library,
    plugins: BTreeMap<String, Plugin>,
    issues: Vec<plugin::ScanIssue>,
    displays: Vec<MonitorInfo>,
    sessions: HashMap<u64, Session>,
    parked: HashMap<u64, (Worker, u64)>,
    status: HashMap<u64, Value>,
    approved: HashSet<u64>,
    captures: HashMap<String, Capture>,
    counts: HashMap<String, u64>,
    surfaces: HashMap<String, Surface>,
    events: VecDeque<Value>,
    dropped: u64,
    revision: u64,
    sequence: u64,
    generation: u64,
    geometry: u64,
    bridge: Option<Bridge>,
    note: Option<(String, u64, Value)>,
}

impl Host {
    fn load(file: PathBuf) -> Result<Self> {
        let (lib, recovery) = Library::open(&file)?;
        let desktop: Desktop = std::fs::read(file.with_file_name("desktop.json"))
            .ok()
            .and_then(|r| serde_json::from_slice(&r).ok())
            .unwrap_or_default();
        let (plugins, issues) = plugin::scan(&file.with_file_name("packages"), desktop.developer);
        let policy_path = file.with_file_name("registry-policy.json");
        let saved = (|| -> Result<_> {
            if !policy_path.try_exists()? {
                return Ok(plugin::registry::Policy::default());
            }
            let data: Value = serde_json::from_slice(&std::fs::read(policy_path)?)?;
            plugin::registry::policy(data["index"].as_str().unwrap_or(""))
        })();
        Ok(Self {
            desktop,
            preparing: false,
            armed: HashSet::new(),
            waiting_hidden: HashSet::new(),
            front: None,
            watch: Default::default(),
            follow: None,
            stable_since: 0,
            fullscreen_hint_until: 0,
            telemetry: HashMap::new(),
            capturing: false,
            policy_invalid: saved.is_err(),
            policy: saved.unwrap_or_default(),
            hidden_all: false,
            anchor: None,
            file,
            recovery,
            lib,
            plugins,
            issues,
            displays: vec![],
            sessions: HashMap::new(),
            parked: HashMap::new(),
            status: HashMap::new(),
            approved: HashSet::new(),
            captures: HashMap::new(),
            counts: HashMap::new(),
            surfaces: HashMap::new(),
            events: VecDeque::new(),
            dropped: 0,
            revision: 1,
            sequence: 0,
            generation: 0,
            geometry: 0,
            bridge: None,
            note: None,
        })
    }
    fn refresh(&mut self, displays: Vec<MonitorInfo>) {
        if self.displays == displays {
            return;
        }
        if self.follow.is_some() {
            self.stop_all();
        }
        self.geometry += 1;
        self.displays = displays;
        self.note = None;
        self.anchor = None;
        let valid: HashSet<_> = self.displays.iter().map(|d| d.key.clone()).collect();
        let affected: Vec<_> = self
            .lib
            .current()
            .iter()
            .filter(|c| {
                [&c.source, &c.target]
                    .into_iter()
                    .flatten()
                    .any(|k| !valid.contains(k))
            })
            .map(|c| c.id)
            .collect();
        for id in affected {
            self.approved.remove(&id);
            if self.sessions.contains_key(&id)
                || self.parked.contains_key(&id)
                || self.armed.contains(&id)
            {
                self.retire(
                    id,
                    "paused",
                    Some("Display layout changed. Check bindings."),
                    false,
                )
            }
        }
        self.surfaces.retain(|key, _| valid.contains(key));
        self.captures.retain(|key, _| valid.contains(key));
        self.telemetry.retain(|key, _| valid.contains(key));
        self.dirty();
        self.revision += 1;
    }
    fn dirty_focus(&mut self, front: Option<String>, now: u64) {
        if self.front != front {
            self.front = front;
            self.stable_since = now;
        }
        if self.follow.is_some() {
            self.route(now);
            return;
        }
        let ids: Vec<_> = self.armed.iter().copied().collect();
        for id in ids {
            let eligible = self
                .lib
                .get(id)
                .is_ok_and(|c| c.application.as_ref() == self.front.as_ref())
                && now >= self.stable_since + 180;
            if !eligible && self.sessions.contains_key(&id) {
                let hidden = self.sessions[&id].hidden;
                self.retire(id, "waiting", None, false);
                if hidden {
                    self.waiting_hidden.insert(id);
                }
                self.armed.insert(id);
            } else if eligible && !self.sessions.contains_key(&id) {
                if let Err(e) = self.start(id, now) {
                    self.fail(id, &e.to_string())
                }
            }
        }
    }
    fn dirty(&mut self) {
        for s in self.surfaces.values_mut() {
            s.dirty = true
        }
    }
    fn retire(&mut self, id: u64, state: &str, error: Option<&str>, preserve: bool) {
        if state != "waiting" {
            self.watch.ids.remove(&id);
        }
        self.armed.remove(&id);
        self.waiting_hidden.remove(&id);
        let mut status = json!({});
        if let Some(s) = self.sessions.remove(&id) {
            status = s.status();
            if preserve && s.ready && s.processing.is_none() {
                if let Some(worker) = s.worker {
                    self.parked.insert(id, (worker, s.interval));
                }
            }
        }
        if !preserve {
            self.parked.remove(&id);
        }
        status["state"] = json!(state);
        status["error"] = json!(error);
        status["hidden"] = json!(false);
        status["busy"] = json!(false);
        status["pixels"] = json!(false);
        status["hasLayer"] = json!(false);
        self.status.insert(id, status);
        self.dirty();
        self.revision += 1;
    }
    fn fail(&mut self, id: u64, e: &str) {
        self.disable_route_instance(id);
        self.approved.remove(&id);
        self.retire(id, "failed", Some(e), false)
    }
    fn stop_all(&mut self) {
        if let Some(routes) = self.follow.take() {
            self.clear_scene();
            self.lib.active = routes.home;
            self.front = None;
        }
        self.watch = Default::default();
        self.bridge = None;
        self.hidden_all = false;
        let ids: Vec<_> = self.lib.current().iter().map(|c| c.id).collect();
        for id in ids {
            self.retire(id, "stopped", None, false)
        }
        self.note = None;
        self.anchor = None;
        self.captures.clear();
        self.surfaces.clear();
        self.approved.clear();
        self.revision += 1;
    }
    fn revoked(&self, p: &Plugin) -> bool {
        p.digest
            .as_ref()
            .is_some_and(|d| self.policy_invalid || self.policy.revoked.contains(d))
    }
    fn surface(&mut self, key: &str) -> Result<()> {
        if !self.surfaces.contains_key(key) {
            let m = model::display(&self.displays, &Some(key.to_string()))?;
            self.generation += 1;
            let window = Surface::open(
                m,
                &format!("surface-{}", self.generation),
                self.desktop.exclude,
            )?;
            self.surfaces.insert(key.to_string(), window);
        }
        Ok(())
    }
    fn start(&mut self, id: u64, now: u64) -> Result<()> {
        if self.sessions.contains_key(&id) {
            return Ok(());
        }
        ensure!(
            self.approved.contains(&id),
            "Review permissions in Screen HUD first"
        );
        let c = self.lib.get(id)?.clone();
        let p = self
            .plugins
            .get(&c.plugin)
            .ok_or_else(|| anyhow::anyhow!("Plugin not found"))?
            .clone();
        if p.digest.is_some() && p.spec.runtime != "html" {
            ensure!(!self.preparing, "Runtime setup already in progress");
            ensure!(
                !plugin::runtime::needs_setup(&p),
                "Prepare managed Python in Settings"
            );
        }
        ensure!(!self.revoked(&p), "Release revoked. Update or uninstall.");
        ensure!(p.unchanged()?, "Plugin changed. Refresh plugins first.");
        c.validate(&p.spec, &self.displays)?;
        if let Some(app) = c.application.as_ref().filter(|_| self.follow.is_none()) {
            self.armed.insert(id);
            if self.front.as_ref() != Some(app) || now < self.stable_since + 180 {
                self.status.insert(id,json!({"state":"waiting","pixels":false,"hasLayer":false,"hidden":self.waiting_hidden.contains(&id)}));
                self.revision += 1;
                return Ok(());
            }
        }
        if let Some(key) = &c.target {
            self.surface(key)?;
        }
        self.generation += 1;
        let session = Session::create(
            self.generation,
            &c,
            p,
            &self.displays,
            now,
            self.geometry,
            self.parked.remove(&id),
        )?;
        let mut session = session;
        session.hidden = self.waiting_hidden.remove(&id);
        self.sessions.insert(id, session);
        self.status.remove(&id);
        self.revision += 1;
        Ok(())
    }
    // Incoming host commands wake the channel immediately. Only pending worker
    // replies need fast polling. A static desktop can sleep between deadlines.
    fn wake_delay(&self, now: u64) -> u64 {
        let mut delay = if self.follow.is_none()
            && self.armed.is_empty()
            && self.sessions.values().all(|s| s.view.is_none())
        {
            100
        } else {
            16
        };
        let mut deadline = self.note.as_ref().map(|n| n.1);
        for s in self.sessions.values() {
            if s.waiting || s.processing.is_some() || !s.ready {
                return 8;
            }
            for t in [s.next, s.expiry].into_iter().flatten() {
                deadline = Some(deadline.map_or(t, |d| d.min(t)));
            }
        }
        if let Some(at) = deadline {
            delay = delay.min(at.saturating_sub(now).max(8));
        }
        delay
    }
    fn tick(&mut self, now: u64) {
        if self.follow.is_some() || !self.armed.is_empty() {
            self.dirty_focus(focus::current(), now)
        } else {
            self.front = None;
        }
        if self.sessions.values().any(|s| s.view.is_some()) && !focus::unlocked() {
            let ids: Vec<_> = self
                .sessions
                .iter()
                .filter(|(_, s)| s.view.is_some())
                .map(|(id, _)| *id)
                .collect();
            for id in ids {
                self.approved.remove(&id);
                self.retire(id, "paused", Some("Desktop locked. Review input."), false)
            }
            self.captures.clear();
        }
        self.reload_tick(now);
        let capturing = self.sessions.values().any(|s| s.view.is_some());
        if self.capturing != capturing {
            self.capturing = capturing;
            #[cfg(not(test))]
            crate::app::capture_indicator(capturing);
        }
        let minimum = match self.desktop.budget.as_str() {
            "eco" => 100,
            "fast" => 8,
            _ => 33,
        };
        let mut failed = vec![];
        let mut groups: HashMap<String, Vec<Request>> = HashMap::new();
        let mut sources = HashSet::new();
        for (&id, s) in &mut self.sessions {
            let was_ready = s.ready;
            if let Err(e) = s.poll(now) {
                failed.push((id, e.to_string()));
                continue;
            }
            if s.ready != was_ready || !s.events.is_empty() {
                self.revision += 1;
            }
            for message in s.events.drain(..) {
                if self.events.len() == 100 {
                    self.dropped += 1;
                    self.events.pop_front();
                }
                self.events
                    .push_back(json!({"id":id,"time":now,"message":message}));
            }
            if let Some(key) = &s.target {
                let Some(surface) = self.surfaces.get_mut(key) else {
                    failed.push((id, "Layer unavailable".into()));
                    continue;
                };
                if !surface.ready {
                    if surface.created.elapsed() > Duration::from_secs(12) {
                        failed.push((id, "Layer load timed out".into()));
                    }
                    continue;
                }
                if s.dirty {
                    surface.dirty = true;
                    s.dirty = false;
                }
            }
            if let (Some(key), Some(view)) = (&s.source, s.view) {
                let key = key.clone();
                if s.ready && (!s.manual || s.next.is_some() || s.waiting) {
                    sources.insert(key.clone());
                }
                if self.captures.get(&key).is_some_and(|cap| cap.busy) {
                    continue;
                }
                if !s.manual && s.delivered > 0 && now < s.frame_time.saturating_add(minimum) {
                    continue;
                }
                if s.due(now) {
                    groups.entry(key).or_default().push(Request {
                        session: s.id,
                        view,
                    });
                    s.waiting = true;
                }
            } else if s.due(now) {
                self.sequence += 1;
                if let Err(e) = s.submit(None, self.sequence, now, now) {
                    failed.push((id, e.to_string()));
                }
            }
        }
        self.captures.retain(|k, _| sources.contains(k));
        for (key, requests) in groups {
            if !self.captures.contains_key(&key) {
                let capture = self
                    .displays
                    .iter()
                    .find(|d| d.key == key)
                    .and_then(|d| Capture::open(d.clone()).ok());
                let Some(capture) = capture else {
                    for (&id, s) in &self.sessions {
                        if s.view.is_some() && s.source.as_ref() == Some(&key) {
                            failed.push((id, "Capture unavailable".into()));
                        }
                    }
                    continue;
                };
                self.captures.insert(key.clone(), capture);
            }
            self.sequence += 1;
            let cap = self.captures.get_mut(&key).unwrap();
            cap.busy = true;
            let fresh = requests.iter().any(|req| {
                self.sessions
                    .values()
                    .any(|s| s.id == req.session && (s.manual || s.delivered == 0))
            });
            let _ = cap.tx.try_send(Batch {
                fresh,
                requests,
                time: now,
                sequence: self.sequence,
            });
        }
        let mut focus_lost = false;
        for (key, cap) in &mut self.captures {
            match cap.rx.try_recv() {
                Ok((batch, frames, stats)) => {
                    self.telemetry.insert(key.clone(), stats);
                    cap.busy = false;
                    *self.counts.entry(key.clone()).or_default() += 1;
                    for req in batch.requests {
                        let Some((&id, s)) =
                            self.sessions.iter_mut().find(|(_, s)| s.id == req.session)
                        else {
                            continue;
                        };
                        let Some(frame) = frames.as_ref().ok().and_then(|f| f.get(&req.view))
                        else {
                            failed.push((id, "Capture failed".into()));
                            continue;
                        };
                        if STOP_PENDING.load(Ordering::SeqCst) > 0 {
                            continue;
                        }
                        if (self.follow.is_some() || self.armed.contains(&id))
                            && (focus_lost || focus::current() != self.front)
                        {
                            focus_lost = true;
                            continue;
                        }
                        if let Err(e) =
                            s.submit(Some(frame.clone()), batch.sequence, batch.time, now)
                        {
                            failed.push((id, e.to_string()));
                        }
                    }
                }
                Err(TryRecvError::Disconnected) => {
                    for (&id, s) in &self.sessions {
                        if s.view.is_some() && s.source.as_ref() == Some(key) {
                            failed.push((id, "Capture stopped".into()));
                        }
                    }
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        if focus_lost {
            self.dirty_focus(None, now);
        }
        for (id, e) in failed {
            self.fail(id, &e)
        }
    }
    fn paint(&mut self, now: u64) {
        if self
            .note
            .as_ref()
            .is_some_and(|(_, until, _)| *until <= now)
        {
            self.note = None;
            self.dirty();
        }
        let mut failed = vec![];
        self.surfaces.retain(|key, surface| {
            let note = self.note.as_ref().filter(|(target, _, _)| key == target);
            let sessions = self
                .lib
                .current()
                .iter()
                .filter_map(|c| self.sessions.get(&c.id).map(|s| (c, s)))
                .filter(|(_, s)| s.target.as_ref() == Some(key))
                .collect::<Vec<_>>();
            if sessions.is_empty() && note.is_none() {
                return false;
            }
            if !surface.ready || !surface.dirty {
                return true;
            }
            let mut known = HashMap::new();
            let mut layers = vec![];
            for (c, s) in &sessions {
                if s.layer.is_null() {
                    continue;
                }
                let (x, y) = self
                    .anchor
                    .as_ref()
                    .filter(|a| a.1 == c.id)
                    .map_or((c.x, c.y), |a| (a.2, a.3));
                let hidden = s.hidden || self.hidden_all;
                let stamp = (s.serial, x, y, c.zoom, hidden);
                known.insert(s.id, stamp);
                if surface.known.get(&s.id) == Some(&stamp) {
                    surface.reused += 1;
                    layers.push(json!({"id":s.id,"hidden":hidden,"keep":true}));
                } else {
                    surface.submitted += 1;
                    let mut layer = s.render(c, !surface.known.contains_key(&s.id));
                    layer["x"] = json!(x);
                    layer["y"] = json!(y);
                    layers.push(layer);
                }
            }
            if let Some((_, _, layer)) = note {
                layers.push(layer.clone())
            }
            if self.hidden_all {
                for layer in &mut layers {
                    layer["hidden"] = json!(true);
                }
            }
            surface.known = known;
            if surface.paint(layers).is_err() {
                failed.extend(sessions.iter().map(|(c, _)| c.id));
                return false;
            }
            true
        });
        for id in failed {
            self.fail(id, "Layer rendering failed")
        }
    }
}

#[cfg(test)]
mod tests;
