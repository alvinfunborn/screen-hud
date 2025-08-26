use std::collections::HashMap;
use std::sync::Mutex;
use once_cell::sync::Lazy;
use tauri::WebviewWindow;

static OVERLAY_WINDOWS: Lazy<Mutex<HashMap<String, WebviewWindow>>> = Lazy::new(|| Mutex::new(HashMap::new()));

pub struct OverlayState;

impl OverlayState {
    pub fn get_window(name: &str) -> Option<WebviewWindow> {
        OVERLAY_WINDOWS.lock().unwrap().get(name).cloned()
    }

    pub fn set_window(name: String, window: WebviewWindow) {
        OVERLAY_WINDOWS.lock().unwrap().insert(name, window);
    }

    pub fn remove_window(name: &str) {
        OVERLAY_WINDOWS.lock().unwrap().remove(name);
    }
    
    // 获取所有overlay窗口
    pub fn get_all_windows() -> HashMap<String, WebviewWindow> {
        OVERLAY_WINDOWS.lock().unwrap().clone()
    }
}