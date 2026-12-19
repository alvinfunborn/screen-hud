use tauri::{Manager, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;

use crate::api::command;

pub fn create_app_builder() -> tauri::Builder<tauri::Wry> {
    tauri::Builder::default()
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_positioner::init())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            crate::app::tray::restore(app);
        }))
        .invoke_handler(tauri::generate_handler![
            command::host,
            crate::api::updates::updates,
            super::shortcuts::shortcuts,
            crate::plugin::registry::registry,
            crate::plugin::runtime::runtime,
            command::overlay_ready,
            command::page_status,
            crate::api::picker::pick_region,
            crate::api::picker::preview_anchor,
            crate::api::picker::picker_ready,
            crate::api::picker::finish_selection,
            command::open_plugins,
        ])
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { .. } = event {
                // 仅当主窗口关闭时退出整个应用；其他窗口（如 overlay）允许正常关闭
                if window.label() == "main" {
                    let _ = std::panic::catch_unwind(|| {
                        crate::system::monitoring::stop_all_monitoring();
                    });
                    let _ = window.app_handle().exit(0);
                }
            }
        })
}
