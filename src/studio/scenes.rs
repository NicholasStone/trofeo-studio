//! Project scene manifest and finite, data-driven playback rules. Lua/assets stay in Bundle.
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::Path,
};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub source: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub version: u32,
    pub preview: String,
    pub default: String,
    pub scenes: Vec<Entry>,
    pub rules: Vec<Rule>,
    pub minimum_dwell_seconds: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub id: String,
    pub enabled: bool,
    pub target: String,
    pub priority: i32,
    pub trigger: Trigger,
    #[serde(default)]
    pub temporary_seconds: Option<u32>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Trigger {
    Time {
        start_minute: u16,
        end_minute: u16,
    },
    Media {
        state: MediaState,
    },
    Agent {
        provider: Provider,
        state: AgentState,
    },
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MediaState {
    Playing,
    Paused,
    Stopped,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    Codex,
    Claude,
    Kimi,
    Cursor,
    Dsh,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AgentState {
    Busy,
    WaitingApproval,
    WaitingInput,
    Completed,
    Error,
    Offline,
}
impl Project {
    pub fn single(source: &str) -> Self {
        Self {
            version: 1,
            preview: "default".into(),
            default: "default".into(),
            scenes: vec![Entry {
                id: "default".into(),
                name: "默认场景".into(),
                source: source.into(),
            }],
            rules: vec![],
            minimum_dwell_seconds: 5,
        }
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.version == 1 && (1..=32).contains(&self.scenes.len()),
            "Invalid scene manifest version/count"
        );
        let valid_id = |id: &str| {
            !id.is_empty()
                && id.len() <= 64
                && id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
        };
        let mut ids = HashSet::new();
        for scene in &self.scenes {
            ensure!(
                valid_id(&scene.id) && ids.insert(&scene.id),
                "Invalid or duplicate scene ID"
            );
            ensure!(
                !scene.name.trim().is_empty()
                    && scene.name.len() <= 160
                    && scene.source.len() <= 256 * 1024,
                "Invalid scene name/source"
            );
        }
        ensure!(
            ids.contains(&self.preview) && ids.contains(&self.default),
            "Unknown preview/default scene"
        );
        ensure!(
            (1..=300).contains(&self.minimum_dwell_seconds) && self.rules.len() <= 64,
            "Invalid rule limits"
        );
        let mut rules = HashSet::new();
        for rule in &self.rules {
            ensure!(
                valid_id(&rule.id) && rules.insert(&rule.id) && ids.contains(&rule.target),
                "Invalid rule ID/target"
            );
            if let Trigger::Time {
                start_minute,
                end_minute,
            } = rule.trigger
            {
                ensure!(
                    start_minute < 1440 && end_minute < 1440 && start_minute != end_minute,
                    "Invalid time range"
                );
            }
            if let Some(ttl) = rule.temporary_seconds {
                ensure!(
                    (5..=300).contains(&ttl)
                        && matches!(
                            rule.trigger,
                            Trigger::Agent {
                                state: AgentState::Completed,
                                ..
                            }
                        ),
                    "Temporary scenes require a completion event and 5–300 seconds"
                );
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Playback {
    pub current: String,
    pub source: String,
    pub manual_hold: bool,
    pub completion_latched: bool,
    pub return_scene: Option<String>,
    pub expires_at_ms: Option<u64>,
    pub switched_at_ms: u64,
    pub completed: BTreeMap<String, String>,
    #[serde(default)]
    pub reasons: BTreeMap<String, String>,
}
impl Playback {
    pub fn load(dir: &Path, project: &Project) -> Self {
        let mut value: Self = fs::read(dir.join("playback.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        if !project.scenes.iter().any(|s| s.id == value.current)
            || !["default", "manual", "automatic", "temporary"].contains(&value.source.as_str())
            || value
                .return_scene
                .as_ref()
                .is_some_and(|id| !project.scenes.iter().any(|s| &s.id == id))
            || (value.manual_hold && value.source != "manual")
            || value.switched_at_ms > now_ms()
            || value
                .expires_at_ms
                .is_some_and(|end| end > now_ms().saturating_add(300_000))
            || (value.source == "temporary"
                && (value.expires_at_ms.is_none() || value.return_scene.is_none()))
        {
            value = Self::default();
            value.current = project.default.clone();
            value.source = "default".into();
        }
        value
    }
    pub fn save(&self, dir: &Path) -> Result<()> {
        let temp = dir.join("playback.tmp");
        fs::write(&temp, serde_json::to_vec(self)?)?;
        fs::rename(temp, dir.join("playback.json"))?;
        Ok(())
    }
    pub fn manual(&mut self, id: String, hold: bool, now: u64) {
        self.current = id;
        self.source = "manual".into();
        self.manual_hold = hold;
        self.completion_latched = false;
        self.return_scene = None;
        self.expires_at_ms = None;
        self.switched_at_ms = now;
    }
    /// `values` is collected once by the engine; tests pass deterministic clock/data snapshots.
    pub fn tick(&mut self, p: &Project, values: &BTreeMap<String, Value>, minute: u16, now: u64) {
        let previous = self.current.clone();
        let mut candidates = Vec::new();
        self.reasons.clear();
        for (index, r) in p.rules.iter().enumerate() {
            let mut event = None;
            let matched = match &r.trigger {
                Trigger::Time {
                    start_minute: a,
                    end_minute: b,
                } => {
                    if a < b {
                        minute >= *a && minute < *b
                    } else {
                        minute >= *a || minute < *b
                    }
                }
                Trigger::Media { state } => {
                    let expected = match state {
                        MediaState::Playing => "playing",
                        MediaState::Paused => "paused",
                        MediaState::Stopped => "stopped",
                    };
                    values
                        .get("media.automation_status")
                        .and_then(Value::as_str)
                        == Some("ok")
                        && values.get("media.state").and_then(Value::as_str) == Some(expected)
                }
                Trigger::Agent { provider, state } => {
                    let provider = match provider {
                        Provider::Codex => "codex",
                        Provider::Claude => "claude",
                        Provider::Kimi => "kimi",
                        Provider::Cursor => "cursor",
                        Provider::Dsh => "dsh",
                    };
                    let snapshot = values
                        .get("agents.snapshots")
                        .and_then(Value::as_array)
                        .and_then(|a| a.iter().find(|s| s["provider"] == provider));
                    snapshot.is_some_and(|s| {
                        let actual = s["state"].as_str().unwrap_or("unknown");
                        let age = now.saturating_sub(s["updated_at"].as_u64().unwrap_or(0));
                        // Offline is an explicit live process observation, not missing data.
                        let fresh = if *state == AgentState::Offline {
                            actual == "offline" && s["client_running"] == false
                        } else {
                            age <= 120_000
                                && s["updated_at"].as_u64().is_some_and(|t| t > 0 && t <= now)
                        };
                        let hit = match state {
                            AgentState::Busy => {
                                matches!(actual, "running" | "thinking" | "reviewing")
                            }
                            AgentState::WaitingApproval => actual == "waiting_approval",
                            AgentState::WaitingInput => actual == "waiting_input",
                            AgentState::Completed => actual == "completed",
                            AgentState::Error => actual == "error",
                            AgentState::Offline => actual == "offline",
                        };
                        if *state == AgentState::Completed && fresh && hit {
                            event = Some(format!(
                                "{}:{}",
                                s["session_id"].as_str().unwrap_or(""),
                                s["updated_at"].as_u64().unwrap_or(0)
                            ));
                        }
                        fresh && hit
                    })
                }
            };
            let consumed = event
                .as_ref()
                .is_some_and(|e| self.completed.get(&r.id) == Some(e));
            // Consume observations even during manual hold or dwell: a completed event never replays later.
            if let Some(e) = event {
                let dwelling =
                    now.saturating_sub(self.switched_at_ms) < p.minimum_dwell_seconds as u64 * 1000;
                if !dwelling || self.manual_hold || !r.enabled {
                    self.completed.insert(r.id.clone(), e);
                }
            }
            let reason = if !r.enabled {
                "已禁用"
            } else if !matched {
                "条件不匹配或数据不可用/过期"
            } else if consumed {
                "完成事件已处理"
            } else if self.manual_hold {
                "手动保持"
            } else {
                "优先级较低或等待最短停留"
            };
            self.reasons.insert(r.id.clone(), reason.into());
            if r.enabled && matched && !consumed {
                candidates.push((index, r));
            }
        }
        self.completed
            .retain(|id, _| p.rules.iter().any(|r| &r.id == id));
        if self.manual_hold {
            return;
        }
        candidates.sort_by_key(|(index, r)| (std::cmp::Reverse(r.priority), *index));
        if self.expires_at_ms.is_some_and(|end| now < end) {
            return;
        }
        let expired = self.expires_at_ms.take().is_some();
        if expired {
            self.completion_latched = false;
        }
        let return_scene = if expired {
            self.return_scene.take()
        } else {
            None
        };
        if !expired
            && now.saturating_sub(self.switched_at_ms) < p.minimum_dwell_seconds as u64 * 1000
        {
            return;
        }
        if let Some((_, r)) = candidates.first() {
            self.completion_latched = matches!(
                r.trigger,
                Trigger::Agent {
                    state: AgentState::Completed,
                    ..
                }
            ) && r.temporary_seconds.is_none();
            if expired {
                self.source = "automatic".into();
            }
            self.reasons.insert(r.id.clone(), "已匹配".into());
            if self.current != r.target {
                if let Some(ttl) = r.temporary_seconds {
                    self.return_scene = Some(if self.source == "automatic" {
                        p.default.clone()
                    } else {
                        self.current.clone()
                    });
                    self.expires_at_ms = Some(now + ttl as u64 * 1000);
                    self.source = "temporary".into();
                } else {
                    self.source = "automatic".into();
                }
                self.current = r.target.clone();
            }
        } else if expired || (self.source == "automatic" && !self.completion_latched) {
            self.current = return_scene
                .filter(|id| p.scenes.iter().any(|s| &s.id == id))
                .unwrap_or_else(|| p.default.clone());
            self.source = "default".into();
        }
        if self.current != previous {
            self.switched_at_ms = now;
        }
    }
}
pub fn now_ms() -> u64 {
    chrono::Utc::now().timestamp_millis().max(0) as u64
}
