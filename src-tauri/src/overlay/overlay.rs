use log::{error, info, warn};
use tauri::{Emitter, Url};
use windows::Win32::{
    Foundation::HWND,
    Graphics::Dwm::{DwmSetWindowAttribute, DWMWINDOWATTRIBUTE},
    UI::WindowsAndMessaging::{
        GetWindowLongW, SetWindowLongW, GWL_EXSTYLE, WS_EX_TRANSPARENT, WS_EX_LAYERED,
        SetWindowPos, HWND_TOPMOST, HWND_NOTOPMOST, SWP_NOMOVE, SWP_NOSIZE, SWP_NOACTIVATE, SWP_SHOWWINDOW,
        SetWindowDisplayAffinity, WINDOW_DISPLAY_AFFINITY, WDA_EXCLUDEFROMCAPTURE,
    },
};

use crate::{app::AppState, monitor::MonitorInfo, overlay::{OverlayState, OverlayPool}};
// 不再在创建时下发样式，前端会在初始化时 invoke 获取

pub fn create_overlay_window(
    hud: &str,
    monitor: &MonitorInfo,
) {
    info!("[create_overlay_window] Starting overlay window creation for hud '{}' on monitor {}", hud, monitor.id);
    
    let monitor_id = monitor.id;
    let window_name = format!("overlay_{}_{}", hud, monitor_id);
    
    // 如果已存在，直接复用
    if let Some(existing_window) = OverlayState::get_window(&window_name) {
        warn!("[create_overlay_window] reuse existing overlay window: {}", window_name);
        let logical_w = monitor.width as f64 / monitor.scale_factor;
        let logical_h = monitor.height as f64 / monitor.scale_factor;
        let _ = existing_window.set_size(tauri::Size::Logical(tauri::LogicalSize::new(logical_w, logical_h)));
        let _ = existing_window.set_position(tauri::PhysicalPosition::new(monitor.x, monitor.y));
        if let Some(u) = resolve_plugin_html_url(hud) { let _ = existing_window.navigate(u); }
        let _ = existing_window.show();
        return;
    }

    // 从预创建的池中获取overlay窗口
    info!("[create_overlay_window] Acquiring pre-created overlay from pool for monitor {}", monitor_id);
    let window = match OverlayPool::acquire(&monitor) {
        Some(w) => w,
        None => { 
            error!("[create_overlay_window] no pre-created overlay available in pool for monitor {}", monitor_id); 
            return; 
        }
    };
    info!("[create_overlay_window] Pre-created overlay acquired successfully");

    // 设置窗口属性
    let logical_w = monitor.width as f64 / monitor.scale_factor;
    let logical_h = monitor.height as f64 / monitor.scale_factor;
    
    if let Err(e) = window.set_size(tauri::Size::Logical(tauri::LogicalSize::new(logical_w, logical_h))) {
        warn!("[create_overlay_window] set_size(Logical) failed: {}", e);
    }
    if let Err(e) = window.set_position(tauri::PhysicalPosition::new(monitor.x, monitor.y)) { 
        warn!("[create_overlay_window] set_position failed: {}", e); 
    }
    if let Err(e) = window.set_title(&window_name) { 
        warn!("[create_overlay_window] set_title failed: {}", e); 
    }

    info!("[create_overlay_window] Window configured: size {}x{} (logical {}x{}), position ({}, {})", 
        monitor.width, monitor.height, logical_w, logical_h, monitor.x, monitor.y);

    // 解析插件URL
    let plugin_url = if let Some(u) = resolve_plugin_html_url(hud) {
        info!("[create_overlay_window] Using plugin HTML: {}", u);
        u
    } else {
        warn!("[create_overlay_window] Plugin HTML not found for '{}', abort creating overlay", hud);
        if let Ok(app) = AppState::get_global() {
            let msg = format!("插件 '{}' 的 HUD 页面未配置。请创建: plugins/{}/screen_hud.html", hud, hud);
            let _ = app.main_window.emit("toast", msg);
        }
        // 将窗口归还到池中
        OverlayPool::release(monitor_id, window);
        return;
    };

    // 直接导航到插件页面
    info!("[create_overlay_window] Navigating to plugin URL: {}", plugin_url);
    
    // 在导航后设置缩放因子配置
    let scale_factor_script = format!(
        "try {{ if (window.setConfig) {{ window.setConfig({{ scaleFactor: {} }}); }} }} catch(e) {{ console.error('set scale factor failed', e); }}",
        monitor.scale_factor
    );
    
    if let Err(e) = window.navigate(plugin_url.clone()) {
        error!("[create_overlay_window] Failed to navigate to plugin URL: {}", e);
        // 导航失败，归还窗口到池中
        OverlayPool::release(monitor_id, window);
        return;
    }

    // 等待页面加载完成后设置缩放因子
    std::thread::sleep(std::time::Duration::from_millis(100));
    if let Err(e) = window.eval(&scale_factor_script) {
        warn!("[create_overlay_window] Failed to set scale factor: {}", e);
    } else {
        info!("[create_overlay_window] Scale factor set to {}", monitor.scale_factor);
    }

    // 显示窗口
    if let Err(e) = window.show() { 
        warn!("[create_overlay_window] Failed to show window: {}", e); 
    } else {
        info!("[create_overlay_window] Window shown successfully");
    }

    // 在 debug 模式下打开 devtools
    if log::max_level() == log::LevelFilter::Debug {
        let _ = window.open_devtools();
        info!("[create_overlay_window] Devtools opened (debug mode)");
    }

    // 保存到OverlayState
    OverlayState::set_window(window_name.clone(), window.clone());
    info!("[create_overlay_window] Window stored in OverlayState");

    // 配置窗口样式
    info!("[create_overlay_window] Configuring window styles...");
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
                    // 通过"先取消再设置顶置 + 显示"确保位于任务栏之上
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
    
    info!("[create_overlay_window] Overlay window creation completed for hud '{}' on monitor {}", hud, monitor_id);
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
        // 清理 OverlayState 映射，避免残留引用
        OverlayState::remove_window(&window_name);
        // 释放回池
        crate::overlay::OverlayPool::release(monitor_id, window);
    }
}

// 关闭指定显示器上的所有overlay窗口
pub fn close_all_overlays_on_monitor(monitor_id: usize) {
    info!("[close_all_overlays_on_monitor] Closing all overlays on monitor {}", monitor_id);
    
    // 获取所有overlay窗口名称
    let all_windows = OverlayState::get_all_windows();
    let mut windows_to_close = Vec::new();
    
    // 找到所有在指定显示器上的overlay窗口
    for (window_name, _) in all_windows {
        if window_name.ends_with(&format!("_{}", monitor_id)) {
            windows_to_close.push(window_name);
        }
    }
    
    // 关闭这些窗口
    for window_name in &windows_to_close {
        info!("[close_all_overlays_on_monitor] Closing overlay window: {}", window_name);
        if let Some(window) = OverlayState::get_window(window_name) {
            // 清理 OverlayState 映射
            OverlayState::remove_window(window_name);
            // 释放回池
            crate::overlay::OverlayPool::release(monitor_id, window);
        }
    }
    
    info!("[close_all_overlays_on_monitor] Closed {} overlay windows on monitor {}", windows_to_close.len(), monitor_id);
}