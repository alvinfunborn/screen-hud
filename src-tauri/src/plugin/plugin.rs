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
        
        // 使用标准化接口
        let f = m.getattr("plugin_process").context("plugin_process function not found")?;
        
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

/// 读取插件的轮询间隔
/// 
/// Args:
///     hud: 插件名称
///     
/// Returns:
///     Option<u64>: 插件的轮询间隔（毫秒），如果没有该接口或读取失败则返回None
pub fn get_plugin_interval(hud: &str) -> Option<u64> {
    let module = plugin_state::get_module(hud)?;
    let ret = Python::with_gil(|py| -> anyhow::Result<u64> {
        let m = module.as_ref(py);
        
        // 使用标准化接口
        let f = m.getattr("plugin_interval").context("plugin_interval function not found")?;
        
        // 调用函数获取轮询间隔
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

/// 调用插件的标准化初始化接口
#[allow(dead_code)]
pub fn call_plugin_init(hud: &str) -> Option<anyhow::Result<bool>> {
    let module = plugin_state::get_module(hud)?;
    let ret = Python::with_gil(|py| -> anyhow::Result<bool> {
        let m = module.as_ref(py);
        
        // 使用标准化接口
        let f = m.getattr("plugin_init").context("plugin_init function not found")?;
        
        let v = f.call0()?;
        let result: bool = v.extract()?;
        Ok(result)
    });
    
    match &ret {
        Ok(result) => info!("[plugin] call_plugin_init: {} -> {}", hud, result),
        Err(e) => error!("[plugin] call_plugin_init failed: {} ({})", hud, e),
    }
    Some(ret)
}

/// 调用插件的标准化就绪检查接口
#[allow(dead_code)]
pub fn call_plugin_ready(hud: &str) -> Option<bool> {
    let module = plugin_state::get_module(hud)?;
    let ret = Python::with_gil(|py| -> anyhow::Result<bool> {
        let m = module.as_ref(py);
        
        // 使用标准化接口
        let f = m.getattr("plugin_ready").context("plugin_ready function not found")?;
        
        let v = f.call0()?;
        let result: bool = v.extract()?;
        Ok(result)
    });
    
    match ret {
        Ok(result) => {
            info!("[plugin] call_plugin_ready: {} -> {}", hud, result);
            Some(result)
        }
        Err(e) => {
            error!("[plugin] call_plugin_ready failed: {} ({})", hud, e);
            None
        }
    }
}

/// 调用插件的标准化清理接口
#[allow(dead_code)]
pub fn call_plugin_cleanup(hud: &str) -> Option<anyhow::Result<bool>> {
    let module = plugin_state::get_module(hud)?;
    let ret = Python::with_gil(|py| -> anyhow::Result<bool> {
        let m = module.as_ref(py);
        
        // 使用标准化接口
        let f = m.getattr("plugin_cleanup").context("plugin_cleanup function not found")?;
        
        let v = f.call0()?;
        let result: bool = v.extract()?;
        Ok(result)
    });
    
    match &ret {
        Ok(result) => info!("[plugin] call_plugin_cleanup: {} -> {}", hud, result),
        Err(e) => error!("[plugin] call_plugin_cleanup failed: {} ({})", hud, e),
    }
    Some(ret)
}

/// 获取插件完整信息（配置+状态）
pub fn get_plugin_info(hud: &str) -> Option<anyhow::Result<Value>> {
    let module = plugin_state::get_module(hud)?;
    let ret = Python::with_gil(|py| -> anyhow::Result<Value> {
        let m = module.as_ref(py);
        
        // 使用标准化接口
        let f = m.getattr("plugin_info").context("plugin_info function not found")?;
        
        let v = f.call0()?;
        // 尝试提取为字符串，然后解析为JSON
        if let Ok(s) = v.extract::<String>() {
            Ok(serde_json::from_str(&s).unwrap_or(Value::Null))
        } else {
            // 如果不是字符串，尝试转换为JSON字符串
            let json_str = v.str()?.to_str()?.to_string();
            Ok(serde_json::from_str(&json_str).unwrap_or(Value::Null))
        }
    });
    
    match &ret {
        Ok(result) => info!("[plugin] get_plugin_info: {} -> {}", hud, result),
        Err(e) => error!("[plugin] get_plugin_info failed: {} ({})", hud, e),
    }
    Some(ret)
}
