//! GitHub registry transport. Runs on Tauri's async runtime, never on the capture loop.
use super::packages::{check_id, Package};
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, path::Path, time::Duration};

const MAX_BYTES: usize = 1024 * 1024;

pub const OFFICIAL_REPOSITORY: &str = "alvinfunborn/screen-hud-registry";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Index {
    #[serde(default)]
    sequence: u64,
    #[serde(default)]
    revoked: Vec<String>,
    format: u8,
    entries: Vec<Entry>,
}

#[derive(Deserialize, Serialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    publisher: String,
    id: String,
    title: String,
    version: String,
    repository: String,
    api: u16,
    runtime: String,
    sha256: String,
}

fn validate_repository(repo: &str) -> Result<()> {
    ensure!(
        repo.split('/').count() == 2
            && repo.split('/').all(|s| (1..=100).contains(&s.len())
                && !s.starts_with('.')
                && s.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b'_'))),
        "Enter a GitHub repository as owner/name"
    );
    Ok(())
}

#[derive(Serialize, Deserialize, Default)]
pub struct Policy {
    pub sequence: u64,
    pub revoked: HashSet<String>,
    pub signature: String,
}
pub fn signed_policy(raw: &str, proof: &str) -> Result<Policy> {
    super::packages::check_signature(
        super::packages::OFFICIAL_KEY.trim(),
        proof.trim(),
        "index",
        raw,
    )?;
    parse_index(raw)?;
    let parsed: Index = serde_json::from_str(raw)?;
    ensure!(
        parsed.sequence > 0
            && parsed.revoked.iter().all(|s| s.len() == 64
                && s.bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())),
        "Invalid registry policy"
    );
    Ok(Policy {
        sequence: parsed.sequence,
        revoked: parsed.revoked.into_iter().collect(),
        signature: proof.trim().into(),
    })
}
fn parse_index(text: &str) -> Result<Vec<Entry>> {
    ensure!(text.len() <= MAX_BYTES, "Index exceeds 1 MiB");
    let index: Index = serde_json::from_str(text.trim_start_matches('\u{feff}'))?;
    ensure!(
        index.format == 1 && index.entries.len() <= 1000,
        "Unsupported registry format or size"
    );
    let mut ids = HashSet::new();
    for e in &index.entries {
        check_id(&e.id)?;
        ensure!(
            e.publisher.len() == 64
                && e.publisher.bytes().all(|b| b.is_ascii_hexdigit())
                && !index.revoked.contains(&e.sha256),
            "Invalid publisher or revoked release"
        );
        validate_repository(&e.repository)?;
        ensure!(ids.insert(&e.id), "Duplicate registry ID: {}", e.id);
        let v = semver::Version::parse(&e.version)?;
        ensure!(
            v.pre.is_empty()
                && v.build.is_empty()
                && e.sha256.len() == 64
                && e.sha256
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
                && !e.title.trim().is_empty()
                && e.title.chars().count() <= 60
                && e.api > 0
                && !e.runtime.is_empty()
                && e.runtime.len() <= 32,
            "Invalid metadata for {}",
            e.id
        );
    }
    Ok(index.entries)
}

fn verify(raw: &str, entry: &Entry) -> Result<()> {
    let p = Package::parse(raw)?.inspect(Path::new("."))?;
    ensure!(
        p.publisher.as_ref() == Some(&entry.publisher)
            && p.name == entry.id
            && p.spec.version == entry.version
            && p.spec.runtime == entry.runtime
            && u16::from(p.spec.api) == entry.api
            && p.digest.as_ref() == Some(&entry.sha256)
            && p.spec.title.as_deref().unwrap_or(&p.name) == entry.title,
        "The downloaded package does not match the registry. Refresh the index."
    );
    Ok(())
}

