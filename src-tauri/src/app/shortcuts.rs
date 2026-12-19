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
fn toggle(app: &AppHandle, key: &str, enabled: bool) -> Result<(), String> {
    let (_, action) = KEYS
        .iter()
        .copied()
        .find(|(k, _)| *k == key)
        .ok_or("Unknown shortcut")?;
    let handler = app.global_shortcut();
    if handler.is_registered(key) == enabled {
        return Ok(());
    }
    if enabled {
        handler
            .on_shortcut(key, move |_, _, event| {
                if event.state == ShortcutState::Released {
                    dispatch(action)
                }
            })
            .map_err(|_| format!("{key} is already in use."))?;
    } else {
        handler.unregister(key).map_err(|e| e.to_string())?;
    }
    Ok(())
}
fn registered(app: &AppHandle) -> Vec<&'static str> {
    KEYS.iter()
        .filter(|(k, _)| app.global_shortcut().is_registered(*k))
        .map(|(k, _)| *k)
        .collect()
}
pub fn init(app: &AppHandle) {
    let file = monitoring::data_dir().join("shortcuts.json");
    if let Some(saved) = std::fs::read(file)
        .ok()
        .and_then(|v| serde_json::from_slice::<Vec<String>>(&v).ok())
    {
        for key in saved {
            if let Err(e) = toggle(app, &key, true) {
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
) -> Result<Value, String> {
    if window.label() != "main" {
        return Err("Main window required".into());
    }
    let app = window.app_handle();
    if let (Some(key), Some(value)) = (key, enabled) {
        let before = app.global_shortcut().is_registered(key.as_str());
        toggle(app, &key, value)?;
        let file = monitoring::data_dir().join("shortcuts.json");
        let tmp = file.with_extension("tmp");
        if let Err(e) = std::fs::write(&tmp, json!(registered(app)).to_string())
            .and_then(|_| std::fs::rename(tmp, file))
        {
            let _ = toggle(app, &key, before);
            return Err(e.to_string());
        }
    }
    Ok(json!(registered(app)))
}
