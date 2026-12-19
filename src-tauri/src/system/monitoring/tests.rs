use super::*;
use crate::monitor::Image;
use capture::{sample, View};
use model::Rect;
use std::{path::Path, sync::Arc, time::Duration};

fn plugin(name: &str) -> Plugin {
    Plugin::read(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../plugins")
            .join(name),
    )
    .unwrap()
}
fn m() -> MonitorInfo {
    MonitorInfo {
        id: 0,
        key: "A".into(),
        x: -1920,
        y: 0,
        width: 1920,
        height: 1080,
        scale_factor: 1.25,
    }
}
fn config(p: &Plugin) -> Instance {
    let spec = &p.spec;
    Instance {
        application: None,
        zoom: 100,
        id: 1,
        name: p.name.clone(),
        plugin: p.name.clone(),
        source: (spec.input != "none").then(|| "A".into()),
        target: (spec.output == "layer").then(|| "A".into()),
        region: (spec.input == "region").then(|| Rect {
            x: 200,
            y: 100,
            width: 800,
            height: 400,
        }),
        trigger: spec.trigger.clone(),
        interval: spec.interval,
        scale: 50,
        x: 50,
        y: 50,
        settings: spec
            .options
            .iter()
            .map(|(k, v)| (k.clone(), json!(v[0])))
            .chain(
                spec.settings
                    .iter()
                    .map(|(k, v)| (k.clone(), v.default.clone())),
            )
            .collect(),
    }
}
#[test]
fn upgrade_previous_scene_preserves_layout_settings_and_backup() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("library.json");
    let p = plugin("Clock");
    let mut lib = Library {
        next: 2,
        ..Library::default()
    };
    lib.edit().push(config(&p));
    let mut old = json!(lib);
    let instance = &mut old["scenes"][0]["instances"][0];
    instance.as_object_mut().unwrap().remove("zoom");
    instance["x"] = json!(37);
    let bytes = serde_json::to_vec(&old).unwrap();
    std::fs::write(&file, &bytes).unwrap();
    let (mut upgrade, warning) = Library::open(&file).unwrap();
    assert!(warning.is_none());
    assert!(upgrade.scenes[0].application.is_none());
    let c = &mut upgrade.edit()[0];
    assert_eq!((c.x, c.zoom), (37, 100));
    assert_eq!(c.settings, lib.get(1).unwrap().settings);
    c.zoom = 301;
    assert!(c.validate(&p.spec, &[m()]).is_err());
    c.zoom = 155;
    c.validate(&p.spec, &[m()]).unwrap();
    upgrade.save(&file).unwrap();
    assert_eq!(Library::load(&file).unwrap().get(1).unwrap().zoom, 155);
    assert_eq!(std::fs::read(file.with_extension("bak")).unwrap(), bytes);
}

fn ready(name: &str, id: u64) -> Session {
    let p = plugin(name);
    let c = config(&p);
    c.validate(&p.spec, &[m()]).unwrap();
    let mut s = Session::create(id, &c, p, &[m()], 0, 1, None).unwrap();
    poll(&mut s, 0);
    s
}
fn poll(s: &mut Session, now: u64) {
    for _ in 0..1000 {
        s.poll(now).unwrap();
        if s.ready && s.processing.is_none() {
            return;
        }
        thread::sleep(Duration::from_millis(5));
    }
    panic!("Worker stalled")
}

