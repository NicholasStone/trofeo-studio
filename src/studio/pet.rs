//! Offline DSH WebM conversion. Playback only consumes validated PNG assets.
use super::project::{safe_path, Bundle};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::Cursor,
    path::{Path, PathBuf},
    process::Command,
};

pub const REPOSITORY: &str = "https://github.com/PC2005-cloud/dsh-pet";
pub const LICENSE: &str = "CC BY-NC-SA 4.0";
pub const AUTHORS: &str =
    "PC2005-cloud/dsh-pet contributors; 原型溟月：上善无形；DeepSeek 女仆鲸鱼娘设计：ZipZipPipe";
pub const NOTICE: &str = "Source: https://github.com/PC2005-cloud/dsh-pet\nAnimation: PC2005-cloud/dsh-pet contributors\nCharacter: 溟月 by 上善无形 (https://space.bilibili.com/4456176); DeepSeek variant by ZipZipPipe (https://space.bilibili.com/4168597). Community character, not official DeepSeek artwork.\nArtwork/animation: CC BY-NC-SA 4.0 (https://creativecommons.org/licenses/by-nc-sa/4.0/) - attribution, non-commercial only, share alike. Public derivatives must link the original repository. Upstream code MIT does not license the artwork.\nChanges: offline VP9-alpha decoding, frame sampling and Lanczos scaling to 320x180 RGBA PNG. Original WebM is not embedded.\n";
pub const CLIPS: [(&str, &str); 7] = [
    ("idle", "待机呼吸休闲"),
    ("thinking", "工作状态-思考冒泡"),
    ("working", "工作状态-忙碌点按"),
    ("result", "工作状态-清点归档"),
    ("waiting", "工作状态-原地踱步张望"),
    ("success", "工作状态-雀跃庆祝"),
    ("error", "工作状态-垂头叹气冒汗"),
];
pub const MAX_INPUT_FILE: usize = 16 * 1024 * 1024;
pub const MAX_PACK_BYTES: usize = 32 * 1024 * 1024;
// Only authored embedded output gets this budget; external import stays 32MiB.
pub const MAX_BUILTIN_PACK_BYTES: usize = 96 * 1024 * 1024;
pub const MAX_FRAMES: u32 = 144;
// 0.18 removes nano from editing; loaded legacy instances keep their geometry.
pub const MINIMUM_SIZE: [u32; 2] = [160, 80];

// Immutable, embedded in both CLI and native App; never copied into a user's bundle.
static BUILTIN: include_dir::Dir<'_> = include_dir::include_dir!("$CARGO_MANIFEST_DIR/studio-assets/pets");
pub const BUILTIN_SELECTION: &str = "builtin:dsh";
pub const BUILTIN_PREFIX: &str = "pets/@builtin/";

/// Upgrade only exact shipped components in memory. Customized scripts and
/// every Bundle byte remain owned by the project.
pub fn component_source(source: &str) -> &str {
    const LEGACY: &str = include_str!("../../studio-templates/zen/legacy/pet-v015.lua");
    const STANDALONE: &str = include_str!("../../studio-templates/zen/legacy/pet-standalone-v015.lua");
    const MOTION_PACK: &str = include_str!("../../studio-templates/zen/legacy/pet-motion-pack-v015.lua");
    const UNIFIED: &str = include_str!("../../studio-templates/zen/legacy/pet-unified-v0161.lua");
    // Earlier stock used this header; still require the entire script to match.
    let early_legacy = LEGACY.replacen(
        "-- DSH artwork: CC BY-NC-SA 4.0; bundled default or project-owned import.",
        "-- DSH artwork is imported by the user; no third-party animation is bundled here.",
        1,
    );
    // Exact pre-0.18 migrations stop at 0.17.1. Changing the clock requires
    // an explicit script upgrade; project Lua/ZIP bytes are never rewritten.
    if source == UNIFIED || source == MOTION_PACK || [LEGACY, STANDALONE, early_legacy.as_str()].iter().any(|old| source == *old || source == old.replace("label=\"宠物素材\",default=\"dsh\"", "label=\"宠物素材\",default=\"\"")) {
        include_str!("../../studio-templates/zen/legacy/pet-fit-v0171.lua")
    } else { source }
}

