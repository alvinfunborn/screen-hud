use log::debug;
use serde::{Deserialize, Serialize};

use super::monitor::MonitorInfo;

use windows::core::Interface;
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D, D3D11_CPU_ACCESS_READ,
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING,
};
use windows::Win32::Graphics::Dxgi::IDXGIAdapter;
use windows::Win32::Graphics::Dxgi::DXGI_ERROR_WAIT_TIMEOUT;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1, IDXGIOutput1};
use windows::Win32::Graphics::Dxgi::{IDXGIOutputDuplication, DXGI_OUTDUPL_FRAME_INFO};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits,
    SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, RGBQUAD, SRCCOPY,
};
use windows::Win32::Graphics::Gdi::{GetDC, ReleaseDC};
use windows::Win32::UI::WindowsAndMessaging::GetDesktopWindow;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Image {
    pub width: i32,
    pub height: i32,
    pub data: Vec<u8>, // BGRA
}

// One owner per subscribed display. Drop COM resources on its capture thread.
pub struct Grabber {
    display: MonitorInfo,
    dx: Option<Desktop>,
    retry: std::time::Instant,
    cached: Option<([u32; 4], std::sync::Arc<Image>)>,
}

impl Grabber {
    pub fn new(display: MonitorInfo) -> Self {
        Self {
            display,
            dx: None,
            cached: None,
            retry: std::time::Instant::now(),
        }
    }
    pub fn read(
        &mut self,
        area: [u32; 4],
        fresh: bool,
    ) -> Result<(std::sync::Arc<Image>, &'static str), String> {
        if self.dx.is_none() && std::time::Instant::now() >= self.retry {
            self.dx = Desktop::open(&self.display)
                .map_err(|e| debug!("DXGI unavailable: {e}"))
                .ok();
            self.retry = std::time::Instant::now() + std::time::Duration::from_secs(5);
            self.cached = None;
        }
        if let Some(dx) = &mut self.dx {
            match dx.next(&self.display, area) {
                Ok(Some(img)) => {
                    let img = std::sync::Arc::new(img);
                    self.cached = Some((area, img.clone()));
                    return Ok((img, "DXGI"));
                }
                Ok(None) if !fresh => {
                    if let Some((r, frame)) = &self.cached {
                        if *r == area {
                            return Ok((frame.clone(), "DXGI · cached"));
                        }
                    }
                }
                Ok(None) => {}
                Err(e) => {
                    debug!("Releasing DXGI source: {e}");
                    self.dx = None;
                    self.cached = None;
                }
            }
        }
        let mut m = self.display.clone();
        m.x += area[0] as i32;
        m.y += area[1] as i32;
        m.width = area[2] as i32;
        m.height = area[3] as i32;
        let img = std::sync::Arc::new(m.screen_shot_gdi()?);
        if self.dx.is_some() {
            self.cached = Some((area, img.clone()));
        }
        Ok((
            img,
            if self.dx.is_some() {
                "GDI · no new DXGI frame"
            } else {
                "GDI · fallback"
            },
        ))
    }
}

struct Desktop {
    duplication: IDXGIOutputDuplication,
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    staging: Option<ID3D11Texture2D>,
    size: [u32; 2],
}

struct FrameGuard<'a>(&'a IDXGIOutputDuplication);
impl Drop for FrameGuard<'_> {
    fn drop(&mut self) {
        unsafe {
            let _ = self.0.ReleaseFrame();
        }
    }
}

