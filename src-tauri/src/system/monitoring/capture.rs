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
}
pub type Frames = HashMap<View, Arc<Image>>;
pub struct Capture {
    pub tx: SyncSender<Batch>,
    pub rx: Receiver<(Batch, Result<Frames, String>)>,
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

pub fn sample(
    batch: &Batch,
    read: impl FnOnce() -> Result<Image, String>,
) -> Result<Frames, String> {
    let src = Arc::new(read()?);
    let mut views = HashMap::new();
    for Request { view, .. } in &batch.requests {
        let r = view.rect;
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
                while let Ok(mut batch) = requests.recv() {
                    let start = std::time::Instant::now();
                    let image = grabber.read();
                    batch.time = batch
                        .time
                        .saturating_add(start.elapsed().as_millis() as u64);
                    let result = sample(&batch, || image);
                    if reply.send((batch, result)).is_err() {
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
