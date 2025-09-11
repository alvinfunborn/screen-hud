use log::{error, info};
use tauri::{Manager, Emitter};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};

mod tray;
mod autostart;
mod panic_handler;
mod app_builder;
mod app_state;
pub use app_state::AppState;

use crate::python::python_env;
use crate::utils::logger;
use crate::config;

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
    let log_level = cfg.system.as_ref().and_then(|s| s.log_level.clone()).unwrap_or_else(|| LOG_LEVEL.to_string());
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
        tray::setup_tray(&app_handle).expect("Failed to setup system tray");

        // Setup main window
        let main_window = app_handle.get_webview_window("main").unwrap();

        // 设置全局App实例
        let app_state = AppState {
            handle: app_handle.clone(),
            main_window: main_window.clone(),
        };
        AppState::set_global(app_state).expect("Failed to set global app instance");
        info!("[✓] global app instance set");

        // Initialize panic handler
        panic_handler::setup_panic_handler(app_handle.clone());
        info!("[✓] panic handler initialized");

        // set autostart
        autostart::set_auto_start(&app_handle).expect("Failed to setup auto start");
        info!("[✓] auto start setup");

        // 1) 异步加载插件（仅注册）
        std::thread::spawn(move || {
            let dirs = crate::plugin::plugin_state::candidate_plugins_dirs();
            info!("[plugins] scan candidates: {:?}", dirs);
            
            match crate::plugin::load_all_plugins() {
                Ok(list) => info!("[✓] plugins loaded (registered): {:?}", list),
                Err(e) => error!("load_all_plugins failed: {}", e),
            }
        });
        
        // 1.5) 预创建所有显示器的overlay窗口
        info!("[overlay] Starting pre-creation of overlay windows for all monitors...");
        match crate::overlay::OverlayPool::pre_create_all_monitors() {
            Ok(()) => {
                let status = crate::overlay::OverlayPool::get_pool_status();
                info!("[✓] overlay windows pre-created successfully: {:?}", status);
            }
            Err(e) => {
                error!("[overlay] Failed to pre-create overlay windows: {}", e);
                // 不因为overlay预创建失败而阻止应用启动
            }
        }

        // 2) 同步初始化 Python 环境 -> 然后初始化插件
        std::thread::spawn(move || {
            // 同步初始化Python环境（阻塞直到完成）
            match python_env::initialize_python_environment() {
                Ok(_) => {
                    info!("[✓] python environment initialized successfully");
                    
                    // Python环境就绪后，初始化所有插件
                    crate::plugin::init_all_plugins();
                    info!("[✓] all plugins initialized");
                }
                Err(e) => {
                    error!("python environment initialization failed: {}", e);
                    error!("[✗] skipping plugin initialization due to python env failure");
                }
            }
        });

        // 3) 延迟预创建overlay窗口，确保Tauri环境完全就绪
        let app_handle_clone = app_handle.clone();
        std::thread::spawn(move || {
            // 等待一段时间确保Tauri环境完全就绪
            std::thread::sleep(std::time::Duration::from_millis(2000));
            info!("[overlay] Delayed pre-creation of overlay windows...");
            
            match crate::overlay::OverlayPool::pre_create_all_monitors() {
                Ok(()) => {
                    let status = crate::overlay::OverlayPool::get_pool_status();
                    info!("[✓] overlay windows pre-created successfully (delayed): {:?}", status);
                    
                    // 通知前端overlay池已就绪
                    if let Some(main_window) = app_handle_clone.get_webview_window("main") {
                        let _ = main_window.emit("overlay_pool_ready", status);
                    }
                }
                Err(e) => {
                    error!("[overlay] Failed to pre-create overlay windows (delayed): {}", e);
                }
            }
        });

        info!("=== application initialized ===");
        Ok(())
    });

    // Build and run application
    let app = builder
        .build(tauri::generate_context!("Tauri.toml"))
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
            
            // 清理所有显示器的DirectX资源
            info!("[cleanup] Cleaning up DirectX resources for all monitors...");
            crate::monitor::screen_shot::cleanup_all_monitor_resources();
            info!("[✓] DirectX resources cleaned up");
        }
    });
}
