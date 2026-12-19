//! Pinned, on-demand Windows interpreter. Local folders retain their own Python.
use crate::system::monitoring;
use anyhow::{ensure, Result};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    ffi::OsString,
    fs,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Mutex,
};
use tauri::ipc::Channel;
static PREPARING: Mutex<()> = Mutex::new(());
pub const VERSION: &str = "3.13.13";
const PY_URL: &str = "https://www.python.org/ftp/python/3.13.13/python-3.13.13-embed-amd64.zip";
const PY_HASH: &str = "8766a8775746235e23cf5aee5027ab1060bb981d93110577adcf3508aa0cbd55";
const PIP_URL:&str="https://files.pythonhosted.org/packages/de/f0/c81e05b613866b76d2d1066490adf1a3dbc4ee9d9c839961c3fc8a6997af/pip-26.0.1-py3-none-any.whl";
const PIP_HASH: &str = "bdb1b08f4274833d62c1aa29e20907365a2ceb950410df15fc9521bad440122b";
pub fn python() -> OsString {
    std::env::var_os("SCREENHUD_PYTHON").unwrap_or_else(|| "python".into())
}
fn root() -> PathBuf {
    monitoring::data_dir().join("runtime")
}
fn base() -> PathBuf {
    root().join(VERSION)
}
fn exe() -> PathBuf {
    base().join("python.exe")
}
pub fn installed() -> bool {
    [
        "python.exe",
        "python313.dll",
        "python313._pth",
        "python313.zip",
        ".generation",
    ]
    .iter()
    .all(|f| base().join(f).is_file())
}
pub fn environment(path: &Path, digest: &str) -> PathBuf {
    path.with_file_name("envs").join(digest).join(VERSION)
}
pub fn needs_setup(p: &super::Plugin) -> bool {
    p.spec.runtime != "html"
        && p.digest.as_ref().is_some_and(|d| {
            !installed()
                || p.spec
                    .resources
                    .values()
                    .any(|m| !super::assets::resource_path(&environment(&p.path, d), m).is_file())
                || !p.spec.dependencies.is_empty()
                    && (!environment(&p.path, d).join(".dependencies").is_file()
                        || !environment(&p.path, d).join("wheels").is_dir())
        })
}
fn command(name: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut cmd = Command::new(name);
    cmd.creation_flags(0x08000000).stdin(Stdio::null());
    cmd
}
pub fn broker(digest: &str, target: &Path) -> Command {
    let mut cmd = command(exe());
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
pub fn validate_wheels(requirements: &[String]) -> Result<()> {
    if requirements.is_empty() {
        return Ok(());
    }
    let pinned = regex::Regex::new(
        r"^[a-zA-Z0-9][a-zA-Z0-9_.-]*==[0-9][a-zA-Z0-9.+_!-]* --hash=sha256:[0-9a-f]{64}$",
    )?;
    ensure!(
        requirements.len() <= 128
            && requirements
                .iter()
                .all(|r| r.len() < 320 && pinned.is_match(r)),
        "Package requires exact versions and SHA-256 hashes"
    );
    Ok(())
}
fn fetch(url: &str, hash: &str, dest: &Path, expected: Option<usize>) -> Result<()> {
    let valid = |bytes: &[u8]| {
        expected.is_none_or(|n| bytes.len() == n) && format!("{:x}", Sha256::digest(bytes)) == hash
    };
    if fs::read(dest).is_ok_and(|bytes| valid(&bytes)) {
        return Ok(());
    }
    let bytes = tauri::async_runtime::block_on(async {
        let mut response = reqwest::Client::builder()
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .timeout(std::time::Duration::from_secs(150))
            .build()?
            .get(url)
            .send()
            .await?
            .error_for_status()?;
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            ensure!(
                bytes.len() + chunk.len() <= expected.unwrap_or(24 * 1024 * 1024),
                "Runtime download too large"
            );
            bytes.extend_from_slice(&chunk);
        }
        Ok::<_, anyhow::Error>(bytes)
    })?;
    ensure!(valid(&bytes), "Runtime checksum mismatch");
    let tmp = dest.with_extension("partial");
    fs::write(&tmp, bytes)?;
    fs::rename(tmp, dest)?;
    Ok(())
}
fn install() -> Result<()> {
    ensure!(
        cfg!(target_arch = "x86_64"),
        "Managed Python requires Windows x64"
    );
    let root = root();
    fs::create_dir_all(&root)?;
    let archive = root.join("python-3.13.13.zip");
    fetch(PY_URL, PY_HASH, &archive, None)?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos()
        .to_string();
    let stage = root.join(format!("stage-{stamp}"));
    let ps = PathBuf::from(
        std::env::var_os("SystemRoot")
            .ok_or_else(|| anyhow::anyhow!("Windows path unavailable"))?,
    )
    .join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let status=command(ps).args(["-NoProfile","-NonInteractive","-Command",r#"$ErrorActionPreference='Stop'; Add-Type -AssemblyName System.IO.Compression.FileSystem; [IO.Compression.ZipFile]::ExtractToDirectory($env:HUD_ARCHIVE,$env:HUD_STAGE)"#]).env("HUD_STAGE",&stage).env("HUD_ARCHIVE",archive).output()?;
    ensure!(status.status.success(), "Failed to extract managed Python");
    ensure!(
        command(stage.join("python.exe"))
            .args([
                "-I",
                "-S",
                "-c",
                "import ctypes,json,sys;assert sys.version_info[:3]==(3,13,13)"
            ])
            .output()?
            .status
            .success(),
        "Managed interpreter failed its startup check"
    );
    fs::write(stage.join(".generation"), &stamp)?;
    let old = root.join(format!("previous-{stamp}"));
    if base().exists() {
        fs::rename(base(), &old)?
    }
    if let Err(e) = fs::rename(&stage, base()) {
        if old.exists() {
            let _ = fs::rename(old, base());
        }
        return Err(e.into());
    }
    if old.exists() {
        let _ = fs::remove_dir_all(old);
    }
    Ok(())
}
fn size(path: &Path) -> u64 {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return 0;
    };
    use std::os::windows::fs::MetadataExt;
    if meta.file_attributes() & 0x400 != 0 {
        return 0;
    }
    if meta.is_dir() {
        fs::read_dir(path)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| size(&e.path()))
            .sum()
    } else {
        meta.len()
    }
}
fn info() -> Value {
    let python = if installed() { Some(VERSION) } else { None };
    let generation = fs::read(base().join(".generation")).ok();
    let envs = monitoring::data_dir().join("packages/envs");
    let envs:Vec<_>=fs::read_dir(envs).into_iter().flatten().flatten().filter_map(|e|{
  let name=e.file_name().into_string().ok()?;
  if !digest_ok(&name)||!e.file_type().ok()?.is_dir(){return None}
  Some(json!({"digest":name,"bytes":size(&e.path()),"ready":generation.is_some() && fs::read(e.path().join(VERSION).join(".ready")).ok()==generation}))
 }).collect();
    json!({"python":python,"version":VERSION,"bytes":size(&root()),"envs":envs})
}
fn digest_ok(d: &str) -> bool {
    d.len() == 64
        && d.bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}
