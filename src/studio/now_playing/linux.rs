use super::*;
use std::process::{Command, Stdio};
fn query(stop: &AtomicBool) -> Result<Snapshot> {
    let format="{{playerName}}\u{1f}{{status}}\u{1f}{{title}}\u{1f}{{artist}}\u{1f}{{album}}\u{1f}{{mpris:length}}\u{1f}{{position}}\u{1f}{{mpris:artUrl}}";
    let mut child = Command::new("playerctl")
        .args(["--all-players", "metadata", "--format", format])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| anyhow::anyhow!("需要安装 playerctl：{e}"))?;
    let begin = Instant::now();
    loop {
        if stop.load(Ordering::Relaxed) || begin.elapsed() > Duration::from_secs(2) {
            let _ = child.kill();
            let _ = child.wait();
            anyhow::bail!("系统媒体查询超时");
        }
        if child.try_wait()?.is_some() {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    let out = child.wait_with_output()?;
    if !out.status.success() {
        return Ok(Snapshot::idle());
    }
    ensure!(out.stdout.len() <= 131_072, "媒体消息过大");
    let mut choices = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| {
            let mut snapshot = from_mpris_line(line)?;
            if let Some(url) = line.split('\u{1f}').nth(7) {
                snapshot.cover = super::super::cover::local_file(url).unwrap_or_default();
            }
            Some(snapshot)
        })
        .collect::<Vec<_>>();
    choices.sort_by_key(|s| match s.state.as_str() {
        "playing" => 0,
        "paused" => 1,
        _ => 2,
    });
    Ok(choices.into_iter().next().unwrap_or_else(Snapshot::idle))
}
pub(super) fn poll(
    state: &Arc<Mutex<Snapshot>>,
    stop: &Arc<AtomicBool>,
    players: &Arc<Mutex<super::super::media_players::Players>>,
    dir: &Path,
) -> Result<()> {
    while !stop.load(Ordering::Relaxed) {
        super::super::media_players::publish(query(stop)?, state, players, dir);
        for _ in 0..10 {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            thread::sleep(Duration::from_millis(100));
        }
    }
    Ok(())
}
