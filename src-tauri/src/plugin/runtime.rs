//! Per-package isolated Python runtime. No Python process runs during discovery.
use crate::system::monitoring;
use anyhow::{ensure, Result};
use serde_json::{json, Value};
use std::{
    ffi::OsString,
    os::windows::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
    sync::Mutex,
};
use tauri::ipc::Channel;

static PREPARING: Mutex<()> = Mutex::new(());

pub fn python() -> OsString {
    if let Some(name) = std::env::var_os("SCREENHUD_PYTHON") {
        return name;
    }
    let saved = monitoring::data_dir().join("python-path");
    if let Ok(path) = std::fs::read_to_string(saved) {
        if Path::new(path.trim()).is_file() {
            return path.trim().into();
        }
    }
    "python".into()
}
fn command(name: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut cmd = Command::new(name);
    cmd.creation_flags(0x08000000).stdin(Stdio::null());
    cmd
}
pub fn broker(digest: &str, target: &Path) -> Command {
    let mut cmd = command(python());
    cmd.args([
        "-I",
        "-S",
        "-B",
        "-X",
        "utf8",
        "-u",
        "-c",
        include_str!("../../../sdk/container_worker.py"),
    ])
    .arg(format!("ScreenHUD.{}", &digest[..40]))
    .arg(target);
    cmd
}
fn check() -> Value {
    let python = command(python())
        .args(["-I", "-S", "-c", "import sys;print(sys.version.split()[0])"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
    let uv = command("uv")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success());
    json!({"python":python,"uv":uv})
}

fn prepare(
    action: &str,
    info: Option<(String, String)>,
    progress: Channel<String>,
) -> Result<Value> {
    if action == "check" {
        return Ok(check());
    }
    let _lock = PREPARING
        .try_lock()
        .map_err(|_| anyhow::anyhow!("Runtime setup already in progress"))?;
    let step = |s: &str| {
        let _ = progress.send(s.to_string());
    };
    if action == "download" {
        ensure!(
            check()["python"].is_null() && std::env::var_os("SCREENHUD_PYTHON").is_none(),
            "Check SCREENHUD_PYTHON first"
        );
        step("Downloading Python 3.12 via uv");
        let managed = monitoring::data_dir().join("python");
        let installed = command("uv")
            .args(["python", "install", "3.12"])
            .env("UV_PYTHON_INSTALL_DIR", &managed)
            .env("UV_PYTHON_BIN_DIR", managed.join("bin"))
            .output()?;
        ensure!(
            installed.status.success(),
            "uv could not download Python 3.12"
        );
        let found = command("uv")
            .args(["python", "find", "--managed-python", "3.12"])
            .env("UV_PYTHON_INSTALL_DIR", &managed)
            .output()?;
        ensure!(found.status.success(), "uv could not download Python 3.12");
        let path = String::from_utf8(found.stdout)?;
        ensure!(
            Path::new(path.trim()).is_absolute() && Path::new(path.trim()).is_file(),
            "Invalid interpreter"
        );
        std::fs::write(monitoring::data_dir().join("python-path"), path.trim())?;
        return Ok(check());
    }
    ensure!(action == "prepare", "Unknown runtime operation");
    let (id, digest) = info.ok_or_else(|| anyhow::anyhow!("Select an installed Python package"))?;
    super::packages::check_id(&id)?;
    let dir = monitoring::data_dir().join("packages");
    let p = super::packages::load(&dir.join(format!("pkg-{id}.json")))?;
    ensure!(
        p.digest.as_ref() == Some(&digest) && p.spec.runtime != "html",
        "Package changed or does not need Python"
    );
    let requirements = &p.spec.dependencies;
    let pinned = regex::Regex::new(
        r"^[a-zA-Z0-9][a-zA-Z0-9_.-]*==[0-9][a-zA-Z0-9.+_!-]* --hash=sha256:[0-9a-f]{64}$",
    )?;
    ensure!(
        requirements.len() <= 128
            && requirements
                .iter()
                .all(|r| r.len() < 320 && pinned.is_match(r)),
        "Requires exact versions and SHA-256 hashes. Check the package manifest."
    );
    let target = dir.join("envs").join(&digest).join("container");
    step("Preparing Windows AppContainer");
    ensure!(
        broker(&digest, &target)
            .args(["--prepare", "-"])
            .output()?
            .status
            .success(),
        "Could not prepare Windows AppContainer. Check Python and disk space."
    );
    if !requirements.is_empty() && !target.join(".dependencies").is_file() {
        step("Downloading and verifying pinned wheels");
        let req = target.join("locked.txt");
        std::fs::write(&req, requirements.join("\n"))?;
        let wheels = target.join("Lib/site-packages");
        std::fs::create_dir_all(&wheels)?;
        let result = command(python())
            .args([
                "-I",
                "-m",
                "pip",
                "--isolated",
                "--disable-pip-version-check",
                "install",
                "--no-input",
                "--only-binary=:all:",
                "--no-deps",
                "--require-hashes",
                "--timeout",
                "20",
                "--retries",
                "1",
                "--target",
            ])
            .arg(&wheels)
            .arg("-r")
            .arg(&req)
            .output()?;
        ensure!(
            result.status.success(),
            "Wheel setup failed. Check hashes, network and Python compatibility."
        );
        std::fs::write(target.join(".dependencies"), "ready")?;
    }
    step("Runtime ready");
    Ok(check())
}

#[tauri::command]
pub async fn runtime(
    window: tauri::WebviewWindow,
    action: String,
    info: Option<(String, String)>,
    progress: Channel<String>,
) -> Result<Value, String> {
    if window.label() != "main" {
        return Err("Main window required".into());
    }
    if let Some((id, digest)) = &info {
        monitoring::request(json!({"op":"runtime_check","plugin":id,"digest":digest})).await?;
    }
    tauri::async_runtime::spawn_blocking(move || {
        prepare(&action, info, progress).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}
