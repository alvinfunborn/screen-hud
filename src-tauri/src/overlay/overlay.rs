use log::{error, info, warn};
use tauri::{Emitter, Manager, Url};
use windows::Win32::{
    Foundation::HWND,
    Graphics::Dwm::{DwmSetWindowAttribute, DWMWINDOWATTRIBUTE},
    UI::WindowsAndMessaging::{
        GetWindowLongW, SetWindowLongW, GWL_EXSTYLE, WS_EX_TRANSPARENT, WS_EX_LAYERED,
        SetWindowPos, HWND_TOPMOST, HWND_NOTOPMOST, SWP_NOMOVE, SWP_NOSIZE, SWP_NOACTIVATE, SWP_SHOWWINDOW,
        SetWindowDisplayAffinity, WINDOW_DISPLAY_AFFINITY, WDA_EXCLUDEFROMCAPTURE,
    },
};

use crate::{app::AppState, monitor::MonitorInfo, overlay::OverlayState};
// 不再在创建时下发样式，前端会在初始化时 invoke 获取

pub fn create_overlay_window(
    hud: &str,
    monitor: &MonitorInfo,
) {
    info!("[create_overlay_window] Starting overlay window creation...");
    info!("[create_overlay_window] Monitor info: monitor={:?}", monitor);
    
    let monitor_id = monitor.id;
    let window_name = format!("overlay_{}_{}", hud, monitor_id);
    // 如果已存在，先关闭
    if let Some(existing_window) = AppState::get_global().unwrap().handle.get_webview_window(&window_name) {
        warn!("[create_overlay_window] close existing window: {}", window_name);
        if let Err(e) = existing_window.close() {
            error!(
                "[create_overlay_window] close existing window failed: {}",
                e
            );
        }
    }

    let width = monitor.width as f64 / monitor.scale_factor;
    let height = monitor.height as f64 / monitor.scale_factor;
    // 使用完整的 monitor 尺寸，确保全屏显示
    let window_width = monitor.width as f64;
    let window_height = monitor.height as f64;
    let position_x = monitor.x;
    let position_y = monitor.y;
    info!(
        "[create_overlay_window] Calculated dimensions: position({}, {}), size({}x{}), scale_factor: {}",
        position_x, position_y, window_width, window_height, monitor.scale_factor
    );
    
    info!("[create_overlay_window] Building window...");
    
    // 添加更多日志来诊断build过程
    info!("[create_overlay_window] About to create WebviewWindowBuilder...");
    
    info!("[create_overlay_window] WebviewWindowBuilder created, calling build()...");
    
    let app_state = AppState::get_global().unwrap();
    let handle = app_state.handle.clone();
    
    // 先解析插件 URL（外部页面，用户可自定义）
    let plugin_url = if let Some(u) = resolve_plugin_html_url(hud) {
        info!("[create_overlay_window] Using external plugin HTML: {}", u);
        u
    } else {
        warn!("[create_overlay_window] Plugin HTML not found for '{}', abort creating overlay", hud);
        if let Ok(app) = AppState::get_global() {
            let msg = format!("插件 '{}' 的 HUD 页面未配置。请创建: plugins/{}/screen_hud.html", hud, hud);
            let _ = app.main_window.emit("toast", msg);
        }
        return;
    };

    // 构建时使用应用内简单页面，避免外部依赖和 feature 限制
    let initial_url = tauri::WebviewUrl::External("about:blank".parse().unwrap());

    info!("[create_overlay_window] Creating WebviewWindowBuilder with URL: {:?}", initial_url);

    let handle_cloned = handle.clone();
    let window_name_cloned = window_name.clone();
    let plugin_url_cloned = plugin_url.clone();

    info!("[create_overlay_window] Dispatch build to main thread...");
    let _ = handle.run_on_main_thread(move || {
        info!("[create_overlay_window][main] getting pre-defined overlay window...");
        let window = match handle_cloned.get_webview_window("overlay_template") {
            Some(w) => w,
            None => { error!("[create_overlay_window][main] overlay_template window not found"); return; }
        };
 
        info!("[create_overlay_window][main] Window created successfully");
 
         // 设置窗口属性
         if let Err(e) = window.set_size(tauri::PhysicalSize::new(window_width, window_height)) { 
             warn!("[create_overlay_window][main] set_size failed: {}", e); 
         }
         if let Err(e) = window.set_position(tauri::PhysicalPosition::new(position_x, position_y)) { 
             warn!("[create_overlay_window][main] set_position failed: {}", e); 
         }
         info!("[create_overlay_window][main] Window size set to {}x{}, position set to ({}, {})", 
             window_width, window_height, position_x, position_y);
         if let Err(e) = window.set_title(&window_name_cloned) { 
             warn!("[create_overlay_window][main] set_title failed: {}", e); 
         }
 
         // 显示窗口
         if let Err(e) = window.show() { 
             warn!("[create_overlay_window][main] Failed to show window: {}", e); 
         } else {
             info!("[create_overlay_window][main] Window shown successfully");
         }
 
         // 延迟导航到插件页面，确保窗口完全加载
         let window_cloned = window.clone();
         let plugin_url_cloned_for_nav = plugin_url_cloned.clone();
         std::thread::spawn(move || {
             std::thread::sleep(std::time::Duration::from_millis(500));
             info!("[create_overlay_window][nav] Attempting to navigate to: {}", plugin_url_cloned_for_nav);
             info!("[create_overlay_window][nav] Current window URL before navigation: {:?}", window_cloned.url());
             match window_cloned.navigate(plugin_url_cloned_for_nav.clone()) {
                 Ok(_) => info!("[create_overlay_window][nav] navigate to plugin url ok: {}", plugin_url_cloned_for_nav),
                 Err(e) => warn!("[create_overlay_window][nav] navigate failed: {}", e),
             }
             // 等待一下再检查导航后的状态
             std::thread::sleep(std::time::Duration::from_millis(100));
             info!("[create_overlay_window][nav] Window URL after navigation: {:?}", window_cloned.url());
         });
 
         // 在 debug 模式下打开 devtools
         if log::max_level() == log::LevelFilter::Debug {
             let _ = window.open_devtools();
             info!("[create_overlay_window][main] Devtools opened (debug mode)");
         }
 
         OverlayState::set_window(window_name_cloned.clone(), window.clone());
         info!("[create_overlay_window][main] Window stored in OverlayState");
     });

    info!("[create_overlay_window] build dispatched to main thread, function return");

    // 确保窗口位置正确
    info!("[create_overlay_window] Getting window handle...");
    if let Some(window) = OverlayState::get_window(&window_name) {
        match window.hwnd() {
            Ok(hwnd) => {
                let hwnd_raw = hwnd.0;
                info!("[create_overlay_window] Window handle obtained: {:?}", hwnd_raw);
                
                const DWMWA_WINDOW_CORNER_PREFERENCE: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(33);
                const DWMWCP_DONOTROUND: u32 = 1;
                let preference: u32 = DWMWCP_DONOTROUND;
                unsafe {
                    // 去掉 Windows 11 圆角
                    let _ = DwmSetWindowAttribute(
                        HWND(hwnd_raw as *mut _),
                        DWMWA_WINDOW_CORNER_PREFERENCE,
                        &preference as *const _ as _,
                        std::mem::size_of_val(&preference) as u32,
                    );
                    info!("[create_overlay_window] Setting transparent style and topmost...");
                    set_window_transparent_style(&window, hwnd_raw as i64);
                    // 通过“先取消再设置顶置 + 显示”确保位于任务栏之上
                    let _ = SetWindowPos(
                        HWND(hwnd_raw as *mut _),
                        Some(HWND(HWND_NOTOPMOST.0)),
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                    let _ = SetWindowPos(
                        HWND(hwnd_raw as *mut _),
                        Some(HWND(HWND_TOPMOST.0)),
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                    );
                }
            }
            Err(e) => {
                error!("[create_overlay_window] Failed to get hwnd: {:?}", e);
            }
        }
    } else {
        warn!("[create_overlay_window] Window not found in OverlayState: {}", window_name);
    }
    
    info!("[create_overlay_window] Overlay window creation completed");
}

fn resolve_plugin_html_url(hud: &str) -> Option<Url> {
	// 开发模式：走 Vite dev server，保证带上 Origin 头
	if cfg!(debug_assertions) {
		let dev_url = format!("http://localhost:1420/plugins/{}/screen_hud.html", hud);
		match Url::parse(&dev_url) {
			Ok(u) => {
				info!("[resolve_plugin_html_url] (dev) use http url: {}", dev_url);
				return Some(u);
			}
			Err(e) => {
				warn!("[resolve_plugin_html_url] (dev) invalid url {}: {}", dev_url, e);
			}
		}
	}

	// 生产/回退：从文件系统查找 file:// URL
	// 与插件加载目录保持一致，并尽量多尝试几层
	let mut candidates = crate::plugin::plugin_state::candidate_plugins_dirs();
	// 追加项目常见层级（若当前 exe 位于 target/* 下）
	if let Ok(exe) = std::env::current_exe() {
		if let Some(dir) = exe.parent() {
			candidates.push(dir.join("../plugins"));
			candidates.push(dir.join("../../plugins"));
			candidates.push(dir.join("../../../plugins"));
			candidates.push(dir.join("../../../../plugins"));
		}
	}
	for base in candidates {
		let html = base.join(hud).join("screen_hud.html");
		info!("[resolve_plugin_html_url] check: {}", html.display());
		if html.exists() {
			match Url::from_file_path(&html) {
				Ok(u) => {
					info!("[resolve_plugin_html_url] found: {}", html.display());
					return Some(u);
				},
				Err(_) => {
					warn!("[resolve_plugin_html_url] invalid file url: {}", html.display());
				}
			}
		}
	}
	warn!("[resolve_plugin_html_url] not found for hud='{}'", hud);
	None
}

fn set_window_transparent_style(window: &tauri::WebviewWindow, hwnd_raw: i64) {
    info!("[set_overlay_style] Setting window transparent style...");
    
    // 设置无任务栏图标并确保在最顶层
    if let Err(e) = window.set_skip_taskbar(true) {
        error!("[set_overlay_style] set skip taskbar failed: {}", e);
    } else {
        info!("[set_overlay_style] Skip taskbar set successfully");
    }
    
    // 置顶（配合后续的 SetWindowPos 再做一次保证）
    if let Err(e) = window.set_always_on_top(true) {
        error!("[set_overlay_style] set always on top failed: {}", e);
    } else {
        info!("[set_overlay_style] Always on top set successfully");
    }

    // 设置扩展窗口样式：对窗口设置穿透与分层
    unsafe {
        let hwnd = HWND(hwnd_raw as *mut _);
        apply_click_through_to_hwnd(hwnd);
        info!("[set_overlay_style] Applied click-through to overlay HWND");
    }
    
    info!("[set_overlay_style] Transparent style setup completed");
}

#[inline]
unsafe fn apply_click_through_to_hwnd(hwnd: HWND) {
    let style = GetWindowLongW(hwnd, GWL_EXSTYLE);
    // 参考 screen-buoy：使用 WS_EX_TRANSPARENT 与 WS_EX_LAYERED
    let new_style = style | (WS_EX_TRANSPARENT.0 | WS_EX_LAYERED.0) as i32;
    if style != new_style {
        let prev = SetWindowLongW(hwnd, GWL_EXSTYLE, new_style);
        if prev == 0 {
            error!(
                "[set_overlay_style] SetWindowLongW failed for child/parent hwnd={:?}",
                hwnd
            );
        } else {
            info!(
                "[set_overlay_style] HWND {:?} exstyle updated: 0x{:x} -> 0x{:x}",
                hwnd, style, new_style
            );
        }
    } else {
        info!("[set_overlay_style] HWND {:?} already click-through", hwnd);
    }

    // 将窗口从屏幕捕获中排除，避免截图时捕获到 overlay，从而无需隐藏/显示马赛克
    match SetWindowDisplayAffinity(hwnd, WINDOW_DISPLAY_AFFINITY(WDA_EXCLUDEFROMCAPTURE.0)) {
        Ok(()) => info!("[set_overlay_style] SetWindowDisplayAffinity: WDA_EXCLUDEFROMCAPTURE applied"),
        Err(e) => warn!("[set_overlay_style] SetWindowDisplayAffinity failed or unsupported: {}", e),
    }
}

pub fn close_overlay_window(hud: &str, monitor_id: usize) {
    let window_name = format!("overlay_{}_{}", hud, monitor_id);
    if let Some(window) = OverlayState::get_window(&window_name) {
        let _ = window.close();
        OverlayState::remove_window(&window_name);
    }
}