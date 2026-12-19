use serde::{Deserialize, Serialize};

use crate::app::AppState;

#[derive(Debug, PartialEq, Clone, Serialize, Deserialize)]
pub struct MonitorInfo {
    pub id: usize,
    pub key: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub scale_factor: f64,
}

// 获取所有显示器信息，按桌面位置排序
pub fn list_monitors() -> Result<Vec<MonitorInfo>, String> {
    let mut monitors = AppState::get_main_window()
        .map_err(|e| e.to_string())?
        .available_monitors()
        .map_err(|e| e.to_string())?
        .into_iter()
        .enumerate()
        .map(|(index, monitor)| {
            let position = monitor.position();
            let size = monitor.size();
            MonitorInfo {
                id: index,
                key: format!(
                    "{}@{},{}:{}x{}:{}",
                    monitor.name().map(String::as_str).unwrap_or("?"),
                    position.x,
                    position.y,
                    size.width,
                    size.height,
                    monitor.scale_factor()
                ),
                x: position.x,
                y: position.y,
                width: size.width as i32,
                height: size.height as i32,
                scale_factor: monitor.scale_factor(),
            }
        })
        .collect::<Vec<_>>();

    // 首先按y坐标排序，然后按x坐标排序
    monitors.sort_by(|a, b| {
        // 优先按y坐标排序
        match a.y.cmp(&b.y) {
            std::cmp::Ordering::Equal => a.x.cmp(&b.x), // y相同时按x排序
            other => other,
        }
    });

    Ok(monitors)
}
