use super::engine::Engine;
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};
use tokio::sync::watch;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Simple,
    Webserver,
    Studio,
}
impl std::str::FromStr for Mode {
    type Err = anyhow::Error;
    fn from_str(value: &str) -> Result<Self> {
        match value {
            "simple" => Ok(Self::Simple),
            "webserver" => Ok(Self::Webserver),
            "studio" => Ok(Self::Studio),
            _ => anyhow::bail!("运行模式必须为 simple / webserver / studio"),
        }
    }
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub mode: Option<Mode>,
    pub audio_enabled: bool,
    pub output_requested: bool,
}
impl Settings {
    pub fn load(dir: &Path) -> Self {
        fs::read(dir.join("runtime.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }
}
#[derive(Clone, Serialize)]
pub struct Status {
    pub mode: Mode,
    pub studio_available: bool,
    pub url: Option<String>,
}
#[derive(Clone)]
pub struct Control {
    pub changes: watch::Sender<Mode>,
    pub status: watch::Sender<Status>,
    engine: Engine,
}
impl Control {
    pub fn new(engine: Engine, mode: Mode, studio_available: bool, url: Option<String>) -> Self {
        Self {
            changes: watch::channel(mode).0,
            status: watch::channel(Status {
                mode,
                studio_available,
                url,
            })
            .0,
            engine,
        }
    }
    pub fn request(&self, mode: Mode) -> Result<()> {
        ensure!(
            mode != Mode::Studio || self.status.borrow().studio_available,
            "当前为 CLI 引擎；Studio 独立窗口请使用原生 App"
        );
        let state = self.engine.state.lock().unwrap();
        state
            .draft
            .save_snapshot(&state.data_dir.join("draft.zip"))?;
        let settings = Settings {
            mode: Some(mode),
            audio_enabled: state.audio_enabled,
            output_requested: state.output_requested,
        };
        let temp = state.data_dir.join("runtime.tmp");
        fs::write(&temp, serde_json::to_vec(&settings)?)?;
        fs::rename(temp, state.data_dir.join("runtime.json"))?;
        self.changes.send_replace(mode);
        Ok(())
    }
}
