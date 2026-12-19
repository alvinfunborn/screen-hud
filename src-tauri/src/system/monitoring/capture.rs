use super::model::Rect;
use crate::monitor::{screen_shot::downscale_image_bgra, Image, MonitorInfo};
use std::{
    collections::HashMap,
    sync::{
        mpsc::{self, Receiver, SyncSender},
        Arc,
    },
    thread,
};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

#[derive(Clone, Copy, Hash, Eq, PartialEq, Debug)]
pub struct View {
    pub rect: Rect,
    pub scale: u32,
}
pub struct Request {
    pub session: u64,
    pub view: View,
}
pub struct Batch {
    pub requests: Vec<Request>,
    pub time: u64,
    pub sequence: u64,
    pub fresh: bool,
}
pub type Frames = HashMap<View, Arc<Image>>;
pub struct Capture {
    pub tx: SyncSender<Batch>,
    pub rx: Receiver<(Batch, Result<Frames, String>, serde_json::Value)>,
    pub busy: bool,
}

fn crop(src: &Image, rect: Rect) -> Image {
    let mut data = Vec::with_capacity(rect.width as usize * rect.height as usize * 4);
    for y in rect.y..rect.y + rect.height {
        let offset = (y as usize * src.width as usize + rect.x as usize) * 4;
        data.extend_from_slice(&src.data[offset..offset + rect.width as usize * 4]);
    }
    Image {
        width: rect.width as i32,
        height: rect.height as i32,
        data,
    }
}

#[cfg(test)]
pub fn sample(
    batch: &Batch,
    read: impl FnOnce() -> Result<Image, String>,
) -> Result<Frames, String> {
    split(batch, Arc::new(read()?), 0, 0)
}

fn bounds(batch: &Batch) -> [u32; 4] {
    let mut left = u32::MAX;
    let mut top = u32::MAX;
    let mut right = 0;
    let mut bottom = 0;
    for req in &batch.requests {
        let r = req.view.rect;
        left = left.min(r.x);
        top = top.min(r.y);
        right = right.max(r.x + r.width);
        bottom = bottom.max(r.y + r.height);
    }
    [left, top, right - left, bottom - top]
}
fn split(batch: &Batch, src: Arc<Image>, x: u32, y: u32) -> Result<Frames, String> {
    let mut views = HashMap::new();
    for Request { view, .. } in &batch.requests {
        let mut r = view.rect;
        r.x -= x;
        r.y -= y;
        if !r.fits(src.width as u32, src.height as u32) {
            return Err("Display resized".into());
        }
        views.entry(*view).or_insert_with(|| {
            if r.width == src.width as u32 && r.height == src.height as u32 && view.scale == 100 {
                return src.clone();
            }
            Arc::new(downscale_image_bgra(
                crop(&src, r),
                view.scale as f32 / 100.0,
            ))
        });
    }
    Ok(views)
}

impl Capture {
    pub fn open(display: MonitorInfo) -> std::io::Result<Self> {
        let (tx, requests) = mpsc::sync_channel::<Batch>(1);
        let (reply, rx) = mpsc::sync_channel(1);
        thread::Builder::new()
            .name("display-capture".into())
            .spawn(move || {
                let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
                let mut grabber = crate::monitor::screen_shot::Grabber::new(display);
                let mut times=std::collections::VecDeque::<u64>::new();
                while let Ok(batch) = requests.recv() {
                    let start=std::time::Instant::now();
                    let area=bounds(&batch);
                    let image=grabber.read(area,batch.fresh);
                    let read_ms=start.elapsed().as_millis() as u64;
                    let mut backend="error";
                    let result=image.and_then(|(img,method)|{backend=method;split(&batch,img,area[0],area[1])});
                    let total=start.elapsed().as_millis() as u64;
                    if times.len()>=120{times.pop_front();}
                    times.push_back(total);
                    let mut sorted=times.iter().copied().collect::<Vec<_>>();sorted.sort_unstable();
                    let stats=serde_json::json!({"backend":backend,"read":read_ms,"crop":total-read_ms,"p95":sorted[(sorted.len()*95).div_ceil(100)-1],"width":area[2],"height":area[3]});
                    if reply.send((batch,result,stats)).is_err(){
                        break;
                    }
                }
                drop(grabber);
                if com.is_ok() {
                    unsafe { CoUninitialize() }
                }
            })?;
        Ok(Self {
            tx,
            rx,
            busy: false,
        })
    }
}
