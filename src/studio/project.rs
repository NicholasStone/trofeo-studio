use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::{Cursor, Read, Write},
    path::{Component, Path},
};

pub const MAX_PROJECT_BYTES: usize = 40 * 1024 * 1024;
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bundle {
    pub source: String,
    pub scripts: BTreeMap<String, String>,
    #[serde(default)]
    pub assets: BTreeMap<String, Vec<u8>>,
}
impl Bundle {
    pub fn zen() -> Self {
        let mut scripts = BTreeMap::new();
        scripts.insert(
            "cpu.lua".into(),
            include_str!("../../studio-templates/zen/components/cpu.lua").into(),
        );
        scripts.insert(
            "memory.lua".into(),
            include_str!("../../studio-templates/zen/components/memory.lua").into(),
        );
        scripts.insert(
            "clock.lua".into(),
            include_str!("../../studio-templates/zen/components/clock.lua").into(),
        );
        scripts.insert(
            "agent.lua".into(),
            include_str!("../../studio-templates/zen/components/agent.lua").into(),
        );
        scripts.insert(
            "spectrum.lua".into(),
            include_str!("../../studio-templates/zen/components/spectrum.lua").into(),
        );
        scripts.insert(
            "text.lua".into(),
            include_str!("../../studio-templates/zen/components/text.lua").into(),
        );
        scripts.insert(
            "image.lua".into(),
            include_str!("../../studio-templates/zen/components/image.lua").into(),
        );
        scripts.insert(
            "now_playing.lua".into(),
            include_str!("../../studio-templates/zen/components/now_playing.lua").into(),
        );
        scripts.insert(
            "lyrics.lua".into(),
            include_str!("../../studio-templates/zen/components/lyrics.lua").into(),
        );
        scripts.insert(
            "weather.lua".into(),
            include_str!("../../studio-templates/zen/components/weather.lua").into(),
        );
        scripts.insert(
            "calendar.lua".into(),
            include_str!("../../studio-templates/zen/components/calendar.lua").into(),
        );
        scripts.insert(
            "analog.lua".into(),
            include_str!("../../studio-templates/zen/components/analog.lua").into(),
        );
        Self {
            source: include_str!("../../studio-templates/zen/project.toml").into(),
            scripts,
            assets: BTreeMap::new(),
        }
    }
    pub fn validate_size(&self) -> Result<()> {
        ensure!(
            self.source.len() <= 256 * 1024 && self.scripts.len() <= 64 && self.assets.len() <= 128,
            "Project limits exceeded"
        );
        let mut total = self.source.len();
        for (name, source) in &self.scripts {
            ensure!(
                safe_path(name) && name.ends_with(".lua") && source.len() <= 128 * 1024,
                "Invalid Lua resource: {name}"
            );
            total += source.len();
        }
        for (name, bytes) in &self.assets {
            ensure!(
                safe_path(name) && bytes.len() <= 12 * 1024 * 1024,
                "Invalid asset: {name}"
            );
            total += bytes.len();
        }
        ensure!(total <= MAX_PROJECT_BYTES, "Project exceeds 40 MiB");
        Ok(())
    }
    pub fn load(dir: &Path) -> Result<Self> {
        let mut b = Self {
            source: read_text(&dir.join("project.toml"), 256 * 1024)?,
            scripts: BTreeMap::new(),
            assets: BTreeMap::new(),
        };
        walk(
            &dir.join("components"),
            &dir.join("components"),
            &mut |p, n| {
                ensure!(
                    n.ends_with(".lua"),
                    "Only Lua files are allowed in components"
                );
                b.scripts.insert(n, read_text(p, 128 * 1024)?);
                Ok(())
            },
        )?;
        walk(&dir.join("assets"), &dir.join("assets"), &mut |p, n| {
            let size = fs::metadata(p)?.len();
            ensure!(size <= 12 * 1024 * 1024, "Asset too large");
            b.assets.insert(n, fs::read(p)?);
            b.validate_size()
        })?;
        b.validate_size()?;
        Ok(b)
    }
    /// Saves immutable bundles with one atomic rename. Old snapshot survives crashes.
    pub fn save_snapshot(&self, path: &Path) -> Result<()> {
        self.validate_size()?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension(format!("{}.tmp", rand::random::<u64>()));
        let mut f = fs::File::create(&tmp)?;
        f.write_all(&self.export()?)?;
        f.sync_all()?;
        drop(f);
        fs::rename(tmp, path)?;
        Ok(())
    }
    pub fn from_snapshot(path: &Path) -> Result<Self> {
        let bytes = fs::read(path)?;
        Self::import(&bytes)
    }
    pub fn write_directory(&self, dir: &Path) -> Result<()> {
        self.validate_size()?;
        fs::create_dir_all(dir)?;
        ensure!(
            !fs::symlink_metadata(dir)?.file_type().is_symlink(),
            "Workspace symlink rejected"
        );
        let mut files = BTreeMap::new();
        files.insert("project.toml".to_string(), self.source.as_bytes().to_vec());
        for (k, v) in &self.scripts {
            files.insert(format!("components/{k}"), v.as_bytes().to_vec());
        }
        for (k, v) in &self.assets {
            files.insert(format!("assets/{k}"), v.clone());
        }
        let expected: std::collections::HashSet<String> = files.keys().cloned().collect();
        for (name, data) in files {
            let target = dir.join(&name);
            let mut check = dir.to_path_buf();
            for part in Path::new(&name).parent().unwrap().components() {
                check.push(part);
                if check.exists() {
                    ensure!(
                        !fs::symlink_metadata(&check)?.file_type().is_symlink(),
                        "Resource directory symlink rejected"
                    );
                }
            }
            if let Some(p) = target.parent() {
                fs::create_dir_all(p)?;
            }
            if target.exists() {
                ensure!(
                    !fs::symlink_metadata(&target)?.file_type().is_symlink(),
                    "Resource symlink rejected"
                );
            }
            let tmp = target.with_extension(format!("{}.tmp", rand::random::<u64>()));
            fs::write(&tmp, data)?;
            fs::rename(tmp, target)?;
        }
        // Retain removed resources so replacing a project cannot silently destroy source files.
        for folder in ["components", "assets"] {
            let root = dir.join(folder);
            walk(&root, &root, &mut |p, n| {
                if !expected.contains(&format!("{folder}/{n}")) {
                    let trash = dir
                        .join(".studio")
                        .join("removed")
                        .join(format!("{}", rand::random::<u64>()))
                        .join(folder)
                        .join(&n);
                    if let Some(parent) = trash.parent() {
                        fs::create_dir_all(parent)?;
                    }
                    fs::rename(p, trash)?;
                }
                Ok(())
            })?;
        }
        Ok(())
    }
    pub fn stamp(dir: &Path) -> Result<u64> {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        let p = dir.join("project.toml");
        let m = fs::metadata(p)?;
        m.len().hash(&mut h);
        m.modified()?.hash(&mut h);
        for folder in ["components", "assets"] {
            let root = dir.join(folder);
            walk(&root, &root, &mut |p, n| {
                n.hash(&mut h);
                let m = fs::metadata(p)?;
                m.len().hash(&mut h);
                m.modified()?.hash(&mut h);
                Ok(())
            })?;
        }
        Ok(h.finish())
    }
    pub fn export(&self) -> Result<Vec<u8>> {
        self.validate_size()?;
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        w.start_file("project.toml", opts)?;
        w.write_all(self.source.as_bytes())?;
        for (name, source) in &self.scripts {
            w.start_file(format!("components/{name}"), opts)?;
            w.write_all(source.as_bytes())?;
        }
        for (name, bytes) in &self.assets {
            w.start_file(format!("assets/{name}"), opts)?;
            w.write_all(bytes)?;
        }
        Ok(w.finish()?.into_inner())
    }
    pub fn import(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= MAX_PROJECT_BYTES, "Archive too large");
        let mut z = zip::ZipArchive::new(Cursor::new(bytes))?;
        ensure!(z.len() <= 193, "Too many files");
        let mut b = Self {
            source: String::new(),
            scripts: BTreeMap::new(),
            assets: BTreeMap::new(),
        };
        let mut total = 0;
        for i in 0..z.len() {
            let mut f = z.by_index(i)?;
            let name = f.name().to_string();
            ensure!(safe_path(name.trim_end_matches('/')), "Unsafe archive path");
            ensure!(
                f.unix_mode().unwrap_or(0) & 0o170000 != 0o120000,
                "Symlinks are not allowed"
            );
            if f.is_dir() {
                continue;
            }
            ensure!(f.size() <= 12 * 1024 * 1024, "Archive entry too large");
            let mut data = Vec::new();
            (&mut f)
                .take((12 * 1024 * 1024 + 1) as u64)
                .read_to_end(&mut data)?;
            total += data.len();
            ensure!(total <= MAX_PROJECT_BYTES, "Expanded archive too large");
            if name == "project.toml" {
                ensure!(b.source.is_empty(), "Duplicate project.toml");
                b.source = String::from_utf8(data)?;
            } else if let Some(n) = name.strip_prefix("components/") {
                ensure!(!b.scripts.contains_key(n), "Duplicate script");
                b.scripts.insert(n.into(), String::from_utf8(data)?);
            } else if let Some(n) = name.strip_prefix("assets/") {
                ensure!(!b.assets.contains_key(n), "Duplicate asset");
                b.assets.insert(n.into(), data);
            } else {
                bail!("Unexpected archive file: {name}");
            }
        }
        b.validate_size()?;
        Ok(b)
    }
}
pub fn safe_path(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 240
        && !s.contains(['\\', ':', '\0'])
        && Path::new(s)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
}
fn read_text(p: &Path, max: usize) -> Result<String> {
    ensure!(
        fs::symlink_metadata(p)?.file_type().is_file(),
        "Not a regular file"
    );
    ensure!(fs::metadata(p)?.len() <= max as u64, "File too large");
    fs::read_to_string(p).with_context(|| p.display().to_string())
}
fn walk(root: &Path, dir: &Path, f: &mut impl FnMut(&Path, String) -> Result<()>) -> Result<()> {
    if !dir.exists() {
        return Ok(());
    }
    ensure!(
        !fs::symlink_metadata(dir)?.file_type().is_symlink(),
        "Symlink directory rejected"
    );
    for e in fs::read_dir(dir)? {
        let p = e?.path();
        if p.file_name()
            .and_then(|s| s.to_str())
            .map(|s| s.starts_with('.'))
            .unwrap_or(false)
        {
            continue;
        }
        let m = fs::symlink_metadata(&p)?;
        ensure!(!m.file_type().is_symlink(), "Symlink rejected");
        if m.is_dir() {
            walk(root, &p, f)?
        } else {
            f(
                &p,
                p.strip_prefix(root)?.to_string_lossy().replace('\\', "/"),
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn archive_roundtrip_and_paths() {
        let b = Bundle::zen();
        let c = Bundle::import(&b.export().unwrap()).unwrap();
        assert_eq!(b.source, c.source);
        assert_eq!(b.scripts, c.scripts);
        for p in ["../x", "/tmp/x", "a/../b", "C:/x", "a\\b"] {
            assert!(!safe_path(p));
        }
    }
}
