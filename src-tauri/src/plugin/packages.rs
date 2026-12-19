//! Single-file packages with fixed roles. No archive paths, extraction or install scripts.
use super::{Manifest, Plugin, ScanIssue};
use anyhow::{bail, ensure, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::Path};

const LIMIT: usize = 1024 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Content {
    pub manifest: Manifest,
    pub html: Option<String>,
    pub python: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Package {
    format: u8,
    payload: String,
    sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    proof: Option<serde_json::Value>,
}

#[derive(Serialize, Deserialize)]
struct Record {
    current: Package,
    previous: Option<Package>,
}

pub fn check_id(id: &str) -> Result<()> {
    ensure!(
        id.len() <= 96
            && id.contains('.')
            && id.split('.').all(|part| {
                let head = part.as_bytes().first().is_some_and(u8::is_ascii_lowercase);
                head && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            }),
        "Invalid plugin ID. Use a lowercase reverse domain, e.g. studio.example.timer"
    );
    Ok(())
}

fn file_stem(id: &str) -> String {
    format!("pkg-{id}.json")
}

impl Package {
    pub fn parse(data: &str) -> Result<Self> {
        ensure!(data.len() <= LIMIT, "Plugin exceeds 1 MiB");
        let pkg: Self = serde_json::from_str(data.trim_start_matches('\u{feff}'))?;
        Ok(pkg)
    }
    #[cfg(test)]
    pub fn build(content: Content) -> Result<Self> {
        let payload = serde_json::to_string(&content)?;
        Ok(Self {
            format: 1,
            proof: None,
            sha256: format!("{:x}", Sha256::digest(&payload)),
            payload,
        })
    }
    pub fn inspect(&self, dir: &Path) -> Result<Plugin> {
        ensure!(self.format == 1, "Unsupported package format");
        ensure!(
            format!("{:x}", Sha256::digest(&self.payload)) == self.sha256,
            "Package checksum mismatch"
        );
        let c: Content = serde_json::from_str(&self.payload)?;
        let m = &c.manifest;
        m.validate()?;
        super::runtime::validate_wheels(&m.dependencies)?;
        let id =
            m.id.as_deref()
                .ok_or_else(|| anyhow::anyhow!("A package requires an id"))?;
        semver::Version::parse(&m.version)?;
        ensure!(
            m.runtime == "python" || c.html.as_ref().is_some_and(|s| !s.trim().is_empty()),
            "Missing HTML"
        );
        ensure!(
            m.runtime == "html" || c.python.as_ref().is_some_and(|s| !s.trim().is_empty()),
            "Missing Python"
        );
        ensure!(
            (m.runtime != "html") == c.python.is_some()
                && (m.runtime != "python") == c.html.is_some(),
            "Unexpected code for this runtime"
        );
        Ok(Plugin {
            name: id.into(),
            spec: m.clone(),
            path: dir.join(file_stem(id)),
            digest: Some(self.sha256.clone()),
            previous: None,
            content: Some(c),
            entry_digest: None,
        })
    }
}

pub fn catalog() -> Result<Vec<Package>> {
    Ok(serde_json::from_str(include_str!(
        "../../../distribution/offline.json"
    ))?)
}

fn read(path: &Path) -> Result<Record> {
    ensure!(
        fs::metadata(path)?.len() <= (LIMIT * 3) as u64,
        "Invalid package size"
    );
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}
pub fn load(path: &Path) -> Result<Plugin> {
    let record = read(path)?;
    let dir = path.parent().unwrap();
    let mut plugin = record.current.inspect(dir)?;
    ensure!(plugin.path == path, "Mismatched package ID");
    if let Some(old) = record.previous {
        let p = old.inspect(dir)?;
        ensure!(
            p.name == plugin.name && p.spec.runtime == plugin.spec.runtime,
            "Mismatched previous version"
        );
        plugin.previous = Some(p.spec.version);
    }
    Ok(plugin)
}

pub fn scan(dir: &Path, plugins: &mut BTreeMap<String, Plugin>, issues: &mut Vec<ScanIssue>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if !name.starts_with("pkg-") || !name.ends_with(".json") {
            continue;
        }
        match load(&e.path()) {
            Ok(p) => {
                if let Some(local) = plugins.insert(p.name.clone(), p) {
                    issues.push(ScanIssue {
                        repair: None,
                        name: local.name,
                        message: format!(
                            "Installed package kept. Skipped local folder with the same ID: {}",
                            local.path.display()
                        ),
                    });
                }
            }
            Err(err) => issues.push(ScanIssue {
                repair: name
                    .strip_prefix("pkg-")
                    .and_then(|x| x.strip_suffix(".json"))
                    .filter(|id| check_id(id).is_ok())
                    .map(str::to_owned),
                name,
                message: err.to_string(),
            }),
        }
    }
}

