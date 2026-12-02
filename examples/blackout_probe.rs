//! Offline check of the cached black JPEG. Never opens USB.
use anyhow::{ensure, Result};
use std::path::PathBuf;
use trofeo_lcd::{studio::display::BLACKOUT_KEEPALIVE, Framebuffer, TROFEO_VISION_9_16};
fn main() -> Result<()> {
    let output = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| "artifacts/blackout".into());
    let jpeg = Framebuffer::new(TROFEO_VISION_9_16).to_jpeg(88)?;
    let decoded = image::load_from_memory(&jpeg)?.to_rgb8();
    ensure!(
        decoded.dimensions() == (1920, 462) && decoded.as_raw().iter().all(|v| *v == 0),
        "Black JPEG did not roundtrip to pure black"
    );
    std::fs::create_dir_all(&output)?;
    std::fs::write(output.join("black.jpg"), &jpeg)?;
    decoded.save(output.join("black.png"))?;
    println!(
        "Pure black 1920x462 JPEG: {} bytes; keepalive {} ms; USB not opened.",
        jpeg.len(),
        BLACKOUT_KEEPALIVE.as_millis()
    );
    Ok(())
}
