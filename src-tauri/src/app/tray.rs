use tauri::{
    image::Image,
    menu::{MenuBuilder, MenuItemBuilder},
    tray::{TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager,
};

pub(super) fn restore(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

pub fn setup_tray(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let menu = MenuBuilder::new(app)
        .item(&MenuItemBuilder::with_id("hud-open", "打开 / Open Screen HUD").build(app)?)
        .item(&MenuItemBuilder::with_id("hud-hide", "显示或隐藏 / Show or hide").build(app)?)
        .item(&MenuItemBuilder::with_id("hud-stop", "全部停止 / Stop all").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("hud-exit", "退出 / Quit Screen HUD").build(app)?)
        .build()?;
    TrayIconBuilder::with_id("screenhud")
        .tooltip("Screen HUD")
        .menu(&menu)
        .icon(Image::from_bytes(include_bytes!("../../icons/icon.ico"))?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "hud-open" => restore(app),
            "hud-hide" => super::shortcuts::dispatch("toggle_layers"),
            "hud-stop" => {
                tauri::async_runtime::spawn(async {
                    if let Err(e) =
                        crate::system::monitoring::request(serde_json::json!({"op":"stop_all"}))
                            .await
                    {
                        log::warn!("Stop all failed: {e}");
                    }
                });
            }
            "hud-exit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: tauri::tray::MouseButton::Left,
                    button_state: tauri::tray::MouseButtonState::Up,
                    ..
                }
            ) {
                restore(tray.app_handle())
            }
        })
        .build(app)?;
    Ok(())
}
