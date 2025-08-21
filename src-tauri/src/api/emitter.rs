use tauri::Emitter;
use serde::Serialize;
use std::sync::{OnceLock, Mutex, Condvar};
use crate::{app::AppState, monitor::Image, utils::rect::Rect};

pub fn emit_message_to_overlay(hud: &str, monitorId: usize, message: &str) {
    let _ = AppState::get_global().unwrap().handle.emit(format!("overlay_{}_{}", hud, monitorId).as_str(), message);
}