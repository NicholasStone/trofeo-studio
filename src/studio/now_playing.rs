//! Read-only system Now Playing metadata. Native work stays off the rendering thread.
use anyhow::{ensure, Result};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    path::Path,
    process::Child,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

#[derive(Clone, Debug)]
pub struct Snapshot {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub cover: String,
    pub player: String,
    pub player_id: String,
    pub state: String,
    pub message: String,
    pub position: Option<f64>,
    pub duration: Option<f64>,
    rate: f64,
    observed: Instant,
}
impl Snapshot {
    fn empty(state: &str, message: &str) -> Self {
        Self {
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            cover: String::new(),
            player: String::new(),
            player_id: String::new(),
            state: state.into(),
            message: message.into(),
            position: None,
            duration: None,
            rate: 1.,
            observed: Instant::now(),
        }
    }
    pub fn idle() -> Self {
        Self::empty("stopped", "暂无系统媒体播放")
    }
    pub fn unavailable(message: &str) -> Self {
        Self::empty("unavailable", message)
    }
    pub fn demo(elapsed: f64) -> Self {
        Self {
            title: "示例歌曲 · Moonlit Walk".into(),
            artist: "Trofeo Studio".into(),
            album: "Demo Sessions".into(),
            cover: super::cover::demo(),
            player: "网易云音乐（模拟）".into(),
            player_id: "netease".into(),
            state: "playing".into(),
            message: String::new(),
            position: Some(elapsed.rem_euclid(246.)),
            duration: Some(246.),
            rate: 1.,
            observed: Instant::now(),
        }
    }
    pub fn position_now(&self) -> Option<f64> {
        self.position.map(|v| {
            let p = v + if self.state == "playing" {
                self.observed.elapsed().as_secs_f64() * self.rate
            } else {
                0.
            };
            self.duration.map(|d| p.min(d)).unwrap_or(p).max(0.)
        })
    }
    pub fn insert(&self, values: &mut BTreeMap<String, Value>) {
        let status = match self.state.as_str() {
            "playing" => "正在播放",
            "paused" => "已暂停",
            "stopped" => "未播放",
            "loading" => "正在读取",
            "filtered" => "来源未允许",
            _ => "媒体不可用",
        };
        for (key, value) in [
            ("title", json!(self.title)),
            ("artist", json!(self.artist)),
            ("album", json!(self.album)),
            ("cover", json!(self.cover)),
            ("player", json!(self.player)),
            ("player_id", json!(self.player_id)),
            ("state", json!(self.state)),
            ("automation_status", json!(if !matches!(self.state.as_str(), "playing"|"paused"|"stopped") {"unavailable"}
                else if self.observed.elapsed()>Duration::from_secs(120) {"stale"}else{"ok"})),
            ("status", json!(status)),
            ("message", json!(self.message)),
            ("position", json!(self.position_now())),
            ("duration", json!(self.duration)),
            (
                "progress",
                json!(self
                    .duration
                    .and_then(|d| self.position_now().map(|p| p / d * 100.))),
            ),
        ] {
            values.insert(format!("media.{key}"), value);
        }
    }
}
fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .take(2048)
        .collect::<String>()
        .trim()
        .into()
}
fn seconds(value: Option<f64>) -> Option<f64> {
    value.filter(|v| v.is_finite() && *v >= 0. && *v <= 31_536_000.)
}
/// Full snapshot format of the pinned MediaRemote adapter (microsecond mode).
pub fn from_system_payload(payload: &Value) -> Snapshot {
    from_payload(
        payload,
        super::cover::Cache::default().base64(payload["artworkData"].as_str().unwrap_or("")),
    )
}
fn from_payload(payload: &Value, cover: String) -> Snapshot {
    let title = payload["title"].as_str().map(clean).unwrap_or_default();
    if title.is_empty() {
        return Snapshot::idle();
    }
    let playing = payload["playing"].as_bool().unwrap_or(false);
    let duration = seconds(payload["durationMicros"].as_f64().map(|v| v / 1e6)).filter(|v| *v > 0.);
    let rate = payload["playbackRate"]
        .as_f64()
        .filter(|v| v.is_finite() && *v >= 0.)
        .unwrap_or(1.)
        .min(4.);
    let mut position = seconds(payload["elapsedTimeMicros"].as_f64().map(|v| v / 1e6));
    if playing {
        if let (Some(pos), Some(stamp)) = (position, payload["timestampEpochMicros"].as_f64()) {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs_f64();
            position = Some(pos + (now - stamp / 1e6).clamp(0., 86400.) * rate);
        }
    }
    if let (Some(pos), Some(d)) = (position, duration) {
        position = Some(pos.min(d));
    }
    let raw_player = clean(
        payload["parentApplicationBundleIdentifier"]
            .as_str()
            .filter(|v| !v.is_empty())
            .or_else(|| payload["bundleIdentifier"].as_str())
            .unwrap_or("系统媒体"),
    );
    let (player_id, player) = super::media_players::identity(&raw_player);
    Snapshot {
        title,
        artist: payload["artist"].as_str().map(clean).unwrap_or_default(),
        album: payload["album"].as_str().map(clean).unwrap_or_default(),
        cover,
        player,
        player_id,
        state: if playing { "playing" } else { "paused" }.into(),
        message: String::new(),
        position,
        duration,
        rate,
        observed: Instant::now(),
    }
}
pub fn decode_event(line: &[u8]) -> Result<Snapshot> {
    decode_event_cached(line, &mut super::cover::Cache::default())
}
pub(super) fn decode_event_cached(
    line: &[u8],
    cache: &mut super::cover::Cache,
) -> Result<Snapshot> {
    let event: Value = serde_json::from_slice(line)?;
    ensure!(
        event["type"] == "data" && event["diff"] == false,
        "Unsupported media event"
    );
    ensure!(event["payload"].is_object(), "Invalid media snapshot");
    let cover = cache.base64(event["payload"]["artworkData"].as_str().unwrap_or(""));
    Ok(from_payload(&event["payload"], cover))
}
/// Unit-separated playerctl fields. Kept portable so parsing is tested on every OS.
#[cfg(any(target_os = "linux", test))]
fn from_mpris_line(line: &str) -> Option<Snapshot> {
    let p = line.split('\u{1f}').collect::<Vec<_>>();
    if !(7..=8).contains(&p.len()) || p[2].trim().is_empty() {
        return None;
    }
    let state = match p[1].trim().to_ascii_lowercase().as_str() {
        "playing" => "playing",
        "paused" => "paused",
        _ => "stopped",
    };
    let duration = seconds(p[5].parse::<f64>().ok().map(|v| v / 1e6)).filter(|v| *v > 0.);
    let mut position = seconds(p[6].trim().parse::<f64>().ok().map(|v| v / 1e6));
    if let (Some(pos), Some(d)) = (position, duration) {
        position = Some(pos.min(d));
    }
    let (player_id, player) = super::media_players::identity(&clean(p[0]));
    Some(Snapshot {
        title: clean(p[2]),
        artist: clean(p[3]),
        album: clean(p[4]),
        cover: String::new(),
        player,
        player_id,
        state: state.into(),
        message: String::new(),
        position,
        duration,
        rate: 1.,
        observed: Instant::now(),
    })
}
pub struct Monitor {
    pub snapshot: Arc<Mutex<Snapshot>>,
    stop: Arc<AtomicBool>,
    child: Arc<Mutex<Option<Child>>>,
    worker: Option<JoinHandle<()>>,
}
impl Monitor {
    pub fn start(
        data_dir: &Path,
        players: Arc<Mutex<super::media_players::Players>>,
    ) -> Result<Self> {
        let snapshot = Arc::new(Mutex::new(Snapshot::empty("loading", "等待系统媒体信息")));
        let stop = Arc::new(AtomicBool::new(false));
        let child = Arc::new(Mutex::new(None));
        let state = snapshot.clone();
        let stopping = stop.clone();
        let process = child.clone();
        let dir = data_dir.to_path_buf();
        let worker = thread::Builder::new()
            .name("studio-now-playing".into())
            .spawn(move || {
                let mut backoff = 2u64;
                while !stopping.load(Ordering::Relaxed) {
                    let began = Instant::now();
                    #[cfg(target_os = "macos")]
                    let result = macos::stream(&dir, &state, &stopping, &process, &players);
                    #[cfg(target_os = "windows")]
                    let result = windows::poll(&state, &stopping, &players, &dir);
                    #[cfg(target_os = "linux")]
                    let result = linux::poll(&state, &stopping, &players, &dir);
                    #[cfg(not(any(
                        target_os = "macos",
                        target_os = "windows",
                        target_os = "linux"
                    )))]
                    let result: Result<()> = Err(anyhow::anyhow!("当前平台暂不支持系统媒体读取"));
                    let _ = (&dir, &process);
                    if stopping.load(Ordering::Relaxed) {
                        break;
                    }
                    *state.lock().unwrap() = Snapshot::unavailable(
                        &result
                            .err()
                            .map(|e| format!("系统媒体读取失败：{e}"))
                            .unwrap_or_else(|| "媒体服务已断开，正在重连".into()),
                    );
                    if began.elapsed() > Duration::from_secs(30) {
                        backoff = 2;
                    }
                    for _ in 0..backoff * 10 {
                        if stopping.load(Ordering::Relaxed) {
                            break;
                        }
                        thread::sleep(Duration::from_millis(100));
                    }
                    backoff = (backoff * 2).min(60);
                }
            })?;
        Ok(Self {
            snapshot,
            stop,
            child,
            worker: Some(worker),
        })
    }
    pub fn current(&self) -> Snapshot {
        let s = self.snapshot.lock().unwrap().clone();
        if s.state == "loading" && s.observed.elapsed() > Duration::from_secs(8) {
            Snapshot::unavailable("系统媒体服务暂未响应")
        } else {
            s
        }
    }
}
impl Drop for Monitor {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(child) = self.child.lock().unwrap().as_mut() {
            let _ = child.kill();
        }
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_netease_play_pause_stop_and_timeline() {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_micros();
        let mut payload = json!({"bundleIdentifier":"com.netease.163music","playing":true,"title":"示例歌曲","artist":"歌手","album":"专辑","durationMicros":240_000_000,"elapsedTimeMicros":60_000_000,"timestampEpochMicros":now-2_000_000,"playbackRate":1});
        let playing = from_system_payload(&payload);
        assert_eq!(playing.player, "网易云音乐");
        assert_eq!(playing.state, "playing");
        assert!((62. ..63.).contains(&playing.position_now().unwrap()));
        payload["playing"] = json!(false);
        let paused = from_system_payload(&payload);
        assert_eq!(paused.state, "paused");
        assert_eq!(paused.position_now(), Some(60.));
        assert_eq!(from_system_payload(&json!({})).state, "stopped");
        payload["durationMicros"] = json!(0);
        assert_eq!(from_system_payload(&payload).duration, None);
    }
    #[test]
    fn clamps_time_and_clears_empty_snapshots() {
        let p = json!({"bundleIdentifier":"com.apple.Music","playing":false,"title":"Track","durationMicros":100_000_000,"elapsedTimeMicros":500_000_000});
        let s = from_system_payload(&p);
        assert_eq!(s.position_now(), Some(100.));
        assert_eq!(s.player, "Apple Music");
        let event = serde_json::to_vec(&json!({"type":"data","diff":false,"payload":p})).unwrap();
        assert_eq!(decode_event(&event).unwrap().title, "Track");
        assert_eq!(
            decode_event(br#"{"type":"data","diff":false,"payload":{}}"#)
                .unwrap()
                .title,
            ""
        );
        assert!(decode_event(br#"{"type":"data","diff":true,"payload":{}}"#).is_err());
        let mut values = BTreeMap::new();
        Snapshot::idle().insert(&mut values);
        assert_eq!(values["media.progress"], Value::Null);
    }
    #[test]
    fn mpris_units_unicode_and_paused_progress_are_preserved() {
        let line = [
            "netease-cloud-music",
            "Paused",
            "歌曲",
            "歌手",
            "专辑",
            "180000000",
            "42000000",
        ]
        .join("\u{1f}");
        let s = from_mpris_line(&line).unwrap();
        assert_eq!(s.player, "网易云音乐");
        assert_eq!(s.state, "paused");
        assert_eq!(s.duration, Some(180.));
        assert_eq!(s.position_now(), Some(42.));
        assert!(from_mpris_line("malformed").is_none());
    }
    #[test]
    fn demo_metadata_and_stopped_state_have_all_catalog_fields() {
        let mut data = BTreeMap::new();
        Snapshot::demo(247.).insert(&mut data);
        super::super::lyrics::demo().insert(&mut data, true);
        assert_eq!(data["media.duration"], json!(246.));
        assert_eq!(data["media.state"], "playing");
        for source in super::super::data::sources()
            .as_array()
            .unwrap()
            .iter()
            .filter(|s| s["key"].as_str().unwrap().starts_with("media."))
        {
            assert!(data.contains_key(source["key"].as_str().unwrap()));
        }
        Snapshot::idle().insert(&mut data);
        assert_eq!(data["media.title"], "");
        assert_eq!(data["media.position"], Value::Null);
    }
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "Reads the real system Now Playing session"]
    fn native_stream_starts_and_stops_without_a_media_player() {
        let root =
            std::env::temp_dir().join(format!("trofeo-media-native-{}", rand::random::<u64>()));
        let monitor = Monitor::start(
            &root,
            Arc::new(Mutex::new(super::super::media_players::Players::default())),
        )
        .unwrap();
        let start = Instant::now();
        while monitor.current().state == "loading" && start.elapsed() < Duration::from_secs(6) {
            thread::sleep(Duration::from_millis(50));
        }
        let snapshot = monitor.current();
        assert_ne!(snapshot.state, "loading");
        assert_ne!(snapshot.state, "unavailable", "{}", snapshot.message);
        let stop = Instant::now();
        drop(monitor);
        assert!(stop.elapsed() < Duration::from_secs(3));
        let _ = std::fs::remove_dir_all(root);
    }
}
