use crate::{monitor::{monitor, MonitorInfo}, system::monitoring};
use log::{info, error};
use std::collections::HashMap;

#[tauri::command]
pub fn get_monitors() -> Vec<MonitorInfo> {
    let t0 = std::time::Instant::now();
    info!("[command] get_monitors enter");
    let res = monitor::list_monitors().unwrap();
    let dt = t0.elapsed().as_millis();
    info!("[command] get_monitors ok: {} monitors ({} ms)", res.len(), dt);
    res
}

#[tauri::command]
pub fn list_plugins() -> Vec<String> {
    let t0 = std::time::Instant::now();
    info!("[command] list_plugins enter");
    let res = crate::plugin::list_loaded_plugins();
    let dt = t0.elapsed().as_millis();
    info!("[command] list_plugins ok: {} items ({} ms)", res.len(), dt);
    res
}

#[tauri::command]
pub fn is_plugin_ready(hud: String) -> bool {
    let t0 = std::time::Instant::now();
    info!("[command] is_plugin_ready enter: {}", hud);
    let res = crate::plugin::is_plugin_ready(&hud);
    let dt = t0.elapsed().as_millis();
    info!("[command] is_plugin_ready ok: {} -> {} ({} ms)", hud, res, dt);
    res
}

#[tauri::command]
pub fn get_overlay_pool_status() -> HashMap<usize, usize> {
    let t0 = std::time::Instant::now();
    info!("[command] get_overlay_pool_status enter");
    let res = crate::overlay::OverlayPool::get_pool_status();
    let dt = t0.elapsed().as_millis();
    info!("[command] get_overlay_pool_status ok: {:?} ({} ms)", res, dt);
    res
}

#[tauri::command]
pub fn manually_pre_create_overlays() -> Result<HashMap<usize, usize>, String> {
    let t0 = std::time::Instant::now();
    info!("[command] manually_pre_create_overlays enter");
    
    match crate::overlay::OverlayPool::pre_create_all_monitors() {
        Ok(()) => {
            let status = crate::overlay::OverlayPool::get_pool_status();
            let dt = t0.elapsed().as_millis();
            info!("[command] manually_pre_create_overlays ok: {:?} ({} ms)", status, dt);
            Ok(status)
        }
        Err(e) => {
            let dt = t0.elapsed().as_millis();
            error!("[command] manually_pre_create_overlays failed: {} ({} ms)", e, dt);
            Err(e)
        }
    }
}

#[tauri::command]
pub fn start_monitoring(monitor: MonitorInfo, hud: String) {
    let t0 = std::time::Instant::now();
    info!(
        "[command] start_monitoring enter: hud={}, monitor={} ({}x{} @({}, {}))",
        hud,
        monitor.id,
        monitor.width,
        monitor.height,
        monitor.x,
        monitor.y
    );

    // 后端保护：插件未就绪时，不允许启动，避免前端绕过校验造成误启动
    if !crate::plugin::is_plugin_ready(&hud) {
        info!("[command] start_monitoring blocked: plugin not ready: {}", hud);
        return;
    }

    monitoring::start_monitoring(monitor, hud);
    let dt = t0.elapsed().as_millis();
    info!("[command] start_monitoring ok ({} ms)", dt);
}

#[tauri::command]
pub fn stop_monitoring(monitor: MonitorInfo, hud: String) {
    let t0 = std::time::Instant::now();
    info!("[command] stop_monitoring enter: hud={}, monitor={}", hud, monitor.id);
    monitoring::stop_monitoring(&monitor, &hud);
    let dt = t0.elapsed().as_millis();
    info!("[command] stop_monitoring ok ({} ms)", dt);
}

#[tauri::command]
pub fn get_plugin_info(hud: String) -> Result<serde_json::Value, String> {
    let t0 = std::time::Instant::now();
    info!("[command] get_plugin_info enter: {}", hud);
    
    match crate::plugin::plugin::get_plugin_info(&hud) {
        Some(result) => {
            let dt = t0.elapsed().as_millis();
            match result {
                Ok(info) => {
                    info!("[command] get_plugin_info ok: {} ({} ms)", hud, dt);
                    Ok(info)
                }
                Err(e) => {
                    let dt = t0.elapsed().as_millis();
                    error!("[command] get_plugin_info failed: {} ({}) ({} ms)", hud, e, dt);
                    Err(e.to_string())
                }
            }
        }
        None => {
            let dt = t0.elapsed().as_millis();
            error!("[command] get_plugin_info failed: plugin not found: {} ({} ms)", hud, dt);
            Err("Plugin not found".to_string())
        }
    }
}