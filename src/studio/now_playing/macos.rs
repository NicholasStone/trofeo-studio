use super::*;
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::PathBuf,
    process::{Command, Stdio},
};
const LIBRARY: &[u8] = include_bytes!(env!("TROFEO_MEDIA_ADAPTER"));
const SCRIPT: &[u8] =
    include_bytes!("../../../vendor/mediaremote-adapter/bin/mediaremote-adapter.pl");
fn private_dir(path: &Path) -> Result<()> {
    fs::create_dir_all(path)?;
    ensure!(
        !fs::symlink_metadata(path)?.file_type().is_symlink(),
        "媒体缓存目录不能为符号链接"
    );
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    Ok(())
}
fn materialize(path: &Path, bytes: &[u8]) -> Result<()> {
    if path.exists() {
        ensure!(
            !fs::symlink_metadata(path)?.file_type().is_symlink(),
            "媒体资源不能为符号链接"
        );
        if fs::read(path)? == bytes {
            return Ok(());
        }
    }
    let temp = path.with_extension(format!("{}.tmp", rand::random::<u64>()));
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&temp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&temp, path)?;
    Ok(())
}
fn resources(data_dir: &Path) -> Result<(PathBuf, PathBuf)> {
    use std::hash::{Hash, Hasher};
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    LIBRARY.hash(&mut hash);
    SCRIPT.hash(&mut hash);
    let cache = data_dir.join("native-media");
    private_dir(&cache)?;
    let dir = cache.join(format!("{:016x}", hash.finish()));
    private_dir(&dir)?;
    let framework = dir.join("MediaRemoteAdapter.framework");
    private_dir(&framework)?;
    let script = dir.join("mediaremote-adapter.pl");
    materialize(&framework.join("MediaRemoteAdapter"), LIBRARY)?;
    materialize(&script, SCRIPT)?;
    Ok((script, framework))
}
pub(super) fn stream(
    data_dir: &Path,
    state: &Arc<Mutex<Snapshot>>,
    stop: &Arc<AtomicBool>,
    child: &Arc<Mutex<Option<Child>>>,
    players: &Arc<Mutex<super::super::media_players::Players>>,
) -> Result<()> {
    let (script, framework) = resources(data_dir)?;
    if stop.load(Ordering::Relaxed) {
        return Ok(());
    }
    let mut process = Command::new("/usr/bin/perl")
        .arg(script)
        .arg(framework)
        .args(["stream", "--no-diff", "--micros", "--debounce=100"])
        .env_remove("PERL5OPT")
        .env_remove("PERL5LIB")
        .env_remove("DYLD_INSERT_LIBRARIES")
        .env_remove("ADAPTER_TEST_MODE")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let output = process.stdout.take().unwrap();
    *child.lock().unwrap() = Some(process);
    if stop.load(Ordering::Relaxed) {
        if let Some(p) = child.lock().unwrap().as_mut() {
            let _ = p.kill();
        }
    }
    let result = (|| -> Result<()> {
        let mut reader = BufReader::new(output);
        let mut covers = super::super::cover::Cache::default();
        while !stop.load(Ordering::Relaxed) {
            let mut line = Vec::new();
            let count = reader
                .by_ref()
                .take(8 * 1024 * 1024 + 1)
                .read_until(b'\n', &mut line)?;
            ensure!(count <= 8 * 1024 * 1024, "媒体消息过大");
            if count == 0 {
                break;
            }
            if line.iter().all(u8::is_ascii_whitespace) {
                continue;
            }
            super::super::media_players::publish(
                decode_event_cached(&line, &mut covers)?,
                state,
                players,
                data_dir,
            );
        }
        Ok(())
    })();
    if let Some(mut process) = child.lock().unwrap().take() {
        let _ = process.kill();
        let _ = process.wait();
    }
    result
}
