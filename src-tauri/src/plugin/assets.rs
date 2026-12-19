//! Optional API 2 resources. Only the host downloads pinned resource files.
//! Reference thumbnails are local to an installed package digest, never in a scene.
use super::{Manifest, Plugin};
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Resource {
    pub path: String,
    pub source: String,
    pub bytes: u64,
    pub sha256: String,
}

pub fn validate(m: &Manifest) -> Result<()> {
    if m.api == 1 {
        ensure!(m.resources.is_empty(), "Resources require API 2");
        return Ok(());
    }
    ensure!(
        m.api == 2
            && m.runtime != "html"
            && m.resources.len() <= 4
            && (m.files.is_empty() || m.files == ["reference-images"]),
        "Invalid API 2 resources"
    );
    let name = regex::Regex::new(r"^[a-z][a-z0-9_]{0,31}$")?;
    let path = regex::Regex::new(
        r"^[A-Za-z0-9_-]{1,80}/[A-Za-z0-9_-]{1,80}/[a-f0-9]{40}/(?:[A-Za-z0-9_-]+/)*[A-Za-z0-9_.-]+\.[A-Za-z0-9]{1,12}$",
    )?;
    for (key, resource) in &m.resources {
        ensure!(
            name.is_match(key)
                && matches!(resource.source.as_str(), "github" | "github-lfs")
                && (1..=24 * 1024 * 1024).contains(&resource.bytes)
                && resource.path.len() <= 300
                && path.is_match(&resource.path)
                && resource.sha256.len() == 64
                && resource
                    .sha256
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()),
            "Invalid pinned resource"
        );
    }
    Ok(())
}

pub fn resource_path(base: &Path, resource: &Resource) -> PathBuf {
    base.join("resources").join(format!(
        "{}.{}",
        resource.sha256,
        resource.path.rsplit('.').next().unwrap()
    ))
}

pub fn allows_images(p: &Plugin) -> bool {
    p.digest.is_some() && p.spec.api == 2 && p.spec.files == ["reference-images"]
}
pub fn reference_path(p: &Plugin) -> Result<PathBuf> {
    ensure!(allows_images(p), "Plugin has no reference image access");
    Ok(p.path
        .with_file_name(format!("references-{}.json", p.digest.as_deref().unwrap())))
}
pub fn references(p: &Plugin) -> Result<Vec<String>> {
    let path = reference_path(p)?;
    if !path.try_exists()? {
        return Ok(vec![]);
    }
    ensure!(
        path.metadata()?.len() <= 2_100_000,
        "Reference file too large"
    );
    let refs: Vec<String> = serde_json::from_slice(&fs::read(path)?)?;
    check(&refs)?;
    Ok(refs)
}
fn check(refs: &[String]) -> Result<()> {
    ensure!(
        refs.len() <= 8
            && refs.iter().all(|s| s.len() <= 262144
                && s.starts_with("/9j/")
                && s.len() % 4 == 0
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"/+=".contains(&b))),
        "Invalid reference images"
    );
    Ok(())
}
pub fn replace(p: &Plugin, refs: Vec<String>) -> Result<()> {
    let path = reference_path(p)?;
    check(&refs)?;
    if refs.is_empty() {
        if path.try_exists()? {
            fs::remove_file(path)?;
        }
    } else {
        let temp = path.with_extension("tmp");
        fs::write(&temp, serde_json::to_vec(&refs)?)?;
        fs::rename(temp, path)?;
    }
    Ok(())
}
