use crate::{monitor::MonitorInfo, plugin::Manifest};
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, path::Path};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Debug)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}
impl Rect {
    pub fn full(m: &MonitorInfo) -> Self {
        Self {
            x: 0,
            y: 0,
            width: m.width as u32,
            height: m.height as u32,
        }
    }
    pub fn fits(&self, w: u32, h: u32) -> bool {
        self.width > 0
            && self.height > 0
            && self.x <= w
            && self.y <= h
            && self.width <= w - self.x
            && self.height <= h - self.y
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Instance {
    #[serde(default = "default_zoom")]
    pub zoom: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub application: Option<String>,
    pub id: u64,
    pub plugin: String,
    pub name: String,
    pub source: Option<String>,
    pub target: Option<String>,
    pub region: Option<Rect>,
    pub trigger: String,
    pub interval: u64,
    pub scale: u32,
    pub settings: BTreeMap<String, serde_json::Value>,
    pub x: u32,
    pub y: u32,
}
fn default_zoom() -> u32 {
    100
}
pub fn display<'a>(displays: &'a [MonitorInfo], key: &Option<String>) -> Result<&'a MonitorInfo> {
    let mut matches = displays.iter().filter(|m| Some(&m.key) == key.as_ref());
    let first = matches
        .next()
        .ok_or_else(|| anyhow::anyhow!("Display changed. Rebind in settings."))?;
    ensure!(matches.next().is_none(), "Ambiguous display");
    Ok(first)
}
impl Instance {
    pub fn validate(&self, p: &Manifest, displays: &[MonitorInfo]) -> Result<()> {
        ensure!(
            !self.name.trim().is_empty() && self.name.chars().count() <= 60,
            "Invalid instance name"
        );
        ensure!(
            (25..=300).contains(&self.zoom)
                && self.x <= 100
                && self.y <= 100
                && (10..=100).contains(&self.scale),
            "Invalid scale or position"
        );
        ensure!(
            (if p.runtime == "html" {
                self.trigger == "page" && self.interval == 0
            } else {
                matches!(self.trigger.as_str(), "manual" | "live" | "timer")
            }) && self.interval <= 86400000
                && (self.trigger != "timer" || self.interval >= 8),
            "Invalid schedule"
        );
        if let Some(path) = &self.application {
            ensure!(
                Path::new(path).is_absolute()
                    && path.len() <= 32768
                    && path.to_ascii_lowercase().ends_with(".exe"),
                "Choose a running application"
            );
        }
        p.validate_settings(&self.settings)?;
        ensure!(
            self.source.is_some() == (p.input != "none")
                && self.target.is_some() == (p.output == "layer"),
            "Check input and output"
        );
        if self.target.is_some() {
            display(displays, &self.target)?;
        }
        if self.source.is_some() {
            let m = display(displays, &self.source)?;
            if let Some(r) = self.region {
                ensure!(
                    r.fits(m.width as u32, m.height as u32),
                    "Region outside display"
                );
            }
        }
        ensure!(
            (p.input == "region") == self.region.is_some(),
            "Select a valid region"
        );
        if p.api == 0 {
            ensure!(
                self.source == self.target && self.trigger == "live",
                "Legacy layers use their source display and plugin timing"
            );
        }
        Ok(())
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Scene {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub application: Option<String>,
    pub name: String,
    pub instances: Vec<Instance>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Library {
    pub scenes: Vec<Scene>,
    pub active: usize,
    pub next: u64,
}
impl Default for Library {
    fn default() -> Self {
        Self {
            scenes: vec![Scene {
                application: None,
                name: "Default".into(),
                instances: Vec::new(),
            }],
            active: 0,
            next: 1,
        }
    }
}
impl Library {
    pub fn current(&self) -> &[Instance] {
        &self.scenes[self.active].instances
    }
    pub fn edit(&mut self) -> &mut Vec<Instance> {
        &mut self.scenes[self.active].instances
    }
    pub fn get(&self, id: u64) -> Result<&Instance> {
        self.current()
            .iter()
            .find(|i| i.id == id)
            .ok_or_else(|| anyhow::anyhow!("Unknown instance"))
    }
    #[cfg(test)]
    pub fn load(file: &Path) -> Result<Self> {
        if !file.exists() {
            return Ok(Self::default());
        }
        Self::decode(&fs::read(file)?)
    }
    fn decode(bytes: &[u8]) -> Result<Self> {
        let data: Self =
            serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes))?;
        ensure!(
            (1..=9_007_199_254_740_991).contains(&data.next),
            "Invalid instance counter"
        );
        ensure!(
            data.scenes.get(data.active).is_some(),
            "Invalid scene index"
        );
        let mut ids = std::collections::HashSet::new();
        for instance in data.scenes.iter().flat_map(|scene| &scene.instances) {
            ensure!(
                instance.id > 0 && instance.id < data.next && ids.insert(instance.id),
                "Invalid instance ID"
            );
        }
        Ok(data)
    }
    pub fn open(file: &Path) -> Result<(Self, Option<String>)> {
        let bytes = match fs::read(file) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok((Self::default(), None))
            }
            Err(e) => return Err(e.into()),
        };
        if let Ok(lib) = Self::decode(&bytes) {
            return Ok((lib, None));
        }
        let backup = file.with_extension("bak");
        let (lib, source) = match fs::read(&backup).ok().and_then(|b| Self::decode(&b).ok()) {
            Some(lib) => (lib, "Loaded the previous backup"),
            None => (Self::default(), "Opened an empty workspace"),
        };
        Ok((
            lib,
            Some(format!(
                "Could not read {}. {source}. Saving will preserve the damaged file separately.",
                file.display()
            )),
        ))
    }
    pub fn save(&self, file: &Path) -> Result<()> {
        if file.try_exists()? {
            let original = fs::read(file)?;
            if Self::decode(&original).is_ok() {
                let tmp = file.with_extension("bak.tmp");
                fs::write(&tmp, original)?;
                fs::rename(tmp, file.with_extension("bak"))?;
            } else {
                use std::io::Write;
                let time = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)?
                    .as_nanos();
                let damaged = file.with_extension(format!("damaged-{time}.json"));
                let mut copy = fs::OpenOptions::new()
                    .create_new(true)
                    .write(true)
                    .open(damaged)?;
                copy.write_all(&original)?;
                copy.sync_all()?;
            }
        }
        let tmp = file.with_extension("tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        fs::rename(tmp, file)?;
        Ok(())
    }
}
