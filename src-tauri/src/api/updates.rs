//! Only use the host repository. A plugin index can never supply host updates.
use anyhow::{ensure, Result};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::time::Duration;

const REPO: &str = "alvinfunborn/screen-hud";
fn select(release: &Value) -> Result<Option<(String, String, String)>> {
    let tag = release["tag_name"].as_str().unwrap_or("");
    let v = semver::Version::parse(tag.trim_start_matches('v'))?;
    if v <= semver::Version::parse(env!("CARGO_PKG_VERSION"))?
        || !v.pre.is_empty()
        || release["draft"] == true
        || release["prerelease"] == true
    {
        return Ok(None);
    }
    ensure!(tag == format!("v{v}"), "Invalid release version");
    let filename = format!("screen-hud_{v}_x64-setup.exe");
    let asset = release["assets"]
        .as_array()
        .and_then(|a| a.iter().find(|x| x["name"] == filename))
        .ok_or_else(|| anyhow::anyhow!("No compatible Windows installer"))?;
    let digest = asset["digest"]
        .as_str()
        .and_then(|s| s.strip_prefix("sha256:"))
        .unwrap_or("");
    ensure!(
        digest.len() == 64 && digest.bytes().all(|c| c.is_ascii_hexdigit()),
        "Missing installer checksum"
    );
    Ok(Some((tag.into(), filename, digest.into())))
}
async fn check(download: Option<String>) -> Result<Value> {
    let client = reqwest::Client::builder()
        .https_only(true)
        .timeout(Duration::from_secs(120))
        .user_agent("ScreenHUD-updates")
        .build()?;
    let response = client
        .get(format!(
            "https://api.github.com/repos/{REPO}/releases/latest"
        ))
        .send()
        .await?;
    let mut info = json!({"current":env!("CARGO_PKG_VERSION")});
    if response.status() == 404 {
        return Ok(info);
    }
    let bytes = response.error_for_status()?.bytes().await?;
    ensure!(bytes.len() < 2_000_000, "Release metadata too large");
    let Some((tag, name, digest)) = select(&serde_json::from_slice(&bytes)?)? else {
        return Ok(info);
    };
    info["available"] = json!(tag);
    if let Some(requested) = download {
        ensure!(tag == requested, "Release changed. Check again.");
        let mut response = client
            .get(format!(
                "https://github.com/{REPO}/releases/download/{tag}/{name}"
            ))
            .send()
            .await?
            .error_for_status()?;
        let mut installer = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            ensure!(
                installer.len() + chunk.len() <= 128 * 1024 * 1024,
                "Installer too large"
            );
            installer.extend_from_slice(&chunk)
        }
        ensure!(
            format!("{:x}", Sha256::digest(&installer)) == digest,
            "Installer checksum mismatch"
        );
        let dir = crate::system::monitoring::data_dir().join("updates");
        std::fs::create_dir_all(&dir)?;
        let file = dir.join(name);
        let tmp = file.with_extension("partial");
        std::fs::write(&tmp, installer)?;
        std::fs::rename(tmp, file)?;
        std::process::Command::new(
            std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default())
                .join("explorer.exe"),
        )
        .arg(dir)
        .spawn()?;
        info["downloaded"] = json!(true)
    }
    Ok(info)
}
#[tauri::command]
pub async fn updates(
    window: tauri::WebviewWindow,
    download: Option<String>,
) -> Result<Value, String> {
    if window.label() != "main" {
        return Err("Main window required".into());
    }
    check(download).await.map_err(|e| e.to_string())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn host_updates_require_matching_installer() {
        let mut release = json!({"tag_name":"v9.0.0","assets":[{"name":"screen-hud_9.0.0_x64-setup.exe","digest":format!("sha256:{}","a".repeat(64))}]});
        assert!(select(&release).unwrap().is_some());
        release["assets"][0]["digest"] = Value::Null;
        assert!(select(&release).is_err());
        release["tag_name"] = json!("v0.0.1");
        assert!(select(&release).unwrap().is_none());
    }
}
