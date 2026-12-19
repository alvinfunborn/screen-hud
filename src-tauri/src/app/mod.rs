use log::{error, info};
use tauri::Manager;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};

mod shortcuts;
mod tray;

mod app_builder;
mod app_state;
mod panic_handler;
pub use app_state::AppState;

use crate::config;
use crate::utils::logger;

const LOG_LEVEL: &str = "debug";

pub fn run() {
    // 自动切换到 exe 所在目录, 为了解决windows自动启动时workding directory读取不到配置文件的问题
    if !cfg!(debug_assertions) {
        if let Ok(exe_path) = std::env::current_exe() {
            if let Some(exe_dir) = exe_path.parent() {
                let _ = std::env::set_current_dir(exe_dir);
            }
        }
    }
    // Initialize config first
    let cfg = config::init_config();

    // Initialize logger
    let log_level = cfg
        .system
        .as_ref()
        .and_then(|s| s.log_level.clone())
        .unwrap_or_else(|| LOG_LEVEL.to_string());
    let _ = logger::init_logger(log_level);
    // 让 Tauri/WebView2 使用默认配置，避免多 WebView 窗口时环境变量互相干扰

    // Initialize COM
    unsafe {
        let result = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        if result.is_err() {
            error!("COM initialize failed: {:?}", result.message());
        } else {
            info!("COM initialized (APARTMENTTHREADED)");
        }
    }

    // Initialize app
    let mut builder = app_builder::create_app_builder();
    // Setup application
    builder = builder.setup(move |app| {
        info!("=== application started ===");
        info!("debug mode: {}", cfg!(debug_assertions));

        let app_handle = app.handle();

        // Setup system tray
        if let Err(e) = tray::setup_tray(app_handle) {
            log::warn!("Tray unavailable: {e}");
        }

        // Setup main window
        let main_window = app_handle.get_webview_window("main").unwrap();

        // 设置全局App实例
        let app_state = AppState {
            main_window: main_window.clone(),
        };
        AppState::set_global(app_state).expect("Failed to set global app instance");
        info!("[✓] global app instance set");

        // Initialize panic handler
        panic_handler::setup_panic_handler(app_handle.clone());
        info!("[✓] panic handler initialized");

        crate::system::monitoring::initialize()?;
        shortcuts::init(app_handle);
        info!("=== application initialized ===");
        Ok(())
    });

    // Build and run application
    let app = builder
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|_app_handle, event| {
        if let tauri::RunEvent::Exit = event {
            info!("application is exiting, cleaning up resources...");

            unsafe {
                CoUninitialize();
                info!("[✓] COM uninitialized");
            }
            // 确保监控线程退出
            crate::system::monitoring::stop_all_monitoring();
        }
    });
}

pub fn capture_indicator(active: bool) {
    if let Ok(win) = AppState::get_main_window() {
        if let Some(tray) = win.app_handle().tray_by_id("screenhud") {
            if let Ok(icon) =
                tauri::image::Image::from_bytes(include_bytes!("../../icons/icon.ico"))
            {
                let (w, h) = (icon.width(), icon.height());
                let mut rgba = icon.rgba().to_vec();
                if active {
                    for (i, pixel) in rgba.chunks_exact_mut(4).enumerate() {
                        let dx = (i as u32 % w) as f32 / w as f32 - 0.72;
                        let dy = (i as u32 / w) as f32 / h as f32 - 0.72;
                        let r = dx * dx + dy * dy;
                        if r < 0.075 {
                            pixel.copy_from_slice(if r < 0.046 {
                                &[245, 64, 45, 255]
                            } else {
                                &[255, 255, 255, 255]
                            });
                        }
                    }
                }
                let _ = tray.set_icon(Some(tauri::image::Image::new_owned(rgba, w, h)));
            }
            let _ = tray.set_tooltip(Some(if active {
                "Screen HUD • 屏幕输入已启用 / Screen input active"
            } else {
                "Screen HUD"
            }));
        }
    }
}
