use anyhow::Context;
use log::{error, info};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict};
use serde_json::Value;
use crate::monitor::screen_shot::Image;
use super::plugin_state;

pub fn call_on_screenshot(hud: &str, image: &Image) -> Option<anyhow::Result<Value>> {
    let t0 = std::time::Instant::now();
    let module = plugin_state::get_module(hud)?;
    let ret = Python::with_gil(|py| -> anyhow::Result<Value> {
        let m = module.as_ref(py);
        let f = m.getattr("on_screenshot").context("on_screenshot not found")?;
        let d = PyDict::new(py);
        d.set_item("width", image.width)?;
        d.set_item("height", image.height)?;
        d.set_item("data", PyBytes::new(py, &image.data))?;
        let v = f.call1((d,))?;
        if let Ok(s) = v.extract::<String>() { Ok(serde_json::from_str(&s).unwrap_or(Value::Null)) } else {
            let s = v.str()?.to_str()?.to_string();
            Ok(serde_json::from_str(&s).unwrap_or(Value::Null))
        }
    });
    let elapsed = t0.elapsed();
    match &ret {
        Ok(result) => {
            let ms = elapsed.as_millis();
            info!("[plugin] call_on_screenshot: {} ({} ms, {}x{}) {}", hud, ms, image.width, image.height, result);
        }
        Err(e) => error!("[plugin] call_on_screenshot failed: {} ({})", hud, e),
    }
    Some(ret)
}

pub fn get_plugin_interval(hud: &str) -> Option<u64> {
    /// 读取插件的轮询间隔
    /// 
    /// Args:
    ///     hud: 插件名称
    ///     
    /// Returns:
    ///     Option<u64>: 插件的轮询间隔（毫秒），如果没有该接口或读取失败则返回None
    let module = plugin_state::get_module(hud)?;
    let ret = Python::with_gil(|py| -> anyhow::Result<u64> {
        let m = module.as_ref(py);
        // 尝试获取interval函数
        let f = m.getattr("interval").context("interval function not found")?;
        // 调用interval函数获取轮询间隔
        let v = f.call0()?;
        let interval: u64 = v.extract()?;
        Ok(interval)
    });
    
    match ret {
        Ok(interval) => {
            info!("[plugin] get_plugin_interval: {} -> {} ms", hud, interval);
            Some(interval)
        }
        Err(e) => {
            error!("[plugin] get_plugin_interval failed: {} ({})", hud, e);
            None
        }
    }
}
