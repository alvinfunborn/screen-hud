use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use once_cell::sync::Lazy;
use log::{info, warn, error};
use tauri::{WebviewWindow, Wry};

use crate::app::AppState;
use crate::monitor::{monitor, MonitorInfo};

// 一个简单的窗口池：按 monitor.id 维护可复用的 overlay host 窗口队列
// 设计目标：
// - 预创建每屏 N 个 host（默认 2），隐藏并设置好尺寸与位置
// - create 时从池借出一个，导航到插件 URL，并赋予唯一 label 保存到 OverlayState（与 hud 绑定）
// - close 时隐藏并清空到 about:blank，将窗口归还到对应屏幕池

static POOL: Lazy<Mutex<HashMap<usize, VecDeque<WebviewWindow>>>> = Lazy::new(|| Mutex::new(HashMap::new()));

pub struct OverlayPool;

impl OverlayPool {
    // 预创建所有显示器的overlay窗口
    pub fn pre_create_all_monitors() -> Result<(), String> {
        info!("[OverlayPool::pre_create_all_monitors] Starting pre-creation for all monitors...");
        
        let monitors = match monitor::list_monitors() {
            Ok(m) => m,
            Err(e) => {
                error!("[OverlayPool::pre_create_all_monitors] Failed to get monitors: {}", e);
                return Err(format!("Failed to get monitors: {}", e));
            }
        };
        
        info!("[OverlayPool::pre_create_all_monitors] Found {} monitors: {:?}", monitors.len(), monitors);
        
        for monitor in &monitors {
            info!("[OverlayPool::pre_create_all_monitors] Processing monitor {}: {:?}", monitor.id, monitor);
            if let Err(e) = Self::pre_create_for_monitor(monitor) {
                error!("[OverlayPool::pre_create_all_monitors] Failed to pre-create for monitor {}: {}", monitor.id, e);
                // 继续创建其他显示器，不因为一个失败而停止
            }
        }
        
        let final_status = Self::get_pool_status();
        info!("[OverlayPool::pre_create_all_monitors] Pre-creation completed for {} monitors. Final pool status: {:?}", monitors.len(), final_status);
        Ok(())
    }
    
    // 为指定显示器预创建overlay窗口
    pub fn pre_create_for_monitor(monitor: &MonitorInfo) -> Result<(), String> {
        info!("[OverlayPool::pre_create_for_monitor] Pre-creating overlay for monitor {}", monitor.id);
        
        let mut map = POOL.lock().unwrap();
        let queue = map.entry(monitor.id).or_insert_with(VecDeque::new);
        
        // 检查是否已经预创建过
        if !queue.is_empty() {
            info!("[OverlayPool::pre_create_for_monitor] Monitor {} already has pre-created overlays (count: {})", monitor.id, queue.len());
            return Ok(());
        }
        
        info!("[OverlayPool::pre_create_for_monitor] Monitor {} pool is empty, starting pre-creation", monitor.id);
        
        // 预创建1个overlay窗口（固定数量）
        const PRE_CREATE_COUNT: usize = 1;
        for i in 0..PRE_CREATE_COUNT {
            info!("[OverlayPool::pre_create_for_monitor] Creating overlay {} for monitor {}", i + 1, monitor.id);
            match Self::create_one_host_for_monitor(monitor) {
                Some(window) => {
                    queue.push_back(window);
                    info!("[OverlayPool::pre_create_for_monitor] Pre-created overlay {} for monitor {} (total: {})", i + 1, monitor.id, queue.len());
                }
                None => {
                    error!("[OverlayPool::pre_create_for_monitor] Failed to pre-create overlay {} for monitor {}", i + 1, monitor.id);
                    return Err(format!("Failed to pre-create overlay {} for monitor {}", i + 1, monitor.id));
                }
            }
        }
        
        info!("[OverlayPool::pre_create_for_monitor] Successfully pre-created {} overlays for monitor {}. Queue size: {}", PRE_CREATE_COUNT, monitor.id, queue.len());
        Ok(())
    }

