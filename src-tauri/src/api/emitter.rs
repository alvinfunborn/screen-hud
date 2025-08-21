use log::{debug, error};
use tauri::Manager;
use crate::app::AppState;
use crate::overlay::OverlayState;

pub fn emit_message_to_overlay(hud: &str, monitor_id: usize, message: &str) {
	debug!("[emit_message_to_overlay] emit message to overlay: {} {} {}", hud, monitor_id, message);
	let label = format!("overlay_{}_{}", hud, monitor_id);
	if let Some(win) = OverlayState::get_window(&label) {
		let script = format!(
			"try {{ if (window.__SCREEN_HUD_DELIVER) {{ window.__SCREEN_HUD_DELIVER({payload}); }} else {{ window.dispatchEvent(new MessageEvent('message', {{ data: {payload} }})); }} }} catch(e) {{ console.error('deliver failed', e); }}",
			payload = message
		);
		let res = win.eval(&script);
		if let Err(e) = res {
			error!("[emit_message_to_overlay] eval failed: {}", e);
			let fallback = format!(
				"try {{ window.dispatchEvent(new MessageEvent('message', {{ data: {payload} }})); }} catch(e) {{ console.error('dispatch failed', e); }}",
				payload = message
			);
			let _ = win.eval(&fallback);
		}
	} else {
		error!("[emit_message_to_overlay] window not found in OverlayState: {}", label);
	}
}