use log::{error, info};
use tauri::{Emitter, Manager};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::{config, monitor::{MonitorInfo, screen_shot}};

use once_cell::sync::Lazy;

pub struct MonitoringSupervisor {
    tasks: Mutex<HashMap<String, (std::thread::JoinHandle<()>, Arc<AtomicBool>)>>,
}

impl MonitoringSupervisor {
    pub fn global() -> &'static MonitoringSupervisor {
        static SUP: Lazy<MonitoringSupervisor> = Lazy::new(|| MonitoringSupervisor { tasks: Mutex::new(HashMap::new()) });
        &SUP
    }

    fn key(hud: &str, monitor_id: usize) -> String { format!("{}_{}", hud, monitor_id) }

    pub fn start(&self, hud: String, monitor: MonitorInfo) {
        let key = Self::key(&hud, monitor.id as usize);
        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_in_thread = stop_flag.clone();
        let handle = std::thread::spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            let interval = config::get_config()
                .and_then(|c| c.monitoring)
                .map(|m| m.interval)
                .unwrap_or(16);
            loop {
                if stop_in_thread.load(Ordering::Relaxed) { break; }
                cal(hud.clone(), monitor.clone());
                if interval > 0 {
                    let ms = if interval < 8 { 8 } else { interval };
                    std::thread::sleep(std::time::Duration::from_millis(ms));
                }
            }
        });

        let mut map = self.tasks.lock().unwrap();
        if let Some((old, flag)) = map.remove(&key) {
            flag.store(true, Ordering::Relaxed);
            let _ = old.join();
        }
        map.insert(key, (handle, stop_flag));
    }

    pub fn stop(&self, hud: &str, monitor_id: usize) {
        let key = Self::key(hud, monitor_id);
        let mut map = self.tasks.lock().unwrap();
        if let Some((handle, flag)) = map.remove(&key) {
            flag.store(true, Ordering::Relaxed);
            let _ = handle.join();
        }
    }

    pub fn stop_all(&self) {
        let mut map = self.tasks.lock().unwrap();
        for (_k, (handle, flag)) in map.drain() {
            flag.store(true, Ordering::Relaxed);
            let _ = handle.join();
        }
    }
}

pub fn start_monitoring(monitor: MonitorInfo, hud: String) {
    crate::overlay::overlay::create_overlay_window(&hud, &monitor);
    MonitoringSupervisor::global().start(hud, monitor);
}

pub fn stop_monitoring(monitor: &MonitorInfo, hud: &str) {
    crate::overlay::overlay::close_overlay_window(hud, monitor.id as usize);
    MonitoringSupervisor::global().stop(hud, monitor.id as usize);
}

pub fn stop_all_monitoring() { MonitoringSupervisor::global().stop_all(); }

fn cal(hud: String, monitor: MonitorInfo) {
    // 截图
    let screenshot_start = std::time::Instant::now();
    let image_result: Result<screen_shot::Image, String> = screen_shot::capture_monitor_image(&monitor);
    let screenshot_elapsed_ms = screenshot_start.elapsed().as_millis();
    info!("[perf] screenshot {} ms", screenshot_elapsed_ms);

    match image_result {
        Ok(image) => {
            // 插件调度：调用 Python on_screenshot
            if let Some(result) = crate::plugin::call_on_screenshot(&hud, &image) {
                match result {
                    Ok(value) => {
                        if let Ok(app) = crate::app::AppState::get_global() {
                            let win_name = format!("overlay_{}_{}", hud, monitor.id);
                            if let Some(win) = app.handle.get_webview_window(&win_name) {
                                let _ = win.emit("message", value);
                            }
                        }
                    }
                    Err(e) => { error!("[cal] plugin on_screenshot error: {}", e); }
                }
            }
        }
        Err(e) => { error!("[cal] screen shot failed: {}", e); }
    }
}