/// One stationary rectangle per action. Old v1 manifests derive it once per VM;
/// imported packs carry precomputed bounds. The builtin uses an authored common
/// source-space viewport: decorations must never change its character scale.
/// RGBA and full-frame playback stay intact.
pub fn subject_crops(m: &Manifest, bundle: &Bundle) -> Result<BTreeMap<String, [u32; 4]>> {
    let mut crops = BTreeMap::new();
    for (action, clip) in &m.clips {
        if let Some(crop) = clip.crop { crops.insert(action.clone(), crop); continue; }
        let (mut left, mut top, mut right, mut bottom) = (m.width, m.height, 0, 0);
        for i in 0..clip.frames {
            let path = m.frame(action, i);
            let bytes = if m.id == "@builtin/dsh" { builtin_asset(&path).context("Builtin frame missing")? } else { &bundle.assets[&path] };
            let image = image::load_from_memory(bytes)?.to_rgba8();
            for (x, y, p) in image.enumerate_pixels() {
                if p[3] > 4 {
                    left = left.min(x); top = top.min(y);
                    right = right.max(x + 1); bottom = bottom.max(y + 1);
                }
            }
        }
        let crop = if right == 0 { [0, 0, m.width, m.height] } else {
            let half = (m.width / 2 - left.min(m.width / 2)).max(right.saturating_sub(m.width / 2)).saturating_add(3).min(m.width / 2);
            let top = top.saturating_sub(3);
            [m.width / 2 - half, top, half * 2, (bottom + 3).max(174).min(m.height) - top]
        };
        crops.insert(action.clone(), crop);
    }
    Ok(crops)
}

pub fn builtin_manifest() -> &'static Manifest {
    static MANIFEST: std::sync::OnceLock<Manifest> = std::sync::OnceLock::new();
    MANIFEST.get_or_init(|| serde_json::from_slice(
        BUILTIN.get_file("dsh/manifest.json").expect("bundled DSH manifest").contents()
    ).expect("valid bundled DSH manifest"))
}

pub fn legacy_builtin_manifest() -> &'static Manifest {
    static MANIFEST: std::sync::OnceLock<Manifest> = std::sync::OnceLock::new();
    MANIFEST.get_or_init(|| serde_json::from_slice(
        BUILTIN.get_file("dsh-v0171/manifest.json").expect("legacy DSH manifest").contents()
    ).expect("valid legacy DSH manifest"))
}

/// Reserved playback namespace always reads embedded bytes, even with a colliding project path.
pub fn builtin_asset(path: &str) -> Option<&'static [u8]> {
    BUILTIN.get_file(path.strip_prefix(BUILTIN_PREFIX)?).map(|f| f.contents())
}

/// A selection is resolved once per VM. Legacy Lua forms paths from pet.id, so the
/// runtime copy uses a reserved locator; the on-disk manifest retains its original id.
pub fn resolve(id: &str, project: &BTreeMap<String, Manifest>) -> Option<Manifest> {
    resolve_for_script(id, project, true)
}

pub fn resolve_for_script(id: &str, project: &BTreeMap<String, Manifest>, native_timing: bool) -> Option<Manifest> {
    if id == BUILTIN_SELECTION || (id == "dsh" && !project.contains_key(id)) {
        // Old Lua encodes 2fps idle/6fps defaults in its frame arithmetic. A
        // read-only old view prevents new frame counts from stretching its clips.
        let mut m = if native_timing { builtin_manifest() } else { legacy_builtin_manifest() }.clone();
        m.id = if native_timing { "@builtin/dsh" } else { "@builtin/dsh-v0171" }.into();
        Some(m)
    } else {
        project.get(id).cloned()
    }
}

/// Selection keys are separate from manifest ids. User-owned dsh overrides the alias,
/// while builtin:dsh remains available without deleting or rewriting user assets.
pub fn catalog(bundle: &Bundle) -> BTreeMap<String, serde_json::Value> {
    let mut builtin = serde_json::to_value(builtin_manifest()).expect("serializable manifest");
    builtin["origin"] = "builtin".into();
    let mut out = BTreeMap::from([("dsh".into(), builtin.clone()), (BUILTIN_SELECTION.into(), builtin)]);
    for (path, bytes) in &bundle.assets {
        if path.starts_with("pets/") && path.ends_with("/manifest.json") {
            if let Ok(m) = serde_json::from_slice::<Manifest>(bytes) {
                let id = m.id.clone();
                let mut value = serde_json::to_value(m).expect("serializable manifest");
                value["origin"] = "project".into();
                out.insert(id, value);
            }
        }
    }
    out
}

