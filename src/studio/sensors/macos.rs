use super::*;
use std::time::Instant;
#[path="../../smc_macos.rs"] mod smc;
#[repr(C)] struct Native {cpu: f64,gpu: f64,usage: f64,disk: f64}
extern "C" {fn trofeo_sensors_read()->Native;}
pub struct Provider { networks: sysinfo::Networks, previous: Instant, primed: bool }
impl Provider {
    pub fn new()->Self {Self{networks:sysinfo::Networks::new_with_refreshed_list(),previous:Instant::now(),primed:false}}
}
impl SensorProvider for Provider {
    fn sample(&mut self)->BTreeMap<String,Option<f64>> {
        let native=unsafe{trofeo_sensors_read()};
        let finite=|v:f64,lo:f64,hi:f64| (v.is_finite()&&(lo..=hi).contains(&v)).then_some(v);
        self.networks.refresh_list();
        let now=Instant::now(); let elapsed=now.duration_since(self.previous).as_secs_f64();
        let mut up=0_u64; let mut down=0_u64; let mut found=false;
        // en* contains physical Ethernet/Wi-Fi. Exclude loopback/VPN/bridges to avoid double counting.
        for (name,network) in &self.networks {
            if name.starts_with("en") {found=true;up=up.saturating_add(network.transmitted());down=down.saturating_add(network.received());}
        }
        let rate=found&&self.primed&&elapsed>0.; self.primed=true; self.previous=now;
        BTreeMap::from([
            ("system.disk.percent".into(),finite(native.disk,0.,100.)),
            ("system.net.up".into(),rate.then_some(up as f64/elapsed)),
            ("system.net.down".into(),rate.then_some(down as f64/elapsed)),
            ("system.temp.cpu".into(),finite(native.cpu,1.,150.).or_else(||["TC0P","TC0C","Tp09","Tp0T","Tp01"].into_iter().find_map(|k|smc::read_sensor(k).and_then(|v|finite(v,1.,150.))))),
            ("system.temp.gpu".into(),finite(native.gpu,1.,150.).or_else(||["Tg05","Tg0D","Tg0L","Tg0T","Tg0f","Tg0j","Tf44","Tf49","Tf4A","Tf4D","Tg0G","Tg0H","Tg1U","Tg1k","Tg0K","Tg0U","Tg0X","Tg0d","Tg0g"].into_iter().find_map(|k|smc::read_sensor(k).and_then(|v|finite(v,1.,150.))))),
            ("system.gpu.usage".into(),finite(native.usage,0.,100.)),
            ("system.fan.0.rpm".into(),smc::fan_rpm(0)), ("system.fan.1.rpm".into(),smc::fan_rpm(1)),
        ])
    }
}