#[test]
fn plugin_diagnostics_locate_errors_without_returning_private_text() {
    let dir = std::env::temp_dir().join(format!("screenhud-diagnostic-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let source = dir.join("screen_hud.py");
    let manifest = dir.join("plugin.json");
    std::fs::write(
        &source,
        "def process(frame):\n    raise ValueError('private')\n",
    )
    .unwrap();
    let mut spec = plugin("Clock").spec;
    spec.interval = 0;
    std::fs::write(&manifest, serde_json::to_vec(&spec).unwrap()).unwrap();
    assert!(Plugin::read(&dir)
        .unwrap_err()
        .to_string()
        .contains("interval"));
    spec.interval = 1000;
    let bom = format!("\u{feff}{}", serde_json::to_string(&spec).unwrap());
    std::fs::write(&manifest, bom).unwrap();
    let p = Plugin::read(&dir).unwrap();
    let mut s = Session::create(1, &config(&p), p, &[m()], 0, 1, None).unwrap();
    poll(&mut s, 0);
    s.submit(None, 1, 0, 0).unwrap();
    let mut error = String::new();
    for _ in 0..500 {
        if let Err(e) = s.poll(1) {
            error = e.to_string();
            break;
        }
        thread::sleep(Duration::from_millis(5));
    }
    assert!(error.contains("ValueError at screen_hud.py:2"), "{error}");
    assert!(!error.contains("private"));
    std::fs::remove_file(source).unwrap();
    std::fs::remove_file(manifest).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn clock_ticks_without_capturing() {
    let mut s = ready("Clock", 1);
    assert!(s.view.is_none());
    for t in (0..60000).step_by(1000) {
        assert!(s.due(t));
        s.submit(None, t, t, t).unwrap();
        poll(&mut s, t + 1);
        assert!(!s.due(t + 500));
    }
    assert_eq!((s.delivered, s.bytes), (60, 0));
    assert_eq!(s.layer["items"][0]["kind"], "text");
}

#[test]
fn three_batches_three_captures_independent_views() {
    let mut calls = 0;
    let view = View {
        rect: Rect {
            x: 1,
            y: 0,
            width: 1,
            height: 1,
        },
        scale: 100,
    };
    for time in [0, 100, 200] {
        let mut requests: Vec<_> = (1..=2).map(|session| Request { session, view }).collect();
        requests.push(Request {
            session: 3,
            view: View {
                rect: Rect {
                    x: 0,
                    y: 0,
                    width: 2,
                    height: 1,
                },
                scale: 100,
            },
        });
        let batch = Batch {
            fresh: false,
            requests,
            time,
            sequence: time / 100,
        };
        let frames = sample(&batch, || {
            calls += 1;
            Ok(Image {
                width: 2,
                height: 1,
                data: vec![255, 0, 0, 0, 1, 2, 3, 4],
            })
        })
        .unwrap();
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[&view].data, [1, 2, 3, 4]);
        assert_eq!(frames[&batch.requests[2].view].data.len(), 8);
    }
    assert_eq!(calls, 3);
    assert!(!Rect {
        x: u32::MAX,
        y: 0,
        width: 2,
        height: 1
    }
    .fits(2, 2));
}

#[test]
fn manual_rejects_overlap_and_expires() {
    let mut s = ready("InspectPoint", 3);
    assert!(!s.due(1));
    s.trigger(2).unwrap();
    assert!(s.trigger(2).is_err());
    assert!(s.due(2));
    s.submit(
        Some(Arc::new(Image {
            width: 1,
            height: 1,
            data: vec![1, 2, 3, 4],
        })),
        10,
        2,
        2,
    )
    .unwrap();
    assert!(s.trigger(3).is_err());
    poll(&mut s, 5);
    assert_eq!(s.events, vec!["#030201"]);
    assert!(!s.due(5000));
    s.poll(5002).unwrap();
    assert!(s.layer.is_null());
}

#[test]
fn legacy_processes_have_independent_state() {
    let mut a = ready("HelloWorld", 1);
    let mut b = ready("HelloWorld", 2);
    let input = Arc::new(Image {
        width: 1,
        height: 1,
        data: vec![1, 2, 3, 4],
    });
    for s in [&mut a, &mut b] {
        s.submit(Some(input.clone()), 1, 0, 0).unwrap();
        poll(s, 10);
        assert_eq!(s.layer["legacy"]["process_count"], 1);
    }
    drop(a);
    b.submit(Some(input), 2, 20, 20).unwrap();
    poll(&mut b, 21);
    assert_eq!(b.layer["legacy"]["process_count"], 2);
}

#[test]
fn expiry_versions_and_event_dedup_are_independent() {
    let mut s = ready("RegionProbe", 4);
    let update =
        json!({"items":[{"kind":"box"}],"events":[{"key":"once","message":"done"}],"version":2});
    s.accept(&update, 1).unwrap();
    s.accept(&update, 2).unwrap();
    s.accept(&Value::Null, 3).unwrap();
    s.accept(&json!({"items":[],"version":1}), 4).unwrap();
    s.accept(&json!({"items":[],"ttl_ms":2}), 5).unwrap();
    assert_eq!(s.stale, 2);
    assert_eq!(s.layer["items"][0]["kind"], "box");
    s.accept(&json!({"items":[]}), 6).unwrap();
    assert!(s.layer.is_null());
    assert_eq!(s.events, vec!["done"]);
    let x = (s.rect[0] + s.rect[2] * 50. / 400.) * 19.2;
    assert!((x - 300.).abs() < 0.001);
    assert_eq!(x.round() as i32 + m().x, -1620);
    assert_eq!((x / m().scale_factor).round() as u32, 240);
}

#[test]
fn scene_lifecycle_rebind_and_agent_scope() {
    let dir = std::env::temp_dir().join(format!("screenhud-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("scenes.json");
    let mut h = Host::load(file.clone()).unwrap();
    h.refresh(vec![m()]);
    let mut c = config(&plugin("ColorAlert"));
    c.id = 0;
    h.command(json!({"op":"save","config":c}), 0, false)
        .unwrap();
    let id = h.lib.current().last().unwrap().id;
    assert_eq!(
        Library::load(&file).unwrap().get(id).unwrap().name,
        "ColorAlert"
    );
    assert!(h.start(id, 0).is_err());
    h.approved.insert(id);
    h.start(id, 0).unwrap();
    let session = h.sessions[&id].id;
    h.start(id, 0).unwrap();
    assert_eq!(session, h.sessions[&id].id);
    h.command(json!({"op":"pause","id":id}), 1, false).unwrap();
    h.start(id, 2).unwrap();
    assert_ne!(session, h.sessions[&id].id);
    h.refresh(vec![]);
    assert!(h.sessions.is_empty());
    assert_eq!(h.status[&id]["state"], "paused");
    assert_eq!(h.status[&id]["pixels"], false);
    assert_eq!(h.status[&id]["hasLayer"], false);
    let full = h.command(json!({"op":"snapshot"}), 10, false).unwrap();
    assert!(full["blocked"][id.to_string()].is_string());
    let delta = h
        .command(json!({"op":"snapshot","known":h.revision}), 10, false)
        .unwrap();
    assert_eq!(delta["partial"], true);
    assert!(delta.get("library").is_none() && delta.get("plugins").is_none());
    assert!(h
        .command(json!({"op":"start","id":id,"approve":true}), 3, true)
        .is_err());
    assert!(!h.approved.contains(&id));
    std::fs::remove_file(file).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn slow_plugin_cannot_block_replace_or_clear_a_sibling() {
    let dir = std::env::temp_dir().join(format!("screenhud-slow-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let clock = plugin("Clock");
    std::fs::copy(clock.path.join("plugin.json"), dir.join("plugin.json")).unwrap();
    std::fs::write(
        dir.join("screen_hud.py"),
        "from time import sleep\ndef process(frame):\n    sleep(30)\n",
    )
    .unwrap();
    let slow = Plugin::read(&dir).unwrap();
    let mut h = Host::load(dir.join("scenes.json")).unwrap();
    h.refresh(vec![m()]);
    let mut c = config(&slow);
    c.id = 2;
    h.plugins.insert(slow.name.clone(), slow);
    h.lib.edit().extend([config(&clock), c]);
    h.approved.extend([1, 2]);
    h.start(1, 0).unwrap();
    h.start(2, 0).unwrap();
    let start = Instant::now();
    for i in 0..400 {
        h.tick(i * 10);
        h.paint(i * 10);
        if h.sessions[&1].last.is_some() && h.sessions[&2].processing.is_some() {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert!(h.sessions[&2].processing.is_some());
    let first = h.sessions[&1].id;
    assert!(h.surfaces["A"].known.contains_key(&first));
    h.tick(30000);
    assert_eq!(h.sessions[&2].delivered, 1);
    assert!(h.sessions[&2].skipped > 0);
    h.retire(2, "paused", None, true);
    h.paint(30001);
    assert!(!h.parked.contains_key(&2));
    assert!(h.surfaces["A"].known.contains_key(&first));
    assert!(start.elapsed() < Duration::from_secs(8));
    h.stop_all();
    assert!(h.sessions.is_empty() && h.surfaces.is_empty());
    std::fs::remove_file(dir.join("screen_hud.py")).unwrap();
    std::fs::remove_file(dir.join("plugin.json")).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn failed_layer_allocation_keeps_previous_session_and_scene_order() {
    let mut h =
        Host::load(std::env::temp_dir().join(format!("hud-order-{}.json", std::process::id())))
            .unwrap();
    let mut invalid = m();
    invalid.key = "missing".into();
    invalid.width = 0;
    h.refresh(vec![m(), invalid]);
    let c = config(&plugin("Clock"));
    let mut second = c.clone();
    second.target = Some("missing".into());
    second.id = 2;
    for mut item in [c, second] {
        item.id = 0;
        h.command(json!({"op":"save","config":item}), 0, false)
            .unwrap();
    }
    h.approved.extend([1, 2]);
    h.start(1, 0).unwrap();
    assert!(h.start(2, 0).is_err());
    assert_eq!(h.sessions.len(), 1);
    assert_eq!(h.surfaces.len(), 1);
    let session = h.sessions[&1].id;
    h.command(
        json!({"op":"move","id":1,"index":1,"x":80,"y":20}),
        1,
        false,
    )
    .unwrap();
    assert_eq!(h.sessions[&1].id, session);
    let stored = Library::load(&h.file).unwrap();
    assert_eq!(stored.current()[1].x, 80);
    h.command(
        json!({"op":"scene","action":"create","name":"Next"}),
        2,
        false,
    )
    .unwrap();
    assert!(h.sessions.is_empty() && h.approved.is_empty());
    h.command(json!({"op":"scene","action":"select","index":0}), 3, false)
        .unwrap();
    assert_eq!(h.lib.current().len(), 2);
    std::fs::remove_file(h.file.with_extension("bak")).unwrap();
    std::fs::remove_file(h.file).unwrap();
}

#[test]
fn page_install_lifecycle_no_worker_or_capture() {
    let root = std::env::temp_dir().join(format!("hud-store-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let file = root.join("scenes.json");
    let mut h = Host::load(file.clone()).unwrap();
    h.refresh(vec![m()]);
    let mut contents = plugin::packages::catalog().unwrap()[0]
        .inspect(&root)
        .unwrap()
        .content
        .unwrap();
    contents.manifest.id = Some("test.host.lifecycle".into());
    let raw = serde_json::to_string(&plugin::packages::Package::build(contents).unwrap()).unwrap();
    let entry = h
        .command(json!({"op":"inspect","package":raw}), 0, false)
        .unwrap();
    let name = entry["name"].as_str().unwrap();
    let install = json!({"op":"install","plugin":name,"package":raw,"digest":entry["digest"]});
    assert!(h.command(install.clone(), 0, true).is_err());
    h.command(install, 0, false).unwrap();
    assert!(h.sessions.is_empty());
    let mut collision = BTreeMap::from([(name.to_owned(), plugin("Clock"))]);
    let mut issues = vec![];
    plugin::packages::scan(&root.join("packages"), &mut collision, &mut issues);
    assert_eq!(collision[name].digest, h.plugins[name].digest);
    assert_eq!(issues.len(), 1);
    let mut c = config(&h.plugins[name]);
    c.id = 0;
    h.command(json!({"op":"save","config":c,"start":true}), 0, false)
        .unwrap();
    h.tick(100000);
    h.paint(100000);
    let s = &h.sessions[&1];
    assert!(
        s.worker.is_none()
            && s.ready
            && s.next.is_none()
            && s.html.as_ref().unwrap().contains("ScreenHUD.onUpdate")
    );
    assert!(h.captures.is_empty() && h.counts.is_empty());
    assert_eq!(s.delivered, 0);
    let serial = s.serial;
    let session = s.id;
    assert_eq!(h.wake_delay(100_000), 100);
    let submitted = h.surfaces["A"].submitted;
    h.dirty();
    h.paint(100_000);
    assert_eq!(h.surfaces["A"].submitted, submitted);
    assert_eq!(h.surfaces["A"].reused, 1);
    h.hidden_all = true;
    h.dirty();
    h.paint(100_000);
    assert_eq!(h.surfaces["A"].submitted, submitted + 1);
    h.hidden_all = false;
    for exclude in [false, true] {
        let mut next = json!(h.desktop);
        next["exclude"] = json!(exclude);
        h.command(json!({"op":"desktop","desktop":next}), 0, false)
            .unwrap();
        assert_eq!(h.sessions[&1].id, session);
        assert_eq!(h.desktop.exclude, exclude);
        assert!(!h.surfaces.is_empty());
    }
    std::fs::remove_file(root.join("desktop.json")).unwrap();
    h.fullscreen_hint_until = 60_000;
    let partial = json!({"op":"snapshot","known":h.revision});
    assert_eq!(
        h.command(partial.clone(), 1, false).unwrap()["recentExclusive"],
        true
    );
    assert_eq!(
        h.command(partial, 60_000, false).unwrap()["recentExclusive"],
        false
    );
    let policy =
        json!({"op":"policy","index":include_str!("../../../../distribution/index.example.json")});
    h.command(policy, 0, false).unwrap();
    assert!(h.command(json!({"op":"toggle_layers"}), 0, false).unwrap()["hiddenAll"] == true);
    assert!(!h.sessions[&1].hidden);
    h.command(json!({"op":"toggle_layers"}), 0, false).unwrap();
    std::fs::remove_file(root.join("registry-policy.json")).unwrap();
    std::fs::remove_file(root.join("registry-checked")).unwrap();
    c.id = 1;
    for invalid in [json!("2"), json!(-1), json!(45), json!(1.5)] {
        c.settings.insert("size".into(), invalid);
        assert!(h
            .command(json!({"op":"save","config":c,"start":true}), 0, false)
            .is_err());
    }
    c.settings.insert("size".into(), json!(24));
    c.settings.insert("time".into(), json!(false));
    c.settings.insert("color".into(), json!("orange"));
    assert!(h
        .command(json!({"op":"save","config":c,"start":true}), 0, false)
        .is_err());
    c.settings.insert("color".into(), json!("#fede23"));
    h.command(json!({"op":"save","config":c,"start":true}), 0, false)
        .unwrap();
    assert_eq!(h.sessions[&1].serial, serial + 1);
    assert_eq!(h.sessions[&1].render(&c, true)["settings"]["time"], false);
    let uninstall = json!({"op":"uninstall","plugin":name,"expected":entry["digest"]});
    assert!(h.command(uninstall.clone(), 0, false).is_err());
    h.stop_all();
    let mut h = Host::load(file.clone()).unwrap();
    assert_eq!(h.lib.current()[0].settings, c.settings);
    let mut content = h.plugins[name].content.clone().unwrap();
    content.manifest.version = "1.2.0".into();
    let pkg = plugin::packages::Package::build(content).unwrap();
    let raw = serde_json::to_string(&pkg).unwrap();
    let checked = h
        .command(json!({"op":"inspect","package":raw}), 0, false)
        .unwrap();
    assert!(h
        .command(
            json!({"op":"inspect","package":raw.replace("1.2.0","9.9.9")}),
            0,
            false
        )
        .is_err());
    h.command(json!({"op":"install","plugin":name,"package":raw,"expected":entry["digest"],"digest":checked["digest"]}),0,false).unwrap();
    assert_eq!(h.plugins[name].spec.version, "1.2.0");
    assert!(h.command(uninstall.clone(), 0, false).is_err());
    h.command(
        json!({"op":"rollback","plugin":name,"expected":checked["digest"]}),
        0,
        false,
    )
    .unwrap();
    assert_eq!(h.plugins[name].spec.version, "1.1.0");
    h.command(uninstall, 0, false).unwrap();
    assert_eq!(h.lib.current().len(), 1);
    assert!(!h.plugins.contains_key(name));
    assert!(
        h.command(json!({"op":"snapshot"}), 1, false).unwrap()["blocked"]["1"]
            .as_str()
            .unwrap()
            .contains("Missing plugin")
    );
    assert!(h
        .command(json!({"op":"start","id":1,"approve":true}), 0, false)
        .is_err());
    assert!(!h.approved.contains(&1));
    std::fs::remove_file(file.with_extension("bak")).unwrap();
    std::fs::remove_file(file).unwrap();
    std::fs::remove_dir(root.join("packages")).unwrap();
    std::fs::remove_dir(root).unwrap();
}

#[test]
#[ignore = "requires a verified managed runtime in SCREENHUD_HOME"]
fn packaged_python_sends_page_data_only_after_start() {
    let mut spec = plugin("Clock").spec;
    spec.id = Some("test.studio.clock".into());
    spec.runtime = "python-html".into();
    let code = r#"from screenhud import page
import ctypes as c
def process(frame):
    kernel = c.windll.kernel32
    token = c.c_void_p()
    n = c.c_uint()
    size = c.c_uint()
    assert c.windll.advapi32.OpenProcessToken(c.c_void_p(-1), 8, c.byref(token))
    assert c.windll.advapi32.GetTokenInformation(token, 29, c.byref(n), 4, c.byref(size))
    kernel.CloseHandle(token)
    return page({"answer": 42, "container":n.value})
"#;
    let content = plugin::packages::Content {
        manifest: spec,
        html: Some("<p>OK</p>".into()),
        python: Some(code.into()),
    };
    let pkg = plugin::packages::Package::build(content).unwrap();
    let root = tempfile::tempdir().unwrap();
    let p = pkg.inspect(root.path()).unwrap();
    let c = config(&p);
    let mut s = Session::create(2, &c, p, &[m()], 0, 1, None).unwrap();
    poll(&mut s, 0);
    s.submit(None, 1, 0, 0).unwrap();
    poll(&mut s, 2);
    let r = s.render(&c, true);
    assert_eq!(r["data"]["answer"], 42);
    assert_eq!(r["data"]["container"], 1);
    assert_eq!(r["page"], true);
    assert!(r.get("python").is_none());
    assert_eq!(r["settings"]["format"], "24h");
    drop(s);
    thread::sleep(Duration::from_millis(500));
}

#[test]
fn preserve_damaged_scenes_and_recover_last_valid_save() {
    let root = std::env::temp_dir().join(format!("hud-recover-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let file = root.join("scenes.json");
    let mut lib = Library::default();
    lib.scenes[0].name = "Original".into();
    lib.save(&file).unwrap();
    lib.scenes[0].name = "New".into();
    lib.save(&file).unwrap();
    std::fs::write(&file, b"broken").unwrap();
    let mut h = Host::load(file.clone()).unwrap();
    assert!(h.recovery.is_some());
    assert_eq!(h.lib.scenes[0].name, "Original");
    assert_eq!(std::fs::read(&file).unwrap(), b"broken");
    h.command(
        json!({"op":"scene","action":"rename","name":"Recovered"}),
        1,
        false,
    )
    .unwrap();
    assert!(h.recovery.is_none());
    assert_eq!(Library::load(&file).unwrap().scenes[0].name, "Recovered");
    let damaged = std::fs::read_dir(&root)
        .unwrap()
        .flatten()
        .find(|f| f.file_name().to_string_lossy().contains("damaged"))
        .unwrap()
        .path();
    assert_eq!(std::fs::read(&damaged).unwrap(), b"broken");
    for f in [damaged, file.with_extension("bak"), file] {
        std::fs::remove_file(f).unwrap()
    }
    std::fs::remove_dir(root).unwrap();
}

#[test]
fn changed_local_entry_needs_rescan_before_start() {
    let dir = std::env::temp_dir().join(format!("hud-entry-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let source = dir.join("screen_hud.py");
    let manifest = dir.join("plugin.json");
    std::fs::copy(plugin("Clock").path.join("plugin.json"), &manifest).unwrap();
    std::fs::write(&source, "def process(frame): return None").unwrap();
    let p = Plugin::read(&dir).unwrap();
    assert!(p.unchanged().unwrap());
    std::fs::write(&source, "def process(frame): return {}").unwrap();
    assert!(!p.unchanged().unwrap());
    std::fs::remove_file(source).unwrap();
    std::fs::remove_file(manifest).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn invalid_registry_cache_disables_packages_until_verified_refresh() {
    let tmp = tempfile::tempdir().unwrap();
    let scenes = tmp.path().join("scenes.json");
    let cache = tmp.path().join("registry-policy.json");
    std::fs::write(&cache, b"{").unwrap();
    let mut h = Host::load(scenes.clone()).unwrap();
    let catalog = json!({"op":"catalog"});
    assert!(h.policy_invalid);
    assert_eq!(h.command(catalog.clone(), 0, false).unwrap(), json!([]));
    let policy =
        json!({"op":"policy","index":include_str!("../../../../distribution/index.example.json")});
    h.command(policy, 0, false).unwrap();
    let mut h = Host::load(scenes).unwrap();
    assert!(!h.policy_invalid);
    let entries = h.command(catalog.clone(), 0, false).unwrap();
    let digest = entries[0]["digest"].as_str().unwrap().to_owned();
    h.policy.revoked.insert(digest.clone());
    let filtered = h.command(catalog, 0, false).unwrap();
    assert!(!filtered
        .as_array()
        .unwrap()
        .iter()
        .any(|entry| entry["digest"] == digest));
}

#[test]
fn foreground_loss_releases_worker_and_stop_disarms() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = Host::load(dir.path().join("scenes.json")).unwrap();
    let mut other = m();
    other.key = "B".into();
    other.id = 1;
    h.refresh(vec![m(), other]);
    let app = Some(r"C:\Apps\Demo.exe".to_owned());
    let mut c = config(&plugin("Clock"));
    c.application = app.clone();
    h.lib.edit().push(c);
    h.approved.insert(1);
    h.start(1, 0).unwrap();
    assert_eq!(h.status[&1]["state"], "waiting");
    h.dirty_focus(app.clone(), 100);
    assert!(h.sessions.is_empty());
    h.dirty_focus(app.clone(), 300);
    assert!(h.sessions[&1].worker.is_some());
    h.refresh(vec![m()]);
    assert!(h.sessions.contains_key(&1));
    h.dirty_focus(None, 350);
    assert!(h.sessions.is_empty() && h.parked.is_empty());
    assert!(h.armed.contains(&1));
    h.stop_all();
    h.dirty_focus(app.clone(), 500);
    h.dirty_focus(app, 900);
    assert!(h.sessions.is_empty() && h.armed.is_empty());
}

#[test]
fn damaged_package_is_preserved_for_repair() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("pkg-org.test.broken.json");
    std::fs::write(&path, b"{broken").unwrap();
    assert!(plugin::packages::quarantine(dir.path(), "../broken").is_err());
    plugin::packages::quarantine(dir.path(), "org.test.broken").unwrap();
    assert!(!path.exists());
    let backup = dir
        .path()
        .read_dir()
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    assert_eq!(std::fs::read(backup).unwrap(), b"{broken");
}

#[test]
fn routes_are_temporary_and_stop_revokes_future_activations() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("scenes.json");
    let mut h = Host::load(file.clone()).unwrap();
    h.refresh(vec![m()]);
    let mut c = config(&plugin("Clock"));
    c.id = 1;
    let path = r"C:\Games\app.exe".to_string();
    h.lib.scenes.push(model::Scene {
        name: "Game".into(),
        application: Some(path.clone()),
        instances: vec![c],
    });
    h.lib.next = 2;
    h.lib.save(&file).unwrap();
    let request = json!({"op":"follow","approve":true,"revision":h.revision});
    assert!(h.command(request.clone(), 0, true).is_err());
    assert!(h
        .command(
            json!({"op":"follow","approve":true,"revision":999}),
            0,
            false
        )
        .is_err());
    h.command(request, 0, false).unwrap();
    h.dirty_focus(Some(path.clone()), 1);
    assert!(h.sessions.is_empty());
    h.dirty_focus(Some(path.clone()), 190);
    assert!(h.sessions.contains_key(&1));
    assert_eq!(h.lib.active, 1);
    assert_eq!(Library::load(&file).unwrap().active, 0);
    let session_id = h.sessions[&1].id;
    let update = json!({"format":1,"sequence":42,"revoked":[],"entries":[]});
    h.command(
        json!({"op":"policy","index":update.to_string()}),
        190,
        false,
    )
    .unwrap();
    assert!(h.follow.is_some());
    assert_eq!(h.sessions[&1].id, session_id);
    assert!(h
        .command(json!({"op":"remove","id":1}), 191, false)
        .is_err());
    h.dirty_focus(None, 200);
    assert!(h.sessions.is_empty() && h.approved.is_empty() && h.surfaces.is_empty());
    assert_eq!(h.lib.active, 0);
    h.dirty_focus(Some(path.clone()), 300);
    h.dirty_focus(Some(path.clone()), 501);
    assert!(h.sessions.contains_key(&1));
    h.stop_all();
    h.dirty_focus(Some(path), 801);
    assert!(h.follow.is_none() && h.sessions.is_empty());
    assert!(Host::load(file).unwrap().follow.is_none());
}

#[test]
fn reload_is_opt_in_and_never_reauthorizes_manifest_changes() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("Clock");
    std::fs::create_dir(&dir).unwrap();
    let clock = plugin("Clock");
    for file in ["plugin.json", "screen_hud.py"] {
        std::fs::copy(clock.path.join(file), dir.join(file)).unwrap();
    }
    let mut h = Host::load(root.path().join("scenes.json")).unwrap();
    h.refresh(vec![m()]);
    let local = Plugin::read(&dir).unwrap();
    let c = config(&local);
    h.plugins.insert(local.name.clone(), local);
    h.lib.edit().push(c);
    h.approved.insert(1);
    h.start(1, 0).unwrap();
    let first = h.sessions[&1].id;
    let watch = json!({"op":"watch","id":1,"enabled":true});
    assert!(h.command(watch.clone(), 0, true).is_err());
    h.command(watch, 0, false).unwrap();
    h.apply_scan((h.plugins.clone(), vec![]));
    assert!(h.approved.contains(&1) && h.watch.ids.contains(&1));
    let entry = dir.join("screen_hud.py");
    std::fs::write(
        &entry,
        format!(
            "{}\n# test edit\n",
            std::fs::read_to_string(&entry).unwrap()
        ),
    )
    .unwrap();
    for i in 1..100 {
        h.reload_tick(i * 20);
        if h.sessions[&1].id != first {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert_ne!(h.sessions[&1].id, first);
    let mut spec = json!(clock.spec);
    spec["version"] = json!("9.1.0");
    std::fs::write(dir.join("plugin.json"), spec.to_string()).unwrap();
    for i in 101..200 {
        h.reload_tick(i * 20);
        if h.sessions.is_empty() {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert!(h.sessions.is_empty() && h.watch.ids.is_empty() && h.approved.is_empty());
    assert_eq!(h.status[&1]["state"], "failed");
}
