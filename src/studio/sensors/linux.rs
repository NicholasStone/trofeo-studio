//! Future provider: statvfs, /proc/net/dev, /sys/class/hwmon and GPU sysfs.
//! No Linux collection implementation in v0.11.
use super::*;
pub struct Provider;
impl SensorProvider for Provider {
    fn sample(&mut self)->BTreeMap<String,Option<f64>> {FIELDS.into_iter().map(|(k,_)|(k.into(),None)).collect()}
}
