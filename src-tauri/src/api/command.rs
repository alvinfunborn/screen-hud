use crate::system::monitoring;
use serde_json::{json, Value};

#[tauri::command]
pub async fn open_plugins(window: tauri::WebviewWindow) -> Result<(), String> {
    if window.label() != "main" {
        return Err("Main window required".into());
    }
    let dir = crate::plugin::primary_directory().ok_or("Cannot locate plugins folder")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let explorer = std::env::var_os("SystemRoot").ok_or("Cannot locate Explorer")?;
    std::process::Command::new(std::path::PathBuf::from(explorer).join("explorer.exe"))
        .arg(dir)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn host(window: tauri::WebviewWindow, request: Value) -> Result<Value, String> {
    if window.label() != "main" {
        return Err("Main window required".into());
    }
    if matches!(
        request["op"].as_str(),
        Some(
            "policy"
                | "runtime_check"
                | "runtime_done"
                | "begin_anchor"
                | "anchor"
                | "end_anchor"
                | "page_status"
                | "ready"
                | "shutdown"
        )
    ) {
        return Err("Internal command".into());
    }
    monitoring::request(request).await
}

#[tauri::command]
pub async fn overlay_ready(window: tauri::WebviewWindow) -> Result<(), String> {
    if !window.label().starts_with("surface-") {
        return Err("Overlay window required".into());
    }
    monitoring::request(json!({"op":"ready","label":window.label()}))
        .await
        .map(|_| ())
}

#[tauri::command]
pub async fn page_status(
    window: tauri::WebviewWindow,
    id: u64,
    state: String,
) -> Result<(), String> {
    if !window.label().starts_with("surface-") {
        return Err("Overlay window required".into());
    }
    monitoring::request(json!({"op":"page_status","label":window.label(),"id":id,"state":state}))
        .await
        .map(|_| ())
}
