//! Main-run-loop CoreLocation bridge. The timer belongs to the process, not its UI.
use std::{ffi::{c_char, CStr}, sync::{atomic::Ordering::Relaxed, OnceLock}, time::{Duration, SystemTime, UNIX_EPOCH}};
use trofeo_lcd::studio::{engine::Engine, location::{administrative_name, Coordinates, NativeCommand, Settings, Status, Update}};

static ENGINE: OnceLock<Engine> = OnceLock::new();
unsafe extern "C" {
    fn trofeo_location_request(prompt: bool, callback: extern "C" fn(i32, f64, f64, f64, *const c_char, *const c_char, *const c_char));
    fn trofeo_location_stop();
    fn trofeo_location_reverse(latitude: f64, longitude: f64, callback: extern "C" fn(i32, f64, f64, f64, *const c_char, *const c_char, *const c_char));
}
extern "C" fn received(status: i32, latitude: f64, longitude: f64, accuracy: f64, city: *const c_char, district: *const c_char, timezone: *const c_char) {
    // The Objective-C bridge guarantees non-null UTF-8 strings during this callback.
    let (city, district, timezone) = unsafe { (CStr::from_ptr(city).to_string_lossy(), CStr::from_ptr(district).to_string_lossy(), CStr::from_ptr(timezone).to_string_lossy()) };
    let engine = ENGINE.get().unwrap();
    let s = engine.state.lock().unwrap();
    let mut location = s.location.lock().unwrap();
    if !location.native_enabled { return; }
    let result = Settings::from_update(Update {
        status: match status { 1 => Status::Granted, 2 => Status::Denied, _ => Status::Unavailable },
        timezone: timezone.parse().ok(),
        coordinates: (status == 1).then_some(Coordinates { latitude, longitude, accuracy }),
    }).and_then(|mut next| {
        next.native_enabled = true;
        next.place_name = if status == 1 { administrative_name(&city, &district) } else { None };
        next.save(&s.data_dir)?;
        *location = next;
        Ok(())
    });
    if let Err(error) = result { eprintln!("保存定位设置失败：{error}"); }
    engine.native_location.pending.store(false, Relaxed);
}
extern "C" fn named(_status: i32, latitude: f64, longitude: f64, _accuracy: f64, city: *const c_char, district: *const c_char, _timezone: *const c_char) {
    let (city, district) = unsafe { (CStr::from_ptr(city).to_string_lossy(), CStr::from_ptr(district).to_string_lossy()) };
    let engine = ENGINE.get().unwrap();
    let s = engine.state.lock().unwrap();
    let mut location = s.location.lock().unwrap();
    if !location.native_enabled && location.coordinates.as_ref().is_some_and(|p| p.latitude == latitude && p.longitude == longitude) {
        location.place_name = administrative_name(&city, &district);
        if let Err(error) = location.save(&s.data_dir) { eprintln!("保存行政区名称失败：{error}"); }
    }
    engine.native_location.pending.store(false, Relaxed);
}
pub fn install(engine: Engine) {
    let _ = ENGINE.set(engine.clone());
    let native = engine.native_location.clone();
    let mut commands = native.commands.subscribe();
    native.available.store(true, Relaxed);
    tauri::async_runtime::spawn(async move {
        let mut timer = tokio::time::interval(Duration::from_secs(60));
        let mut attempted = UNIX_EPOCH;
        let mut named_position = None;
        loop {
            let command = tokio::select! {
                _ = timer.tick() => NativeCommand::Idle,
                result = commands.changed() => {
                    if result.is_err() { break; }
                    *commands.borrow_and_update()
                }
            };
            if engine.stop.load(Relaxed) { break; }
            match command {
                NativeCommand::Stop => { unsafe { trofeo_location_stop(); } native.pending.store(false, Relaxed); }
                NativeCommand::Request => { attempted = SystemTime::now(); unsafe { trofeo_location_request(true, received); } }
                NativeCommand::Idle => {
                    let location = engine.state.lock().unwrap().location.lock().unwrap().clone();
                    let updated = UNIX_EPOCH + Duration::from_millis(location.updated_at_ms.max(0) as u64);
                    let elapsed = SystemTime::now().duration_since(attempted.max(updated)).unwrap_or_default();
                    if should_refresh(location.native_enabled, native.needed.load(Relaxed), native.pending.load(Relaxed), elapsed) {
                        native.pending.store(true, Relaxed);
                        attempted = SystemTime::now();
                        unsafe { trofeo_location_request(false, received); }
                    } else if !location.native_enabled && native.needed.load(Relaxed) && !native.pending.load(Relaxed) && location.place_name.is_none() && location.coordinates != named_position {
                        // Upgrade an existing browser fix without requesting the location sensor or permission.
                        if let Some(position) = &location.coordinates {
                            named_position = location.coordinates.clone();
                            native.pending.store(true, Relaxed);
                            unsafe { trofeo_location_reverse(position.latitude, position.longitude, named); }
                        }
                    }
                }
            }
        }
        unsafe { trofeo_location_stop(); }
    });
}
fn should_refresh(enabled: bool, needed: bool, pending: bool, elapsed: Duration) -> bool {
    enabled && needed && !pending && elapsed >= Duration::from_secs(3600)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refresh_requires_opt_in_and_a_weather_consumer_but_no_frontend_or_http_server() {
        assert!(!should_refresh(false, true, false, Duration::from_secs(3600)));
        assert!(!should_refresh(true, false, false, Duration::from_secs(3600)));
        assert!(!should_refresh(true, true, true, Duration::from_secs(3600)));
        assert!(should_refresh(true, true, false, Duration::from_secs(3600)));
        assert!(!should_refresh(true, true, false, Duration::from_secs(3599)));
        assert!(should_refresh(true, true, false, Duration::from_secs(3600)));
    }
}