// Replace the record in one rename. The current install survives any validation or write failure.
pub fn change(
    dir: &Path,
    id: &str,
    action: &str,
    new: Option<Package>,
    expected: Option<&str>,
    revoked: &std::collections::HashSet<String>,
) -> Result<Option<Plugin>> {
    check_id(id)?;
    let path = dir.join(file_stem(id));
    let prior = if path.exists() {
        Some(read(&path)?)
    } else {
        None
    };
    ensure!(
        prior.as_ref().map(|p| p.current.sha256.as_str()) == expected,
        "Installation changed. Refresh the library."
    );
    // Keep photos for a rollback, but erase them when their version is discarded.
    let discard = |pkg: &Package| -> Result<()> {
        let p = pkg.inspect(dir)?;
        if super::assets::allows_images(&p) {
            super::assets::replace(&p, vec![])?;
        }
        Ok(())
    };
    let obsolete = prior
        .as_ref()
        .and_then(|p| p.previous.as_ref())
        .filter(|_| action == "install")
        .map(|p| p.inspect(dir))
        .transpose()?;
    let next = match (action, prior, new) {
        ("install", prior, Some(pkg)) => {
            let next = pkg.inspect(dir)?;
            ensure!(next.name == id, "Wrong plugin ID");
            if let Some(old) = &prior {
                let current = old.current.inspect(dir)?;
                ensure!(
                    current.name == id && current.spec.runtime == next.spec.runtime,
                    "Cannot change ID or runtime in an update"
                );
                ensure!(
                    semver::Version::parse(&next.spec.version)?
                        .cmp_precedence(&semver::Version::parse(&current.spec.version)?)
                        .is_gt(),
                    "Use a newer version or roll back"
                );
            }
            Record {
                current: pkg,
                previous: prior.map(|p| p.current),
            }
        }
        (
            "rollback",
            Some(Record {
                current,
                previous: Some(old),
            }),
            None,
        ) => {
            let from = current.inspect(dir)?;
            let to = old.inspect(dir)?;
            ensure!(
                to.name == id && from.name == id && to.spec.runtime == from.spec.runtime,
                "Rollback ID mismatch"
            );
            Record {
                current: old,
                previous: Some(current),
            }
        }
        ("uninstall", Some(record), None) => {
            discard(&record.current)?;
            if let Some(old) = &record.previous {
                discard(old)?;
            }
            fs::remove_file(path)?;
            return Ok(None);
        }
        _ => bail!("Package action unavailable"),
    };
    ensure!(!revoked.contains(&next.current.sha256), "Release revoked");
    let mut plugin = next.current.inspect(dir)?;
    if let Some(old) = &next.previous {
        plugin.previous = Some(old.inspect(dir)?.spec.version);
    }
    fs::create_dir_all(dir)?;
    let tmp = path.with_extension("tmp");
    let data = serde_json::to_vec(&next)?;
    ensure!(data.len() <= LIMIT * 3, "Package record too large");
    fs::write(&tmp, data)?;
    if let Some(old) = obsolete {
        if super::assets::allows_images(&old) && old.digest != plugin.digest {
            super::assets::replace(&old, vec![])?;
        }
    }
    fs::rename(tmp, path)?;
    Ok(Some(plugin))
}

pub fn quarantine(dir: &Path, id: &str) -> Result<()> {
    check_id(id)?;
    let file = dir.join(file_stem(id));
    ensure!(
        file.symlink_metadata()?.file_type().is_file() && load(&file).is_err(),
        "Record changed. Rescan first."
    );
    let stamped = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let backup = dir.join(format!("damaged-{id}-{stamped}.bak"));
    ensure!(!backup.try_exists()?, "Backup already exists");
    fs::rename(file, backup)?;
    Ok(())
}
