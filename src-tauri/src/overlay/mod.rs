#[cfg(not(test))]
use crate::app::AppState;
use crate::monitor::MonitorInfo;
use anyhow::Result;
use serde_json::Value;
use std::{collections::HashSet, time::Instant};
#[cfg(not(test))]
use tauri::{PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub struct Surface {
    #[cfg(not(test))]
    window: WebviewWindow,
    pub label: String,
    pub ready: bool,
    pub created: Instant,
    pub known: HashSet<u64>,
    pub dirty: bool,
}

impl Surface {
    #[cfg(not(test))]
    pub fn open(display: &MonitorInfo, label: &str, exclude: bool) -> Result<Self> {
        let handle = AppState::get_main_window().map_err(|e| anyhow::anyhow!("{}", e))?;
        let window =
            WebviewWindowBuilder::new(&handle, label, WebviewUrl::App("overlay.html".into()))
                .title("Screen HUD · Overlay")
                .transparent(true)
                .decorations(false)
                .shadow(false)
                .visible(false)
                .focused(false)
                .resizable(false)
                .always_on_top(true)
                .skip_taskbar(true)
                .build()?;
        let setup = || -> Result<()> {
            window.set_position(PhysicalPosition::new(display.x, display.y))?;
            window.set_size(PhysicalSize::new(
                display.width as u32,
                display.height as u32,
            ))?;
            window.set_ignore_cursor_events(true)?;
            if let Err(e) = window.set_content_protected(exclude) {
                log::warn!("Overlay capture exclusion unavailable: {}", e)
            }
            Ok(())
        };
        if let Err(e) = setup() {
            let _ = window.destroy();
            return Err(e);
        }
        Ok(Self {
            window,
            label: label.into(),
            ready: false,
            created: Instant::now(),
            known: HashSet::new(),
            dirty: true,
        })
    }
    #[cfg(not(test))]
    pub fn paint(&mut self, layers: Vec<Value>) -> Result<()> {
        let visible = layers.iter().any(|l| l["hidden"] != true);
        self.window
            .eval(format!("window.renderLayers({})", Value::Array(layers)))?;
        if visible && !self.window.is_visible()? {
            self.window.show()?;
        }
        if !visible {
            self.window.hide()?;
        }
        self.dirty = false;
        Ok(())
    }
}
#[cfg(test)]
impl Surface {
    pub fn open(display: &MonitorInfo, label: &str, exclude: bool) -> Result<Self> {
        let _ = exclude;
        anyhow::ensure!(display.width > 0, "Surface creation failed");
        Ok(Self {
            label: label.into(),
            ready: true,
            created: Instant::now(),
            known: HashSet::new(),
            dirty: true,
        })
    }
    pub fn paint(&mut self, _: Vec<Value>) -> Result<()> {
        self.dirty = false;
        Ok(())
    }
}
#[cfg(not(test))]
impl Drop for Surface {
    fn drop(&mut self) {
        let _ = self.window.destroy();
    }
}
