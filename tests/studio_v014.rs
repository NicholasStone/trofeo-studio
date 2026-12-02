#![cfg(feature = "studio")]
use serde_json::{json, Value};
use std::{collections::BTreeMap, fs, path::PathBuf, time::Instant};
use trofeo_lcd::studio::{
    external::*,
    lua::SceneVm,
    model::{GridMode, Scene, SizeVariant},
    project::Bundle,
    render::{png, Renderer},
};
fn dir() -> PathBuf {
    let d = std::env::temp_dir().join(format!("trofeo-v014-{}", rand::random::<u64>()));
    fs::create_dir_all(&d).unwrap();
    d
}
fn manage(s: &mut Snapshot, v: Value) -> Value {
    s.manage(serde_json::from_value(v).unwrap()).unwrap()
}
fn setup(s: &mut Snapshot, id: &str) -> String {
    manage(s,json!({"action":"create","app_id":id,"name":"模拟气象站","fields":{"message":{"type":"string"},"progress":{"type":"number","unit":"%"},"ready":{"type":"boolean"},"samples":{"type":"array","element_type":"number"}}}))["token"].as_str().unwrap().into()
}
fn push(v: Value) -> Push {
    decode(&serde_json::to_vec(&v).unwrap()).unwrap()
}
#[test]
fn model_types_limits_lifecycle_atomicity_and_namespaces() {
    let mut s = Snapshot::default();
    let token = setup(&mut s, "demo");
    let other = setup(&mut s, "other");
    assert!(app_id_valid("a-19"));
    for bad in ["", "A", "0demo", "a.b", "é"] {
        assert!(!app_id_valid(bad));
    }
    for bad in ["a..b", ".a", "a/../b", "a-source"] {
        assert!(!key_valid(bad));
    }
    assert!(key_valid("device_1.voltage"));
    assert!(key_valid("status"));
    assert!(key_valid("device.status"));
    assert!(s.manage(serde_json::from_value(json!({"action":"update","app_id":"demo","fields":{"device":{"type":"number"},"device.status":{"type":"string"}}})).unwrap()).is_err());
    let v = json!({"values":{"message":{"type":"string","value":"原创模拟：云帆试验"},"progress":{"type":"number","value":-125.5,"ttl_ms":1000},"ready":{"type":"boolean","value":false},"samples":{"type":"array","value":[1,-2,3.25]}}});
    s.push(&token, None, push(v.clone()), 10_000).unwrap();
    assert_eq!(
        s.status("demo", 10_999, 0)["fields"]["progress"]["value"],
        -125.5
    );
    let stale = s.status("demo", 11_000, 0);
    assert_eq!(stale["fields"]["progress"]["status"], "stale");
    assert!(stale["fields"]["progress"]["value"].is_null());
    assert_eq!(stale["fields"]["progress"]["last_value"], -125.5);
    let mut values = BTreeMap::new();
    s.insert(&mut values, 11_000);
    assert!(values["external.demo.progress"].is_null());
    assert_eq!(values["external.demo.ready"], false);
    assert_eq!(
        s.push(&other, Some("demo"), push(v.clone()), 11_000)
            .unwrap_err()
            .code,
        403
    );
    let before = serde_json::to_vec(&s.apps["demo"].values).unwrap();
    for bad in [
        json!({"values":{"progress":{"type":"string","value":"wrong"},"message":{"type":"string","value":"must not commit"}}}),
        json!({"values":{"progress":{"type":"number","value":1,"ttl_ms":999}}}),
        json!({"values":{"progress":{"type":"number","value":1,"ttl_ms":86400001}}}),
        json!({"values":{"samples":{"type":"array","value":[true]}}}),
        json!({"values":{"samples":{"type":"array","value":vec![1;257]}}}),
        json!({"values":{"message":{"type":"string","value":"字".repeat(4097)}}}),
        json!({"values":{"message":{"type":"string","value":"data:image/png;base64,ABC"}}}),
        json!({"values":{"message":{"type":"string","value":"https://example.invalid/image.png"}}}),
    ] {
        assert_eq!(
            s.push(&token, None, push(bad), 11_000).unwrap_err().code,
            422
        );
        assert_eq!(serde_json::to_vec(&s.apps["demo"].values).unwrap(), before);
    }
    for bad in [
        json!({"values":{"progress":{"type":"number","value":null}}}),
        json!({"values":{"samples":{"type":"array","value":[{}]}}}),
        json!({"values":{},"display_name":"other"}),
    ] {
        assert!(decode(&serde_json::to_vec(&bad).unwrap()).is_err());
    }
    assert_eq!(decode(&vec![b' '; MAX_BYTES + 1]).err().unwrap().code, 413);
    assert_eq!(
        s.push(
            &token,
            None,
            push(json!({"values":{"external.other.message":{"type":"string","value":"x"}}})),
            11_000
        )
        .unwrap_err()
        .code,
        403
    );
    s.push(&token,None,push(json!({"values":{"message":{"type":"string","value":"界".repeat(4096),"ttl_ms":86400000},"samples":{"type":"array","value":vec![1;256]}}})),11_000).unwrap();
    s.delete(&token, "message", 11_100).unwrap();
    assert_eq!(
        s.status("demo", 11_100, 0)["fields"]["message"]["status"],
        "unavailable"
    );
    let rotated = manage(&mut s, json!({"action":"rotate","app_id":"demo"}))["token"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(s.authenticate(&token).is_err());
    assert!(s.authenticate(&rotated).is_ok());
    manage(
        &mut s,
        json!({"action":"update","app_id":"demo","enabled":false}),
    );
    assert!(s.authenticate(&rotated).is_err());
    assert_eq!(
        s.status("demo", 11_100, 0)["fields"]["progress"]["status"],
        "unavailable"
    );
    manage(&mut s, json!({"action":"revoke","app_id":"other"}));
    assert!(s.authenticate(&other).is_err());
    let fields: BTreeMap<_, _> = (0..64)
        .map(|i| (format!("f{i}"), json!({"type":"number"})))
        .collect();
    manage(
        &mut s,
        json!({"action":"update","app_id":"demo","fields":fields}),
    );
    let fields: BTreeMap<_, _> = (0..65)
        .map(|i| (format!("f{i}"), json!({"type":"number"})))
        .collect();
    assert!(s
        .manage(
            serde_json::from_value(json!({"action":"update","app_id":"demo","fields":fields}))
                .unwrap()
        )
        .is_err());
}
#[test]
fn persistence_atomic_recovery_concurrent_cli_and_rate() {
    let d = dir();
    let (token, _) = transaction(&d, |s| Ok(setup(s, "demo"))).unwrap();
    fs::write(d.join("external/state.tmp"), "interrupted").unwrap();
    let receipt = transaction(&d, |s| {
        s.push(
            &token,
            None,
            push(json!({"values":{"progress":{"type":"number","value":42,"ttl_ms":1000}}})),
            100_000,
        )
    })
    .unwrap()
    .0;
    assert_eq!(
        Snapshot::read(&d).unwrap().status("demo", 101_000, 0)["fields"]["progress"]["status"],
        "stale"
    );
    let saved = fs::read(d.join("external/state.json")).unwrap();
    assert!(!String::from_utf8_lossy(&saved).contains(&token));
    let handles:Vec<_>=(0..8).map(|i| {let d=d.clone();let token=token.clone();std::thread::spawn(move||transaction(&d,|s|s.push(&token,None,push(json!({"values":{"message":{"type":"string","value":format!("模拟{i}")}}})),101_000)).unwrap().0["update_id"].as_u64().unwrap())}).collect();
    let mut ids: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 8);
    assert!(ids[0] > receipt["update_id"].as_u64().unwrap());
    let mut s = Snapshot::default();
    let token = setup(&mut s, "rate");
    for _ in 0..20 {
        s.push(
            &token,
            None,
            push(json!({"values":{"ready":{"type":"boolean","value":true}}})),
            1000,
        )
        .unwrap();
    }
    assert_eq!(
        s.push(
            &token,
            None,
            push(json!({"values":{"ready":{"type":"boolean","value":true}}})),
            1000
        )
        .unwrap_err()
        .code,
        429
    );
    s.push(
        &token,
        None,
        push(json!({"values":{"ready":{"type":"boolean","value":true}}})),
        1100,
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(d.join("external/state.json"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
    }
    fs::write(d.join("external/state.json"), "corrupt").unwrap();
    assert!(Snapshot::read(&d).is_err());
    assert!(transaction(&d, |_| Ok(())).is_err());
    assert_eq!(
        fs::read_to_string(d.join("external/state.json")).unwrap(),
        "corrupt"
    );
    fs::remove_dir_all(d).unwrap();
}
fn fixture(variant: SizeVariant, theme: &str, style: &str) -> Bundle {
    let mut b = Bundle::zen();
    let mut scene = Scene::parse(&b.source).unwrap();
    scene.canvas.grid.mode = GridMode::Pixel;
    scene.canvas.grid.enabled = false;
    scene.canvas.grid.gap = 0;
    scene.components.clear();
    scene.theme = Some(trofeo_lcd::studio::theme::Selection {
        palette: theme.into(),
        style: if style == "metro" {
            trofeo_lcd::studio::theme::Style::Metro
        } else {
            trofeo_lcd::studio::theme::Style::Macos
        },
    });
    let meta = trofeo_lcd::studio::lua::descriptors(&b).unwrap();
    for (i, id) in [
        "external.text",
        "external.number",
        "external.progress",
        "external.badge",
    ]
    .iter()
    .enumerate()
    {
        let size = &meta[*id].sizes[&variant];
        scene.components.push(serde_json::from_value(json!({"id":format!("v{i}"),"component":id,"x":i as f32*475.,"y":10.,"width":size.width.min(465),"height":size.height.min(440),"variant":variant,"opacity":0.8,"corner_radii":[8,12,16,20],"props":{},"bindings":{"value":format!("external.demo.{}",["message","progress","progress","ready"][i])}})).unwrap());
    }
    b.source = toml::to_string_pretty(&scene).unwrap();
    b
}
#[test]
fn components_all_sizes_themes_statuses_mismatches_and_portability() {
    let out = std::path::Path::new("artifacts/v0.14");
    fs::create_dir_all(out).unwrap();
    let mut r = Renderer::new().unwrap();
    let mut count = 0;
    for theme in ["macos-dark", "macos-light"] {
        for style in ["macos", "metro"] {
            for variant in [
                SizeVariant::Nano,
                SizeVariant::Mini,
                SizeVariant::Normal,
                SizeVariant::Large,
            ] {
                let b = fixture(variant, theme, style);
                let vm = SceneVm::new(&b).unwrap();
                for state in ["waiting", "ok", "stale", "unavailable", "mismatch"] {
                    let mut unbound = b.clone();
                    let mut scene = Scene::parse(&unbound.source).unwrap();
                    for component in &mut scene.components {
                        component.bindings.clear();
                    }
                    unbound.source = toml::to_string_pretty(&scene).unwrap();
                    let waiting_vm = SceneVm::new(&unbound).unwrap();
                    let (b, vm) = if state == "waiting" {
                        (&unbound, &waiting_vm)
                    } else {
                        (&b, &vm)
                    };
                    let mut values = BTreeMap::new();
                    for (key, v) in [
                        ("message", json!("原创星港试验 · ".repeat(400))),
                        ("progress", json!(-1.0e100)),
                        ("ready", json!(false)),
                    ] {
                        values.insert(
                            format!("external.demo.{key}"),
                            if state == "ok" {
                                v
                            } else if state == "mismatch" {
                                json!([1, 2])
                            } else {
                                Value::Null
                            },
                        );
                        if state != "waiting" {
                            values.insert(
                                format!("external.demo.{key}.status"),
                                json!(if state == "mismatch" { "ok" } else { state }),
                            );
                        }
                    }
                    let frame = r.render(vm, b, &values, 0., 0.).unwrap();
                    assert!(
                        frame.errors.is_empty(),
                        "{theme} {style} {variant:?} {state}: {:?}",
                        frame.errors
                    );
                    count += 1;
                    fs::write(
                        out.join(format!("{theme}-{style}-{variant:?}-{state}.png")),
                        png(&frame.pixmap).unwrap(),
                    )
                    .unwrap();
                    let nodes = vm.widgets[0].nodes(&values, 0., 0.).unwrap();
                    if state == "waiting" {
                        assert!(nodes
                            .iter()
                            .any(|n| n["text"].as_str().is_some_and(|t| t.contains("等待绑定"))));
                    }
                    if state == "stale" {
                        assert!(nodes
                            .iter()
                            .any(|n| n["text"].as_str().is_some_and(|t| t.contains("已过期"))));
                        assert!(!nodes
                            .iter()
                            .any(|n| n["text"].as_str().is_some_and(|t| t.contains("星港"))));
                    }
                }
            }
        }
    }
    assert_eq!(count, 80);
    let mut b = Bundle::zen();
    let source = b.source.clone();
    b.scripts.retain(|f, _| !f.starts_with("external_"));
    b.scripts.insert(
        "external_text.lua".into(),
        "return {api_version=1,id='custom.keep',name='keep',render=function() return {} end}"
            .into(),
    );
    let custom = b.scripts["external_text.lua"].clone();
    assert!(b.add_external_components().unwrap());
    assert_eq!(b.source, source);
    assert_eq!(b.scripts["external_text.lua"], custom);
    assert!(!b.add_external_components().unwrap());
    let zip = b.export().unwrap();
    assert_eq!(Bundle::import(&zip).unwrap().source, source);
}
#[test]
#[ignore = "explicit offline release benchmark"]
fn snapshot_and_render_budget() {
    let b = fixture(SizeVariant::Normal, "macos-dark", "macos");
    let vm = SceneVm::new(&b).unwrap();
    let mut r = Renderer::new().unwrap();
    let mut s = Snapshot::default();
    let token = setup(&mut s, "demo");
    let mut times = Vec::new();
    let mut last = 0;
    for i in 0..60 {
        let began = Instant::now();
        let receipt=s.push(&token,None,push(json!({"values":{"progress":{"type":"number","value":i},"message":{"type":"string","value":"原创航站模拟"},"ready":{"type":"boolean","value":true}}})),i*100+100_000).unwrap();
        last = receipt["update_id"].as_u64().unwrap();
        s.generation += 1;
        let mut values = BTreeMap::new();
        s.insert(&mut values, i * 100 + 100_000);
        let frame = r
            .render(&vm, &b, &values, i as f64 / 12., 1. / 12.)
            .unwrap();
        assert!(frame.errors.is_empty());
        trofeo_lcd::studio::jpeg::Encoder::new(
            trofeo_lcd::studio::acceleration::Encoding::Software,
        )
        .encode(&frame.pixmap, 88)
        .unwrap();
        times.push(began.elapsed().as_secs_f64() * 1000.);
    }
    times.sort_by(f64::total_cmp);
    let mean = times.iter().sum::<f64>() / 60.;
    assert!(times[56] < 83.33, "p95 {}", times[56]);
    fs::create_dir_all("artifacts/v0.14").unwrap();
    fs::write("artifacts/v0.14/benchmark.json",serde_json::to_vec_pretty(&json!({"frames":60,"mean_ms":mean,"p95_ms":times[56],"last_update_id":last,"usb":false})).unwrap()).unwrap();
}

#[test]
fn runtime_watches_offline_delivery_without_render_io_or_retries() {
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    };
    use std::time::Duration;
    let d = dir();
    let runtime = Arc::new(Runtime::new(d.clone()).unwrap());
    let stop = Arc::new(AtomicBool::new(false));
    let watcher = runtime.watch(stop.clone()).unwrap();
    let (token, _) = transaction(&d, |s| Ok(setup(s, "demo"))).unwrap();
    let now = now_ms();
    let (receipt,_)=transaction(&d,|s|s.request(&token,None,now,|s,id|s.write_values(id,push(json!({"values":{"message":{"type":"string","value":"原创离线观测","ttl_ms":1000}}})),now))).unwrap();
    let receipt = receipt.unwrap();
    for _ in 0..100 {
        if runtime.snapshot().generation >= receipt["update_id"].as_u64().unwrap() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let snapshot = runtime.snapshot();
    let mut values = BTreeMap::new();
    snapshot.insert(&mut values, now);
    assert_eq!(values["external.demo.message"], "原创离线观测");
    snapshot.insert(&mut values, now + 1000);
    assert!(values["external.demo.message"].is_null());
    runtime.consume(&snapshot);
    assert_eq!(runtime.consumed("demo"), receipt["update_id"]);
    fs::write(d.join("external/state.json"), "broken").unwrap();
    for _ in 0..100 {
        if runtime.error.lock().unwrap().is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(runtime.error.lock().unwrap().is_some());
    assert_eq!(runtime.snapshot().generation, snapshot.generation);
    stop.store(true, Ordering::Relaxed);
    watcher.join().unwrap();
    fs::remove_dir_all(d).unwrap();
}
