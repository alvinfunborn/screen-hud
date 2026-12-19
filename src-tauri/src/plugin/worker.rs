use crate::monitor::Image;
use anyhow::{ensure, Result};
use serde_json::Value;
use std::{
    io::{BufRead, BufReader, Read, Write},
    process::{Child, Command, Stdio},
    sync::{
        mpsc::{self, Receiver, SyncSender},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use windows::Win32::{Foundation::HANDLE, System::JobObjects::*};

// Tie the whole worker tree to this host even if Windows closes the app abruptly.
fn job_for(child: &Child) -> Result<OwnedHandle> {
    unsafe {
        let job = CreateJobObjectW(None, windows::core::PCWSTR::null())?;
        let owned = OwnedHandle::from_raw_handle(job.0);
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
            std::mem::size_of_val(&limits) as u32,
        )?;
        AssignProcessToJobObject(job, HANDLE(child.as_raw_handle()))?;
        Ok(owned)
    }
}

type Input = (Value, Option<Arc<Image>>);
pub struct Worker {
    tx: Option<SyncSender<Input>>,
    pub replies: Receiver<Value>,
    child: Option<Child>,
    job: Option<OwnedHandle>,
}

impl Worker {
    pub fn launch(plugin: &super::Plugin, mut hello: Value) -> Result<Self> {
        let sdk = include_str!("../../../sdk/screenhud.py");
        let script=format!("import sys, types\nm = sys.modules['screenhud'] = types.ModuleType('screenhud')\nexec({}, m.__dict__)\n{}",
            serde_json::to_string(sdk)?,include_str!("../../../sdk/worker.py"));
        if let Some(content) = &plugin.content {
            hello["source"] = serde_json::json!(content.python);
        }
        if plugin.spec.api == 2 {
            let base = plugin
                .digest
                .as_ref()
                .map(|d| super::runtime::environment(&plugin.path, d))
                .unwrap_or_else(|| plugin.path.clone());
            let mut resources = serde_json::Map::new();
            for (key, resource) in &plugin.spec.resources {
                resources.insert(
                    key.clone(),
                    serde_json::json!(super::assets::resource_path(&base, resource)),
                );
            }
            hello["resources"] = Value::Object(resources);
            if super::assets::allows_images(plugin) {
                hello["references"] = serde_json::json!(super::assets::references(plugin)?);
            }
        }
        let venv = if let Some(digest) = &plugin.digest {
            plugin.path.with_file_name("envs").join(digest)
        } else {
            plugin.path.join(".venv")
        };
        let local = venv.join("Scripts/python.exe");
        let python = if plugin.spec.api >= 1 && local.is_file() {
            local.into_os_string()
        } else {
            super::runtime::python()
        };
        let mut cmd = Command::new(python);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let sandboxed = plugin.content.is_some();
        if let Some(digest) = &plugin.digest {
            let target = super::runtime::environment(&plugin.path, digest);
            ensure!(
                super::runtime::installed(),
                "Download managed Python in Settings first"
            );
            ensure!(
                plugin.spec.dependencies.is_empty() || target.join(".dependencies").is_file(),
                "Prepare the isolated runtime in Settings first."
            );
            cmd = super::runtime::broker(digest, &target);
            cmd.arg(&script);
        } else {
            cmd.args(["-B", "-u", "-X", "utf8", "-c", &script]);
        }
        let mut child = cmd
            .arg(if sandboxed {
                std::path::PathBuf::from("screen_hud.py")
            } else {
                plugin.path.join("screen_hud.py")
            })
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| anyhow::anyhow!("Cannot start Python. Check SCREENHUD_PYTHON or PATH."))?;
        let mut input = child.stdin.take().unwrap();
        let mut output = BufReader::new(child.stdout.take().unwrap());
        let (frames, rx) = mpsc::sync_channel::<Input>(1);
        let (tx, replies) = mpsc::sync_channel(1);
        let job = job_for(&child).inspect_err(|_| {
            let _ = child.kill();
            let _ = child.wait();
        })?;
        let worker = Self {
            tx: Some(frames),
            replies,
            child: Some(child),
            job: Some(job),
        };
        // The pipe thread owns blocking reads and writes. Never block the host on plugin I/O.
        thread::Builder::new()
            .name("plugin-pipe".into())
            .spawn(move || {
                let mut pump = || -> Result<()> {
                    if sandboxed {
                        input.write_all(b"G")?;
                    }
                    writeln!(input, "{}", hello)?;
                    loop {
                        let mut buf = Vec::new();
                        Read::by_ref(&mut output)
                            .take(1048577)
                            .read_until(b'\n', &mut buf)?;
                        ensure!(buf.last() == Some(&b'\n'), "Broken plugin response");
                        tx.send(serde_json::from_slice(&buf)?)?;
                        let Ok((meta, img)) = rx.recv() else { break };
                        writeln!(input, "{}", meta)?;
                        if let Some(img) = img {
                            input.write_all(&img.data)?;
                        }
                    }
                    Ok(())
                };
                let _ = pump();
            })?;
        Ok(worker)
    }
    pub fn submit(&self, meta: Value, frame: Option<Arc<Image>>) -> Result<()> {
        self.tx
            .as_ref()
            .unwrap()
            .try_send((meta, frame))
            .map_err(|_| anyhow::anyhow!("Worker pipe unavailable"))
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        // EOF runs cleanup for cooperative plugins. A hung process cannot delay other instances.
        drop(self.tx.take());
        if let Some(mut child) = self.child.take() {
            let job = self.job.take();
            thread::spawn(move || {
                let _job = job;
                let end = Instant::now() + Duration::from_millis(450);
                while Instant::now() < end {
                    if let Ok(Some(_)) = child.try_wait() {
                        return;
                    }
                    thread::sleep(Duration::from_millis(15));
                }
                let _ = child.kill();
                let _ = child.wait();
            });
        }
    }
}
