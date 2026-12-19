//! Single-file packages with fixed roles. No archive paths, extraction or install scripts.
use super::{Manifest, Plugin, ScanIssue};
use anyhow::{bail, ensure, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::Path};

pub const OFFICIAL_KEY: &str = include_str!("../../../distribution/publisher.pub");
fn unhex(s: &str, n: usize) -> Result<Vec<u8>> {
    ensure!(
        s.len() == 2 * n && s.bytes().all(|c| c.is_ascii_hexdigit()),
        "Invalid signature encoding"
    );
    (0..n)
        .map(|i| Ok(u8::from_str_radix(&s[2 * i..2 * i + 2], 16)?))
        .collect()
}
pub fn check_signature(key: &str, sig: &str, domain: &str, data: &str) -> Result<()> {
    let bytes = unhex(key, 32)?;
    let proof = unhex(sig, 64)?;
    ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, bytes)
        .verify(format!("ScreenHUD/{domain}/1\n{data}").as_bytes(), &proof)
        .map_err(|_| anyhow::anyhow!("Invalid {domain} signature"))
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Proof {
    key: String,
    signature: String,
}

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
    proof: Option<Proof>,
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
        if let Some(proof) = &self.proof {
            check_signature(&proof.key, &proof.signature, "package", &self.payload)?;
        }
        let publisher = self.proof.as_ref().map(|p| p.key.to_ascii_lowercase());
        let official = publisher.as_deref() == Some(OFFICIAL_KEY.trim());
        let c: Content = serde_json::from_str(&self.payload)?;
        let m = &c.manifest;
        m.validate()?;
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
            publisher,
            official,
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
                        name: local.name,
                        message: format!(
                            "Installed package kept. Skipped local folder with the same ID: {}",
                            local.path.display()
                        ),
                    });
                }
            }
            Err(err) => issues.push(ScanIssue {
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
    let next = match (action, prior, new) {
        ("install", prior, Some(pkg)) => {
            let next = pkg.inspect(dir)?;
            ensure!(next.name == id, "Wrong plugin ID");
            ensure!(
                !id.starts_with("org.screenhud.") || next.official,
                "Official plugin signature required"
            );
            if let Some(old) = &prior {
                let current = old.current.inspect(dir)?;
                ensure!(
                    current.publisher.is_none() || current.publisher == next.publisher,
                    "Publisher changed. Update refused."
                );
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
                from.publisher == to.publisher,
                "Cannot roll back to another publisher"
            );
            ensure!(
                to.name == id && from.name == id && to.spec.runtime == from.spec.runtime,
                "Rollback ID mismatch"
            );
            Record {
                current: old,
                previous: Some(current),
            }
        }
        ("uninstall", Some(_), None) => {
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
    fs::rename(tmp, path)?;
    Ok(Some(plugin))
}
