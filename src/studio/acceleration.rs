//! Independent, device-local acceleration preferences. Scene/project files stay portable.
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Encoding {
    #[default]
    Auto,
    Hardware,
    Software,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Gpu {
    #[default]
    Auto,
    On,
    Off,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub encoding: Encoding,
    pub gpu: Gpu,
}
impl Settings {
    pub fn load(dir: &Path) -> Self {
        fs::read(dir.join("acceleration.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }
    pub fn save(self, dir: &Path) -> Result<()> {
        let path = dir.join("acceleration.json.tmp");
        fs::write(&path, serde_json::to_vec_pretty(&self)?)?;
        fs::rename(path, dir.join("acceleration.json"))?;
        Ok(())
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Health {
    Ok,
    Degraded,
    Unavailable,
}
#[derive(Clone, Debug, Serialize)]
pub struct Status {
    pub state: Health,
    pub backend: &'static str,
    pub message: String,
}
impl Status {
    pub fn new(state: Health, backend: &'static str, message: impl Into<String>) -> Self {
        Self {
            state,
            backend,
            message: message.into(),
        }
    }
}
