//! Optional device location, shared by browser updates and the native background service.
use anyhow::{ensure, Result};
use chrono::{DateTime, Local, Offset, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{fs, io::Write, path::Path};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    #[default]
    Idle,
    Granted,
    Denied,
    Unavailable,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Coordinates {
    pub latitude: f64,
    pub longitude: f64,
    pub accuracy: f64,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub status: Status,
    pub timezone: Option<Tz>,
    pub coordinates: Option<Coordinates>,
    pub updated_at_ms: i64,
    pub native_enabled: bool,
    pub place_name: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Update {
    pub status: Status,
    pub timezone: Option<Tz>,
    pub coordinates: Option<Coordinates>,
}
impl Settings {
    fn validate(&self) -> Result<()> {
        ensure!(
            (self.status == Status::Granted) == self.coordinates.is_some(),
            "定位状态与坐标不一致"
        );
        if let Some(c) = &self.coordinates {
            ensure!(
                c.latitude.is_finite()
                    && (-90. ..=90.).contains(&c.latitude)
                    && c.longitude.is_finite()
                    && (-180. ..=180.).contains(&c.longitude)
                    && c.accuracy.is_finite()
                    && c.accuracy >= 0.,
                "定位坐标或精度无效"
            );
        }
        Ok(())
    }
    pub fn load(dir: &Path) -> Self {
        fs::read(dir.join("location.json"))
            .ok()
            .and_then(|v| serde_json::from_slice::<Self>(&v).ok())
            .filter(|v| v.validate().is_ok())
            .unwrap_or_default()
    }
    pub fn from_update(update: Update) -> Result<Self> {
        let mut next = Self {
            status: update.status,
            timezone: update.timezone,
            coordinates: update.coordinates,
            updated_at_ms: Utc::now().timestamp_millis(),
            ..Default::default()
        };
        next.validate()?;
        if let Some(c) = &mut next.coordinates {
            c.latitude = (c.latitude * 1000.).round() / 1000.;
            c.longitude = (c.longitude * 1000.).round() / 1000.;
            c.accuracy = c.accuracy.max(150.);
        }
        Ok(next)
    }
    pub fn save(&self, dir: &Path) -> Result<()> {
        fs::create_dir_all(dir)?;
        let temp = dir.join(format!("location-{}.tmp", rand::random::<u64>()));
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temp)?;
        file.write_all(&serde_json::to_vec_pretty(self)?)?;
        drop(file);
        fs::rename(temp, dir.join("location.json"))?;
        Ok(())
    }
    pub fn system_offset(&self, now: DateTime<Utc>) -> i32 {
        self.timezone
            .map(|tz| now.with_timezone(&tz).offset().fix().local_minus_utc())
            .unwrap_or_else(|| now.with_timezone(&Local).offset().local_minus_utc())
    }
    pub fn view(&self) -> Value {
        let mut value = serde_json::to_value(self).unwrap();
        value["system_offset_seconds"] = json!(self.system_offset(Utc::now()));
        value
    }
}

/// City and district from a geocoder, without duplicate municipality labels.
pub fn administrative_name(city: &str, district: &str) -> Option<String> {
    let city = city.trim();
    let city = city.strip_suffix('市').unwrap_or(city);
    let district = district.trim();
    let district = if district == city || district.strip_suffix('市') == Some(city) { "" } else { district };
    let name = match (city.is_empty(), district.is_empty()) {
        (true, true) => return None,
        (false, true) => city.to_string(),
        (true, false) => district.to_string(),
        (false, false) => format!("{city}·{district}"),
    };
    Some(name.chars().take(96).collect())
}
#[derive(Clone, Copy, Default)]
pub enum NativeCommand { #[default] Idle, Request, Stop }
/// Process-local native capabilities and commands; never persisted as permissions.
pub struct Native {
    pub available: std::sync::atomic::AtomicBool,
    pub pending: std::sync::atomic::AtomicBool,
    pub needed: std::sync::atomic::AtomicBool,
    pub commands: tokio::sync::watch::Sender<NativeCommand>,
}
impl Default for Native {
    fn default() -> Self {
        Self {
            available: false.into(), pending: false.into(), needed: false.into(),
            commands: tokio::sync::watch::channel(NativeCommand::Idle).0,
        }
    }
}
impl Native {
    pub fn view(&self, settings: &Settings) -> Value {
        use std::sync::atomic::Ordering::Relaxed;
        let mut value = settings.view();
        value["native_available"] = json!(self.available.load(Relaxed));
        value["request_pending"] = json!(self.pending.load(Relaxed));
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn optional_location_is_rounded_private_persistent_and_clearable() {
        let dir = std::env::temp_dir().join(format!("trofeo-location-{}", rand::random::<u64>()));
        assert_eq!(Settings::load(&dir).status, Status::Idle);
        let granted = Settings::from_update(Update {
            status: Status::Granted,
            timezone: Some(chrono_tz::Asia::Shanghai),
            coordinates: Some(Coordinates {
                latitude: 31.230456,
                longitude: 121.473701,
                accuracy: 35.,
            }),
        })
        .unwrap();
        assert_eq!(granted.coordinates.as_ref().unwrap().latitude, 31.23);
        assert_eq!(granted.coordinates.as_ref().unwrap().longitude, 121.474);
        assert_eq!(granted.coordinates.as_ref().unwrap().accuracy, 150.);
        granted.save(&dir).unwrap();
        assert_eq!(Settings::load(&dir), granted);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(dir.join("location.json"))
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o777,
                0o600
            );
        }
        let denied = Settings::from_update(Update {
            status: Status::Denied,
            timezone: Some(chrono_tz::Asia::Tokyo),
            coordinates: None,
        })
        .unwrap();
        denied.save(&dir).unwrap();
        assert!(Settings::load(&dir).coordinates.is_none());
        assert_eq!(denied.system_offset(Utc::now()), 32400);
        assert!(!fs::read_to_string(dir.join("location.json"))
            .unwrap()
            .contains("121.474"));
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn administrative_names_preserve_districts_and_deduplicate_municipalities() {
        assert_eq!(administrative_name("上海市", "徐汇区").as_deref(), Some("上海·徐汇区"));
        assert_eq!(administrative_name("杭州市", "西湖区").as_deref(), Some("杭州·西湖区"));
        assert_eq!(administrative_name("北京市", "北京市").as_deref(), Some("北京"));
        assert_eq!(administrative_name("", "").as_deref(), None);
    }
    #[test]
    fn invalid_location_updates_are_rejected_at_the_boundary() {
        for coordinates in [
            Coordinates {
                latitude: 91.,
                longitude: 0.,
                accuracy: 1.,
            },
            Coordinates {
                latitude: 0.,
                longitude: f64::NAN,
                accuracy: 1.,
            },
            Coordinates {
                latitude: 0.,
                longitude: 0.,
                accuracy: -1.,
            },
        ] {
            assert!(Settings::from_update(Update {
                status: Status::Granted,
                timezone: None,
                coordinates: Some(coordinates)
            })
            .is_err());
        }
        assert!(Settings::from_update(Update {
            status: Status::Granted,
            timezone: None,
            coordinates: None
        })
        .is_err());
        assert!(serde_json::from_value::<Update>(
            json!({"status":"denied","timezone":"invalid/zone","coordinates":null})
        )
        .is_err());
    }
}
