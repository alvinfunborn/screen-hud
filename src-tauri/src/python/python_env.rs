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
  pub fn new() -> Self { Self { python_path: None, is_initialized: false } }

  pub fn initialize(&mut self) -> Result<(), String> {
    if self.is_initialized { return Ok(()); }
    // 1) 检测可用 python 可执行文件
    let candidates = ["python", "python3", "py"]; // 尽量通用
    let mut found: Option<PathBuf> = None;
    for cmd in &candidates {
      if let Ok(out) = new_cmd(cmd)
        .arg("-c").arg("import sys; print(sys.executable)")
        .stdout(Stdio::piped()).stderr(Stdio::piped()).output() {
        if out.status.success() {
          let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
          if !p.is_empty() { found = Some(PathBuf::from(p)); break; }
        }
      }
    }
    if found.is_none() { return Err("No python executable found in PATH".to_string()); }
    self.python_path = found;

    // 2) 确保 pip 可用（尽量不拉取网络依赖，仅启用 ensurepip）
    let py = self.python_path.as_ref().unwrap();
    let has_pip = new_cmd(py)
      .arg("-m").arg("pip").arg("--version")
      .stdout(Stdio::null()).stderr(Stdio::null()).status()
      .map(|s| s.success()).unwrap_or(false);
    if !has_pip {
      let _ = new_cmd(py)
        .arg("-m").arg("ensurepip").arg("--upgrade")
        .stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
    let ok = new_cmd(py)
      .arg("-m").arg("pip").arg("--version")
      .stdout(Stdio::null()).stderr(Stdio::null()).status()
      .map(|s| s.success()).unwrap_or(false);
    if !ok { return Err("pip not available after ensurepip".to_string()); }

    self.is_initialized = true;
    Ok(())
  }

  pub fn is_ready(&self) -> bool { self.is_initialized }
}

pub fn initialize_python_environment() -> Result<(), String> {
  if PYTHON_ENV_MANAGER.get().is_some() { return Ok(()); }
  let mut manager = PythonEnvManager::new();
  manager.initialize()?;
  PYTHON_ENV_MANAGER.set(manager).map_err(|_| "Python environment already initialized".to_string())
}

pub fn is_python_ready() -> bool { PYTHON_ENV_MANAGER.get().map(|m| m.is_ready()).unwrap_or(false) }