/// Automatically removed conversion/upload workspace; never points at a user directory.
pub struct WorkDir(pub PathBuf);
impl WorkDir {
    pub fn new() -> Result<Self> {
        let path = std::env::temp_dir().join(format!("trofeo-pet-{}", rand::random::<u64>()));
        fs::create_dir(&path)?;
        Ok(Self(path))
    }
}
impl Drop for WorkDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clip {
    pub name: String,
    pub frames: u32,
    pub fps: u32,
    pub source_duration_ms: u64,
    pub source_sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crop: Option<[u32; 4]>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub version: u32,
    pub id: String,
    pub width: u32,
    pub height: u32,
    pub source_repository: String,
    pub authors: String,
    pub license: String,
    pub license_url: String,
    pub code_license: String,
    pub non_commercial: bool,
    pub share_alike: bool,
    pub changes: String,
    pub clips: BTreeMap<String, Clip>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub groups: BTreeMap<String, Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_commit: Option<String>,
}
impl Manifest {
    pub fn frame(&self, action: &str, index: u32) -> String {
        format!("pets/{}/{action}/{index:03}.png", self.id)
    }
}
#[derive(Deserialize)]
struct Probe {
    streams: Vec<Stream>,
    format: Format,
}
#[derive(Deserialize)]
struct Stream {
    codec_type: String,
    codec_name: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    #[serde(default)]
    tags: BTreeMap<String, String>,
}
#[derive(Deserialize)]
struct Format {
    duration: String,
    format_name: String,
}
fn tool(name: &str) -> Command {
    let brew = Path::new("/opt/homebrew/bin").join(name);
    Command::new(if brew.is_file() { brew } else { name.into() })
}

