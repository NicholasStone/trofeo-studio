//! Software display controls for LY panels. Does not change the hardware backlight.
use anyhow::{ensure, Result};
use chrono::Timelike;
use serde::{Deserialize, Serialize};
use std::{fs, path::Path, time::Duration};

/// Cached black frames must stay below the LY firmware's ~2–3s idle timeout.
pub const BLACKOUT_KEEPALIVE: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Schedule {
    pub enabled: bool,
    pub start_minute: u16,
    pub end_minute: u16,
    pub brightness: u8,
}
impl Default for Schedule {
    fn default() -> Self {
        Self {
            enabled: true,
            start_minute: 23 * 60,
            end_minute: 8 * 60,
            brightness: 25,
        }
    }
}
impl Schedule {
    pub fn validate(self) -> Result<()> {
        validate_window(self.start_minute, self.end_minute)?;
        ensure!(
            (1..=100).contains(&self.brightness),
            "定时亮度范围为 1–100%"
        );
        Ok(())
    }
    pub fn active_at(self, minute: u16) -> bool {
        window_active(self.enabled, self.start_minute, self.end_minute, minute)
    }
    pub fn menu_label(self) -> String {
        format!(
            "定时亮度：{:02}:{:02}–{:02}:{:02} · {}%",
            self.start_minute / 60,
            self.start_minute % 60,
            self.end_minute / 60,
            self.end_minute % 60,
            self.brightness
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OffSchedule {
    pub enabled: bool,
    pub start_minute: u16,
    pub end_minute: u16,
}
impl Default for OffSchedule {
    fn default() -> Self {
        Self {
            enabled: false,
            start_minute: 23 * 60,
            end_minute: 8 * 60,
        }
    }
}
impl OffSchedule {
    pub fn validate(self) -> Result<()> {
        validate_window(self.start_minute, self.end_minute)
    }
    pub fn active_at(self, minute: u16) -> bool {
        window_active(self.enabled, self.start_minute, self.end_minute, minute)
    }
    pub fn menu_label(self) -> String {
        format!(
            "定时黑屏：{:02}:{:02}–{:02}:{:02}",
            self.start_minute / 60,
            self.start_minute % 60,
            self.end_minute / 60,
            self.end_minute % 60,
        )
    }
}
fn validate_window(start: u16, end: u16) -> Result<()> {
    ensure!(start < 1440 && end < 1440, "定时时间必须在 00:00–23:59 内");
    ensure!(start != end, "开始时间与结束时间不能相同");
    Ok(())
}
fn window_active(enabled: bool, start: u16, end: u16, minute: u16) -> bool {
    enabled
        && minute < 1440
        && start != end
        && if start < end {
            minute >= start && minute < end
        } else {
            minute >= start || minute < end
        }
}
pub fn local_minute() -> u16 {
    let now = chrono::Local::now();
    (now.hour() * 60 + now.minute()) as u16
}
#[derive(Clone, Copy, Default)]
pub struct Update {
    pub screen_off: Option<bool>,
    pub brightness: Option<u8>,
    pub schedule: Option<Schedule>,
    pub off_schedule: Option<OffSchedule>,
    pub refresh_fps: Option<Option<u8>>,
    pub adaptive_refresh: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub screen_off: bool,
    pub brightness: u8,
    pub schedule: Schedule,
    pub off_schedule: OffSchedule,
    pub refresh_fps: Option<u8>,
    pub adaptive_refresh: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            screen_off: false,
            brightness: 100,
            schedule: Schedule::default(),
            off_schedule: OffSchedule::default(),
            refresh_fps: None,
            adaptive_refresh: true,
        }
    }
}
impl Settings {
    pub fn load(dir: &Path) -> Self {
        fs::read(dir.join("display.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Self>(&b).ok())
            .filter(|s| s.validate().is_ok())
            .unwrap_or_default()
    }
    pub fn save(self, dir: &Path) -> Result<()> {
        self.validate()?;
        let temp = dir.join(format!("display-{}.tmp", rand::random::<u64>()));
        fs::write(&temp, serde_json::to_vec(&self)?)?;
        fs::rename(temp, dir.join("display.json"))?;
        Ok(())
    }
    pub fn validate(self) -> Result<()> {
        ensure!((1..=100).contains(&self.brightness), "亮度范围为 1–100%");
        self.schedule.validate()?;
        self.off_schedule.validate()?;
        ensure!(
            self.refresh_fps
                .map(|fps| (1..=30).contains(&fps))
                .unwrap_or(true),
            "刷新频率范围为 1–30 FPS"
        );
        Ok(())
    }
    pub fn updated(self, update: Update) -> Result<Self> {
        let mut next = self;
        if let Some(v) = update.screen_off {
            next.screen_off = v;
        }
        if let Some(v) = update.brightness {
            next.brightness = v;
        }
        if let Some(v) = update.schedule {
            next.schedule = v;
        }
        if let Some(v) = update.off_schedule {
            next.off_schedule = v;
        }
        if let Some(v) = update.refresh_fps {
            next.refresh_fps = v;
        }
        if let Some(v) = update.adaptive_refresh {
            next.adaptive_refresh = v;
        }
        next.validate()?;
        Ok(next)
    }
    pub fn effective_at(self, minute: u16) -> u8 {
        if self.schedule.active_at(minute) {
            self.schedule.brightness
        } else {
            self.brightness
        }
    }
    pub fn effective_now(self) -> u8 {
        self.effective_at(local_minute())
    }
    pub fn screen_off_at(self, minute: u16) -> bool {
        self.screen_off || self.off_schedule.active_at(minute)
    }
    pub fn screen_off_now(self) -> bool {
        self.screen_off_at(local_minute())
    }
    pub fn refresh_rate(self, active: bool, project_active: u32, project_idle: u32) -> u32 {
        let target = self.refresh_fps.map(u32::from).unwrap_or(project_active);
        if self.adaptive_refresh && !active {
            target.min(project_idle)
        } else {
            target
        }
    }
    pub fn view(self) -> serde_json::Value {
        self.view_at(local_minute())
    }
    fn view_at(self, minute: u16) -> serde_json::Value {
        let mut value = serde_json::to_value(self).unwrap();
        let off = self.screen_off_at(minute);
        value["effective_brightness"] =
            serde_json::json!(if off { 0 } else { self.effective_at(minute) });
        value["effective_screen_off"] = serde_json::json!(off);
        value["off_schedule_active"] = serde_json::json!(self.off_schedule.active_at(minute));
        value["schedule_active"] = serde_json::json!(self.schedule.active_at(minute));
        value
    }
}
pub fn dim(pixmap: &mut tiny_skia::Pixmap, brightness: u8) {
    if brightness >= 100 {
        return;
    }
    for pixel in pixmap.data_mut().chunks_exact_mut(4) {
        for channel in &mut pixel[..3] {
            *channel = ((*channel as u16 * brightness as u16 + 50) / 100) as u8;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn software_brightness_preserves_alpha_and_settings_roundtrip() {
        let mut pm = tiny_skia::Pixmap::new(2, 2).unwrap();
        pm.fill(tiny_skia::Color::from_rgba8(100, 200, 40, 255));
        dim(&mut pm, 50);
        assert_eq!(&pm.data()[..4], &[50, 100, 20, 255]);
        dim(&mut pm, 0);
        assert_eq!(&pm.data()[..4], &[0, 0, 0, 255]);
        let dir = std::env::temp_dir().join(format!("trofeo-display-{}", rand::random::<u64>()));
        fs::create_dir_all(&dir).unwrap();
        let settings = Settings {
            screen_off: true,
            brightness: 75,
            ..Settings::default()
        };
        settings.save(&dir).unwrap();
        let read = Settings::load(&dir);
        assert!(read.screen_off);
        assert_eq!(read.brightness, 75);
        assert!(Settings {
            screen_off: false,
            brightness: 0,
            ..Settings::default()
        }
        .save(&dir)
        .is_err());
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn overnight_schedule_boundaries_restore_manual_brightness_and_keep_black_screen_state() {
        let s = Settings {
            brightness: 75,
            screen_off: true,
            ..Settings::default()
        };
        for minute in [23 * 60, 23 * 60 + 59, 0, 7 * 60 + 59] {
            assert_eq!(s.effective_at(minute), 25);
            assert!(s.screen_off);
        }
        for minute in [8 * 60, 12 * 60, 22 * 60 + 59] {
            assert_eq!(s.effective_at(minute), 75);
        }
        let mut disabled = s;
        disabled.schedule.enabled = false;
        assert_eq!(disabled.effective_at(0), 75);
        let mut daytime = s;
        daytime.schedule.start_minute = 9 * 60;
        daytime.schedule.end_minute = 18 * 60;
        assert_eq!(daytime.effective_at(9 * 60), 25);
        assert_eq!(daytime.effective_at(18 * 60), 75);
        assert_eq!(daytime.effective_at(0), 75);
        let legacy: Settings =
            serde_json::from_str(r#"{"screen_off":false,"brightness":50}"#).unwrap();
        assert_eq!(legacy.brightness, 50);
        assert_eq!(legacy.schedule, Schedule::default());
        let mut bad = s;
        bad.schedule.start_minute = bad.schedule.end_minute;
        assert!(bad.validate().is_err());
        bad = s;
        bad.schedule.start_minute = 1440;
        assert!(bad.validate().is_err());
        bad = s;
        bad.schedule.brightness = 0;
        assert!(bad.validate().is_err());
    }
    #[test]
    fn panel_updates_preserve_other_settings_and_refresh_can_follow_or_override_project() {
        let s = Settings {
            brightness: 65,
            screen_off: true,
            ..Settings::default()
        };
        assert_eq!(s.refresh_rate(true, 12, 2), 12);
        assert_eq!(s.refresh_rate(false, 12, 2), 2);
        let next = s
            .updated(Update {
                refresh_fps: Some(Some(5)),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(next.brightness, 65);
        assert!(next.screen_off);
        assert_eq!(next.schedule, s.schedule);
        assert_eq!(next.refresh_rate(true, 12, 2), 5);
        assert_eq!(next.refresh_rate(false, 12, 2), 2);
        let fixed = next
            .updated(Update {
                adaptive_refresh: Some(false),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(fixed.refresh_rate(false, 12, 2), 5);
        let follow = fixed
            .updated(Update {
                refresh_fps: Some(None),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(follow.refresh_rate(true, 12, 2), 12);
        assert!(s
            .updated(Update {
                brightness: Some(40),
                refresh_fps: Some(Some(0)),
                ..Default::default()
            })
            .is_err());
        assert_eq!(s.brightness, 65);
        assert!(s
            .updated(Update {
                refresh_fps: Some(Some(31)),
                ..Default::default()
            })
            .is_err());
    }
    #[test]
    fn scheduled_blackout_wins_overlap_and_resumes_dimmed_or_regular_screen_at_end() {
        let mut s = Settings {
            brightness: 75,
            ..Default::default()
        };
        s.off_schedule = OffSchedule {
            enabled: true,
            start_minute: 0,
            end_minute: 7 * 60,
        };
        assert!(s.validate().is_ok()); // Overlap is allowed; black has priority.
        assert!(!s.screen_off_at(23 * 60));
        assert_eq!(s.view_at(23 * 60)["effective_brightness"], 25);
        for minute in [0, 1, 7 * 60 - 1] {
            let view = s.view_at(minute);
            assert!(s.screen_off_at(minute));
            assert_eq!(view["effective_brightness"], 0);
            assert_eq!(view["schedule_active"], true);
            assert_eq!(view["off_schedule_active"], true);
            assert!(!s.screen_off); // Scheduling never overwrites the manual flag.
        }
        assert!(!s.screen_off_at(7 * 60));
        assert_eq!(s.view_at(7 * 60)["effective_brightness"], 25);
        assert_eq!(s.view_at(8 * 60)["effective_brightness"], 75);
        s.off_schedule.end_minute = 9 * 60;
        assert_eq!(s.view_at(9 * 60)["effective_brightness"], 75);
        s.screen_off = true;
        assert!(s.screen_off_at(12 * 60)); // Manual black survives a timer ending.
        assert_eq!(s.view_at(12 * 60)["effective_brightness"], 0);
    }
    #[test]
    fn blackout_schedule_wraps_midnight_and_preserves_legacy_preferences_on_roundtrip() {
        let old = r#"{"brightness":65,"schedule":{"enabled":true,"start_minute":1320,"end_minute":540,"brightness":30},"refresh_fps":5,"adaptive_refresh":false}"#;
        let settings: Settings = serde_json::from_str(old).unwrap();
        assert_eq!(settings.off_schedule, OffSchedule::default());
        assert!(!settings.screen_off_at(0));
        let off = OffSchedule {
            enabled: true,
            ..Default::default()
        };
        for minute in [1380, 1439, 0, 479] {
            assert!(off.active_at(minute));
        }
        for minute in [480, 1379, 1440] {
            assert!(!off.active_at(minute));
        }
        let next = settings
            .updated(Update {
                off_schedule: Some(off),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(next.schedule, settings.schedule);
        assert_eq!(next.refresh_fps, Some(5));
        let restored: Settings =
            serde_json::from_str(&serde_json::to_string(&next).unwrap()).unwrap();
        assert_eq!(restored, next);
        for bad in [
            OffSchedule {
                start_minute: 480,
                end_minute: 480,
                ..off
            },
            OffSchedule {
                end_minute: 1440,
                ..off
            },
        ] {
            assert!(settings
                .updated(Update {
                    brightness: Some(10),
                    off_schedule: Some(bad),
                    ..Default::default()
                })
                .is_err());
        }
        assert_eq!(settings.brightness, 65);
    }
}
