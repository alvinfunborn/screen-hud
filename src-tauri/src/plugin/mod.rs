pub mod assets;
pub mod packages;
mod plugin_state;
pub mod registry;
pub mod runtime;
mod settings;
mod worker;
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};
pub use worker::Worker;

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub api: u8,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default = "python")]
    pub runtime: String,
    pub description: String,
    pub version: String,
    pub input: String,
    pub output: String,
    pub trigger: String,
    pub interval: u64,
    pub network: Vec<String>,
    pub files: Vec<String>,
    pub dependencies: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub resources: BTreeMap<String, assets::Resource>,
    #[serde(default)]
    pub settings: BTreeMap<String, settings::Field>,
    #[serde(default)]
    pub options: BTreeMap<String, Vec<String>>,
}
#[derive(Clone, Serialize, Debug)]
pub struct Plugin {
    pub name: String,
    pub path: PathBuf,
    pub digest: Option<String>,
    pub previous: Option<String>,
    #[serde(skip)]
    pub content: Option<packages::Content>,
    #[serde(skip)]
    entry_digest: Option<[u8; 32]>,
    #[serde(flatten)]
    pub spec: Manifest,
}

fn python() -> String {
    "python".into()
}
impl Manifest {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            matches!(self.runtime.as_str(), "html" | "python" | "python-html"),
            "plugin.json: invalid runtime"
        );
        if let Some(id) = &self.id {
            packages::check_id(id)?;
        }
        if let Some(title) = &self.title {
            ensure!(
                !title.trim().is_empty() && title.chars().count() <= 60,
                "Invalid title"
            );
        }
        if self.runtime == "html" {
            ensure!(
                self.input == "none"
                    && self.output == "layer"
                    && self.trigger == "page"
                    && self.interval == 0
                    && self.network.is_empty()
                    && self.dependencies.is_empty()
                    && self.files.is_empty(),
                "HTML pages require none/page/layer, interval 0 and empty access lists"
            );
        }
        if self.runtime == "python-html" {
            ensure!(self.output == "layer", "Python + HTML requires a layer");
        }
        assets::validate(self)?;
        ensure!(
            matches!(
                self.input.as_str(),
                "none" | "geometry" | "screen" | "region"
            ),
            "plugin.json: input must be none, geometry, screen or region"
        );
        ensure!(
            if self.runtime == "html" {
                self.trigger == "page"
            } else {
                matches!(self.trigger.as_str(), "timer" | "manual" | "live")
            },
            "plugin.json: trigger must be timer, manual or live"
        );
        ensure!(
            matches!(self.output.as_str(), "layer" | "events" | "none"),
            "plugin.json: output must be layer, events or none"
        );
        ensure!(
            self.interval <= 86400000 && (self.trigger != "timer" || self.interval >= 8),
            "plugin.json: interval must be 0–86400000 ms (timer minimum 8)"
        );
        ensure!(
            self.options.values().all(|v| !v.is_empty()),
            "plugin.json: each option needs at least one choice"
        );

        self.check_fields()
    }
}
impl Plugin {
    pub fn page(&self) -> Result<String> {
        if let Some(c) = &self.content {
            return c
                .html
                .clone()
                .ok_or_else(|| anyhow::anyhow!("Missing HTML"));
        }
        Ok(fs::read_to_string(self.path.join("screen_hud.html"))?)
    }
    pub fn same_local_source(&self, other: &Self) -> bool {
        self.digest.is_none()
            && other.digest.is_none()
            && self.path == other.path
            && self.entry_digest.is_some()
            && self.entry_digest == other.entry_digest
            && self.spec == other.spec
    }
    pub fn unchanged(&self) -> Result<bool> {
        if self.digest.is_some() {
            let disk = packages::load(&self.path)?;
            return Ok(disk.digest == self.digest);
        }
        let current = Self::read(&self.path)?;
        Ok(current.spec == self.spec && current.entry_digest == self.entry_digest)
    }