async fn fetch(url: String) -> Result<String> {
    let client = reqwest::Client::builder()
        .user_agent("ScreenHUD-registry/1")
        .timeout(Duration::from_secs(25))
        .https_only(true)
        .redirect(reqwest::redirect::Policy::custom(|a| {
            if a.previous().len() < 4
                && a.url().scheme() == "https"
                && matches!(
                    a.url().host_str(),
                    Some(
                        "release-assets.githubusercontent.com"
                            | "objects.githubusercontent.com"
                            | "github.com"
                            | "raw.githubusercontent.com"
                    )
                )
            {
                a.follow()
            } else {
                a.stop()
            }
        }))
        .build()?;
    let mut response = client.get(url).send().await.map_err(|e| e.without_url())?;
    ensure!(
        response.status().is_success(),
        "GitHub returned {}. Check the public repository, main branch and release.",
        response.status()
    );
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|e| e.without_url())? {
        ensure!(
            bytes.len() + chunk.len() <= MAX_BYTES,
            "Download exceeds 1 MiB"
        );
        bytes.extend_from_slice(&chunk);
    }
    Ok(String::from_utf8(bytes)?)
}

async fn query(
    repository: String,
    selection: Option<(String, String)>,
) -> Result<serde_json::Value> {
    validate_repository(&repository)?;
    let index = fetch(format!(
        "https://raw.githubusercontent.com/{repository}/main/index.json"
    ))
    .await?;
    let entries = parse_index(&index)?;
    if repository.eq_ignore_ascii_case(OFFICIAL_REPOSITORY) {
        let proof = fetch(format!(
            "https://raw.githubusercontent.com/{repository}/main/index.json.sig"
        ))
        .await?;
        crate::system::monitoring::request(
            serde_json::json!({"op":"policy","index":index,"proof":proof}),
        )
        .await
        .map_err(anyhow::Error::msg)?;
    }
    if let Some((id, digest)) = selection {
        let e = entries
            .iter()
            .find(|e| e.id == id && e.sha256 == digest)
            .ok_or_else(|| anyhow::anyhow!("Registry changed. Refresh the index."))?;
        ensure!(
            e.api == 1 && matches!(e.runtime.as_str(), "html" | "python" | "python-html"),
            "Unsupported SDK or runtime"
        );
        let repo = &e.repository;
        let version = &e.version;
        let raw = fetch(format!(
            "https://github.com/{repo}/releases/download/v{version}/{id}-{version}.hudplugin"
        ))
        .await?;
        verify(&raw, e)?;
        return Ok(serde_json::Value::String(raw));
    }
    Ok(serde_json::to_value(entries)?)
}

#[tauri::command]
pub async fn registry(
    window: tauri::WebviewWindow,
    repository: String,
    selection: Option<(String, String)>,
) -> Result<serde_json::Value, String> {
    if window.label() != "main" {
        return Err("Main window required".into());
    }
    query(repository, selection)
        .await
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn index_requires_unique_ids_and_an_exact_release_match() {
        let raw = &serde_json::to_string(&super::super::packages::catalog().unwrap()[0]).unwrap();
        let index = include_str!("../../../distribution/index.example.json");
        let proof = include_str!("../../../distribution/index.example.json.sig");
        assert_eq!(signed_policy(index, proof).unwrap().sequence, 1);
        assert!(signed_policy(&index.replace("1.0.0", "1.0.1"), proof).is_err());
        let entries = parse_index(index).unwrap();
        verify(raw, &entries[0]).unwrap();
        let packages = super::super::packages::catalog().unwrap();
        assert_eq!(entries.len(), packages.len());
        for (pkg, entry) in packages.iter().zip(entries.iter()) {
            verify(&serde_json::to_string(pkg).unwrap(), entry).unwrap();
        }
        let mut entry = serde_json::to_value(&entries[0]).unwrap();
        assert!(parse_index(&json!({"format":1,"entries":[entry,entry]}).to_string()).is_err());
        entry["sha256"] = json!("0".repeat(64));
        assert!(verify(raw, &serde_json::from_value(entry).unwrap()).is_err());
        for repo in [
            "https://github.com/a/b",
            "owner/../path",
            "user/b?x",
            "x/..",
            "/name",
        ] {
            assert!(validate_repository(repo).is_err());
        }
    }
}