/// Import exactly the seven configured DSH actions. No network, runtime or scene mutation.
pub fn convert(input: &Path, id: &str, fps: u32) -> Result<(Manifest, BTreeMap<String, Vec<u8>>)> {
    ensure!(
        super::model::valid_id(id) && id.len() <= 48 && !id.contains('.'),
        "Invalid pet id"
    );
    ensure!((1..=12).contains(&fps), "Animation fps must be 1..12");
    let work = WorkDir::new()?;
    let mut manifest = Manifest {
        version: 1, id: id.into(), width: 320, height: 180,
        source_repository: REPOSITORY.into(), authors: AUTHORS.into(), license: LICENSE.into(),
        license_url: "https://creativecommons.org/licenses/by-nc-sa/4.0/".into(), code_license: "MIT (code only)".into(),
        non_commercial: true, share_alike: true,
        changes: "VP9-alpha decoded offline; sampled at idle 2fps / work fps; Lanczos scaled to 320x180 RGBA PNG".into(),
        clips: BTreeMap::new(), groups: BTreeMap::new(), source_commit: None,
    };
    let mut assets = BTreeMap::new();
    let mut total = 0;
    for (action, name) in CLIPS {
        let source = input.join(format!("{name}.webm"));
        let meta = fs::symlink_metadata(&source)
            .with_context(|| format!("Missing local animation: {name}.webm"))?;
        ensure!(
            meta.file_type().is_file() && meta.len() > 0 && meta.len() <= MAX_INPUT_FILE as u64,
            "WebM must be a regular file <=16 MiB: {name}"
        );
        let output = tool("ffprobe")
            .args([
                "-v",
                "error",
                "-protocol_whitelist",
                "file,pipe",
                "-show_streams",
                "-show_format",
                "-of",
                "json",
            ])
            .arg(&source)
            .output()
            .context("ffprobe is required for offline import")?;
        ensure!(
            output.status.success(),
            "ffprobe rejected {name}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let probe: Probe =
            serde_json::from_slice(&output.stdout).context("Invalid ffprobe output")?;
        let seconds: f64 = probe.format.duration.parse()?;
        ensure!(
            seconds.is_finite() && seconds > 0. && seconds <= 12.,
            "Animation duration must be <=12s: {name}"
        );
        ensure!(
            probe.format.format_name.contains("webm") && probe.streams.len() == 1,
            "One WebM video stream required: {name}"
        );
        let stream = &probe.streams[0];
        ensure!(
            stream.codec_type == "video"
                && stream.codec_name.as_deref() == Some("vp9")
                && stream.width == Some(640)
                && stream.height == Some(360),
            "Expected 640x360 VP9: {name}"
        );
        ensure!(
            stream
                .tags
                .iter()
                .any(|(k, v)| k.eq_ignore_ascii_case("alpha_mode") && v == "1"),
            "WebM alpha metadata missing: {name}"
        );
        let rate = if action == "idle" { 2 } else { fps };
        let target = work.0.join(action);
        fs::create_dir(&target)?;
        // FFmpeg's native VP9 decoder discards alpha: explicitly use libvpx-vp9.
        let output = tool("ffmpeg")
            .args([
                "-nostdin",
                "-v",
                "error",
                "-protocol_whitelist",
                "file,pipe",
                "-c:v",
                "libvpx-vp9",
                "-i",
            ])
            .arg(&source)
            .args([
                "-map",
                "0:v:0",
                "-an",
                "-sn",
                "-vf",
                &format!("fps={rate},scale=320:180:flags=lanczos,format=rgba"),
                "-frames:v",
                "145",
                "-start_number",
                "0",
                "-threads",
                "1",
            ])
            .arg(target.join("%03d.png"))
            .output()
            .context("ffmpeg with libvpx-vp9 is required for offline import")?;
        ensure!(
            output.status.success(),
            "ffmpeg rejected {name}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let count = fs::read_dir(&target)?.count() as u32;
        ensure!(
            count > 0 && count <= MAX_FRAMES,
            "Animation frame limit exceeded: {name}"
        );
        let mut transparent = false;
        for frame in 0..count {
            let bytes = fs::read(target.join(format!("{frame:03}.png")))?;
            total += bytes.len();
            ensure!(total <= MAX_PACK_BYTES, "Pet pack exceeds 32 MiB");
            let image =
                image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)?.to_rgba8();
            ensure!(
                image.dimensions() == (320, 180),
                "Invalid converted frame dimensions"
            );
            transparent |= image.pixels().any(|p| p[3] < 255);
            assets.insert(manifest.frame(action, frame), bytes);
        }
        ensure!(transparent, "Decoded animation lost alpha: {name}");
        manifest.clips.insert(
            action.into(),
            Clip {
                name: name.into(),
                frames: count,
                fps: rate,
                source_duration_ms: (seconds * 1000.).round() as u64,
                source_sha256: format!("{:x}", Sha256::digest(fs::read(&source)?)),
                crop: None,
            },
        );
    }
    assets.insert(format!("pets/{id}/NOTICE.txt"), NOTICE.as_bytes().to_vec());
    assets.insert(
        format!("pets/{id}/manifest.json"),
        serde_json::to_vec_pretty(&manifest)?,
    );
    Ok((manifest, assets))
}

/// Validate project-owned manifests once when building a VM, including imported ZIPs.
pub fn manifests(bundle: &Bundle) -> Result<BTreeMap<String, Manifest>> {
    let mut out = BTreeMap::new();
    for (path, bytes) in &bundle.assets {
        if !path.starts_with("pets/") || !path.ends_with("/manifest.json") {
            continue;
        }
        ensure!(bytes.len() <= 16 * 1024, "Pet manifest too large");
        let m: Manifest = serde_json::from_slice(bytes)?;
        ensure!(
            m.version == 1
                && super::model::valid_id(&m.id)
                && m.id.len() <= 48
                && !m.id.contains('.')
                && *path == format!("pets/{}/manifest.json", m.id),
            "Invalid pet manifest identity"
        );
        ensure!(
            m.width == 320
                && m.height == 180
                && m.source_repository == REPOSITORY
                && m.license == LICENSE
                && m.authors == AUTHORS
                && m.non_commercial
                && m.share_alike
                && !m.changes.is_empty(),
            "DSH artwork attribution/license required"
        );
        ensure!(
            m.license_url == "https://creativecommons.org/licenses/by-nc-sa/4.0/"
                && m.code_license == "MIT (code only)",
            "Invalid license metadata"
        );
        ensure!(
            bundle
                .assets
                .get(&format!("pets/{}/NOTICE.txt", m.id))
                .is_some_and(|v| v == NOTICE.as_bytes()),
            "DSH artwork NOTICE required"
        );
        ensure!(
            m.clips.contains_key("idle") && m.clips.len() <= 32,
            "Idle animation required"
        );
        ensure!(m.source_commit.as_ref().is_none_or(|v| v.len() == 40 && v.bytes().all(|b| b.is_ascii_hexdigit())), "Invalid source commit");
        for (state, pool) in &m.groups {
            ensure!(CLIPS.iter().any(|(key, _)| key == state) && !pool.is_empty() && pool.len() <= 16, "Invalid animation group");
            let mut seen = std::collections::BTreeSet::new();
            for key in pool {
                let clip = m.clips.get(key).context("Animation group references missing clip")?;
                ensure!(seen.insert(key) && (state != "idle" || clip.fps == 2), "Duplicate clip or invalid idle rate");
            }
        }
        let mut total = 0;
        for (action, clip) in &m.clips {
            ensure!(
                super::model::valid_id(action) && !action.contains('.') && action.len() <= 48
                    && !clip.name.is_empty() && clip.name.len() <= 256
                    && (1..=MAX_FRAMES).contains(&clip.frames)
                    && (1..=12).contains(&clip.fps)
                    && (action != "idle" || clip.fps == 2)
                    && (1..=12_000).contains(&clip.source_duration_ms)
                    && clip.source_sha256.len() == 64
                    && clip.source_sha256.bytes().all(|b| b.is_ascii_hexdigit()),
                "Invalid animation clip"
            );
            if let Some([x, y, w, h]) = clip.crop {
                ensure!(w > 0 && h > 0 && x as u64 + w as u64 <= m.width as u64 && y as u64 + h as u64 <= m.height as u64, "Invalid action crop");
            }
            for frame in 0..clip.frames {
                let path = m.frame(action, frame);
                ensure!(safe_path(&path), "Invalid frame path");
                let bytes = bundle.assets.get(&path).context("Pet frame missing")?;
                total += bytes.len();
                ensure!(total <= MAX_PACK_BYTES, "Pet pack exceeds 32 MiB");
                let reader =
                    image::ImageReader::with_format(Cursor::new(bytes), image::ImageFormat::Png);
                ensure!(
                    reader.into_dimensions()? == (m.width, m.height),
                    "Invalid pet PNG dimensions"
                );
                if let Some([x, y, w, h]) = clip.crop {
                    let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)?.to_rgba8();
                    ensure!(image.enumerate_pixels().all(|(px, py, p)| p[3] <= 4 || (px >= x && py >= y && px < x + w && py < y + h)), "Action crop cuts the subject");
                }
            }
        }
        ensure!(out.len() < 4, "At most four pet packs per project");
        out.insert(m.id.clone(), m);
    }
    Ok(out)
}

