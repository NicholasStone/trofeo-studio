//! Hardware JPEG is optional; every failed frame is encoded through the existing Rust path.
use super::{
    acceleration::{Encoding, Health, Status},
    render::jpeg,
};
use anyhow::{bail, Result};
use std::sync::Arc;
use tiny_skia::Pixmap;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    Create,
    Encode,
    Oversized,
}

pub struct Encoder {
    mode: Encoding,
    pub status: Status,
    failure: Option<String>,
    #[cfg(target_os = "macos")]
    sessions: Vec<Hardware>,
    /// Faults are local to this encoder, never process-wide environment switches.
    fault: Option<Failure>,
}
impl Default for Encoder {
    fn default() -> Self {
        Self::new(Encoding::Auto)
    }
}
impl Encoder {
    pub fn new(mode: Encoding) -> Self {
        Self {
            mode,
            status: Status::new(Health::Unavailable, "pending", "等待编码"),
            failure: None,
            #[cfg(target_os = "macos")]
            sessions: Vec::new(),
            fault: None,
        }
    }
    /// Deterministic unavailable/create/encode failures for isolated acceptance tests.
    pub fn with_failure(mode: Encoding, stage: Failure) -> Self {
        Self {
            fault: Some(stage),
            ..Self::new(mode)
        }
    }
    pub fn configure(&mut self, mode: Encoding) {
        if mode != self.mode {
            *self = Self::new(mode);
        }
    }
    pub fn encode(&mut self, pm: &Pixmap, quality: u8) -> Result<Arc<Vec<u8>>> {
        #[cfg(target_os = "macos")]
        if self.mode != Encoding::Software && quality >= 90 {
            // Rust switches to 4:4:4 at 90. Apple's JPEG HW stays at 4:2:0,
            // even at Quality=1, so it cannot preserve that chroma fidelity.
            self.status = Status::new(
                Health::Degraded,
                "software",
                "JPEG 质量 ≥90 使用纯 Rust 4:4:4，保留彩色细节",
            );
            return jpeg(pm, quality);
        }
        #[cfg(not(target_os = "macos"))]
        if self.mode == Encoding::Auto && self.fault.is_none() {
            self.status = Status::new(Health::Ok, "software", "本平台使用纯 Rust JPEG");
            return jpeg(pm, quality);
        }
        if self.mode != Encoding::Software && self.failure.is_none() {
            match self.hardware(pm, quality) {
                Ok(bytes) => {
                    self.status = Status::new(Health::Ok, "videotoolbox", "VideoToolbox 硬件 JPEG");
                    return Ok(Arc::new(bytes));
                }
                Err(e) => {
                    let reason = format!("{e:#}");
                    if self.status.message != reason {
                        eprintln!("JPEG fallback: {reason}");
                    }
                    // Size fallback is per frame: a later ordinary frame can still use hardware.
                    if !reason.starts_with("JPEG_SIZE:") {
                        self.failure = Some(reason.clone());
                    }
                    self.status = Status::new(Health::Degraded, "software", reason);
                }
            }
        } else if let Some(reason) = &self.failure {
            self.status = Status::new(Health::Degraded, "software", reason.clone());
        } else {
            self.status = Status::new(Health::Ok, "software", "纯 Rust JPEG");
        }
        jpeg(pm, quality)
    }
    fn hardware(&mut self, pm: &Pixmap, quality: u8) -> Result<Vec<u8>> {
        if self.fault == Some(Failure::Create) {
            bail!("模拟 VideoToolbox 会话创建失败");
        }
        if self.fault == Some(Failure::Oversized) {
            bail!("JPEG_SIZE: 模拟硬件帧超过 450000 字节");
        }
        #[cfg(target_os = "macos")]
        {
            let size = (pm.width(), pm.height());
            if !self.sessions.iter().any(|s| s.size == size) {
                if self.sessions.len() == 2 {
                    self.sessions.clear();
                }
                self.sessions.push(Hardware::new(size)?);
            }
            if self.fault == Some(Failure::Encode) {
                bail!("模拟 VideoToolbox 运行错误");
            }
            let session = self.sessions.iter_mut().find(|s| s.size == size).unwrap();
            let mut bytes = vec![0; 450_000];
            let mut length = 0;
            // The acceptance benchmark calibrates this curve against Rust JPEG on identical pixels.
            let vt_quality = (quality as f64 / 100. + 0.10).min(1.);
            let error = unsafe {
                trofeo_jpeg_encode(
                    session.context,
                    pm.data().as_ptr(),
                    vt_quality,
                    bytes.as_mut_ptr(),
                    bytes.len(),
                    &mut length,
                )
            };
            if error == -20001 {
                bail!("JPEG_SIZE: 硬件帧 {length} 字节超过 450000，使用软件限长编码");
            }
            anyhow::ensure!(error == 0, "VideoToolbox encode OSStatus={error}");
            bytes.truncate(length);
            Ok(bytes)
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (pm, quality);
            // Other platforms retain their software default and do not initialize GPU APIs.
            if self.mode == Encoding::Auto {
                self.status = Status::new(Health::Ok, "software", "本平台使用纯 Rust JPEG");
            }
            bail!("本平台未实现硬件 JPEG，使用纯 Rust JPEG")
        }
    }
}
#[cfg(target_os = "macos")]
struct Hardware {
    context: *mut std::ffi::c_void,
    size: (u32, u32),
}
#[cfg(target_os = "macos")]
impl Hardware {
    fn new(size: (u32, u32)) -> Result<Self> {
        let mut error = 0;
        let context = unsafe { trofeo_jpeg_create(size.0 as i32, size.1 as i32, &mut error) };
        anyhow::ensure!(
            !context.is_null(),
            "VideoToolbox create OSStatus={error} (hardware required)"
        );
        Ok(Self { context, size })
    }
}
#[cfg(target_os = "macos")]
impl Drop for Hardware {
    fn drop(&mut self) {
        unsafe { trofeo_jpeg_destroy(self.context) }
    }
}
#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn trofeo_jpeg_create(width: i32, height: i32, error: *mut i32) -> *mut std::ffi::c_void;
    fn trofeo_jpeg_encode(
        context: *mut std::ffi::c_void,
        rgba: *const u8,
        quality: f64,
        output: *mut u8,
        capacity: usize,
        length: *mut usize,
    ) -> i32;
    fn trofeo_jpeg_destroy(context: *mut std::ffi::c_void);
}
