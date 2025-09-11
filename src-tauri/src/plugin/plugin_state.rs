use anyhow::{Context, Result};
use log::{error, info, warn};
use once_cell::sync::Lazy;
use pyo3::prelude::*;
use pyo3::types::{PyModule};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

// 全局注册表：hud -> Python Module
static REGISTRY: Lazy<RwLock<HashMap<String, Py<PyAny>>>> = Lazy::new(|| RwLock::new(HashMap::new()));

// 扫描到的插件列表（立即可用，不依赖Python模块加载）
static SCANNED_PLUGINS: Lazy<RwLock<Vec<String>>> = Lazy::new(|| RwLock::new(Vec::new()));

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
    
    // 使用写锁确保插件能够被初始化
    match REGISTRY.write() {
        Ok(mut guard) => {
            // 收集插件名称并排序，确保初始化顺序一致
            let mut plugin_names: Vec<String> = guard.keys().cloned().collect();
            plugin_names.sort();
            info!("[plugin] init_all_plugins order: {:?}", plugin_names);
            
            // 按排序后的顺序初始化插件
            for name in plugin_names {
                if let Some(module) = guard.get_mut(&name) {
                    info!("[plugin] starting initialization: {}", name);
                    let start_time = std::time::Instant::now();
                    
                    let res = Python::with_gil(|py| {
                        let m = module.as_ref(py);
                        // 使用标准化接口
                        let f = m.getattr("plugin_init");
                        if let Ok(func) = f { 
                            func.call0().map(|_| ()) 
                        } else { 
                            Ok(()) 
                        }
                    });
                    
                    let duration = start_time.elapsed();
                    match res { 
                        Ok(()) => info!("[plugin] oninit ok: {} (took {:?})", name, duration), 
                        Err(e) => error!("[plugin] oninit failed ({}): {} (took {:?})", name, e, duration) 
                    }
                    
                    // 如果初始化时间过长，给出警告
                    if duration > std::time::Duration::from_secs(5) {
                        warn!("[plugin] {} initialization took {:?}, this may cause UI freezing", name, duration);
                    }
                }
            }
        },
        Err(e) => {
            error!("[plugin] init_all_plugins: failed to acquire write lock: {}", e);
        }
    }
}

pub fn load_all_plugins() -> Result<Vec<String>> {
    // 收集所有插件信息，使用HashSet去重
    let mut all_plugin_dirs = Vec::new();
    let mut seen_plugins = std::collections::HashSet::new();
    
    for base in candidate_plugins_dirs() {
        if !base.exists() { info!("[plugins] base not found, skip: {}", base.display()); continue; }
        info!("[plugins] scanning base: {}", base.display());
        
        for entry in std::fs::read_dir(&base).with_context(|| format!("read_dir {} failed", base.display()))? {
            let entry = entry?;
            if !entry.path().is_dir() { continue; }
            let hud_name = entry.file_name().to_string_lossy().to_string();
            let dir = entry.path();
            if dir.join("screen_hud.py").exists() && dir.join("screen_hud.html").exists() {
                // 去重：只添加第一次遇到的插件
                if !seen_plugins.contains(&hud_name) {
                    seen_plugins.insert(hud_name.clone());
                    all_plugin_dirs.push((hud_name, dir));
                } else {
                    info!("[plugins] duplicate plugin found, skip: {} at {}", hud_name, dir.display());
                }
            }
        }
    }
    
    // 按插件名称排序，确保加载顺序一致
    all_plugin_dirs.sort_by(|a, b| a.0.cmp(&b.0));
    let plugin_names: Vec<String> = all_plugin_dirs.iter().map(|(name, _)| name.clone()).collect();
    info!("[plugins] total unique plugins found: {}, sorted order: {:?}", plugin_names.len(), plugin_names);
    
    // 立即保存扫描到的插件列表到全局变量
    if let Ok(mut scanned_guard) = SCANNED_PLUGINS.write() {
        *scanned_guard = plugin_names.clone();
        info!("[plugins] scanned plugins saved to global state: {:?}", plugin_names);
    } else {
        error!("[plugins] failed to save scanned plugins to global state");
    }
    
    // 立即返回插件列表，不等待加载完成
    info!("[plugins] returning plugin list immediately: {:?}", plugin_names);
    
    // 异步加载插件（在后台线程中）
    let plugin_dirs_clone = all_plugin_dirs.clone();
    std::thread::spawn(move || {
        load_plugins_async(plugin_dirs_clone);
    });
    
    Ok(plugin_names)
}

