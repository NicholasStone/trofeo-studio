//! Future provider: disk space, interface counters, DXGI/PDH/vendor GPU metrics,
//! fan/temperature providers and display frame-rate measurement. No implementation in v0.11.
use super::*;
pub struct Provider;
impl SensorProvider for Provider {
    fn sample(&mut self)->BTreeMap<String,Option<f64>> {FIELDS.into_iter().map(|(k,_)|(k.into(),None)).collect()}
}
