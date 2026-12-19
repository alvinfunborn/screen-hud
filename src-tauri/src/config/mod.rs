mod monitoring;
mod system;

pub use monitoring::*;
pub use system::*;

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use toml;

#[derive(Debug, Deserialize, Serialize, Clone, Default)]
pub struct Config {
    pub monitoring: Option<MonitoringConfig>,
    pub system: Option<SystemConfig>,
}

pub fn get_config_path() -> Option<String> {
    let config_paths = vec!["config.toml", "src-tauri/config.toml", "../config.toml"];
    for path in config_paths {
        if Path::new(path).exists() {
            return Some(path.to_string());
        }
    }
    None
}

pub fn load_config() -> Config {
    if let Some(path) = get_config_path() {
        match fs::read_to_string(&path)
            .ok()
            .and_then(|s| toml::from_str(&s).ok())
        {
            Some(config) => return config,
            None => log::warn!("Cannot read configuration at {path}. Using defaults."),
        }
    }
    Config::default()
}

// 全局配置实例
use once_cell::sync::Lazy;
use std::sync::Mutex;

pub static CONFIG: Lazy<Mutex<Option<Config>>> = Lazy::new(|| Mutex::new(None));

// 初始化配置
pub fn init_config() -> Config {
    let config = load_config();
    let mut config_guard = CONFIG.lock().unwrap();
    *config_guard = Some(config.clone());
    config
}

// 获取配置
pub fn get_config() -> Option<Config> {
    CONFIG.lock().unwrap().clone()
}