// 异步加载插件的函数
fn load_plugins_async(all_plugin_dirs: Vec<(String, std::path::PathBuf)>) {
    let mut loaded = Vec::new();
    let mut retry_count = 0;
    const MAX_RETRIES: usize = 10;
    
    // 重试机制：确保所有插件都成功加载
    while loaded.len() < all_plugin_dirs.len() && retry_count < MAX_RETRIES {
        if retry_count > 0 {
            info!("[plugins] async retry attempt {}/{} for remaining plugins", retry_count + 1, MAX_RETRIES);
            std::thread::sleep(std::time::Duration::from_millis(100 * retry_count as u64));
        }
        
        let mut current_loaded = Vec::new();
        
        for (hud_name, dir) in &all_plugin_dirs {
            // 跳过已经成功加载的插件
            if loaded.contains(hud_name) {
                current_loaded.push(hud_name.clone());
                continue;
            }
            
            // 先检查是否已注册（快速读锁检查）
            let already_registered = match REGISTRY.try_read() {
                Ok(guard) => guard.contains_key(hud_name),
                Err(_) => false,
            };
            
            if already_registered {
                info!("[plugin] already registered, skip: {} at {}", hud_name, dir.display());
                current_loaded.push(hud_name.clone());
                continue;
            }
            
            info!("[plugin] async loading: {} at {}", hud_name, dir.display());
            
            // 在锁外加载Python模块（耗时操作）
            match load_python_module_from_dir(hud_name, dir) {
                Ok(module) => {
                    // 快速获取写锁并注册
                    match REGISTRY.try_write() {
                        Ok(mut guard) => {
                            // 再次检查是否已注册（防止并发问题）
                            if !guard.contains_key(hud_name) {
                                guard.insert(hud_name.clone(), module);
                                info!("[plugin] async registered: {}", hud_name);
                                current_loaded.push(hud_name.clone());
                            } else {
                                info!("[plugin] already registered during async loading, skip: {}", hud_name);
                                current_loaded.push(hud_name.clone());
                            }
                        },
                        Err(_) => {
                            warn!("[plugin] async load: write lock busy, will retry plugin {}", hud_name);
                        }
                    }
                },
                Err(e) => {
                    error!("[plugin] async failed to load {}: {}, will retry", hud_name, e);
                }
            }
        }
        
        loaded = current_loaded;
        retry_count += 1;
        
        info!("[plugins] async loading progress: {}/{} plugins loaded", loaded.len(), all_plugin_dirs.len());
    }
    
    // 检查是否所有插件都成功加载
    if loaded.len() < all_plugin_dirs.len() {
        let missing: Vec<String> = all_plugin_dirs.iter()
            .map(|(name, _)| name.clone())
            .filter(|name| !loaded.contains(name))
            .collect();
        error!("[plugins] async failed to load all plugins after {} retries. Missing: {:?}", MAX_RETRIES, missing);
    } else {
        info!("[plugins] async loading completed successfully: {:?}", loaded);
    }
    
    
    // 使用 try_read 避免死锁
    let total_registered = match REGISTRY.try_read() {
        Ok(guard) => guard.len(),
        Err(_) => {
            warn!("[plugin] load_all_plugins: final read lock check failed, using loaded count");
            loaded.len()
        }
    };
    info!("[plugins] async scan completed. visible={}, registered_total={}", loaded.len(), total_registered);
}

pub fn list_loaded_plugins() -> Vec<String> { 
    info!("[plugin] list_loaded_plugins: reading scanned plugins...");
    
    // 从扫描到的插件列表读取，不依赖Python模块加载状态
    match SCANNED_PLUGINS.read() {
        Ok(guard) => {
            let result = guard.clone();
            info!("[plugin] list_loaded_plugins: returning {} scanned plugins: {:?}", result.len(), result);
            result
        },
        Err(e) => {
            error!("[plugin] list_loaded_plugins: failed to read scanned plugins: {}", e);
            vec![]
        }
    }
}


pub fn is_plugin_ready(hud: &str) -> bool {
    // 使用读锁，多个读操作可以并发进行
    match REGISTRY.read() {
        Ok(map) => {
            if let Some(module) = map.get(hud) {
                Python::with_gil(|py| {
                    let m = module.as_ref(py);
                    // 使用标准化接口
                    let f = m.getattr("plugin_ready");
                    if let Ok(func) = f { 
                        func.call0().map(|v| v.is_true().unwrap_or(false)).unwrap_or(false) 
                    } else { 
                        true 
                    }
                })
            } else {
                false
            }
        },
        Err(e) => {
            error!("[plugin] is_plugin_ready: failed to acquire read lock for {}: {}", hud, e);
            false
        }
    }
}

// 获取已加载的 Python 模块（克隆 Py<PyAny>，避免持有锁）
pub fn get_module(hud: &str) -> Option<Py<PyAny>> {
    // 使用读锁，多个读操作可以并发进行
    match REGISTRY.read() {
        Ok(map) => map.get(hud).cloned(),
        Err(e) => {
            error!("[plugin] get_module: failed to acquire read lock for {}: {}", hud, e);
            None
        }
    }
}
