use anyhow::{Context, Result};
use log::{error, info};
use once_cell::sync::Lazy;
use pyo3::prelude::*;
use pyo3::types::{PyModule};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

// 全局注册表：hud -> Python Module
static REGISTRY: Lazy<Mutex<HashMap<String, Py<PyAny>>>> = Lazy::new(|| Mutex::new(HashMap::new()));

pub fn candidate_plugins_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = vec![
        PathBuf::from("plugins"),
        PathBuf::from("./plugins"),
        PathBuf::from("../plugins"),
        PathBuf::from("../../plugins"),
    ];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            dirs.push(dir.join("plugins"));
            dirs.push(dir.join("../plugins"));
            dirs.push(dir.join("../../plugins"));
            // 进一步向上查找到项目根目录的 plugins
            dirs.push(dir.join("../../../plugins"));
            dirs.push(dir.join("../../../../plugins"));
        }
    }
    dirs
}

fn load_python_module_from_dir(hud: &str, dir: &Path) -> Result<Py<PyAny>> {
    let entry_py = dir.join("screen_hud.py");
    anyhow::ensure!(entry_py.exists(), "missing screen_hud.py in {}", dir.display());
    let code = std::fs::read_to_string(&entry_py)
        .with_context(|| format!("read {} failed", entry_py.display()))?;

    info!("[plugin] loading python module '{}' from {}", hud, dir.display());

    let module_name = format!("hud_{}", hud);
    let module = Python::with_gil(|py| -> Result<Py<PyAny>> {
        let m = PyModule::from_code(
            py,
            &code,
            entry_py.to_string_lossy().as_ref(),
            &module_name,
        )?;
        Ok(m.into())
    })?;

    info!("[plugin] module created: {}", hud);
    Ok(module)
}

pub fn init_all_plugins() {
    let _ = Python::with_gil(|_| ());
    let mut guard = REGISTRY.lock().unwrap();
    for (name, module) in guard.iter_mut() {
        let res = Python::with_gil(|py| {
            let m = module.as_ref(py);
            if let Ok(f) = m.getattr("oninit") { f.call0().map(|_| ()) } else { Ok(()) }
        });
        match res { Ok(()) => info!("[plugin] oninit ok: {}", name), Err(e) => error!("[plugin] oninit failed ({}): {}", name, e) }
    }
}

pub fn load_all_plugins() -> Result<Vec<String>> {
    let mut loaded = Vec::new();
    for base in candidate_plugins_dirs() {
        if !base.exists() { info!("[plugins] base not found, skip: {}", base.display()); continue; }
        info!("[plugins] scanning base: {}", base.display());
        for entry in std::fs::read_dir(&base).with_context(|| format!("read_dir {} failed", base.display()))? {
            let entry = entry?;
            if !entry.path().is_dir() { continue; }
            let hud_name = entry.file_name().to_string_lossy().to_string();
            let dir = entry.path();
            if dir.join("screen_hud.py").exists() && dir.join("screen_hud.html").exists() {
                if !REGISTRY.lock().unwrap().contains_key(&hud_name) {
                    info!("[plugin] discovered: {} at {}", hud_name, dir.display());
                    let module = load_python_module_from_dir(&hud_name, &dir)
                        .with_context(|| format!("load python plugin {} failed", hud_name))?;
                    REGISTRY.lock().unwrap().insert(hud_name.clone(), module);
                    info!("[plugin] registered: {}", hud_name);
                } else {
                    info!("[plugin] already registered, skip: {} at {}", hud_name, dir.display());
                }
                loaded.push(hud_name);
            }
        }
    }
    let total_registered = REGISTRY.lock().unwrap().len();
    info!("[plugins] scan completed. visible={}, registered_total={}", loaded.len(), total_registered);
    Ok(loaded)
}

pub fn list_loaded_plugins() -> Vec<String> { REGISTRY.lock().unwrap().keys().cloned().collect() }

pub fn is_plugin_ready(hud: &str) -> bool {
    let map = REGISTRY.lock().unwrap();
    if let Some(module) = map.get(hud) {
        Python::with_gil(|py| {
            let m = module.as_ref(py);
            if let Ok(f) = m.getattr("is_ready") { f.call0().map(|v| v.is_true().unwrap_or(false)).unwrap_or(false) } else { true }
        })
    } else {
        false
    }
}

// 获取已加载的 Python 模块（克隆 Py<PyAny>，避免持有锁）
pub fn get_module(hud: &str) -> Option<Py<PyAny>> {
    let map = REGISTRY.lock().ok()?;
    map.get(hud).cloned()
}