    // 按需创建一个 host 并加入池
    fn create_one_host_for_monitor(m: &MonitorInfo) -> Option<WebviewWindow> {
        info!("[OverlayPool::create_one_host_for_monitor] Starting creation for monitor {}", m.id);
        
        // 获取全局应用状态
        let app = match AppState::get_global() { 
            Ok(a) => a, 
            Err(e) => { 
                error!("[OverlayPool] get app failed: {}", e); 
                return None; 
            } 
        };
        
        let handle = app.handle.clone();
        let name = format!("overlay_host_{}_{}", m.id, rand_suffix());
        info!("[OverlayPool::create_one_host_for_monitor] Window name: {}", name);
        
        let lw = m.width as f64 / m.scale_factor;
        let lh = m.height as f64 / m.scale_factor;
        info!("[OverlayPool::create_one_host_for_monitor] Creating builder with size {}x{}", lw, lh);
        
        // 使用更安全的窗口创建方式
        let builder = tauri::WebviewWindowBuilder::<Wry, tauri::AppHandle<Wry>>::new(
            &handle,
            &name,
            tauri::WebviewUrl::App("overlay.html".into()),
        )
        .title("OverlayHost")
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .inner_size(lw, lh)
        .resizable(false)
        .visible(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .center(); // 先居中，避免位置设置失败
        
        info!("[OverlayPool::create_one_host_for_monitor] About to call builder.build()...");
        
        // 尝试创建窗口
        match builder.build() {
            Ok(w) => {
                info!("[OverlayPool::create_one_host_for_monitor] Window created successfully, setting position...");
                
                // 设置位置，如果失败则记录警告但不阻止窗口创建
                if let Err(e) = w.set_position(tauri::PhysicalPosition::new(m.x, m.y)) {
                    warn!("[OverlayPool::create_one_host_for_monitor] Failed to set position for monitor {}: {}", m.id, e);
                } else {
                    info!("[OverlayPool::create_one_host_for_monitor] Position set successfully");
                }
                
                info!("[OverlayPool::create_one_host_for_monitor] Window creation completed for monitor {}", m.id);
                Some(w)
            }
            Err(e) => { 
                error!("[OverlayPool] create host failed for monitor {}: {}", m.id, e); 
                None 
            }
        }
    }

    pub fn acquire(m: &MonitorInfo) -> Option<WebviewWindow> {
        info!("[OverlayPool::acquire] Starting acquire for monitor {}", m.id);
        let mut map = POOL.lock().unwrap();
        if let Some(q) = map.get_mut(&m.id) {
            let win = q.pop_front();
            if win.is_none() {
                warn!("[OverlayPool] pool empty for monitor {}", m.id);
            } else {
                info!("[OverlayPool::acquire] Got window from pool for monitor {}", m.id);
            }
            return win;
        }
        // 没有池/池空则即时创建一个
        info!("[OverlayPool::acquire] No pool exists for monitor {}, creating new host...", m.id);
        drop(map);
        if let Some(w) = Self::create_one_host_for_monitor(m) {
            let mut map2 = POOL.lock().unwrap();
            let _q = map2.entry(m.id).or_insert_with(VecDeque::new);
            info!("[OverlayPool] on-demand host created for monitor {}", m.id);
            Some(w)
        } else {
            error!("[OverlayPool::acquire] Failed to create host for monitor {}", m.id);
            None
        }
    }

    pub fn release(monitor_id: usize, win: WebviewWindow) {
        let mut map = POOL.lock().unwrap();
        let q = map.entry(monitor_id).or_insert_with(VecDeque::new);
        let _ = win.hide();
        if let Ok(url) = tauri::Url::parse("about:blank") { let _ = win.navigate(url); }
        q.push_back(win);
        info!("[OverlayPool] released host back to monitor {} (pool size={})", monitor_id, q.len());
    }
    
    // 获取池状态信息
    pub fn get_pool_status() -> HashMap<usize, usize> {
        let map = POOL.lock().unwrap();
        map.iter().map(|(monitor_id, queue)| (*monitor_id, queue.len())).collect()
    }
}

fn rand_suffix() -> u32 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().subsec_nanos() }