fn prepare(
    action: &str,
    info_arg: Option<(String, String)>,
    progress: Channel<String>,
) -> Result<Value> {
    if action == "check" {
        return Ok(info());
    }
    let _lock = PREPARING
        .try_lock()
        .map_err(|_| anyhow::anyhow!("Runtime setup already in progress"))?;
    let step = |s: &str| {
        let _ = progress.send(s.to_string());
    };
    if action == "download" {
        step("Downloading managed Python");
        install()?;
        return Ok(info());
    }
    let (id, digest) = info_arg.ok_or_else(|| anyhow::anyhow!("Select a package"))?;
    ensure!(digest_ok(&digest), "Invalid digest");
    let dir = monitoring::data_dir().join("packages");
    if action == "remove" {
        let path = dir.join("envs").join(&digest);
        ensure!(
            path.symlink_metadata()?.file_type().is_dir(),
            "Invalid environment"
        );
        if installed() && path.join(VERSION).join(".ready").exists() {
            ensure!(
                broker(&digest, &path)
                    .args(["--remove", "-"])
                    .output()?
                    .status
                    .success(),
                "Stop the worker before cleanup"
            );
        }
        fs::remove_dir_all(path)?;
        return Ok(info());
    }
    ensure!(
        action == "prepare" && installed(),
        "Install managed Python first"
    );
    super::packages::check_id(&id)?;
    let p = super::packages::load(&dir.join(format!("pkg-{id}.json")))?;
    ensure!(
        p.digest.as_ref() == Some(&digest) && p.spec.runtime != "html",
        "Package changed or does not need Python"
    );
    let requirements = &p.spec.dependencies;
    validate_wheels(requirements)?;
    let target = environment(&p.path, &digest);
    fs::create_dir_all(&target)?;
    for resource in p.spec.resources.values() {
        step("Downloading plugin resources");
        let base = if resource.source == "github-lfs" {
            "https://media.githubusercontent.com/media"
        } else {
            "https://raw.githubusercontent.com"
        };
        fs::create_dir_all(target.join("resources"))?;
        fetch(
            &format!("{}/{}", base, resource.path),
            &resource.sha256,
            &super::assets::resource_path(&target, resource),
            Some(resource.bytes as usize),
        )?;
    }
    step("Preparing Windows AppContainer");
    ensure!(
        broker(&digest, &target)
            .args(["--prepare", "-"])
            .output()?
            .status
            .success(),
        "Could not prepare Windows AppContainer"
    );
    if !requirements.is_empty() {
        step("Downloading and verifying pinned wheels");
        let pip = root().join("pip-26.0.1.whl");
        fetch(PIP_URL, PIP_HASH, &pip, None)?;
        let req = target.join("locked.txt");
        fs::write(&req, requirements.join("\n"))?;
        let wheels = target.join("wheels");
        let staging = target.join("staging");
        if staging.exists() {
            fs::remove_dir_all(&staging)?;
        }
        let result=command(exe()).args(["-I","-S","-c","import sys,runpy;sys.path.insert(0,sys.argv.pop(1));runpy.run_module('pip',run_name='__main__')"]).arg(pip).args(["--isolated","--disable-pip-version-check","install","--no-input","--only-binary=:all:","--no-deps","--require-hashes","--timeout","20","--retries","1","--target"]).arg(&staging).arg("-r").arg(&req).output()?;
        ensure!(
            result.status.success(),
            "Wheel setup failed. Check hashes, network and Python compatibility."
        );
        // pip moves packages out of a private temporary directory. Restore
        // inheritance on the new wheel tree only, before making it active.
        let icacls = PathBuf::from(
            std::env::var_os("SystemRoot")
                .ok_or_else(|| anyhow::anyhow!("Windows path unavailable"))?,
        )
        .join("System32/icacls.exe");
        ensure!(
            command(icacls)
                .arg(&staging)
                .args(["/reset", "/T", "/L", "/Q"])
                .output()?
                .status
                .success(),
            "Unable to prepare isolated dependency access"
        );
        if wheels.exists() {
            fs::remove_dir_all(&wheels)?;
        }
        fs::rename(staging, wheels)?;
        fs::write(target.join(".dependencies"), "ready")?;
    }
    step("Runtime ready");
    Ok(info())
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
    let mutating = action != "check";
    if mutating {
        monitoring::request(json!({"op":"runtime_check","action":action,"plugin":info.as_ref().map(|i|&i.0),"digest":info.as_ref().map(|i|&i.1)})).await?;
    }
    let result = tauri::async_runtime::spawn_blocking(move || {
        prepare(&action, info, progress).map_err(|e| e.to_string())
    })
    .await;
    if mutating {
        let _ = monitoring::request(json!({"op":"runtime_done"})).await;
    }
    result.map_err(|e| e.to_string())?
}
