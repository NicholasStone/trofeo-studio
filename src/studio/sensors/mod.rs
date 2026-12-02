//! Background sensor snapshots. Platform providers return typed readings once per second.
use serde::Serialize;
use serde_json::{json, Value};
use std::{collections::BTreeMap, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}}, thread::JoinHandle, time::Duration};
#[cfg(target_os="macos")] mod macos;
#[cfg(target_os="windows")] mod windows;
#[cfg(target_os="linux")] mod linux;

pub const FIELDS: [(&str,&str);8] = [
    ("system.disk.percent","percent"), ("system.net.up","B/s"), ("system.net.down","B/s"),
    ("system.temp.cpu","°C"), ("system.temp.gpu","°C"), ("system.fan.0.rpm","rpm"), ("system.fan.1.rpm","rpm"), ("system.gpu.usage","percent"),
];
/// Reserved schema for future platform implementations; absent from the active source catalog.
pub const RESERVED_FIELDS: [&str;4] = ["system.gpu.memory_bytes","system.gpu.frequency_mhz","system.gpu.temperature_c","system.display.fps"];
pub trait SensorProvider: Send { fn sample(&mut self) -> BTreeMap<String, Option<f64>>; }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all="snake_case")]
pub enum Status { Ok, Unavailable, Stale }
#[derive(Clone, Default)]
struct Reading { value: Option<f64>, updated_at_ms: i64 }
impl Reading {
    fn status(&self, now: i64) -> Status {
        if self.value.is_none() {Status::Unavailable} else if now-self.updated_at_ms>10_000 {Status::Stale} else {Status::Ok}
    }
}
pub struct Monitor {
    values: Arc<Mutex<BTreeMap<String,Reading>>>, stop: Arc<AtomicBool>, worker: Option<JoinHandle<()>>,
}
impl Monitor {
    pub fn start() -> Self {
        let values=Arc::new(Mutex::new(BTreeMap::<String,Reading>::new()));
        let stop=Arc::new(AtomicBool::new(false));
        let shared=values.clone(); let ending=stop.clone();
        let worker=std::thread::spawn(move || {
            #[cfg(target_os="macos")] let mut provider=macos::Provider::new();
            #[cfg(target_os="windows")] let mut provider=windows::Provider;
            #[cfg(target_os="linux")] let mut provider=linux::Provider;
            while !ending.load(Ordering::Relaxed) {
                let sample=provider.sample(); let now=chrono::Utc::now().timestamp_millis();
                {
                    let mut values=shared.lock().unwrap();
                    for (key,value) in sample {
                        let entry=values.entry(key).or_default();
                        // Hardware values are validated at the provider boundary.
                        if let Some(value)=value { *entry=Reading{value:Some(value),updated_at_ms:now}; }
                    }
                }
                std::thread::park_timeout(Duration::from_secs(1));
            }
        });
        Self {values,stop,worker:Some(worker)}
    }
    pub fn insert(&self, data: &mut BTreeMap<String,Value>) {
        let now=chrono::Utc::now().timestamp_millis(); let values=self.values.lock().unwrap();
        for (key,_) in FIELDS {
            let reading=values.get(key).cloned().unwrap_or_default(); let status=reading.status(now);
            data.insert(key.into(),if status==Status::Ok {json!(reading.value)} else {Value::Null});
            data.insert(format!("{key}.status"),json!(status));
            data.insert(format!("{key}.updated_at_ms"),json!(reading.updated_at_ms));
            data.insert(format!("{key}.source"),json!(std::env::consts::OS));
        }
        data.insert("system.sensors.simulated".into(),json!(false));
        data.insert("system.cpu.temperature_c".into(),data["system.temp.cpu"].clone());
    }
}
impl Drop for Monitor {
    fn drop(&mut self) {
        self.stop.store(true,Ordering::Relaxed);
        if let Some(worker)=self.worker.take() {worker.thread().unpark(); let _=worker.join();}
    }
}
pub fn demo(data: &mut BTreeMap<String,Value>, elapsed: f64) {
    for ((key,_),value) in FIELDS.into_iter().zip([62.,45_000.,1_200_000.,48.,44.,1200.,1100.,27.]) {
        data.insert(key.into(),json!(value+(elapsed*0.3).sin()));
        data.insert(format!("{key}.status"),json!(Status::Ok));
        data.insert(format!("{key}.source"),json!("模拟示例"));
        data.insert(format!("{key}.updated_at_ms"),json!(chrono::Utc::now().timestamp_millis()));
    }
    data.insert("system.sensors.simulated".into(),json!(true));
    data.insert("system.cpu.temperature_c".into(),data["system.temp.cpu"].clone());
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn unavailable_stale_and_fresh_readings_are_distinct() {
        assert_eq!(Reading::default().status(20_000),Status::Unavailable);
        let r=Reading{value:Some(0.),updated_at_ms:10_000};
        assert_eq!(r.status(20_000),Status::Ok); assert_eq!(r.status(20_001),Status::Stale);
        let mut d=BTreeMap::new(); demo(&mut d,0.);
        for (key,_) in FIELDS {assert!(d[key].is_number());assert_eq!(d[&format!("{key}.status")],"ok");assert_eq!(d[&format!("{key}.source")],"模拟示例");}
        assert_eq!(d["system.sensors.simulated"],true);
    }
    #[test] fn stale_values_are_null_and_never_look_like_zero() {
        let m=Monitor{values:Arc::new(Mutex::new(BTreeMap::from([("system.temp.cpu".into(),Reading{value:Some(42.),updated_at_ms:1})]))),stop:Arc::new(AtomicBool::new(false)),worker:None};
        let mut d=BTreeMap::new(); m.insert(&mut d);
        assert_eq!(d["system.temp.cpu.status"],"stale");assert_eq!(d["system.temp.cpu"],Value::Null);
        assert_eq!(d["system.gpu.usage.status"],"unavailable");assert_eq!(d["system.gpu.usage"],Value::Null);
    }
    #[test] #[ignore="Reads local sensors without USB or user settings"]
    fn read_only_local_sensor_snapshot() {
        let monitor=Monitor::start();std::thread::sleep(Duration::from_millis(2200));
        let mut d=BTreeMap::new();monitor.insert(&mut d);
        assert_eq!(d["system.disk.percent.status"],"ok");
        assert_eq!(d["system.net.up.status"],"ok");
        if let Some(dir)=std::env::var_os("TROFEO_V011_ARTIFACTS") {
            std::fs::create_dir_all(&dir).unwrap();std::fs::write(std::path::Path::new(&dir).join("sensors.json"),serde_json::to_vec_pretty(&d).unwrap()).unwrap();
        }
        println!("{}",serde_json::to_string(&d).unwrap());
    }

}
