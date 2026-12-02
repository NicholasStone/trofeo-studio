//! Background weather from regional agencies via Open-Meteo. No API keys required.
use anyhow::{ensure, Context, Result};
use chrono::{DateTime, Offset, Utc};
use chrono_tz::Tz;
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    io::Read,
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
fn encode(value: &str) -> String {
    value
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}
fn request(url: &str) -> Result<Value> {
    #[cfg(target_os = "macos")]
    let curl = "/usr/bin/curl";
    #[cfg(not(target_os = "macos"))]
    let curl = "curl";
    let mut child = Command::new(curl)
        .args([
            "--fail",
            "--silent",
            "--show-error",
            "--proto",
            "=https",
            "--connect-timeout",
            "10",
            "--max-time",
            "15",
            "--max-filesize",
            "262144",
            url,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("需要系统 curl")?;
    let mut bytes = Vec::new();
    let read = child
        .stdout
        .take()
        .unwrap()
        .take(262145)
        .read_to_end(&mut bytes);
    if read.is_err() || bytes.len() > 262144 {
        let _ = child.kill();
        let _ = child.wait();
        anyhow::bail!("天气响应过大或读取失败");
    }
    ensure!(child.wait()?.success(), "天气服务暂时无法连接");
    Ok(serde_json::from_slice(&bytes)?)
}
pub fn description(code: i64) -> &'static str {
    match code {
        0 => "晴",
        1 => "大部晴朗",
        2 => "多云",
        3 => "阴",
        45 | 48 => "雾",
        51 | 53 | 55 => "毛毛雨",
        56 | 57 | 66 | 67 => "冻雨",
        61 => "小雨",
        63 => "中雨",
        65 => "大雨",
        71 | 73 | 75 | 77 => "雪",
        80 | 81 | 82 => "阵雨",
        85 | 86 => "阵雪",
        95 | 96 | 99 => "雷雨",
        _ => "天气未知",
    }
}
fn reading(city: &str, name: &str, data: &Value) -> Result<Value> {
    let c = &data["current"];
    let temperature = c["temperature_2m"]
        .as_f64()
        .filter(|v| v.is_finite() && (-100. ..=100.).contains(v))
        .context("天气服务未返回温度")?;
    let code = c["weather_code"].as_i64().unwrap_or(-1);
    let daily = data["daily"]["time"].as_array().into_iter().flatten().take(5).enumerate().map(|(i, date)| {
        let d = &data["daily"];
        json!({"date":date,"code":d["weather_code"][i],"high":d["temperature_2m_max"][i],"low":d["temperature_2m_min"][i],"sunrise":d["sunrise"][i],"sunset":d["sunset"][i]})
    }).collect::<Vec<_>>();
    Ok(
        json!({"city":city,"name":name,"temperature":temperature,"feels_like":c["apparent_temperature"],"humidity":c["relative_humidity_2m"],"wind":c["wind_speed_10m"],"code":code,"description":description(code),"is_day":c["is_day"].as_i64()==Some(1),"daily":daily,"updated":c["time"],"status":"ok","message":""}),
    )
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Provider {
    #[default]
    Auto,
    OpenMeteo,
    Cma,
    Jma,
    Dwd,
    Noaa,
    Ukmo,
}
impl Provider {
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "自动（按位置/时区）",
            Self::OpenMeteo => "Open-Meteo 自动",
            Self::Cma => "中国 CMA",
            Self::Jma => "日本 JMA",
            Self::Dwd => "德国 DWD",
            Self::Noaa => "美国 NOAA",
            Self::Ukmo => "英国 UKMO",
        }
    }
    pub fn from_label(value: &str) -> Option<Self> {
        [
            Self::Auto,
            Self::OpenMeteo,
            Self::Cma,
            Self::Jma,
            Self::Dwd,
            Self::Noaa,
            Self::Ukmo,
        ]
        .into_iter()
        .find(|p| p.label() == value)
    }
    fn attribution(self) -> &'static str {
        match self {
            Self::Auto => "自动 · Open-Meteo",
            Self::OpenMeteo => "Open-Meteo",
            Self::Cma => "CMA · Open-Meteo",
            Self::Jma => "JMA · Open-Meteo",
            Self::Dwd => "DWD · Open-Meteo",
            Self::Noaa => "NOAA · Open-Meteo",
            Self::Ukmo => "UKMO · Open-Meteo",
        }
    }
    fn url(self, place: &Place) -> String {
        let endpoint = match self {
            Self::Cma => "cma",
            Self::Jma => "jma",
            Self::Dwd => "dwd-icon",
            Self::Noaa => "gfs",
            _ => "forecast",
        };
        let model = if self == Self::Ukmo {
            "&models=ukmo_seamless"
        } else {
            ""
        };
        format!("https://api.open-meteo.com/v1/{endpoint}?latitude={}&longitude={}&current=temperature_2m,relative_humidity_2m,apparent_temperature,is_day,weather_code,wind_speed_10m&wind_speed_unit=ms&timezone=auto&forecast_days=5&daily=weather_code,temperature_2m_max,temperature_2m_min,sunrise,sunset{model}",place.lat,place.lon)
    }
}
/// Time-zone proximity is a user preference, not a forecast-accuracy ranking.
fn nearest(local: i32, now: DateTime<Utc>) -> Provider {
    [
        (Provider::Cma, chrono_tz::Asia::Shanghai),
        (Provider::Jma, chrono_tz::Asia::Tokyo),
        (Provider::Dwd, chrono_tz::Europe::Berlin),
        (Provider::Noaa, chrono_tz::America::New_York),
        (Provider::Ukmo, chrono_tz::Europe::London),
    ]
    .into_iter()
    .min_by_key(|(_, zone)| {
        let offset = now.with_timezone(zone).offset().fix().local_minus_utc();
        let distance = (local - offset).abs();
        distance.min(86400 - distance)
    })
    .unwrap()
    .0
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Query {
    pub city: String,
    pub provider: Provider,
    pub use_device_location: bool,
}
struct Place {
    name: String,
    lat: f64,
    lon: f64,
    timezone: String,
    zone: Option<Tz>,
}
impl Place {
    fn from_geo(city: &str, geo: &Value) -> Result<Self> {
        let place = &geo["results"][0];
        let lat = place["latitude"]
            .as_f64()
            .filter(|v| v.is_finite() && (-90. ..=90.).contains(v))
            .context("未找到城市，请使用常见中英文名称")?;
        let lon = place["longitude"]
            .as_f64()
            .filter(|v| v.is_finite() && (-180. ..=180.).contains(v))
            .context("未找到城市")?;
        let timezone = place["timezone"].as_str().unwrap_or("").to_string();
        Ok(Self {
            name: place["name"]
                .as_str()
                .unwrap_or(city)
                .chars()
                .take(64)
                .collect(),
            lat,
            lon,
            zone: timezone.parse().ok(),
            timezone,
        })
    }
}
fn fetch(
    query: &Query,
    place: &mut Place,
    location: &super::location::Settings,
    now: DateTime<Utc>,
    mut get: impl FnMut(&str) -> Result<Value>,
) -> Result<Value> {
    let using_device = query.use_device_location && location.coordinates.is_some();
    let mut seed = None;
    if using_device && query.provider == Provider::Auto && place.zone.is_none() {
        if let Ok(data) = get(&Provider::OpenMeteo.url(place)) {
            place.timezone = data["timezone"].as_str().unwrap_or("").to_string();
            place.zone = place.timezone.parse().ok();
            seed = reading(&query.city, &place.name, &data).ok();
        }
    }
    let offset = if query.use_device_location && !using_device {
        location.system_offset(now)
    } else {
        place
            .zone
            .map(|zone| now.with_timezone(&zone).offset().fix().local_minus_utc())
            .unwrap_or_else(|| location.system_offset(now))
    };
    let preferred = if query.provider == Provider::Auto {
        nearest(offset, now)
    } else {
        query.provider
    };
    let primary = if preferred == Provider::OpenMeteo && seed.is_some() {
        Ok(seed.take().unwrap())
    } else {
        get(&preferred.url(place)).and_then(|data| reading(&query.city, &place.name, &data))
    };
    let (actual, mut value) = match primary {
        Ok(value) => (preferred, value),
        Err(_) if preferred != Provider::OpenMeteo => (
            Provider::OpenMeteo,
            if let Some(value) = seed {
                value
            } else {
                reading(
                    &query.city,
                    &place.name,
                    &get(&Provider::OpenMeteo.url(place))?,
                )?
            },
        ),
        Err(error) => return Err(error),
    };
    value["use_device_location"] = json!(query.use_device_location);
    value["location_basis"] = json!(if using_device {
        "device_location"
    } else if query.use_device_location {
        "system_timezone"
    } else {
        "city"
    });
    value["system_offset_seconds"] = json!(location.system_offset(now));
    value["selection_timezone"] = json!(if query.use_device_location && !using_device {
        location
            .timezone
            .map(|tz| tz.to_string())
            .unwrap_or_else(|| "系统时区".into())
    } else {
        place.timezone.clone()
    });
    value["requested_provider"] = json!(query.provider.label());
    value["provider"] = json!(actual.label());
    value["preferred_provider"] = json!(preferred.label());
    value["source"] = json!(actual.attribution());
    value["timezone"] = json!(place.timezone);
    value["fallback"] = json!(actual != preferred);
    if actual != preferred {
        value["message"] = json!(format!("{} 暂不可用，已使用 Open-Meteo", preferred.label()));
    }
    Ok(value)
}
fn empty(query: &Query, status: &str, message: &str) -> Value {
    json!({"city":query.city,"name":query.city,"requested_provider":query.provider.label(),"use_device_location":query.use_device_location,"source":query.provider.attribution(),"status":status,"message":message})
}
pub fn demo(cities: &[String]) -> Value {
    demo_queries(
        &cities
            .iter()
            .map(|city| Query {
                city: city.clone(),
                provider: Provider::Auto,
                use_device_location: false,
            })
            .collect::<Vec<_>>(),
    )
}
pub fn demo_queries(queries: &[Query]) -> Value {
    json!(queries.iter().map(|query|json!({"city":query.city,"name":format!("{}（模拟）",query.city),"requested_provider":query.provider.label(),"use_device_location":query.use_device_location,"source":format!("{}（模拟）",query.provider.attribution()),"temperature":18.,"feels_like":17.,"humidity":62,"wind":2.8,"code":2,"description":"多云","is_day":true,"updated":"2026-12-01T12:00","daily":(1..=5).map(|day|json!({"date":format!("2026-12-{day:02}"),"code":([2,0,61,71,95][day-1]),"high":20-day,"low":10-day,"sunrise":"2026-12-01T06:35","sunset":"2026-12-01T16:53"})).collect::<Vec<_>>(),"status":"ok","message":""})).collect::<Vec<_>>())
}
pub struct Monitor {
    queries: Arc<Mutex<Vec<Query>>>,
    values: Arc<Mutex<BTreeMap<Query, Value>>>,
    stop: Arc<AtomicBool>,
}
impl Monitor {
    pub fn start(
        queries: Vec<Query>,
        location: Arc<Mutex<super::location::Settings>>,
    ) -> Result<Self> {
        let this = Self {
            queries: Arc::new(Mutex::new(queries)),
            values: Arc::new(Mutex::new(BTreeMap::new())),
            stop: Arc::new(AtomicBool::new(false)),
        };
        let (queries, values, stop) =
            (this.queries.clone(), this.values.clone(), this.stop.clone());
        thread::Builder::new().name("studio-weather".into()).spawn(move|| {
            let mut checked=BTreeMap::<Query,Instant>::new();
            let mut places=BTreeMap::<(String,bool),Place>::new();
            let mut previous_location=None;
            while !stop.load(Ordering::Relaxed) {
                let wanted=queries.lock().unwrap().clone();
                let location=location.lock().unwrap().clone();
                if previous_location.as_ref()!=Some(&location) {checked.clear();places.clear();values.lock().unwrap().clear();previous_location=Some(location.clone());}
                values.lock().unwrap().retain(|query,_|wanted.contains(query));
                checked.retain(|query,_|wanted.contains(query));
                places.retain(|(city,device),_|wanted.iter().any(|q|q.city==*city&&q.use_device_location==*device));
                for query in wanted {
                    if stop.load(Ordering::Relaxed) {break;}
                    let previous=values.lock().unwrap().get(&query).cloned();
                    let interval=if previous.as_ref().is_some_and(|v|v["status"]=="ok"){600}else{60};
                    if checked.get(&query).is_some_and(|t|t.elapsed()<Duration::from_secs(interval)) {continue;}
                    let result=(||->Result<Value>{
                        ensure!(!query.city.trim().is_empty()&&query.city.chars().count()<=64,"城市名长度应为 1–64 字符");
                        let key=(query.city.clone(),query.use_device_location);
                        if !places.contains_key(&key) {
                            let place=if let Some(position)=location.coordinates.as_ref().filter(|_|query.use_device_location) {
                                Place{name:location.place_name.clone().unwrap_or_else(|| "设备附近".into()),lat:position.latitude,lon:position.longitude,timezone:String::new(),zone:None}
                            } else {
                                let geo=request(&format!("https://geocoding-api.open-meteo.com/v1/search?name={}&count=1&language=zh&format=json",encode(&query.city)))?;
                                Place::from_geo(&query.city,&geo)?
                            };
                            places.insert(key.clone(),place);
                        }
                        if stop.load(Ordering::Relaxed){anyhow::bail!("已停止天气读取");}
                        fetch(&query,places.get_mut(&key).unwrap(),&location,Utc::now(),request)
                    })();
                    let value=match result {
                        Ok(v)=>v,
                        Err(e)=> {
                            let message=e.to_string();
                            if let Some(mut old)=previous.filter(|v|v["temperature"].is_number()) {old["status"]=json!("stale");old["message"]=json!(message);old}
                            else {empty(&query,"unavailable",&message)}
                        }
                    };
                    checked.insert(query.clone(),Instant::now());
                    if queries.lock().unwrap().contains(&query) {values.lock().unwrap().insert(query,value);}
                }
                for _ in 0..10 { if stop.load(Ordering::Relaxed){break;}thread::sleep(Duration::from_millis(100)); }
            }
        })?;
        Ok(this)
    }
    pub fn set_queries(&self, queries: Vec<Query>) {
        *self.queries.lock().unwrap() = queries;
    }
    pub fn current(&self) -> Value {
        let queries = self.queries.lock().unwrap().clone();
        let values = self.values.lock().unwrap();
        json!(queries
            .iter()
            .map(|query| values.get(query).cloned().unwrap_or_else(|| empty(
                query,
                "loading",
                "正在读取天气"
            )))
            .collect::<Vec<_>>())
    }
}
impl Drop for Monitor {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    #[test]
    fn nearest_source_handles_fractional_zones_dst_and_the_date_line() {
        let winter = Utc.with_ymd_and_hms(2026, 1, 15, 12, 0, 0).unwrap();
        let summer = Utc.with_ymd_and_hms(2026, 7, 15, 12, 0, 0).unwrap();
        for (zone, expected) in [
            (chrono_tz::Asia::Shanghai, Provider::Cma),
            (chrono_tz::Asia::Tokyo, Provider::Jma),
            (chrono_tz::Europe::London, Provider::Ukmo),
            (chrono_tz::Europe::Paris, Provider::Dwd),
            (chrono_tz::America::New_York, Provider::Noaa),
            (chrono_tz::Asia::Kathmandu, Provider::Cma),
            (chrono_tz::Etc::GMTPlus12, Provider::Jma),
        ] {
            let offset = winter.with_timezone(&zone).offset().fix().local_minus_utc();
            assert_eq!(nearest(offset, winter), expected, "{zone}");
        }
        let zone = chrono_tz::Africa::Algiers;
        assert_eq!(
            nearest(
                winter.with_timezone(&zone).offset().fix().local_minus_utc(),
                winter
            ),
            Provider::Dwd
        );
        assert_eq!(
            nearest(
                summer.with_timezone(&zone).offset().fix().local_minus_utc(),
                summer
            ),
            Provider::Ukmo
        );
    }
    #[test]
    fn source_override_and_fallback_report_the_actual_data_origin() {
        let now = Utc.with_ymd_and_hms(2026, 1, 15, 12, 0, 0).unwrap();
        let mut place=Place::from_geo("上海",&json!({"results":[{"name":"上海","latitude":31.23,"longitude":121.47,"timezone":"Asia/Shanghai"}]})).unwrap();
        let data = json!({"current":{"temperature_2m":18,"weather_code":0},"daily":{"time":["2026-01-15"]}});
        let mut query = Query {
            city: "上海".into(),
            provider: Provider::Auto,
            use_device_location: false,
        };
        let mut urls = Vec::new();
        let value = fetch(&query, &mut place, &Default::default(), now, |url| {
            urls.push(url.to_string());
            if urls.len() == 1 {
                anyhow::bail!("fixture outage");
            }
            Ok(data.clone())
        })
        .unwrap();
        assert!(urls[0].contains("/v1/cma?"));
        assert!(urls[1].contains("/v1/forecast?"));
        assert_eq!(value["source"], "Open-Meteo");
        assert_eq!(value["fallback"], true);
        assert_eq!(value["preferred_provider"], Provider::Cma.label());
        query.provider = Provider::Noaa;
        let value = fetch(&query, &mut place, &Default::default(), now, |url| {
            assert!(url.contains("/v1/gfs?"));
            Ok(data.clone())
        })
        .unwrap();
        assert_eq!(value["provider"], Provider::Noaa.label());
        assert_eq!(value["fallback"], false);
        assert!(fetch(
            &query,
            &mut place,
            &Default::default(),
            now,
            |_| anyhow::bail!("offline")
        )
        .is_err());
    }
    #[test]
    fn denied_device_location_uses_system_timezone_while_granted_uses_position_timezone() {
        let now = Utc.with_ymd_and_hms(2026, 1, 15, 12, 0, 0).unwrap();
        let mut place = Place::from_geo(
            "London",
            &json!({"results":[{"latitude":51.5,"longitude":-0.12,"timezone":"Europe/London"}]}),
        )
        .unwrap();
        let query = Query {
            city: "London".into(),
            provider: Provider::Auto,
            use_device_location: true,
        };
        let denied = super::super::location::Settings {
            status: super::super::location::Status::Denied,
            timezone: Some(chrono_tz::Asia::Shanghai),
            ..Default::default()
        };
        let data =
            json!({"timezone":"Asia/Tokyo","current":{"temperature_2m":18,"weather_code":0}});
        let value = fetch(&query, &mut place, &denied, now, |url| {
            assert!(url.contains("/v1/cma?"));
            Ok(data.clone())
        })
        .unwrap();
        assert_eq!(value["location_basis"], "system_timezone");
        assert_eq!(value["selection_timezone"], "Asia/Shanghai");
        let granted = super::super::location::Settings {
            status: super::super::location::Status::Granted,
            coordinates: Some(super::super::location::Coordinates {
                latitude: 35.68,
                longitude: 139.69,
                accuracy: 150.,
            }),
            ..denied
        };
        let mut place = Place {
            name: "设备附近".into(),
            lat: 35.68,
            lon: 139.69,
            timezone: String::new(),
            zone: None,
        };
        let mut urls = Vec::new();
        let value = fetch(&query, &mut place, &granted, now, |url| {
            urls.push(url.to_string());
            Ok(data.clone())
        })
        .unwrap();
        assert!(urls[0].contains("/v1/forecast?"));
        assert!(urls[1].contains("/v1/jma?"));
        assert_eq!(value["provider"], Provider::Jma.label());
        assert_eq!(value["location_basis"], "device_location");
    }
    #[test]
    fn same_city_with_different_sources_and_location_modes_has_separate_values() {
        let queries = vec![
            Query {
                city: "上海".into(),
                provider: Provider::Cma,
                use_device_location: false,
            },
            Query {
                city: "上海".into(),
                provider: Provider::Jma,
                use_device_location: false,
            },
            Query {
                city: "上海".into(),
                provider: Provider::Jma,
                use_device_location: true,
            },
        ];
        let values = demo_queries(&queries);
        assert_eq!(values.as_array().unwrap().len(), 3);
        assert_eq!(values[0]["requested_provider"], Provider::Cma.label());
        assert_eq!(values[1]["requested_provider"], Provider::Jma.label());
        assert_eq!(values[2]["use_device_location"], true);
    }
    #[test]
    #[ignore = "Contacts public Open-Meteo endpoints using Shanghai sample coordinates"]
    fn live_sources_support_current_and_five_day_forecasts() {
        thread::scope(|scope| {
            let handles: Vec<_> = [
                Provider::Cma,
                Provider::Jma,
                Provider::Dwd,
                Provider::Noaa,
                Provider::Ukmo,
            ]
            .into_iter()
            .map(|provider| {
                scope.spawn(move || {
                    let mut place = Place {
                        name: "上海".into(),
                        lat: 31.23,
                        lon: 121.47,
                        timezone: "Asia/Shanghai".into(),
                        zone: Some(chrono_tz::Asia::Shanghai),
                    };
                    let query = Query {
                        city: "上海".into(),
                        provider,
                        use_device_location: false,
                    };
                    let value = fetch(&query, &mut place, &Default::default(), Utc::now(), request)
                        .unwrap();
                    assert_eq!(value["fallback"], false, "{provider:?}");
                    assert_eq!(value["daily"].as_array().unwrap().len(), 5);
                    println!("{}: current + 5 days OK", provider.label());
                })
            })
            .collect();
            for handle in handles {
                handle.join().unwrap();
            }
        });
    }
    #[test]
    fn weather_units_missing_data_and_demo_city_matching_are_explicit() {
        let data = json!({"current":{"temperature_2m":18.5,"apparent_temperature":17.,"relative_humidity_2m":64,"wind_speed_10m":2.4,"weather_code":63,"is_day":0,"time":"2026-11-30T19:00"}});
        let item = reading("上海", "上海市", &data).unwrap();
        assert_eq!(item["temperature"], 18.5);
        assert_eq!(item["description"], "中雨");
        assert_eq!(item["wind"], 2.4);
        assert_eq!(item["is_day"], false);
        assert_eq!(item["daily"], json!([]));
        let forecast = reading("上海", "上海", &json!({"current":{"temperature_2m":18},"daily":{"time":["2026-12-01","2026-12-02"],"weather_code":[0,95],"temperature_2m_max":[20,21],"temperature_2m_min":[10,11],"sunrise":[null,"2026-12-02T06:30"]}})).unwrap();
        assert_eq!(forecast["daily"][1]["code"], 95);
        assert_eq!(forecast["daily"][0]["sunrise"], Value::Null);
        assert_eq!(
            demo(&["上海".into()])[0]["daily"].as_array().unwrap().len(),
            5
        );
        assert!(reading("上海", "上海", &json!({})).is_err());
        assert_eq!(demo(&["太原".into()])[0]["city"], "太原");
        assert_eq!(
            encode("上海, 中国"),
            "%E4%B8%8A%E6%B5%B7%2C%20%E4%B8%AD%E5%9B%BD"
        );
    }
}
