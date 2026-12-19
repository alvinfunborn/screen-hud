use crate::system::monitoring;
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
const KEYS: [(&str, &str); 3] = [
    ("Ctrl+Alt+H", "toggle_layers"),
    ("Ctrl+Alt+N", "next_scene"),
    ("Ctrl+Alt+X", "stop_all"),
];
pub fn dispatch(action: &'static str) {
    tauri::async_runtime::spawn(async move {
        if let Err(e) = monitoring::request(json!({"op":action})).await {
            log::warn!("Shortcut failed: {e}")
        }
    });
}
type Keys = [Option<String>; 3];
fn saved() -> Keys {
    let data = std::fs::read(monitoring::data_dir().join("shortcuts.json")).unwrap_or_default();
    if let Ok(map) = serde_json::from_slice::<Value>(&data) {
        if let Some(keys) = map.get("bindings") {
            return serde_json::from_value(keys.clone()).unwrap_or_default();
        }
        return KEYS.map(|(key, _)| {
            map.as_array()
                .is_some_and(|a| a.iter().any(|v| v == key))
                .then(|| key.to_string())
        });
    }
    Default::default()
}
fn valid(key: &str) -> bool {
    ["Ctrl+Alt+", "Ctrl+Shift+", "Alt+Shift+"]
        .iter()
        .any(|prefix| {
            key.strip_prefix(prefix)
                .is_some_and(|s| s.len() == 1 && s.as_bytes()[0].is_ascii_uppercase())
        })
}
fn register(app: &AppHandle, i: usize, key: &str) -> Result<(), String> {
    if !valid(key) {
        return Err("Choose a modifier pair and A–Z".into());
    }
    let action = KEYS[i].1;
    app.global_shortcut()
        .on_shortcut(key, move |_, _, event| {
            if event.state == ShortcutState::Released {
                dispatch(action)
            }
        })
        .map_err(|_| format!("{key} is already in use."))
}
pub fn init(app: &AppHandle) {
    for (i, key) in saved().iter().enumerate() {
        if let Some(key) = key {
            if let Err(e) = register(app, i, key) {
                log::warn!("{e}")
            }
        }
    }
}
#[tauri::command]
pub async fn shortcuts(
    window: tauri::WebviewWindow,
    key: Option<String>,
    enabled: Option<bool>,
    slot: Option<usize>,
    detail: Option<bool>,
) -> Result<Value, String> {
    if window.label() != "main" {
        return Err("Main window required".into());
    }
    let app = window.app_handle();
    let mut bindings = saved();
    let handler = app.global_shortcut();
    if let (Some(key), Some(enable)) = (key, enabled) {
        let i = slot
            .or_else(|| KEYS.iter().position(|(k, _)| *k == key))
            .filter(|i| *i < 3)
            .ok_or("Choose a shortcut")?;
        if enable
            && bindings
                .iter()
                .enumerate()
                .any(|(j, b)| j != i && b.as_ref() == Some(&key))
        {
            return Err("Shortcut already assigned".into());
        }
        let before = bindings[i]
            .clone()
            .filter(|b| handler.is_registered(b.as_str()));
        if enable && before.as_ref() != Some(&key) {
            register(app, i, &key)?
        }
        bindings[i] = enable.then(|| key.clone());
        let path = monitoring::data_dir().join("shortcuts.json");
        let tmp = path.with_extension("tmp");
        if let Err(e) = std::fs::write(&tmp, json!({"bindings":bindings}).to_string())
            .and_then(|_| std::fs::rename(tmp, path))
        {
            if enable && before.as_ref() != Some(&key) {
                let _ = handler.unregister(key.as_str());
            }
            return Err(e.to_string());
        }
        if before != bindings[i] {
            if let Some(old) = before {
                handler
                    .unregister(old.as_str())
                    .map_err(|e| e.to_string())?
            }
        }
    }
    let active: Vec<_> = bindings
        .iter()
        .flatten()
        .filter(|k| handler.is_registered(k.as_str()))
        .collect();
    if detail == Some(true) {
        return Ok(json!({"bindings":bindings,"active":active}));
    }
    Ok(json!(active))
}
