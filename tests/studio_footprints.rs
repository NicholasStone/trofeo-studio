#![cfg(feature = "studio")]

use serde_json::json;
use std::collections::BTreeMap;
use trofeo_lcd::studio::{
    lua::{descriptors, SceneVm},
    model::{CellRect, GridMode, Scene, SizeVariant},
    project::Bundle,
    render::{png, Renderer},
};

#[test]
fn studio_footprint_descriptors_include_builtins_and_preserve_custom_contracts() {
    let mut b = Bundle::zen();
    // Copied project source owns rendering; built-in ids still own their footprint contract.
    b.scripts.insert("custom.lua".into(), r#"return {api_version=1,id="custom.card",name="custom",footprints={mini={columns=3,rows=2}},render=function(c)return {}end}"#.into());
    b.scripts.insert("cpu.lua".into(), b.scripts["cpu.lua"].replace("id=\"cpu.card\"", "footprints={nano={columns=1,rows=1}},id=\"cpu.card\""));
    let d = descriptors(&b).unwrap();
    let mut count = 0;
    let mut tiers = 0;
    for (id, meta) in &d {
        let v = serde_json::to_value(meta).unwrap();
        if id == "basic.image" {
            assert!(meta.footprints.is_empty());
            assert!(v.get("footprints").is_none(), "free descriptors omit empty maps so sizes remain the fallback");
            continue;
        }
        let footprints = v["footprints"].as_object().expect("descriptor footprints map");
        if id == "custom.card" { assert_eq!(v["footprints"], json!({"mini":{"columns":3,"rows":2}})); continue; }
        count += 1;
        assert!(!footprints.is_empty(), "{id}");
        if ["pet.dsh", "media.lyrics", "agent.card", "usage.subscription", "calendar.month"].contains(&id.as_str()) {
            assert!(!footprints.contains_key("nano"), "{id}");
        }
        for f in footprints.values() {
            assert!((1..=48).contains(&f["columns"].as_u64().unwrap()), "{id}");
            assert!((1..=12).contains(&f["rows"].as_u64().unwrap()), "{id}");
            tiers += 1;
        }
    }
    assert_eq!((count, tiers), (17, 63));
    assert_eq!(serde_json::to_value(&d["cpu.card"]).unwrap()["footprints"]["nano"], json!({"columns":4,"rows":2}));
}

#[test]
fn studio_footprints_render_every_component_and_tier_at_anchor_density() {
    let output = std::env::var_os("TROFEO_FOOTPRINT_ARTIFACTS").map(std::path::PathBuf::from);
    if let Some(dir) = &output { std::fs::create_dir_all(dir).unwrap(); }
    let base = Bundle::zen();
    let metadata = descriptors(&base).unwrap();
    let data = BTreeMap::from([
        ("clock.time".into(), json!("22:08")), ("clock.date".into(), json!("12月05日 周六")),
        ("clock.parts".into(), json!([22,8,30])), ("clock.calendar".into(), json!([2026,12,5,1,31])),
        ("weather.locations".into(), trofeo_lcd::studio::weather::demo(&["上海".into()])),
        ("system.cpu.usage_percent".into(), json!(42)), ("system.cpu.cores".into(), json!([30,45,65,27])),
        ("system.memory.percent".into(), json!(54)), ("system.memory.used_gb".into(), json!(8.6)), ("system.memory.total_gb".into(), json!(16)),
        ("external.footprint.string".into(),json!("今日晴朗")),
        ("external.footprint.number".into(),json!(42)),
        ("external.footprint.boolean".into(),json!(true)),
        ("audio.spectrum".into(), json!([0.2,0.5,0.8,0.4,0.6,0.3,0.7,0.9])),
        ("media.title".into(), json!("原创示例歌曲")), ("media.artist".into(), json!("示例歌手")), ("media.album".into(), json!("示例专辑")),
        ("media.player".into(), json!("示例播放器")), ("media.state".into(), json!("playing")), ("media.position".into(), json!(45)), ("media.duration".into(), json!(240)),
        ("media.lyrics".into(), json!((0..20).map(|i|json!({"time":i*5,"text":format!("原创歌词第{i}行\nExample translation {i}")})).collect::<Vec<_>>())),
        ("media.lyrics_status".into(), json!("synced")),
        ("agents.snapshots".into(), json!([{"name":"Codex","state":"running","status":"执行中","detail":"正在完成组件校准","project":"trofeo-lcd","stats":"本轮 9 个任务","activity":"检查渲染","updated_at":1}])),
        ("usage.providers".into(), json!([{"source":"codex_native","provider":"codex","status":"ok","windows":[{"name":"5小时","duration_minutes":300,"used_percent":35,"remaining_percent":65},{"name":"7天","duration_minutes":10080,"used_percent":55,"remaining_percent":45}],"balances":[],"metrics":[],"updated_text":"刚刚"}])),
    ]);
    let mut renderer = Renderer::new().unwrap();
    let mut evidence = Vec::new();
    let mut failures = Vec::new();
    for (id, meta) in &metadata {
        for (variant, f) in &meta.footprints {
            let f=serde_json::to_value(f).unwrap();
            let variant=serde_json::to_value(variant).unwrap().as_str().unwrap().to_string();
            let mut b = base.clone();
            let mut scene = Scene::parse(&b.source).unwrap();
            scene.canvas.grid.mode = GridMode::Logical;
            scene.canvas.grid.enabled = true; scene.canvas.grid.fit = true;
            scene.canvas.grid.columns = 48; scene.canvas.grid.rows = 12; scene.canvas.grid.gap = 8;
            scene.components.truncate(1);
            let c = &mut scene.components[0]; c.component = id.clone(); c.props.clear();
            c.variant = Some(serde_json::from_value::<SizeVariant>(json!(variant)).unwrap());
            c.bindings = meta.inputs.keys().map(|k|(k.clone(),"@default".into())).collect();
            if id.starts_with("external.") {
                c.bindings.insert("value".into(),format!("external.footprint.{}",meta.inputs["value"].kind));
            }
            c.cell = Some(CellRect { col:0,row:0,columns:f["columns"].as_u64().unwrap() as u32,rows:f["rows"].as_u64().unwrap() as u32 });
            b.source = toml::to_string(&scene).unwrap();
            let vm = SceneVm::new(&b).unwrap();
            let nodes = vm.widgets[0].nodes(&data, 0., 0.).unwrap();
            let c = &vm.widgets[0].instance;
            let rendered = renderer.render(&vm, &b, &data, 0., 0.).unwrap();
            let mut issues = Vec::new();
            if !rendered.errors.is_empty() { issues.push(format!("errors: {:?}", rendered.errors)); }
            if nodes.is_empty() { issues.push("no content nodes".into()); }
            for n in nodes.iter().filter(|n|n["type"]=="text") {
                let x=n["x"].as_f64().unwrap(); let y=n["y"].as_f64().unwrap();
                let width=n["width"].as_f64().unwrap(); let size=n["font_size"].as_f64().unwrap();
                if x<0. || y<0. || x+width>c.width as f64+0.5 || y+size>c.height as f64+0.5 {
                    issues.push(format!("text outside {}x{}: {n}",c.width,c.height));
                }
                // Fixed small captions/credits are metadata, not body text. Calendar dates
                // and widget readings remain subject to the 14px body floor.
                let caption = match id.as_str() {
                    "clock.card" => n["text"]!="22:08",
                    "media.lyrics" => n["text"].as_str().unwrap().starts_with("Example translation"),
                    "pet.dsh" => true, // Optional state caption; the pet image is the content.
                    "agent.card" => size==12. || size==13.,
                    "media.now_playing" => size==12.,
                    "external.text"|"external.number"|"external.badge"|"external.progress" => variant=="mini" && n["y"]==8,
                    "calendar.month" => variant=="mini" && n["y"]==0,
                    _ => false,
                };
                if !caption && size<14. { issues.push(format!("body below 14px: {n}")); }
            }
            let texts = nodes.iter().filter(|n|n["type"]=="text").filter_map(|n|n["text"].as_str()).collect::<Vec<_>>().join("\n");
            if id=="clock.card" && !texts.contains("22:08") { issues.push("digital time missing".into()); }
            // Supervisor ruling 7: analog hands are time; analog needs no time text.
            if id=="weather.current" && variant!="nano" && !texts.contains("体感") { issues.push("tall weather feels-like missing".into()); }
            if id=="media.lyrics" && !texts.contains("原创歌词") { issues.push("lyric line missing".into()); }
            if let Some(dir) = &output {
                let crop=rendered.pixmap.clone_rect(tiny_skia::IntRect::from_xywh(c.x as i32,c.y as i32,c.width as u32,c.height as u32).unwrap()).unwrap();
                std::fs::write(dir.join(format!("{id}-{variant}.png")),png(&crop).unwrap()).unwrap();
            }
            for issue in &issues { failures.push(format!("{id}/{variant}: {issue}")); }
            evidence.push(json!({"component":id,"variant":variant,"footprint":f,"width":c.width,"height":c.height,"errors":rendered.errors,"issues":issues,"nodes":nodes}));
        }
    }
    assert_eq!(evidence.len(),63);
    if let Some(dir) = &output { std::fs::write(dir.join("calibration.json"),serde_json::to_vec_pretty(&evidence).unwrap()).unwrap(); }
    assert!(failures.is_empty(),"{}",failures.join("\n"));
}
