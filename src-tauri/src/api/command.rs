use crate::{monitor::{monitor, MonitorInfo}, system::monitoring};
use log::info;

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
pub fn start_monitoring(monitor: MonitorInfo, hud: String) {
    let t0 = std::time::Instant::now();
    info!("[command] start_monitoring enter: hud={}, monitor={} ({}x{} @({}, {}))", hud, monitor.id, monitor.width, monitor.height, monitor.x, monitor.y);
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