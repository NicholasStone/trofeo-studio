//! On-demand multi-source lyrics. All provider and cache IO stays off the renderer.
mod apple;
mod providers;
mod ttml;
use super::now_playing::Snapshot;
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    hash::{Hash, Hasher},
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Track {
    title: String,
    artist: String,
    album: String,
    duration: Option<u32>,
}
impl Track {
    fn from_media(media: &Snapshot) -> Option<Self> {
        if !matches!(media.state.as_str(), "playing" | "paused")
            || media.title.trim().is_empty()
            || media.artist.trim().is_empty()
        {
            return None;
        }
        Some(Self {
            title: media.title.chars().take(256).collect(),
            artist: media.artist.chars().take(256).collect(),
            album: media.album.chars().take(256).collect(),
            duration: media
                .duration
                .filter(|v| (1. ..=3600.).contains(v))
                .map(|v| v.round() as u32),
        })
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub time: Option<f64>,
    pub text: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Stopped,
    Loading,
    Synced,
    Plain,
    Instrumental,
    NotFound,
    Unavailable,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    #[default]
    None,
    AppleMusic,
    Qq,
    Kugou,
    Amll,
    Lrclib,
}
impl Source {
    fn label(self) -> &'static str {
        match self {
            Self::None => "",
            Self::AppleMusic => "Apple Music 本地",
            Self::Qq => "QQ 音乐",
            Self::Kugou => "酷狗音乐",
            Self::Amll => "AMLL TTML DB",
            Self::Lrclib => "LRCLIB",
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Sheet {
    #[serde(default)]
    pub source: Source,
    pub kind: Kind,
    pub lines: Vec<Line>,
}
impl Sheet {
    fn empty(kind: Kind) -> Self {
        Self {
            kind,
            source: Source::None,
            lines: Vec::new(),
        }
    }
    pub fn insert(&self, values: &mut BTreeMap<String, Value>, demo: bool) {
        let message = match self.kind {
            Kind::Stopped => "等待播放音乐",
            Kind::Loading => "正在查找歌词",
            Kind::Synced => "同步歌词",
            Kind::Plain => "纯文本歌词 · 无时间轴",
            Kind::Instrumental => "纯音乐 · 无歌词",
            Kind::NotFound => "暂无匹配歌词",
            Kind::Unavailable => "歌词服务暂不可用",
        };
        values.insert("media.lyrics".into(), json!(self.lines));
        values.insert("media.lyrics_status".into(), json!(self.kind));
        values.insert("media.lyrics_message".into(), json!(message));
        values.insert(
            "media.lyrics_source".into(),
            json!(if demo {
                "模拟歌词"
            } else {
                self.source.label()
            }),
        );
    }
}

/// LRC boundary: supports multiple timestamps, empty interludes and millisecond offset.
pub fn parse_lrc(source: &str) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut offset = 0.;
    for raw in source.lines().take(4000) {
        let mut rest = raw.trim_start_matches('\u{feff}').trim();
        if let Some(value) = rest
            .strip_prefix("[offset:")
            .and_then(|v| v.strip_suffix(']'))
        {
            offset = value
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite() && v.abs() <= 3_600_000.)
                .unwrap_or(0.)
                / 1000.;
            continue;
        }
        let mut times = Vec::new();
        while let Some(tag) = rest.strip_prefix('[').and_then(|v| v.split_once(']')) {
            let Some((minute, second)) = tag.0.split_once(':') else {
                break;
            };
            let Some(minute) = minute.parse::<u32>().ok().filter(|v| *v < 1440) else {
                break;
            };
            let Some(second) = second
                .replace(',', ".")
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite() && (0. ..60.).contains(v))
            else {
                break;
            };
            times.push(minute as f64 * 60. + second);
            rest = tag.1;
        }
        let text = rest
            .chars()
            .filter(|c| !c.is_control())
            .take(512)
            .collect::<String>()
            .trim()
            .to_string();
        for time in times {
            lines.push(Line {
                time: Some(time),
                text: text.clone(),
            });
        }
        if lines.len() >= 2000 {
            lines.truncate(2000);
            break;
        }
    }
    for line in &mut lines {
        line.time = line.time.map(|time| (time - offset).max(0.));
    }
    lines.sort_by(|a, b| a.time.partial_cmp(&b.time).unwrap());
    let mut grouped: Vec<Line> = Vec::new();
    for line in lines {
        if let Some(previous) = grouped.last_mut().filter(|p| p.time == line.time) {
            if !line.text.is_empty() && previous.text != line.text {
                if !previous.text.is_empty() {
                    previous.text.push('\n');
                }
                previous.text.push_str(&line.text);
                previous.text = previous.text.chars().take(1024).collect();
            }
        } else {
            grouped.push(line);
        }
    }
    grouped
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    track_name: String,
    artist_name: String,
    album_name: String,
    duration: f64,
    instrumental: bool,
    plain_lyrics: Option<String>,
    synced_lyrics: Option<String>,
}
fn normalized(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}
impl Track {
    fn matches(&self, title: &str, artist: &str, duration: Option<f64>) -> bool {
        let title_key = normalized(&self.title);
        let artist_key = normalized(&self.artist);
        title_key == normalized(title)
            && !title_key.is_empty()
            && artist
                .split([',', '，', ';', '/', '&', '、'])
                .map(normalized)
                .any(|name| !name.is_empty() && artist_key.contains(&name))
            && self
                .duration
                .map(|wanted| {
                    duration.is_some_and(|found| {
                        found.is_finite() && found > 0. && (found - wanted as f64).abs() <= 2.
                    })
                })
                .unwrap_or(true)
    }
}
impl Record {
    fn matches(&self, track: &Track) -> bool {
        track.matches(&self.track_name, &self.artist_name, Some(self.duration))
    }
    fn sheet(self) -> Result<Sheet> {
        ensure!(
            self.synced_lyrics
                .as_ref()
                .map(|s| s.len() <= 131072)
                .unwrap_or(true)
                && self
                    .plain_lyrics
                    .as_ref()
                    .map(|s| s.len() <= 131072)
                    .unwrap_or(true),
            "歌词内容过大"
        );
        if self.instrumental {
            return Ok(Sheet {
                source: Source::Lrclib,
                ..Sheet::empty(Kind::Instrumental)
            });
        }
        let lines = self
            .synced_lyrics
            .as_deref()
            .map(parse_lrc)
            .unwrap_or_default();
        if lines.iter().any(|line| !line.text.is_empty()) {
            return Ok(Sheet {
                kind: Kind::Synced,
                source: Source::Lrclib,
                lines,
            });
        }
        let lines = self
            .plain_lyrics
            .unwrap_or_default()
            .lines()
            .filter(|s| !s.trim().is_empty())
            .take(2000)
            .map(|text| Line {
                time: None,
                text: text.chars().filter(|c| !c.is_control()).take(512).collect(),
            })
            .collect::<Vec<_>>();
        Ok(if lines.is_empty() {
            Sheet::empty(Kind::NotFound)
        } else {
            Sheet {
                kind: Kind::Plain,
                source: Source::Lrclib,
                lines,
            }
        })
    }
}

