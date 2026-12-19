//! Opt-in, per-login local mailbox for the stdio MCP adapter. No listening network port.
use anyhow::Result;
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub struct Bridge {
    dir: PathBuf,
    session: String,
}
impl Bridge {
    pub fn open(dir: &Path) -> Result<Self> {
        fs::create_dir_all(dir)?;
        let session = SystemTime::now()
            .duration_since(UNIX_EPOCH)?
            .as_nanos()
            .to_string();
        fs::write(dir.join("active"), &session)?;
        Ok(Self {
            dir: dir.into(),
            session,
        })
    }
    pub fn poll(&self) -> Vec<(PathBuf, Value)> {
        let mut entries = vec![];
        let Ok(files) = fs::read_dir(&self.dir) else {
            return entries;
        };
        for file in files.flatten().take(256) {
            let name = file.file_name();
            let name = name.to_string_lossy();
            let Some(id) = name.strip_suffix(".request") else {
                continue;
            };
            if id.len() != 32 || !id.bytes().all(|c| c.is_ascii_hexdigit()) {
                continue;
            }
            let path = file.path();
            let Ok(meta) = file.metadata() else { continue };
            if !meta.is_file() || meta.len() > 8192 {
                continue;
            }
            let Ok(bytes) = fs::read(&path) else { continue };
            if fs::remove_file(&path).is_err() {
                continue;
            }
            let Ok(value) = serde_json::from_slice::<Value>(&bytes) else {
                continue;
            };
            if value["bridge"] == self.session
                && meta
                    .modified()
                    .ok()
                    .and_then(|t| t.elapsed().ok())
                    .is_some_and(|age| age.as_secs() < 5)
            {
                entries.push((path.with_extension("reply"), value));
            }
        }
        entries
    }
    pub fn respond(path: PathBuf, response: Result<Value>) {
        let temp = path.with_extension("out");
        let data = match response {
            Ok(value) => json!({"result":value}),
            Err(e) => json!({"error":e.to_string()}),
        };
        if fs::write(&temp, data.to_string()).is_ok() {
            let _ = fs::rename(temp, path);
        }
    }
}
impl Drop for Bridge {
    fn drop(&mut self) {
        let _ = fs::remove_file(self.dir.join("active"));
    }
}
