use chrono::Local;
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use sysinfo::System;

pub struct Collector {
    sys: System,
    sensors: Option<super::sensors::Monitor>,
    last: Instant,
    agents: Option<super::agents::Monitor>,
    agent_dir: PathBuf,
    boot: Instant,
    audio: Option<Audio>,
    media: Option<super::now_playing::Monitor>,
    media_players: std::sync::Arc<std::sync::Mutex<super::media_players::Players>>,
    lyrics: Option<super::lyrics::Monitor>,
    weather: Option<super::weather::Monitor>,
    usage: Option<super::usage::Monitor>,
    weather_queries: Vec<super::weather::Query>,
    location: std::sync::Arc<std::sync::Mutex<super::location::Settings>>,
}
impl Collector {
    pub fn new(
        media_players: std::sync::Arc<std::sync::Mutex<super::media_players::Players>>,
        location: std::sync::Arc<std::sync::Mutex<super::location::Settings>>,
    ) -> Self {
        Self {
            sys: System::new_all(),
            sensors: None,
            last: Instant::now() - Duration::from_secs(60),
            agents: None,
            agent_dir: super::server::default_data_dir(),
            boot: Instant::now(),
            audio: None,
            media: None,
            media_players,
            lyrics: None,
            weather: None,
            usage: None,
            weather_queries: Vec::new(),
            location,
        }
    }
    pub fn set_agent_dir(&mut self, dir: PathBuf) {
        if self.agent_dir != dir {
            self.agents = None;
            self.agent_dir = dir;
        }
    }
    fn agent_processes(&self) -> super::agents::Processes {
        super::agents::Processes {
            names: self
                .sys
                .processes()
                .values()
                .map(|p| p.name().to_ascii_lowercase())
                .collect(),
            pids: self.sys.processes().keys().map(|p| p.as_u32()).collect(),
        }
    }
    pub fn set_weather(
        &mut self,
        queries: Vec<super::weather::Query>,
        active: Vec<super::weather::Query>,
    ) {
        self.weather_queries = queries.clone();
        if active.is_empty() {
            self.weather = None;
            return;
        }
        if let Some(m) = &self.weather {
            m.set_queries(active);
        } else {
            self.weather = super::weather::Monitor::start(active, self.location.clone()).ok();
        }
    }
    pub fn set_usage(&mut self, queries: Vec<super::usage::Query>) {
        if !queries.is_empty() && self.usage.is_none() { self.usage = Some(super::usage::Monitor::start()); }
        // Keep an idle worker after disabling so render never joins a child/thread.
        // The changed generation cancels the child within 25ms and discards old results.
        if let Some(m) = &self.usage { m.set_queries(queries); }
    }
    pub fn set_media(&mut self, enabled: bool, data_dir: &Path) {
        if enabled && self.media.is_none() {
            self.media =
                super::now_playing::Monitor::start(data_dir, self.media_players.clone()).ok();
        }
        if !enabled {
            self.media = None;
        }
    }
    pub fn set_audio(&mut self, enabled: bool) {
        if enabled && self.audio.is_none() {
            self.audio = Audio::start().ok();
        }
        if !enabled {
            self.audio = None;
        }
    }
    pub fn set_lyrics(&mut self, enabled: bool, data_dir: &Path) {
        if enabled && self.lyrics.is_none() {
            self.lyrics = super::lyrics::Monitor::start(data_dir).ok();
        }
        if !enabled {
            self.lyrics = None;
        }
    }
    pub fn collect(&mut self, demo: bool) -> BTreeMap<String, Value> {
        if self.last.elapsed() > Duration::from_secs(1) {
            self.sys.refresh_cpu_usage();
            self.sys.refresh_memory();
            self.sys.refresh_processes();
            if let Some(m) = &self.agents {
                m.set_processes(self.agent_processes());
            }
            self.last = Instant::now();
        }
        let t = self.boot.elapsed().as_secs_f64();
        let now = Local::now();
        let mut d = BTreeMap::new();
        let cpu = if demo {
            28. + 18. * (t * 0.7).sin()
        } else {
            self.sys.global_cpu_info().cpu_usage() as f64
        };
        d.insert("system.cpu.usage_percent".into(), json!(cpu));
        d.insert(
            "system.cpu.cores".into(),
            if demo {
                json!((0..12)
                    .map(|i| 10. + 40. * (t * 0.8 + i as f64 * 0.9).sin().abs())
                    .collect::<Vec<_>>())
            } else {
                json!(self
                    .sys
                    .cpus()
                    .iter()
                    .map(|c| c.cpu_usage())
                    .collect::<Vec<_>>())
            },
        );
        let (used, total) = if demo {
            (12_400_000_000u64, 17_179_869_184u64)
        } else {
            (self.sys.used_memory(), self.sys.total_memory())
        };
        for (key, value) in [
            ("used_bytes", json!(used)),
            ("total_bytes", json!(total)),
            ("used_gb", json!(used as f64 / 1e9)),
            ("total_gb", json!(total as f64 / 1e9)),
            ("percent", json!(used as f64 / total.max(1) as f64 * 100.)),
        ] {
            d.insert(format!("system.memory.{key}"), value);
        }
        if demo { super::sensors::demo(&mut d,t); }
        else {
            if self.sensors.is_none() { self.sensors=Some(super::sensors::Monitor::start()); }
            self.sensors.as_ref().unwrap().insert(&mut d);
        }
        d.insert("clock.time".into(), json!(now.format("%H:%M").to_string()));
        d.insert("clock.seconds".into(), json!(now.format("%S").to_string()));
        let weekdays = ["周一", "周二", "周三", "周四", "周五", "周六", "周日"];
        use chrono::{Datelike, Timelike};
        let first = chrono::NaiveDate::from_ymd_opt(now.year(), now.month(), 1).unwrap();
        let (ny, nm) = if now.month() == 12 {
            (now.year() + 1, 1)
        } else {
            (now.year(), now.month() + 1)
        };
        let days = (chrono::NaiveDate::from_ymd_opt(ny, nm, 1).unwrap() - first).num_days();
        d.insert(
            "clock.calendar".into(),
            json!([
                now.year(),
                now.month() as i32,
                now.day() as i32,
                first.weekday().num_days_from_monday() as i32,
                days as i32
            ]),
        );
        d.insert(
            "clock.parts".into(),
            json!([now.hour(), now.minute(), now.second()]),
        );
        d.insert(
            "clock.date".into(),
            json!(format!(
                "{} {}",
                now.format("%m月%d日"),
                weekdays[now.weekday().num_days_from_monday() as usize]
            )),
        );
        d.insert(
            "audio.spectrum".into(),
            if demo {
                json!((0..96)
                    .map(|i| ((t * 3. + i as f64 * 0.43).sin().abs() * 0.6
                        + (t + i as f64 * 0.1).sin().abs() * 0.3)
                        .min(1.))
                    .collect::<Vec<_>>())
            } else if let Some(audio) = &mut self.audio {
                json!(audio.bars())
            } else {
                Value::Null
            },
        );
        d.insert(
            "audio.status".into(),
            json!(self
                .audio
                .as_ref()
                .map(|a| a.status.lock().unwrap().clone())
                .unwrap_or_else(|| "未启用".into())),
        );
        let alive = |needle: &str| {
            self.sys
                .processes()
                .values()
                .any(|p| p.name().to_ascii_lowercase().contains(needle))
        };
        let snapshots = if demo {
            super::agents::demo()
        } else {
            if self.agents.is_none() {
                self.agents = Some(super::agents::Monitor::start(
                    self.agent_processes(),
                    self.agent_dir.clone(),
                ));
            }
            self.agents.as_ref().unwrap().current()
        };
        super::agents::insert(&mut d, &snapshots);
        d.insert(
            "processes.chatgpt.status".into(),
            json!(format!(
                "ChatGPT · {}",
                if alive("chatgpt") {
                    "运行中"
                } else {
                    "未运行"
                }
            )),
        );
        d.insert(
            "processes.dsh.status".into(),
            json!(format!(
                "DSH · {}",
                if alive("dsh") || alive("deepseek harness") || alive("deepseekharness") {
                    "运行中"
                } else {
                    "未运行"
                }
            )),
        );
        let media = if demo {
            super::now_playing::Snapshot::demo(t)
        } else {
            self.media_players.lock().unwrap().filter(
                self.media
                    .as_ref()
                    .map(|m| m.current())
                    .unwrap_or_else(super::now_playing::Snapshot::idle),
            )
        };
        media.insert(&mut d);
        if self.media.is_none() {d.insert("media.automation_status".into(),json!("unavailable"));}
        if demo {
            super::lyrics::demo().insert(&mut d, true);
        } else {
            self.lyrics
                .as_ref()
                .map(|monitor| monitor.current(&media))
                .unwrap_or_else(|| super::lyrics::Sheet {
                    source: super::lyrics::Source::None,
                    kind: super::lyrics::Kind::Stopped,
                    lines: Vec::new(),
                })
                .insert(&mut d, false);
        }
        d.insert(
            "weather.locations".into(),
            if demo {
                super::weather::demo_queries(&self.weather_queries)
            } else {
                self.weather
                    .as_ref()
                    .map(|m| m.current())
                    .unwrap_or_else(|| json!([]))
            },
        );
        d.insert("usage.providers".into(), self.usage.as_ref().map(|m| m.current()).unwrap_or_else(|| json!([])));
        d
    }
}
struct Audio {
    ring: crate::audio::SharedRing,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
    status: std::sync::Arc<std::sync::Mutex<String>>,
    fft: std::sync::Arc<dyn rustfft::Fft<f32>>,
    peak: f32,
    smoothed: Vec<f32>,
}
impl Audio {
    fn start() -> anyhow::Result<Self> {
        use std::sync::{atomic::AtomicBool, Arc, Mutex};
        let stop = Arc::new(AtomicBool::new(false));
        let status = Arc::new(Mutex::new("等待系统音频信号或授权".into()));
        #[cfg(target_os = "macos")]
        let (ring, thread) = {
            let ring = Arc::new(Mutex::new(std::collections::VecDeque::new()));
            let r = ring.clone();
            let s = stop.clone();
            let status = status.clone();
            let thread = std::thread::spawn(move || {
                if let Err(e) = crate::audio_macos::run_with_shutdown(r, s, status.clone()) {
                    *status.lock().unwrap() = format!("{e:#}");
                }
            });
            (ring, Some(thread))
        };
        #[cfg(not(target_os = "macos"))]
        let (ring, thread) = (crate::audio::spawn_capture()?, None);
        let mut planner = rustfft::FftPlanner::<f32>::new();
        Ok(Self {
            ring,
            stop,
            thread,
            status,
            fft: planner.plan_fft_forward(1024),
            peak: 1e-6,
            smoothed: vec![0.; 96],
        })
    }
    fn bars(&mut self) -> Vec<f32> {
        let samples = crate::audio::take_latest(&self.ring, 1024);
        let silent = samples.iter().all(|v| v.abs() < 0.005);
        let mut v: Vec<_> = samples
            .iter()
            .enumerate()
            .map(|(i, s)| {
                rustfft::num_complex::Complex32::new(
                    s * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / 1023.).cos()),
                    0.,
                )
            })
            .collect();
        self.fft.process(&mut v);
        let mut bars = vec![0.; 96];
        let mut max = 1e-6f32;
        for (i, b) in bars.iter_mut().enumerate() {
            let lo = (45. * (15000f32 / 45.).powf(i as f32 / 96.) / (44100. / 1024.)) as usize;
            let hi = ((45. * (15000f32 / 45.).powf((i + 1) as f32 / 96.) / (44100. / 1024.))
                as usize)
                .max(lo + 1)
                .min(512);
            *b = v[lo.min(511)..hi]
                .iter()
                .map(|c| c.norm())
                .fold(0., f32::max);
            max = max.max(*b);
        }
        self.peak = max.max(self.peak * 0.98).max(1e-6);
        for (dst, raw) in self.smoothed.iter_mut().zip(bars) {
            let target = if silent {
                0.
            } else {
                (raw / self.peak).min(1.).powf(0.6)
            };
            *dst = if target > *dst {
                target
            } else {
                *dst * 0.75 + target * 0.25
            };
        }
        self.smoothed.clone()
    }
}
impl Drop for Audio {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
pub fn sources() -> Value {
    let mut sources = json!([
     {"key":"system.cpu.usage_percent","type":"number","unit":"percent"},{"key":"system.cpu.cores","type":"array"},
     {"key":"system.memory.percent","type":"number","unit":"percent"},{"key":"system.memory.used_gb","type":"number","unit":"GB"},{"key":"system.memory.total_gb","type":"number","unit":"GB"},
     {"key":"clock.calendar","type":"array"},{"key":"clock.parts","type":"array"},{"key":"clock.time","type":"string"},{"key":"clock.date","type":"string"},{"key":"clock.seconds","type":"string"},
     {"key":"audio.spectrum","type":"array"},{"key":"agents.kimi.status","type":"string"},{"key":"agents.kimi.detail","type":"string"},{"key":"agents.kimi.stats","type":"string"},
     {"key":"media.title","type":"string"},{"key":"media.artist","type":"string"},{"key":"media.album","type":"string"},{"key":"media.cover","type":"image"},{"key":"media.player","type":"string"},{"key":"media.player_id","type":"string"},{"key":"media.state","type":"string"},{"key":"media.status","type":"string"},{"key":"media.message","type":"string"},
     {"key":"media.position","type":"number","unit":"seconds"},{"key":"media.duration","type":"number","unit":"seconds"},{"key":"media.progress","type":"number","unit":"percent"},
     {"key":"media.lyrics","type":"array"},{"key":"media.lyrics_status","type":"string"},{"key":"media.lyrics_message","type":"string"},{"key":"media.lyrics_source","type":"string"},
     {"key":"weather.locations","type":"array"},{"key":"usage.providers","type":"array"},
     {"key":"processes.chatgpt.status","type":"string"},{"key":"processes.dsh.status","type":"string"}
    ]);
    let list = sources.as_array_mut().unwrap();
    for (key,unit) in super::sensors::FIELDS {
        list.push(json!({"key":key,"type":"number","unit":unit}));
        for (field,kind) in [("status","string"),("source","string"),("updated_at_ms","number")] {
            list.push(json!({"key":format!("{key}.{field}"),"type":kind}));
        }
    }
    list.push(json!({"key":"system.sensors.simulated","type":"boolean"}));
    list.push(json!({"key":"system.cpu.temperature_c","type":"number","unit":"°C"}));
    list.push(json!({"key":"agents.snapshots","type":"array"}));
    list.push(json!({"key":"agents.any.state","type":"string"}));
    list.push(json!({"key":"agents.any.needs_attention","type":"boolean"}));
    list.push(json!({"key":"agents.any.provider","type":"string"}));
    list.push(json!({"key":"agents.any.updated_at","type":"number"}));
    for provider in ["kimi", "codex", "claude", "cursor", "dsh"] {
        for field in [
            "state",
            "status",
            "detail",
            "stats",
            "project",
            "activity",
            "tool",
            "model",
            "source",
            "needs_attention",
            "hook_status",
            "hook_message",
        ] {
            let key = format!("agents.{provider}.{field}");
            if !list.iter().any(|v| v["key"] == key) {
                list.push(
                    json!({"key":key,"type":if field=="needs_attention"{"boolean"}else{"string"}}),
                );
            }
        }
    }
    sources
}
