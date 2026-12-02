//! Small, bounded runtime album artwork. No URLs are fetched by the renderer.
use base64::{engine::general_purpose::STANDARD, Engine as _};
use std::{
    hash::{Hash, Hasher},
    sync::OnceLock,
};
pub const MAX_SOURCE: usize = 4 * 1024 * 1024;
pub const MAX_URI: usize = 256 * 1024;
#[derive(Default)]
pub struct Cache {
    key: Option<u64>,
    value: String,
}
impl Cache {
    pub fn base64(&mut self, raw: &str) -> String {
        if raw.len() > MAX_SOURCE * 4 / 3 + 4 {
            return String::new();
        }
        let mut h = std::collections::hash_map::DefaultHasher::new();
        raw.hash(&mut h);
        let key = h.finish();
        if self.key != Some(key) {
            self.value = STANDARD
                .decode(raw)
                .ok()
                .and_then(|b| normalize(&b))
                .unwrap_or_default();
            self.key = Some(key);
        }
        self.value.clone()
    }
}
pub fn normalize(bytes: &[u8]) -> Option<String> {
    if bytes.is_empty() || bytes.len() > MAX_SOURCE {
        return None;
    }
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().ok()?.thumbnail(256, 256).to_rgb8();
    encode(&image)
}
fn encode(image: &image::RgbImage) -> Option<String> {
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85)
        .encode_image(image)
        .ok()?;
    let uri = format!("data:image/jpeg;base64,{}", STANDARD.encode(out));
    (uri.len() <= MAX_URI).then_some(uri)
}
pub fn decode_uri(uri: &str) -> anyhow::Result<Vec<u8>> {
    anyhow::ensure!(uri.len() <= MAX_URI, "封面数据过大");
    let data = uri
        .strip_prefix("data:image/jpeg;base64,")
        .or_else(|| uri.strip_prefix("data:image/png;base64,"))
        .ok_or_else(|| anyhow::anyhow!("封面仅支持内嵌 PNG/JPEG"))?;
    Ok(STANDARD.decode(data)?)
}
pub fn local_file(url: &str) -> Option<String> {
    use std::io::Read;
    let path = url
        .strip_prefix("file://localhost")
        .or_else(|| url.strip_prefix("file://"))?;
    if !path.starts_with('/') || path.len() > 16 * 1024 {
        return None;
    }
    let mut bytes = Vec::new();
    let mut chars = path.as_bytes().iter().copied();
    while let Some(c) = chars.next() {
        if c == b'%' {
            let a = (chars.next()? as char).to_digit(16)?;
            let b = (chars.next()? as char).to_digit(16)?;
            bytes.push((a * 16 + b) as u8);
        } else {
            bytes.push(c);
        }
    }
    let path = String::from_utf8(bytes).ok()?;
    let file = std::fs::File::open(path).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > MAX_SOURCE as u64 {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(MAX_SOURCE as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    normalize(&bytes)
}
pub fn demo() -> String {
    static IMAGE: OnceLock<String> = OnceLock::new();
    IMAGE
        .get_or_init(|| {
            let image = image::RgbImage::from_fn(256, 256, |x, y| {
                let d = ((x as f32 - 128.).powi(2) + (y as f32 - 128.).powi(2)).sqrt();
                if (45. ..85.).contains(&d) {
                    image::Rgb([138, 195, 236])
                } else if d < 12. {
                    image::Rgb([238, 196, 218])
                } else {
                    image::Rgb([
                        30 + (x / 5) as u8,
                        28 + (y / 8) as u8,
                        65 + ((x + y) / 5) as u8,
                    ])
                }
            });
            encode(&image).unwrap_or_default()
        })
        .clone()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn artwork_is_bounded_normalized_cached_and_rejects_urls_or_invalid_data() {
        let uri = demo();
        let bytes = decode_uri(&uri).unwrap();
        let norm = normalize(&bytes).unwrap();
        let im = image::load_from_memory(&decode_uri(&norm).unwrap()).unwrap();
        assert!(im.width() <= 256 && im.height() <= 256);
        assert!(normalize(b"not an image").is_none());
        assert!(decode_uri("https://example.com/cover.jpg").is_err());
        let mut cache = Cache::default();
        let raw = STANDARD.encode(bytes);
        assert!(!cache.base64(&raw).is_empty());
        assert_eq!(cache.base64(&raw), cache.value);
        assert!(cache.base64("").is_empty());
        assert!(cache.base64(&"A".repeat(MAX_SOURCE * 2)).is_empty());
    }
}
