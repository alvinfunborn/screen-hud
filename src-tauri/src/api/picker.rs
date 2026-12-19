use crate::monitor::monitor::list_monitors;
use serde::{Deserialize, Serialize};
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Mutex,
};
use tauri::{
    PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};
use tokio::sync::oneshot;

#[derive(Clone, Copy, Deserialize, Serialize)]
pub struct Selection {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

type Pending = (String, oneshot::Sender<Option<Selection>>, Option<u64>);
#[tauri::command]
pub async fn preview_anchor(window: WebviewWindow, x: u32, y: u32) -> Result<(), String> {
    let id = ACTIVE
        .lock()
        .unwrap()
        .as_ref()
        .filter(|p| p.0 == window.label())
        .and_then(|p| p.2)
        .ok_or("Inactive picker")?;
    crate::system::monitoring::request(
        serde_json::json!({"op":"anchor","id":id,"x":x,"y":y,"token":window.label()}),
    )
    .await?;
    Ok(())
}
static ACTIVE: Mutex<Option<Pending>> = Mutex::new(None);
static NEXT: AtomicU64 = AtomicU64::new(0);

fn complete(label: &str, region: Option<Selection>) {
    let mut active = ACTIVE.lock().unwrap();
    if active.as_ref().is_some_and(|(key, _, _)| key == label) {
        if let Some((_, tx, _)) = active.take() {
            let _ = tx.send(region);
        }
    }
}

#[tauri::command]
pub fn finish_selection(window: WebviewWindow, region: Option<Selection>) {
    complete(window.label(), region);
}

#[tauri::command]
pub fn picker_ready(window: WebviewWindow) -> Result<(), String> {
    if !window.label().starts_with("picker-") {
        return Err("Selection window required".into());
    }
    // WebView2 can reset its keyboard focus during the first navigation.
    let view: &tauri::Webview = window.as_ref();
    window
        .set_focus()
        .and_then(|_| view.set_focus())
        .map_err(|e| e.to_string())
}

// The selector is a transparent pointer surface. No screen pixels enter this webview.
#[tauri::command]
pub async fn pick_region(
    window: WebviewWindow,
    key: String,
    instance: Option<u64>,
) -> Result<Option<Selection>, String> {
    if window.label() != "main" {
        return Err("Main window required".into());
    }
    let display = list_monitors()?
        .into_iter()
        .find(|d| d.key == key)
        .ok_or("Display disconnected")?;
    let (w, h) = (display.width as u32, display.height as u32);
    let label = format!("picker-{}", NEXT.fetch_add(1, Ordering::Relaxed));
    let (tx, rx) = oneshot::channel();
    {
        let mut active = ACTIVE.lock().unwrap();
        if active.is_some() {
            return Err("A selection is already active".into());
        }
        *active = Some((label.clone(), tx, instance));
    }
    let picker = WebviewWindowBuilder::new(&window, &label, WebviewUrl::App("picker.html".into()))
        .title("Screen HUD · Select region")
        .initialization_script(format!(
            "window.screenHudSize = [{w}, {h}]; window.positionMode={};",
            instance.is_some()
        ))
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .visible(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .build()
        .map_err(|e| {
            complete(&label, None);
            e.to_string()
        })?;
    let token = label.clone();
    picker.on_window_event(move |event| {
        if matches!(
            event,
            WindowEvent::Destroyed | WindowEvent::CloseRequested { .. }
        ) {
            complete(&token, None);
        }
    });
    let open = || -> tauri::Result<()> {
        picker.set_position(PhysicalPosition::new(display.x, display.y))?;
        picker.set_size(PhysicalSize::new(w, h))?;
        let _ = picker.set_content_protected(true);
        picker.show()?;
        picker.set_focus()?;
        window.hide()
    };
    if let Some(id) = instance {
        let begin = crate::system::monitoring::request(
            serde_json::json!({"op":"begin_anchor","id":id,"key":key,"token":label}),
        )
        .await;
        if let Err(e) = begin {
            complete(&label, None);
            let _ = picker.destroy();
            return Err(e);
        }
    }
    let result = match open() {
        Ok(()) => tokio::time::timeout(std::time::Duration::from_secs(90), rx)
            .await
            .map_err(|_| "Selection timed out".to_string())
            .map(|v| v.unwrap_or(None)),
        Err(e) => Err(e.to_string()),
    };
    complete(&label, None);
    if let Some(id) = instance {
        let _ = crate::system::monitoring::request(
            serde_json::json!({"op":"end_anchor","token":label,"id":id}),
        )
        .await;
    }
    let _ = picker.destroy();
    let _ = window.show();
    let _ = window.set_focus();
    if let Some(r) = result? {
        if instance.is_some() {
            if r.x > 100 || r.y > 100 || !list_monitors()?.iter().any(|d| d.key == key) {
                return Err("Display changed".into());
            }
            return Ok(Some(r));
        }
        if r.width == 0
            || r.height == 0
            || r.x.saturating_add(r.width) > w
            || r.y.saturating_add(r.height) > h
            || !list_monitors()?.iter().any(|d| d.key == key)
        {
            return Err("Display changed. Select the region again.".into());
        }
        return Ok(Some(r));
    }
    Ok(None)
}