    pub fn read(path: &Path) -> Result<Self> {
        let path = path.canonicalize()?;
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let file = path.join("plugin.json");
        let spec = if file.exists() {
            let raw = fs::read(file)?;
            let spec: Manifest =
                serde_json::from_slice(raw.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&raw))
                    .map_err(|e| anyhow::anyhow!("plugin.json: {e}"))?;
            spec.validate()?;
            spec
        } else {
            ensure!(
                path.join("screen_hud.html").is_file(),
                "Missing plugin.json or legacy HTML"
            );
            Manifest {
                api: 0,
                resources: BTreeMap::new(),
                id: None,
                title: None,
                runtime: python(),
                description: "Legacy Python + HTML · permissions undeclared".into(),
                version: "legacy".into(),
                input: "screen".into(),
                output: "layer".into(),
                trigger: "live".into(),
                interval: crate::config::get_config()
                    .and_then(|c| c.monitoring)
                    .map_or(16, |m| m.interval)
                    .min(86400000),
                network: vec![],
                files: vec![],
                dependencies: vec![],
                options: BTreeMap::new(),
                settings: BTreeMap::new(),
            }
        };
        if spec.runtime != "html" {
            ensure!(
                path.join("screen_hud.py").is_file(),
                "Missing screen_hud.py"
            );
        }
        if spec.runtime != "python" {
            ensure!(
                path.join("screen_hud.html").is_file(),
                "Missing screen_hud.html"
            );
        }
        use sha2::{Digest, Sha256};
        let mut hash = Sha256::new();
        for (file, required) in [
            ("screen_hud.py", spec.runtime != "html"),
            ("screen_hud.html", spec.runtime != "python" || spec.api == 0),
        ] {
            if required {
                let mut f = fs::File::open(path.join(file))?;
                hash.update(f.metadata()?.len().to_le_bytes());
                std::io::copy(&mut f, &mut hash)?;
            }
        }
        let name = spec.id.clone().unwrap_or(name);
        Ok(Self {
            name,
            path,
            spec,
            digest: None,
            previous: None,
            content: None,
            entry_digest: Some(hash.finalize().into()),
        })
    }
}

pub fn primary_directory() -> Option<PathBuf> {
    plugin_state::candidate_plugins_dirs().into_iter().next()
}

#[derive(Serialize)]
pub struct ScanIssue {
    #[serde(skip_serializing_if = "Option::is_none")]
    repair: Option<String>,
    name: String,
    message: String,
}

pub fn scan(dir: &Path, developer: bool) -> (BTreeMap<String, Plugin>, Vec<ScanIssue>) {
    let mut plugins = BTreeMap::new();
    let mut issues = vec![];
    for dir in plugin_state::candidate_plugins_dirs()
        .into_iter()
        .filter(|_| developer)
    {
        let entries = match fs::read_dir(&dir) {
            Ok(v) => v,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => {
                issues.push(ScanIssue {
                    repair: None,
                    name: dir.display().to_string(),
                    message: e.to_string(),
                });
                continue;
            }
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.join("screen_hud.py").is_file() && !path.join("plugin.json").is_file() {
                continue;
            }
            match Plugin::read(&path) {
                Ok(p) => {
                    if plugins.contains_key(&p.name) {
                        issues.push(ScanIssue {
                            repair: None,
                            name: p.name,
                            message: format!("Duplicate local ID. Skipped {}", p.path.display()),
                        });
                    } else {
                        plugins.insert(p.name.clone(), p);
                    }
                }
                Err(e) => issues.push(ScanIssue {
                    repair: None,
                    name: entry.file_name().to_string_lossy().into_owned(),
                    message: e.to_string(),
                }),
            }
        }
    }
    packages::scan(dir, &mut plugins, &mut issues);
    issues.sort_by(|a, b| a.name.cmp(&b.name));
    (plugins, issues)
}