impl Desktop {
    fn open(m: &MonitorInfo) -> anyhow::Result<Self> {
        unsafe {
            let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
            let mut i = 0;
            while let Ok(a) = factory.EnumAdapters1(i) {
                i += 1;
                let mut j = 0;
                while let Ok(o) = a.EnumOutputs(j) {
                    j += 1;
                    let r = o.GetDesc()?.DesktopCoordinates;
                    if (r.left, r.top, r.right - r.left, r.bottom - r.top)
                        != (m.x, m.y, m.width, m.height)
                    {
                        continue;
                    }
                    let adapter: IDXGIAdapter = a.cast()?;
                    let mut device = None;
                    let mut context = None;
                    D3D11CreateDevice(
                        Some(&adapter),
                        windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN,
                        windows::Win32::Foundation::HMODULE::default(),
                        D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                        None,
                        D3D11_SDK_VERSION,
                        Some(&mut device),
                        None,
                        Some(&mut context),
                    )?;
                    let device = device.ok_or_else(|| anyhow::anyhow!("No device"))?;
                    let context = context.ok_or_else(|| anyhow::anyhow!("No context"))?;
                    let duplication = o.cast::<IDXGIOutput1>()?.DuplicateOutput(&device)?;
                    return Ok(Self {
                        device,
                        context,
                        duplication,
                        staging: None,
                        size: [0, 0],
                    });
                }
            }
        }
        anyhow::bail!("Display not found")
    }
    fn next(&mut self, m: &MonitorInfo, area: [u32; 4]) -> anyhow::Result<Option<Image>> {
        unsafe {
            let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
            let mut resource = None;
            if let Err(e) = self
                .duplication
                .AcquireNextFrame(16, &mut info, &mut resource)
            {
                if e.code() == DXGI_ERROR_WAIT_TIMEOUT {
                    return Ok(None);
                }
                return Err(e.into());
            }
            let _release = FrameGuard(&self.duplication);
            let tex: ID3D11Texture2D = resource
                .ok_or_else(|| anyhow::anyhow!("Missing DXGI frame"))?
                .cast()?;
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            tex.GetDesc(&mut desc);
            anyhow::ensure!(
                desc.Width == m.width as u32
                    && desc.Height == m.height as u32
                    && desc.Format
                        == windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
                "Display orientation or format requires GDI"
            );
            let [x, y, width, height] = area;
            anyhow::ensure!(
                width > 0 && height > 0 && x + width <= desc.Width && y + height <= desc.Height,
                "Invalid readback area"
            );
            if self.size != [width, height] {
                self.staging = None;
                self.size = [width, height];
            }
            if self.staging.is_none() {
                desc.Width = width;
                desc.Height = height;
                desc.Usage = D3D11_USAGE_STAGING;
                desc.BindFlags = 0;
                desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
                desc.MiscFlags = 0;
                self.device
                    .CreateTexture2D(&desc, None, Some(&mut self.staging))?;
            }
            let dst = self
                .staging
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("Missing staging texture"))?;
            let region = windows::Win32::Graphics::Direct3D11::D3D11_BOX {
                left: x,
                top: y,
                front: 0,
                right: x + width,
                bottom: y + height,
                back: 1,
            };
            self.context
                .CopySubresourceRegion(dst, 0, 0, 0, 0, &tex, 0, Some(&region));
            let stride = width as usize * 4;
            let mut data = vec![0; stride * height as usize];
            let mut mapped =
                windows::Win32::Graphics::Direct3D11::D3D11_MAPPED_SUBRESOURCE::default();
            self.context.Map(
                dst,
                0,
                windows::Win32::Graphics::Direct3D11::D3D11_MAP_READ,
                0,
                Some(&mut mapped),
            )?;
            let pitch = mapped.RowPitch as usize;
            if pitch < stride || mapped.pData.is_null() {
                self.context.Unmap(dst, 0);
                anyhow::bail!("Invalid row pitch")
            }
            for (y, row) in data.chunks_exact_mut(stride).enumerate() {
                std::ptr::copy_nonoverlapping(
                    (mapped.pData as *const u8).add(y * pitch),
                    row.as_mut_ptr(),
                    stride,
                );
            }
            self.context.Unmap(dst, 0);
            Ok(Some(Image {
                width: width as i32,
                height: height as i32,
                data,
            }))
        }
    }
}
impl MonitorInfo {
    fn screen_shot_gdi(&self) -> Result<Image, String> {
        unsafe {
            let start_time = std::time::Instant::now();

            // 获取桌面窗口的DC
            let desktop = GetDesktopWindow();
            let dc = GetDC(Some(desktop));
            if dc.is_invalid() {
                return Err("Failed to get desktop DC".to_string());
            }

            // 创建兼容的DC和位图
            let mem_dc = CreateCompatibleDC(Some(dc));
            if mem_dc.is_invalid() {
                let released = ReleaseDC(Some(desktop), dc);
                if released == 0 {
                    debug!("[screen_shot_gdi] ReleaseDC failed when mem_dc invalid");
                }
                return Err("Failed to create compatible DC".to_string());
            }

            let bitmap = CreateCompatibleBitmap(dc, self.width, self.height);
            if bitmap.is_invalid() {
                let ok = DeleteDC(mem_dc).as_bool();
                if !ok {
                    debug!("[screen_shot_gdi] DeleteDC failed after CreateCompatibleBitmap error");
                }
                let released = ReleaseDC(Some(desktop), dc);
                if released == 0 {
                    debug!("[screen_shot_gdi] ReleaseDC failed after CreateCompatibleBitmap error");
                }
                return Err("Failed to create compatible bitmap".to_string());
            }

            // 选择位图到内存DC
            let old_bitmap = SelectObject(mem_dc, bitmap.into());
            if old_bitmap.is_invalid() {
                let ok1 = DeleteObject(bitmap.into()).as_bool();
                if !ok1 {
                    debug!("[screen_shot_gdi] DeleteObject failed after SelectObject error");
                }
                let ok2 = DeleteDC(mem_dc).as_bool();
                if !ok2 {
                    debug!("[screen_shot_gdi] DeleteDC failed after SelectObject error");
                }
                let released = ReleaseDC(Some(desktop), dc);
                if released == 0 {
                    debug!("[screen_shot_gdi] ReleaseDC failed after SelectObject error");
                }
                return Err("Failed to select bitmap".to_string());
            }

            // 复制屏幕内容到位图
            let result = BitBlt(
                mem_dc,
                0,
                0,
                self.width,
                self.height,
                Some(dc),
                self.x,
                self.y,
                SRCCOPY,
            );

            if result.is_err() {
                let _ = SelectObject(mem_dc, old_bitmap);
                let ok1 = DeleteObject(bitmap.into()).as_bool();
                if !ok1 {
                    debug!("[screen_shot_gdi] DeleteObject failed after BitBlt error");
                }
                let ok2 = DeleteDC(mem_dc).as_bool();
                if !ok2 {
                    debug!("[screen_shot_gdi] DeleteDC failed after BitBlt error");
                }
                let released = ReleaseDC(Some(desktop), dc);
                if released == 0 {
                    debug!("[screen_shot_gdi] ReleaseDC failed after BitBlt error");
                }
                return Err("BitBlt failed".to_string());
            }

            // 获取位图信息
            let mut bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: self.width,
                    biHeight: -self.height, // 负值表示自上而下
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    biSizeImage: 0,
                    biXPelsPerMeter: 0,
                    biYPelsPerMeter: 0,
                    biClrUsed: 0,
                    biClrImportant: 0,
                },
                bmiColors: [RGBQUAD::default()],
            };

