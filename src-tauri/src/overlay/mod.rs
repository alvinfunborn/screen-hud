#[cfg(not(test))]
use crate::app::AppState;
use crate::monitor::MonitorInfo;
use anyhow::Result;
use serde_json::Value;
use std::{collections::HashMap, time::Instant};
#[cfg(not(test))]
use tauri::{PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub type Stamp = (u64, u32, u32, u32, bool);

pub struct Surface {
    #[cfg(not(test))]
    window: WebviewWindow,
    pub label: String,
    pub ready: bool,
    pub created: Instant,
    pub known: HashMap<u64, Stamp>,
    pub submitted: u64,
    pub reused: u64,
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
                .focusable(false)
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
            set_capture(&window, exclude)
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
            known: HashMap::new(),
            submitted: 0,
            reused: 0,
            dirty: true,
        })
    }
    #[cfg(not(test))]
    pub fn set_excluded(&self, exclude: bool) -> Result<()> {
        set_capture(&self.window, exclude)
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
#[cfg(not(test))]
fn set_capture(window: &WebviewWindow, exclude: bool) -> Result<()> {
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE,
    };
    // Report Win32 errors synchronously before the window can be shown.
    let affinity = if exclude {
        WDA_EXCLUDEFROMCAPTURE
    } else {
        WDA_NONE
    };
    unsafe { SetWindowDisplayAffinity(window.hwnd()?, affinity) }
        .map_err(|e| anyhow::anyhow!("Windows could not change HUD capture exclusion: {e}"))
}
#[cfg(test)]
impl Surface {
    pub fn set_excluded(&self, _: bool) -> Result<()> {
        Ok(())
    }
    pub fn open(display: &MonitorInfo, label: &str, exclude: bool) -> Result<Self> {
        let _ = exclude;
        anyhow::ensure!(display.width > 0, "Surface creation failed");
        Ok(Self {
            label: label.into(),
            ready: true,
            created: Instant::now(),
            known: HashMap::new(),
            submitted: 0,
            reused: 0,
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
