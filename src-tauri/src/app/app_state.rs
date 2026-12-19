use std::sync::Mutex;

use once_cell::sync::Lazy;
use tauri::WebviewWindow;

static APP: Lazy<Mutex<Option<AppState>>> = Lazy::new(|| Mutex::new(None));

#[derive(Clone)]
pub struct AppState {
    pub main_window: WebviewWindow,
}

impl AppState {
    /// 设置全局App实例
    pub fn set_global(app: AppState) -> Result<(), Box<dyn std::error::Error>> {
        let mut app_guard = APP
            .lock()
            .map_err(|e| format!("Failed to lock app mutex: {}", e))?;
        *app_guard = Some(app);
        Ok(())
    }

    /// 获取全局App实例
    pub fn get_global() -> Result<AppState, Box<dyn std::error::Error>> {
        let app_guard = APP
            .lock()
            .map_err(|e| format!("Failed to lock app mutex: {}", e))?;
        app_guard
            .clone()
            .ok_or_else(|| "App not initialized".into())
    }

    /// 获取全局MainWindow
    pub fn get_main_window() -> Result<WebviewWindow, Box<dyn std::error::Error>> {
        Self::get_global().map(|app| app.main_window)
    }
}