            // 分配缓冲区
            let buffer_size = self.width as usize * self.height as usize * 4;
            let mut buffer = vec![0u8; buffer_size];

            // 获取位图数据
            let _ = SelectObject(mem_dc, old_bitmap);
            let lines = GetDIBits(
                mem_dc,
                bitmap,
                0,
                self.height as u32,
                Some(buffer.as_mut_ptr() as *mut _),
                &mut bmi,
                DIB_RGB_COLORS,
            );

            if lines != self.height {
                let _ = SelectObject(mem_dc, old_bitmap);
                let ok1 = DeleteObject(bitmap.into()).as_bool();
                if !ok1 {
                    debug!("[screen_shot_gdi] DeleteObject failed after GetDIBits error");
                }
                let ok2 = DeleteDC(mem_dc).as_bool();
                if !ok2 {
                    debug!("[screen_shot_gdi] DeleteDC failed after GetDIBits error");
                }
                let released = ReleaseDC(Some(desktop), dc);
                if released == 0 {
                    debug!("[screen_shot_gdi] ReleaseDC failed after GetDIBits error");
                }
                return Err("GetDIBits failed".to_string());
            }

            // 清理资源
            let _ = SelectObject(mem_dc, old_bitmap);
            let ok1 = DeleteObject(bitmap.into()).as_bool();
            if !ok1 {
                debug!("[screen_shot_gdi] DeleteObject failed during cleanup");
            }
            let ok2 = DeleteDC(mem_dc).as_bool();
            if !ok2 {
                debug!("[screen_shot_gdi] DeleteDC failed during cleanup");
            }
            let released = ReleaseDC(Some(desktop), dc);
            if released == 0 {
                debug!("[screen_shot_gdi] ReleaseDC failed during cleanup");
            }

            let elapsed = start_time.elapsed();
            debug!(
                "[screen_shot_gdi] GDI screenshot completed in {:?}: {}x{}",
                elapsed, self.width, self.height
            );

            Ok(Image {
                width: self.width,
                height: self.height,
                data: buffer,
            })
        }
    }
}

// 最近邻快速缩放 BGRA 图像
pub fn downscale_image_bgra(src: Image, scale: f32) -> Image {
    let src_w = src.width.max(1) as usize;
    let src_h = src.height.max(1) as usize;
    let dst_w = ((src.width as f32) * scale).round().max(1.0) as usize;
    let dst_h = ((src.height as f32) * scale).round().max(1.0) as usize;
    if dst_w == src_w && dst_h == src_h {
        return src;
    }

    let mut dst = vec![0u8; dst_w * dst_h * 4];
    let x_ratio = (src_w as f32) / (dst_w as f32);
    let y_ratio = (src_h as f32) / (dst_h as f32);

    for dy in 0..dst_h {
        let sy = (dy as f32 * y_ratio).floor() as usize;
        let sy = sy.min(src_h - 1);
        for dx in 0..dst_w {
            let sx = (dx as f32 * x_ratio).floor() as usize;
            let sx = sx.min(src_w - 1);
            let sidx = (sy * src_w + sx) * 4;
            let didx = (dy * dst_w + dx) * 4;
            dst[didx..didx + 4].copy_from_slice(&src.data[sidx..sidx + 4]);
        }
    }

    Image {
        width: dst_w as i32,
        height: dst_h as i32,
        data: dst,
    }
}
