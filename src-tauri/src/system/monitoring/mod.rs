use log::{error, info};
use tauri::{Emitter, Manager};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::api::emitter;
use crate::{config, monitor::{MonitorInfo, screen_shot}, plugin::plugin::get_plugin_interval};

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
            
            // 优先使用插件的interval接口，如果没有则使用全局配置
            let interval = get_plugin_interval(&hud)
                .or_else(|| {
                    config::get_config()
                        .and_then(|c| c.monitoring)
                        .map(|m| m.interval)
                })
                .unwrap_or(16);
            
            info!("[MonitoringSupervisor] Using interval: {} ms for plugin: {}", interval, hud);
            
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

    // 停止指定显示器上的所有监控
    pub fn stop_all_on_monitor(&self, monitor_id: usize) {
        let mut map = self.tasks.lock().unwrap();
        let mut keys_to_remove = Vec::new();
        
        // 找到所有在指定显示器上的监控任务
        for (key, (_handle, _flag)) in map.iter() {
            if key.ends_with(&format!("_{}", monitor_id)) {
                keys_to_remove.push(key.clone());
            }
        }
        
        // 停止并移除这些任务
        for key in keys_to_remove {
            if let Some((handle, flag)) = map.remove(&key) {
                info!("[MonitoringSupervisor] Stopping monitoring task: {}", key);
                flag.store(true, Ordering::Relaxed);
                let _ = handle.join();
            }
        }
        
        info!("[MonitoringSupervisor] Stopped all monitoring tasks on monitor {}", monitor_id);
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
    info!("[start_monitoring] Starting monitoring for hud '{}' on monitor {}", hud, monitor.id);
    
    // 在启动新监控前，先停止同一显示器上的所有其他监控
    info!("[start_monitoring] Stopping all existing monitoring on monitor {}", monitor.id);
    MonitoringSupervisor::global().stop_all_on_monitor(monitor.id as usize);
    
    // 关闭同一显示器上的所有overlay窗口
    info!("[start_monitoring] Closing all existing overlays on monitor {}", monitor.id);
    crate::overlay::overlay::close_all_overlays_on_monitor(monitor.id as usize);
    
    // 创建新的overlay窗口并启动监控
    info!("[start_monitoring] Creating new overlay window and starting monitoring");
    crate::overlay::overlay::create_overlay_window(&hud, &monitor);
    MonitoringSupervisor::global().start(hud.clone(), monitor.clone());
    
    info!("[start_monitoring] Monitoring started successfully for hud '{}' on monitor {}", hud, monitor.id);
}

pub fn stop_monitoring(monitor: &MonitorInfo, hud: &str) {
    crate::overlay::overlay::close_overlay_window(hud, monitor.id as usize);
    MonitoringSupervisor::global().stop(hud, monitor.id as usize);
    
    // 注意：不清理DirectX资源，让资源管理器保留以便复用
    // 资源会在应用退出时统一清理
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
                        if let Ok(value_str) = serde_json::to_string(&value) {
                            emitter::emit_message_to_overlay(&hud, monitor.id as usize, &value_str);
                        }
                    }
                    Err(e) => { error!("[cal] plugin on_screenshot error: {}", e); }
                }
            }
        }
        Err(e) => { error!("[cal] screen shot failed: {}", e); }
    }
}