/// CLI produces a standalone optional library project; never changes an existing project.
pub fn cli(args: &[String]) -> Result<()> {
    let mut input = None;
    let mut output = None;
    let mut id = "dsh".to_string();
    let mut fps = 6;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--input" => {
                input = Some(PathBuf::from(
                    args.next().context("--input requires directory")?,
                ))
            }
            "--output" => {
                output = Some(PathBuf::from(
                    args.next()
                        .context("--output requires new project directory")?,
                ))
            }
            "--id" => id = args.next().context("--id requires name")?.clone(),
            "--fps" => fps = args.next().context("--fps requires 1..12")?.parse()?,
            "--help" | "-h" => {
                println!("import-pet --input LOCAL_WEBM_DIR --output NEW_PROJECT_DIR [--id dsh] [--fps 6]\nOffline seven-clip DSH import; ffprobe/ffmpeg required. Artwork: CC BY-NC-SA 4.0, non-commercial, attribution/share alike. https://github.com/PC2005-cloud/dsh-pet");
                return Ok(());
            }
            _ => anyhow::bail!("Unknown import-pet argument: {arg}"),
        }
    }
    let output = output.context("--output required")?;
    ensure!(!output.exists(), "Output must be a new directory");
    let (manifest, assets) = convert(&input.context("--input required")?, &id, fps)?;
    let mut b = Bundle::zen();
    let mut s = super::model::Scene::parse(&b.source)?;
    s.components.clear();
    b.source = toml::to_string_pretty(&s)?;
    b.assets = assets;
    manifests(&b)?;
    b.write_directory(&output)?;
    println!(
        "Imported {}: {} PNG frames into {}. No scene instance added. {}",
        manifest.id,
        manifest.clips.values().map(|c| c.frames).sum::<u32>(),
        output.display(),
        LICENSE
    );
    Ok(())
}
