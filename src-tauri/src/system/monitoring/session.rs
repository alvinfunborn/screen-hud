use super::{
    capture::View,
    model::{display, Instance, Rect},
};
use crate::{
    monitor::{Image, MonitorInfo},
    plugin::{Plugin, Worker},
};
use anyhow::{bail, ensure, Result};
use serde_json::{json, Value};
use std::{
    collections::VecDeque,
    sync::{mpsc::TryRecvError, Arc},
};

pub struct Session {
    pub id: u64,
    pub plugin: Plugin,
    pub worker: Option<Worker>,
    pub view: Option<View>,
    pub source: Option<String>,
    pub target: Option<String>,
    pub ready: bool,
    pub page_state: Option<&'static str>,
    pub hidden: bool,
    pub html: Option<String>,
    pub layer: Value,
    pub expiry: Option<u64>,
    pub version: u64,
    pub serial: u64,
    pub waiting: bool,
    pub processing: Option<u64>,
    pub started: u64,
    pub next: Option<u64>,
    pub interval: u64,
    pub delivered: u64,
    pub skipped: u64,
    pub stale: u64,
    pub latency: u64,
    pub last: Option<u64>,
    pub bytes: u64,
    pub geometry: u64,
    pub dimensions: (i32, i32),
    pub rect: [f64; 4],
    pub factor: f64,
    pub seen: VecDeque<String>,
    pub events: Vec<String>,
    pub dirty: bool,
    pub manual: bool,
    pub timed: bool,
    pub frame_time: u64,
    pub end_to_end: u64,
}
impl Session {
    pub fn create(
        id: u64,
        c: &Instance,
        p: Plugin,
        displays: &[MonitorInfo],
        now: u64,
        geometry: u64,
        parked: Option<(Worker, u64)>,
    ) -> Result<Self> {
        let legacy = p.spec.api == 0;
        let page = p.spec.runtime == "html";
        let html = if legacy || p.spec.runtime != "python" {
            Some(p.page()?)
        } else {
            None
        };
        let mut dimensions = (0, 0);
        let mut rect = [0., 0., 100., 100.];
        let mut factor = 1.;
        let mut view = None;
        if c.source.is_some() {
            let m = display(displays, &c.source)?;
            let r = c.region.unwrap_or(Rect::full(m));
            dimensions = (m.width, m.height);
            if c.source == c.target {
                rect = [
                    100. * r.x as f64 / m.width as f64,
                    100. * r.y as f64 / m.height as f64,
                    100. * r.width as f64 / m.width as f64,
                    100. * r.height as f64 / m.height as f64,
                ];
            }
            if p.spec.input != "geometry" {
                factor = m.scale_factor * c.scale as f64 / 100.;
                view = Some(View {
                    rect: r,
                    scale: c.scale,
                });
            }
        }
        let resumed = parked.is_some();
        let (worker, interval) = if page {
            (None, 0)
        } else if let Some((worker, interval)) = parked {
            (Some(worker), interval)
        } else {
            (
                Some(Worker::launch(
                    &p,
                    json!({"settings":c.settings,"legacy":legacy,"interval":c.interval}),
                )?),
                c.interval,
            )
        };
        Ok(Self {
            id,
            plugin: p,
            worker,
            source: c.source.clone(),
            target: c.target.clone(),
            view,
            ready: resumed || page,
            page_state: None,
            html,
            layer: if page {
                json!({"data":null})
            } else {
                Value::Null
            },
            hidden: false,
            expiry: None,
            version: 0,
            serial: 0,
            waiting: false,
            processing: None,
            started: now,
            next: if page || c.trigger == "manual" {
                None
            } else {
                Some(now)
            },
            interval,
            delivered: 0,
            skipped: 0,
            stale: 0,
            latency: 0,
            last: None,
            bytes: 0,
            geometry,
            dimensions,
            rect,
            factor,
            seen: VecDeque::new(),
            events: vec![],
            dirty: true,
            manual: c.trigger == "manual",
            timed: c.trigger == "timer",
            frame_time: 0,
            end_to_end: 0,
        })
    }
    pub fn trigger(&mut self, now: u64) -> Result<()> {
        ensure!(self.manual && self.ready, "Manual instance not ready");
        ensure!(
            !self.waiting && self.processing.is_none() && self.next.is_none(),
            "Already running"
        );
        self.next = Some(now);
        Ok(())
    }
    pub fn due(&mut self, now: u64) -> bool {
        if !self.ready || !self.next.is_some_and(|n| n <= now) {
            return false;
        }
        if self.waiting || self.processing.is_some() {
            if self.timed {
                self.skipped += 1;
                self.next = Some(now + self.interval);
            }
            return false;
        }
        self.next = if self.timed {
            Some(now + self.interval)
        } else {
            None
        };
        true
    }
    pub fn submit(&mut self, img: Option<Arc<Image>>, seq: u64, time: u64, now: u64) -> Result<()> {
        let size = img.as_ref().map_or(0, |i| i.data.len());
        if let Some(i) = &img {
            self.dimensions = (i.width, i.height);
        }
        let (width, height) = self.dimensions;
        self.worker.as_ref().ok_or_else(||anyhow::anyhow!("Page has no worker"))?.submit(json!({"timestamp_ms":time,"sequence":seq,"width":width,"height":height,
            "source":self.source,"region":self.view.map(|v|v.rect),"session":self.id,"geometry":self.geometry,"size":size}),img)?;
        self.waiting = false;
        self.delivered += 1;
        self.bytes += size as u64;
        self.processing = Some(now);
        self.frame_time = time;
        Ok(())
    }
    pub fn poll(&mut self, now: u64) -> Result<()> {
        if self.expiry.is_some_and(|t| t <= now) {
            self.layer = Value::Null;
            self.expiry = None;
            self.dirty = true;
        }
        if !self.ready && now - self.started > 180000 {
            bail!("Plugin setup timed out")
        }
        if self.processing.is_some_and(|t| now - t > 45000) {
            bail!("Plugin processing timed out")
        }
        let Some(worker) = &self.worker else {
            return Ok(());
        };
        let reply = match worker.replies.try_recv() {
            Ok(v) => v,
            Err(TryRecvError::Empty) => return Ok(()),
            Err(TryRecvError::Disconnected) => bail!("Python worker exited"),
        };
        if let Some(e) = reply["error"].as_str() {
            bail!(
                "{} failed ({})",
                if self.ready { "Processing" } else { "Setup" },
                e
            )
        }
        if !self.ready {
            let interval = reply["ready"]
                .as_u64()
                .ok_or_else(|| anyhow::anyhow!("Invalid plugin interval"))?;
            self.interval = interval.clamp(8, 86400000);
            self.ready = true;
            return Ok(());
        }
        self.latency = now
            - self
                .processing
                .take()
                .ok_or_else(|| anyhow::anyhow!("Unexpected reply"))?;
        self.last = Some(now);
        self.end_to_end = now.saturating_sub(self.frame_time);
        if !self.timed && !self.manual {
            self.next = Some(
                now + if self.plugin.spec.api == 0 && self.interval > 8 {
                    self.interval
                } else {
                    self.interval.saturating_sub(self.latency)
                },
            )
        }
        self.accept(&reply["result"], now)
    }
    pub fn accept(&mut self, result: &Value, now: u64) -> Result<()> {
        if result.is_null() {
            return Ok(());
        }
        ensure!(result.is_object(), "Result must be an object");
        let expiry = result["ttl_ms"]
            .as_u64()
            .map(|ttl| self.frame_time.saturating_add(ttl));
        let version = result["version"].as_u64().unwrap_or(self.version);
        if expiry.is_some_and(|t| t <= now) || version < self.version {
            self.stale += 1;
            return Ok(());
        }
        self.version = version;
        if self.plugin.spec.output != "none" {
            if let Some(events) = result["events"].as_array() {
                ensure!(events.len() <= 64, "Too many events");
                for e in events {
                    let (Some(k), Some(msg)) = (e["key"].as_str(), e["message"].as_str()) else {
                        bail!("Invalid event")
                    };
                    ensure!(k.len() <= 256 && msg.len() <= 2048, "Event too large");
                    if self.seen.iter().any(|s| s == k) {
                        continue;
                    }
                    if self.seen.len() >= 256 {
                        self.seen.pop_front();
                    }
                    self.seen.push_back(k.into());
                    self.events.push(msg.into());
                }
            }
        }
        if self.target.is_some() {
            if self.plugin.spec.api == 0 {
                self.layer = json!({"legacy":result["legacy"]});
            } else if self.plugin.spec.runtime == "python-html" {
                let Some(data) = result.get("data") else {
                    ensure!(
                        result.get("items").is_none(),
                        "HTML renderer needs page(data)"
                    );
                    return Ok(());
                };
                self.layer = if data.is_null() {
                    Value::Null
                } else {
                    json!({"data":data})
                };
            } else if let Some(items) = result.get("items") {
                let Some(items) = items.as_array() else {
                    bail!("Expected an item array")
                };
                ensure!(
                    items.len() <= 4096
                        && items
                            .iter()
                            .all(|i| matches!(i["kind"].as_str(), Some("text" | "box"))),
                    "Invalid layer items"
                );
                self.layer = if items.is_empty() {
                    Value::Null
                } else {
                    json!({"items":items})
                };
            } else {
                return Ok(());
            }
            self.expiry = expiry;
            self.serial += 1;
            self.dirty = true;
        }
        Ok(())
    }
    pub fn render(&self, c: &Instance, include_html: bool) -> Value {
        let mut layer = json!({"id":self.id,"serial":self.serial,"zoom":c.zoom,"x":c.x,"y":c.y,"hidden":self.hidden,
            "width":self.dimensions.0.max(1),"height":self.dimensions.1.max(1),"factor":self.factor,"rect":self.rect});
        if self.plugin.spec.api == 1 && self.html.is_some() {
            layer["settings"] = json!(c.settings);
            layer["page"] = json!(true);
        }
        if include_html {
            if let Some(html) = &self.html {
                layer["html"] = json!(html)
            }
        }
        if let Some(map) = self.layer.as_object() {
            layer.as_object_mut().unwrap().extend(map.clone());
        }
        layer
    }
    pub fn status(&self) -> Value {
        json!({"pageState":self.page_state,"pixels":self.view.is_some(),"hasLayer":!self.layer.is_null(),"state":if !self.ready{"starting"}else{"running"},"session":self.id,
            "hidden":self.hidden,"busy":self.waiting||self.processing.is_some()||self.manual&&self.next.is_some(),
            "delivered":self.delivered,"skipped":self.skipped,"stale":self.stale,"latency":self.latency,
            "last":self.last,"endToEnd":self.end_to_end,"bytes":self.bytes,"interval":self.interval})
    }
}
