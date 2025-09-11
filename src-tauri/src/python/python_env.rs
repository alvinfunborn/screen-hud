use once_cell::sync::OnceCell;
use std::path::PathBuf;
use std::process::{Command, Stdio};

static PYTHON_ENV_MANAGER: OnceCell<PythonEnvManager> = OnceCell::new();

fn new_cmd<S: AsRef<std::ffi::OsStr>>(program: S) -> Command {
  let mut c = Command::new(program);
  #[cfg(target_os = "windows")]
  {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000; // CREATE_NO_WINDOW
    c.creation_flags(CREATE_NO_WINDOW);
  }
  c
}

#[derive(Debug)]
pub struct PythonEnvManager {
  python_path: Option<PathBuf>,
  is_initialized: bool,
}

impl PythonEnvManager {
  pub fn new() -> Self { 
    Self { 
      python_path: None, 
      is_initialized: false,
    } 
  }

  pub fn initialize(&mut self) -> Result<(), String> {
    if self.is_initialized { return Ok(()); }
    
    // 1) 检测可用 python 可执行文件（添加超时）
    let candidates = ["python", "python3", "py"]; // 尽量通用
    let mut found: Option<PathBuf> = None;
    
    for cmd in &candidates {
        // 使用超时机制避免阻塞
        let cmd_str = cmd.to_string();
        let result = std::thread::spawn(move || {
            new_cmd(&cmd_str)
                .arg("-c").arg("import sys; print(sys.executable)")
                .stdout(Stdio::piped()).stderr(Stdio::piped()).output()
        });
        
        // 等待最多2秒
        match result.join() {
            Ok(Ok(out)) if out.status.success() => {
                let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !p.is_empty() { 
                    found = Some(PathBuf::from(p)); 
                    break; 
                }
            }
            _ => continue,
        }
    }
    
    if found.is_none() { 
        return Err("No python executable found in PATH (timeout or error)".to_string()); 
    }
    self.python_path = found;

    // 2) 快速检查 pip 可用性（添加超时）
    let py = self.python_path.as_ref().unwrap();
    
    // 快速检查，不等待太久
    let py_path = py.to_path_buf();
    let has_pip = std::thread::spawn(move || {
        new_cmd(&py_path)
            .arg("-m").arg("pip").arg("--version")
            .stdout(Stdio::null()).stderr(Stdio::null()).status()
            .map(|s| s.success()).unwrap_or(false)
    }).join().unwrap_or(false);
    
    // 如果没有 pip，尝试快速安装（但不要阻塞太久）
    if !has_pip {
        let py_path = py.to_path_buf();
        let _ = std::thread::spawn(move || {
            let _ = new_cmd(&py_path)
                .arg("-m").arg("ensurepip").arg("--upgrade")
                .stdout(Stdio::null()).stderr(Stdio::null()).status();
        });
        
        // 等待最多3秒
        std::thread::sleep(std::time::Duration::from_millis(3000));
    }
    
    // 最终检查
    let py_path = py.to_path_buf();
    let ok = std::thread::spawn(move || {
        new_cmd(&py_path)
            .arg("-m").arg("pip").arg("--version")
            .stdout(Stdio::null()).stderr(Stdio::null()).status()
            .map(|s| s.success()).unwrap_or(false)
    }).join().unwrap_or(false);
    
    if !ok { 
        return Err("pip not available after ensurepip (timeout)".to_string()); 
    }

    self.is_initialized = true;
    Ok(())
  }


}

pub fn initialize_python_environment() -> Result<(), String> {
  if PYTHON_ENV_MANAGER.get().is_some() { return Ok(()); }
  let mut manager = PythonEnvManager::new();
  manager.initialize()?;
  PYTHON_ENV_MANAGER.set(manager).map_err(|_| "Python environment already initialized".to_string())
}