fn request(url: &str, referer: &str, next_request: &mut Instant) -> Result<(u16, Vec<u8>)> {
    if let Some(wait) = next_request.checked_duration_since(Instant::now()) {
        ensure!(wait <= Duration::from_secs(1), "歌词来源限流中");
        thread::sleep(wait);
    }
    #[cfg(target_os = "macos")]
    let curl = "/usr/bin/curl";
    #[cfg(not(target_os = "macos"))]
    let curl = "curl";
    let mut child = Command::new(curl)
        .args([
            "--silent",
            "--show-error",
            "--proto",
            "=https",
            "--connect-timeout",
            "4",
            "--max-time",
            "8",
            "--max-filesize",
            "2097152",
            "--dump-header",
            "-",
            "--user-agent",
            "TrofeoStudio/0.10 (https://github.com/sukualam/trofeo-lcd)",
            "--referer",
            referer,
            url,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("歌词读取需要系统 curl")?;
    let mut bytes = Vec::new();
    let read = child
        .stdout
        .take()
        .unwrap()
        .take(2_162_689)
        .read_to_end(&mut bytes);
    if read.is_err() || bytes.len() > 2_162_688 {
        let _ = child.kill();
        let _ = child.wait();
        anyhow::bail!("歌词响应过大或读取失败");
    }
    *next_request = Instant::now() + Duration::from_millis(350);
    ensure!(child.wait()?.success(), "歌词服务连接失败");
    decode_reply(&bytes, next_request)
}
fn decode_reply(bytes: &[u8], next_request: &mut Instant) -> Result<(u16, Vec<u8>)> {
    let mut body = bytes;
    let mut status = 0;
    let mut retry = Duration::from_secs(60);
    // curl may include the proxy CONNECT header before the actual HTTPS response.
    while body.starts_with(b"HTTP/") {
        let end = body
            .windows(4)
            .position(|value| value == b"\r\n\r\n")
            .context("歌词响应缺少 HTTP 标头")?;
        let header = String::from_utf8_lossy(&body[..end]);
        status = header
            .lines()
            .next()
            .and_then(|line| line.split_whitespace().nth(1))
            .context("歌词 HTTP 状态缺失")?
            .parse::<u16>()?;
        for line in header.lines().skip(1) {
            if let Some((key, value)) = line.split_once(':') {
                if key.eq_ignore_ascii_case("retry-after") {
                    let seconds = value.trim().parse::<u64>().ok().or_else(|| {
                        chrono::DateTime::parse_from_rfc2822(value.trim())
                            .ok()
                            .map(|date| {
                                (date.timestamp() - chrono::Utc::now().timestamp()).max(0) as u64
                            })
                    });
                    if let Some(seconds) = seconds {
                        retry = Duration::from_secs(seconds);
                    }
                }
            }
        }
        body = &body[end + 4..];
    }
    if matches!(status, 429 | 503) {
        let jitter = Duration::from_secs_f64(
            retry.as_secs_f64() * (rand::random::<u8>() as f64 / 255.) * 0.2,
        );
        *next_request = Instant::now() + retry + jitter;
        anyhow::bail!("歌词服务繁忙，等待后重试");
    }
    Ok((status, body.to_vec()))
}
fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}
fn lrclib(track: &Track, next_request: &mut Instant) -> Result<Sheet> {
    let mut url = format!(
        "https://lrclib.net/api/get?track_name={}&artist_name={}&album_name={}",
        encode(&track.title),
        encode(&track.artist),
        encode(&track.album)
    );
    if let Some(duration) = track.duration {
        url.push_str(&format!("&duration={duration}"));
    }
    let (status, bytes) = request(&url, "https://lrclib.net/", next_request)?;
    if status == 200 {
        let record: Record = serde_json::from_slice(&bytes)?;
        if record.matches(track) {
            return record.sheet();
        }
    } else {
        ensure!(status == 404, "歌词服务返回 HTTP {status}");
    }
    let (status, bytes) = request(
        &format!(
            "https://lrclib.net/api/search?track_name={}",
            encode(&track.title)
        ),
        "https://lrclib.net/",
        next_request,
    )?;
    ensure!(status == 200, "歌词搜索返回 HTTP {status}");
    let records: Vec<Record> = serde_json::from_slice(&bytes)?;
    let best = records
        .into_iter()
        .filter(|record| record.matches(track))
        .max_by_key(|record| {
            (
                record.synced_lyrics.as_ref().is_some_and(|s| !s.is_empty()),
                normalized(&record.album_name) == normalized(&track.album),
            )
        });
    best.map(Record::sheet)
        .unwrap_or_else(|| Ok(Sheet::empty(Kind::NotFound)))
}

#[derive(Serialize, Deserialize)]
struct CacheEntry {
    #[serde(default)]
    version: u8,
    track: Track,
    sheet: Sheet,
    written: u64,
}
pub struct Monitor {
    wanted: Arc<Mutex<Option<Track>>>,
    current: Arc<Mutex<Option<(Track, Sheet)>>>,
    stop: Arc<AtomicBool>,
}
impl Monitor {
    pub fn start(dir: &Path) -> Result<Self> {
        let this = Self {
            wanted: Default::default(),
            current: Default::default(),
            stop: Arc::new(AtomicBool::new(false)),
        };
        let (wanted, current, stop) =
            (this.wanted.clone(), this.current.clone(), this.stop.clone());
        let dir: PathBuf = dir.join("lyrics-cache");
        thread::Builder::new()
            .name("studio-lyrics".into())
            .spawn(move || {
                let mut checked: Option<(Track, Instant)> = None;
                let mut client = providers::Client::default();
                let mut local_checked = Instant::now();
                while !stop.load(Ordering::Relaxed) {
                    let track = wanted.lock().unwrap().clone();
                    if let Some(track) = track {
                        let due = checked
                            .as_ref()
                            .map(|(old, when)| {
                                old != &track || when.elapsed() >= Duration::from_secs(300)
                            })
                            .unwrap_or(true);
                        if due {
                            let mut hash = std::collections::hash_map::DefaultHasher::new();
                            track.hash(&mut hash);
                            let file = dir.join(format!("{:016x}.json", hash.finish()));
                            let now = SystemTime::now()
                                .duration_since(UNIX_EPOCH)
                                .unwrap_or_default()
                                .as_secs();
                            let cached = fs::metadata(&file)
                                .ok()
                                .filter(|m| m.len() <= 262144)
                                .and_then(|_| fs::read(&file).ok())
                                .and_then(|bytes| serde_json::from_slice::<CacheEntry>(&bytes).ok())
                                .filter(|entry| {
                                    entry.version == 2
                                        && entry.track == track
                                        && now.saturating_sub(entry.written)
                                            < if entry.sheet.kind == Kind::NotFound {
                                                21600
                                            } else {
                                                2592000
                                            }
                                })
                                .filter(|entry| {
                                    matches!(
                                        entry.sheet.kind,
                                        Kind::Synced
                                            | Kind::Plain
                                            | Kind::Instrumental
                                            | Kind::NotFound
                                    ) && entry.sheet.lines.len() <= 2000
                                        && entry.sheet.lines.iter().all(|line| {
                                            line.text.chars().count() <= 1025
                                                && line
                                                    .time
                                                    .map(|time| {
                                                        time.is_finite()
                                                            && (0. ..=90000.).contains(&time)
                                                    })
                                                    .unwrap_or(true)
                                        })
                                });
                            let local = apple::lookup(&track);
                            local_checked = Instant::now();
                            let fresh = local.is_some() || cached.is_none();
                            let result = local
                                .or_else(|| cached.map(|entry| entry.sheet))
                                .map(Ok)
                                .unwrap_or_else(|| client.lookup(&track));
                            let sheet = match result {
                                Ok(sheet) => {
                                    if fresh && fs::create_dir_all(&dir).is_ok() {
                                        let entry = CacheEntry {
                                            version: 2,
                                            track: track.clone(),
                                            sheet: sheet.clone(),
                                            written: now,
                                        };
                                        if let Ok(bytes) = serde_json::to_vec(&entry) {
                                            let temporary = file.with_extension("tmp");
                                            if fs::write(&temporary, bytes).is_ok() {
                                                let _ = fs::rename(temporary, &file);
                                            }
                                        }
                                        if let Ok(files) = fs::read_dir(&dir) {
                                            let mut files = files
                                                .flatten()
                                                .filter(|entry| {
                                                    entry
                                                        .path()
                                                        .extension()
                                                        .and_then(|s| s.to_str())
                                                        == Some("json")
                                                })
                                                .collect::<Vec<_>>();
                                            files.sort_by_key(|entry| {
                                                entry.metadata().and_then(|m| m.modified()).ok()
                                            });
                                            let excess = files.len().saturating_sub(64);
                                            for entry in files.into_iter().take(excess) {
                                                let _ = fs::remove_file(entry.path());
                                            }
                                        }
                                    }
                                    sheet
                                }
                                Err(_) => Sheet::empty(Kind::Unavailable),
                            };
                            checked = Some((track.clone(), Instant::now()));
                            if wanted.lock().unwrap().as_ref() == Some(&track) {
                                *current.lock().unwrap() = Some((track, sheet));
                            }
                        } else if local_checked.elapsed() >= Duration::from_secs(30) {
                            local_checked = Instant::now();
                            let needs_local = current
                                .lock()
                                .unwrap()
                                .as_ref()
                                .is_some_and(|(_, sheet)| sheet.source != Source::AppleMusic);
                            if needs_local {
                                if let Some(sheet) = apple::lookup(&track) {
                                    if wanted.lock().unwrap().as_ref() == Some(&track) {
                                        *current.lock().unwrap() = Some((track, sheet));
                                    }
                                }
                            }
                        }
                    }
                    thread::sleep(Duration::from_millis(100));
                }
            })?;
        Ok(this)
    }
    pub fn current(&self, media: &Snapshot) -> Sheet {
        let track = Track::from_media(media);
        *self.wanted.lock().unwrap() = track.clone();
        match track {
            None => Sheet::empty(Kind::Stopped),
            Some(track) => self
                .current
                .lock()
                .unwrap()
                .as_ref()
                .filter(|(old, _)| old == &track)
                .map(|(_, sheet)| sheet.clone())
                .unwrap_or_else(|| Sheet::empty(Kind::Loading)),
        }
    }
}
impl Drop for Monitor {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
pub fn demo() -> Sheet {
    Sheet {
        source: Source::None,
        kind: Kind::Synced,
        lines: [
            "示例歌词 · 音符落在屏幕上",
            "窗外的光慢慢流过",
            "跟着旋律向前走",
            "让这一刻停留",
            "下一句正在靠近",
            "在安静里听见节奏",
            "时间沿着歌词流动",
            "音乐仍在继续",
        ]
        .into_iter()
        .enumerate()
        .map(|(i, text)| Line {
            time: Some(i as f64 * 30.),
            text: text.into(),
        })
        .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filtered_player_cannot_request_lyrics() {
        let media = super::super::now_playing::from_system_payload(
            &json!({"bundleIdentifier":"com.google.Chrome","title":"Title","artist":"Artist","playing":true}),
        );
        assert!(Track::from_media(&media).is_some());
        let filtered = super::super::media_players::Players::default().filter(media);
        assert!(Track::from_media(&filtered).is_none());
    }

    #[test]
    fn lrc_handles_repeats_offsets_translation_interludes_and_bad_tags() {
        let lines = parse_lrc("\u{feff}[ti:标题]\n[offset:+500]\n[00:03.250][00:08]重复句\n[00:03.250]译文\n[00:07.000]\n[00:60]错误\n[00:NaN]错误\n[00:01,50]开头");
        assert_eq!(lines.len(), 4);
        assert_eq!(
            lines[0],
            Line {
                time: Some(1.),
                text: "开头".into()
            }
        );
        assert_eq!(
            lines[1],
            Line {
                time: Some(2.75),
                text: "重复句\n译文".into()
            }
        );
        assert_eq!(lines[2].text, "");
        assert_eq!(lines[3].time, Some(7.5));
    }
    #[test]
    fn track_matching_handles_system_multi_artist_and_rejects_wrong_versions() {
        let mut media = Snapshot::demo(42.);
        media.title = "Speed of Light".into();
        media.artist = "塞壬唱片-MSR, DJ OKAWARI & 二宫爱".into();
        media.duration = Some(245.);
        let track = Track::from_media(&media).unwrap();
        let mut record: Record = serde_json::from_value(json!({"trackName":"Speed Of Light","artistName":"DJ OKAWARI & Ai Ninomiya","albumName":"Speed of Light","duration":246,"instrumental":false})).unwrap();
        assert!(record.matches(&track));
        record.artist_name = "Dub Pistols".into();
        assert!(!record.matches(&track));
        record.artist_name = "DJ OKAWARI".into();
        record.duration = 260.;
        assert!(!record.matches(&track));
        record.duration = 246.;
        record.track_name = "Speed of Light (Live)".into();
        assert!(!record.matches(&track));
        media.state = "stopped".into();
        assert!(Track::from_media(&media).is_none());
    }
    #[test]
    fn record_fallbacks_do_not_fabricate_timings_or_instrumental_lyrics() {
        let base = json!({"trackName":"示例","artistName":"示例","albumName":"","duration":60,"instrumental":false,"syncedLyrics":null,"plainLyrics":"第一行\n第二行"});
        let sheet = serde_json::from_value::<Record>(base.clone())
            .unwrap()
            .sheet()
            .unwrap();
        assert_eq!(sheet.kind, Kind::Plain);
        assert!(sheet.lines.iter().all(|line| line.time.is_none()));
        let mut instrumental = base;
        instrumental["instrumental"] = json!(true);
        let sheet = serde_json::from_value::<Record>(instrumental)
            .unwrap()
            .sheet()
            .unwrap();
        assert_eq!(sheet.kind, Kind::Instrumental);
        assert!(sheet.lines.is_empty());
    }
    #[test]
    fn song_changes_and_stop_never_expose_previous_songs_lyrics() {
        let media = Snapshot::demo(12.);
        let monitor = Monitor {
            wanted: Default::default(),
            current: Arc::new(Mutex::new(Some((
                Track::from_media(&media).unwrap(),
                demo(),
            )))),
            stop: Default::default(),
        };
        assert_eq!(monitor.current(&media).kind, Kind::Synced);
        let mut next = media.clone();
        next.title = "另一首".into();
        assert_eq!(monitor.current(&next).kind, Kind::Loading);
        assert!(monitor.current(&next).lines.is_empty());
        assert_eq!(monitor.current(&Snapshot::idle()).kind, Kind::Stopped);
    }
    #[test]
    fn cached_lyrics_load_without_network_or_blocking_the_consumer() {
        let dir = std::env::temp_dir().join(format!("trofeo-lyrics-{}", rand::random::<u64>()));
        fs::create_dir_all(dir.join("lyrics-cache")).unwrap();
        let media = Snapshot::demo(12.);
        let track = Track::from_media(&media).unwrap();
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        track.hash(&mut hash);
        let entry = CacheEntry {
            version: 2,
            track,
            sheet: demo(),
            written: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs(),
        };
        fs::write(
            dir.join("lyrics-cache")
                .join(format!("{:016x}.json", hash.finish())),
            serde_json::to_vec(&entry).unwrap(),
        )
        .unwrap();
        let monitor = Monitor::start(&dir).unwrap();
        let began = Instant::now();
        let initial = monitor.current(&media);
        assert!(began.elapsed() < Duration::from_millis(250));
        assert!(matches!(initial.kind, Kind::Loading | Kind::Synced));
        for _ in 0..100 {
            if monitor.current(&media).kind == Kind::Synced {
                break;
            }
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(monitor.current(&media).kind, Kind::Synced);
        drop(monitor);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn http_proxy_headers_are_separated_and_retry_after_delays_all_requests() {
        let mut next = Instant::now();
        let (status,body)=decode_reply(b"HTTP/1.1 200 Connection established\r\n\r\nHTTP/2 200\r\nContent-Type: application/json\r\n\r\n[]",&mut next).unwrap();
        assert_eq!(status, 200);
        assert_eq!(body, b"[]");
        let began = Instant::now();
        assert!(decode_reply(
            b"HTTP/2 429\r\nRetry-After: 10\r\n\r\nrate limited",
            &mut next
        )
        .is_err());
        assert!(next >= began + Duration::from_secs(10));
    }
}
