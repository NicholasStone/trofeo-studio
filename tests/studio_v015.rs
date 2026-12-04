#![cfg(feature = "studio")]
use serde_json::{json, Value};
use std::{collections::BTreeMap, fs, time::Instant};
use trofeo_lcd::studio::{
    lua::SceneVm,
    model::{GridMode, Scene, SizeVariant},
    pet::*,
    project::Bundle,
    render::{png, rotate_output, Renderer},
};

fn fixture() -> Bundle {
    let mut b = Bundle::zen();
    // This suite owns the old imported-pack/old-Lua contract.
    b.scripts.insert("pet.lua".into(), include_str!("../studio-templates/zen/legacy/pet-fit-v0171.lua").into());
    let m = Manifest {
        version: 1,
        id: "test".into(),
        width: 320,
        height: 180,
        source_repository: REPOSITORY.into(),
        authors: AUTHORS.into(),
        license: LICENSE.into(),
        license_url: "https://creativecommons.org/licenses/by-nc-sa/4.0/".into(),
        code_license: "MIT (code only)".into(),
        non_commercial: true,
        share_alike: true,
        changes: "synthetic test pixels, not upstream artwork".into(),
        groups: BTreeMap::new(),
        source_commit: None,
        clips: CLIPS
            .iter()
            .map(|(a, n)| {
                (
                    a.to_string(),
                    Clip {
                        name: n.to_string(),
                        frames: 4,
                        fps: if *a == "idle" { 2 } else { 6 },
                        source_duration_ms: 2000,
                        source_sha256: "0".repeat(64),
                        crop: None,
                    },
                )
            })
            .collect(),
    };
    for (action, _) in CLIPS {
        for i in 0..4 {
            let mut im = image::RgbaImage::new(320, 180);
            for x in 120..200 {
                for y in 30..150 {
                    im.put_pixel(
                        x,
                        y,
                        image::Rgba([40 + i as u8 * 40, 150, 230, if x < 130 { 128 } else { 255 }]),
                    );
                }
            }
            let mut bytes = std::io::Cursor::new(Vec::new());
            im.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
            b.assets.insert(m.frame(action, i), bytes.into_inner());
        }
    }
    b.assets.insert(
        "pets/test/manifest.json".into(),
        serde_json::to_vec(&m).unwrap(),
    );
    b.assets
        .insert("pets/test/NOTICE.txt".into(), NOTICE.as_bytes().to_vec());
    let mut s = Scene::parse(&b.source).unwrap();
    s.canvas.grid.mode = GridMode::Pixel;
    s.canvas.grid.enabled = false;
    let mut c = s.components[0].clone();
    c.id = "pet".into();
    c.component = "pet.dsh".into();
    c.props = BTreeMap::from([("pet".into(), json!("test")), ("provider".into(), json!("dsh"))]);
    c.bindings = BTreeMap::from([
        ("state".into(), "@default".into()),
        ("needs_attention".into(), "@default".into()),
    ]);
    c.x = 10.;
    c.y = 10.;
    c.width = 320.;
    c.height = 160.;
    c.variant = Some(SizeVariant::Normal);
    c.background = None;
    c.opacity = 1.;
    s.components = vec![c];
    b.source = toml::to_string_pretty(&s).unwrap();
    b
}
fn data(state: &str, attention: bool) -> BTreeMap<String, Value> {
    BTreeMap::from([
        ("agents.dsh.state".into(), json!(state)),
        ("agents.dsh.needs_attention".into(), json!(attention)),
    ])
}
fn asset(vm: &SceneVm, state: &str, attention: bool, t: f64) -> String {
    vm.widgets[0]
        .nodes(&data(state, attention), t, 0.1)
        .unwrap()[0]["asset"]
        .as_str()
        .unwrap()
        .into()
}

#[test]
fn manifest_boundary_and_project_roundtrip() {
    let b = fixture();
    assert_eq!(manifests(&b).unwrap().len(), 1);
    let zip = b.export().unwrap();
    let round = Bundle::import(&zip).unwrap();
    assert!(b.same_project(&round));
    for edit in ["license", "frames", "path", "notice", "dimensions"] {
        let mut bad = b.clone();
        let mut m: Manifest =
            serde_json::from_slice(&bad.assets["pets/test/manifest.json"]).unwrap();
        match edit {
            "license" => m.license = "MIT".into(),
            "frames" => m.clips.get_mut("idle").unwrap().frames = 145,
            "path" => m.id = "../bad".into(),
            "notice" => {
                bad.assets.remove("pets/test/NOTICE.txt");
            }
            _ => {
                bad.assets
                    .insert("pets/test/idle/000.png".into(), vec![0; 30]);
            }
        }
        bad.assets.insert(
            "pets/test/manifest.json".into(),
            serde_json::to_vec(&m).unwrap(),
        );
        assert!(SceneVm::new(&bad).is_err(), "{edit}");
    }
    let mut old = Bundle::zen();
    old.scripts.remove("pet.lua");
    let source = old.source.clone();
    old.scripts.insert(
        "pet.lua".into(),
        "return {api_version=1,id='custom.pet',name='keep',render=function() return {} end}".into(),
    );
    assert!(old.add_pet_component().unwrap());
    assert_eq!(old.source, source);
    assert!(old.scripts["pet.lua"].contains("custom.pet"));
    assert!(!old.add_pet_component().unwrap());
    let work = WorkDir::new().unwrap();
    b.write_directory(&work.0).unwrap();
    assert!(b.same_project(&Bundle::load(&work.0).unwrap()));
    assert!(convert(&work.0, "../x", 6).is_err());
    assert!(convert(&work.0, "x", 13).is_err());
    fs::write(work.0.join("待机呼吸休闲.webm"), "invalid webm").unwrap();
    assert!(convert(&work.0, "x", 6).is_err());
}

#[test]
fn mapping_once_attention_fallback_monotonic_and_freeze() {
    let b = fixture();
    let vm = SceneVm::new(&b).unwrap();
    for (state, action) in [
        ("idle", "idle"),
        ("thinking", "thinking"),
        ("running", "working"),
        ("reviewing", "result"),
        ("waiting_approval", "waiting"),
        ("waiting_input", "waiting"),
        ("completed", "success"),
        ("error", "error"),
        ("interrupted", "idle"),
        ("offline", "idle"),
        ("stale", "idle"),
        ("garbage", "idle"),
    ] {
        assert!(
            asset(&vm, state, false, 10.).contains(&format!("/{action}/000.png")),
            "{state}"
        );
    }
    assert!(asset(&vm, "running", true, 12.).contains("/waiting/"));
    assert!(asset(&vm, "offline", true, 12.).contains("/idle/000"));
    assert!(asset(&vm, "completed", false, 20.).contains("/success/000"));
    assert!(asset(&vm, "completed", false, 20.5).contains("/success/003"));
    assert!(asset(&vm, "completed", false, 21.).contains("/idle/"));
    assert!(!asset(&vm, "completed", false, 40.).contains("/success/"));
    assert!(!vm.animated());
    assert!(asset(&vm, "running", false, 50.).contains("/working/000"));
    assert!(vm.animated());
    assert!(asset(&vm, "running", false, 50.1).contains("/working/000"));
    assert!(asset(&vm, "running", false, 50.2).contains("/working/001"));
    // A stalled render jumps directly by monotonic age; no per-frame increment/catch-up.
    assert!(asset(&vm, "running", false, 70.5).contains("/working/003"));
    let mut frozen = data("running", false);
    frozen.insert("studio.animation_elapsed".into(), json!(71.));
    let before = vm.widgets[0].nodes(&frozen, 100., 0.1).unwrap();
    let after = vm.widgets[0].nodes(&frozen, 500., 0.1).unwrap();
    assert_eq!(before, after);
    assert!(asset(&vm, "error", false, 100.).contains("/error/000"));
    assert!(asset(&vm, "error", false, 101.).contains("/idle/"));
    let mut missing = b.clone();
    let mut m: Manifest =
        serde_json::from_slice(&missing.assets["pets/test/manifest.json"]).unwrap();
    m.clips.remove("success");
    missing.assets.insert(
        "pets/test/manifest.json".into(),
        serde_json::to_vec(&m).unwrap(),
    );
    let vm = SceneVm::new(&missing).unwrap();
    assert!(asset(&vm, "completed", false, 0.).contains("/idle/"));
    let mut no_pack = b.clone();
    no_pack.assets.clear();
    let vm = SceneVm::new(&no_pack).unwrap();
    assert!(vm.widgets[0]
        .nodes(&data("running", false), 0., 0.)
        .unwrap()[0]["text"]
        .as_str()
        .unwrap()
        .contains("导入"));
}

#[test]
fn multi_scene_provider_cache_alpha_and_rotation() {
    let mut b = fixture();
    let mut p = b.scene_project();
    let mut copy = p.scenes[0].clone();
    copy.id = "other".into();
    let mut s = Scene::parse(&copy.source).unwrap();
    s.components[0]
        .props
        .insert("provider".into(), json!("codex"));
    copy.source = toml::to_string_pretty(&s).unwrap();
    p.scenes.push(copy);
    b.scenes = Some(p);
    let vm = SceneVm::new(&b).unwrap();
    let other = SceneVm::new(&b.scene_bundle("other").unwrap()).unwrap();
    let mut d = data("running", false);
    d.insert("agents.codex.state".into(), json!("waiting_input"));
    d.insert("agents.codex.needs_attention".into(), json!(true));
    assert!(vm.widgets[0].nodes(&d, 0., 0.).unwrap()[0]["asset"]
        .as_str()
        .unwrap()
        .contains("working"));
    assert!(other.widgets[0].nodes(&d, 0., 0.).unwrap()[0]["asset"]
        .as_str()
        .unwrap()
        .contains("waiting"));
    let mut r = Renderer::new().unwrap();
    for (i, state) in [
        "running",
        "thinking",
        "reviewing",
        "completed",
        "error",
        "idle",
    ]
    .iter()
    .enumerate()
    {
        for frame in 0..4 {
            let out = r
                .render(
                    &vm,
                    &b,
                    &data(state, false),
                    i as f64 * 10. + frame as f64 / 6.,
                    0.1,
                )
                .unwrap();
            assert!(out.errors.is_empty(), "{:?}", out.errors);
            assert!(r.image_cache_bytes() <= 8 * 320 * 180 * 4);
        }
    }
    let out = r.render(&vm, &b, &data("idle", false), 100., 0.1).unwrap();
    let bg = out.pixmap.pixel(0, 0).unwrap();
    assert_eq!(out.pixmap.pixel(11, 11).unwrap(), bg);
    assert_ne!(out.pixmap.pixel(170, 80).unwrap(), bg);
    for rotation in [0, 90, 180, 270] {
        let rotated = rotate_output(&out.pixmap, rotation);
        assert_eq!(
            rotated.width(),
            if rotation % 180 == 0 { 1920 } else { 462 }
        );
    }
    let mut faded = b.clone();
    let mut s = Scene::parse(&b.source).unwrap();
    s.components[0].opacity = 0.;
    faded.source = toml::to_string_pretty(&s).unwrap();
    let faded_vm = SceneVm::new(&faded).unwrap();
    let out = r
        .render(&faded_vm, &faded, &data("idle", false), 0., 0.)
        .unwrap();
    assert_eq!(out.pixmap.pixel(170, 80).unwrap(), bg);
}

#[test]
#[ignore = "explicit isolated real seven-clip acceptance and release benchmark"]
fn real_pack_snapshots_and_release_benchmark() {
    let root = std::env::var("TROFEO_PET_FIXTURE").expect("isolated imported project directory");
    let imported = Bundle::load(std::path::Path::new(&root)).unwrap();
    let mut b = fixture();
    b.assets = imported.assets.clone();
    let m = manifests(&b).unwrap().into_values().next().unwrap();
    let mut scene = Scene::parse(&b.source).unwrap();
    scene.components[0].props.insert("pet".into(), json!(m.id));
    let out = std::path::Path::new("artifacts/v0.15");
    fs::create_dir_all(out.join("snapshots")).unwrap();
    let mut r = Renderer::new().unwrap();
    let mut snapshots = 0;
    for palette in ["macos-dark", "macos-light"] {
        for style in [
            trofeo_lcd::studio::theme::Style::Macos,
            trofeo_lcd::studio::theme::Style::Metro,
        ] {
            for variant in [
                SizeVariant::Nano,
                SizeVariant::Mini,
                SizeVariant::Normal,
                SizeVariant::Large,
            ] {
                let size = &trofeo_lcd::studio::model::default_sizes()[&variant];
                scene.theme = Some(trofeo_lcd::studio::theme::Selection {
                    palette: palette.into(),
                    style,
                });
                scene.components[0].width = size.width as f32;
                scene.components[0].height = size.height as f32;
                scene.components[0].variant = Some(variant);
                scene.components[0].opacity = 0.85;
                b.source = toml::to_string_pretty(&scene).unwrap();
                let vm = SceneVm::new(&b).unwrap();
                for (i, state) in [
                    "idle",
                    "thinking",
                    "running",
                    "reviewing",
                    "waiting_approval",
                    "completed",
                    "error",
                    "offline",
                    "unknown",
                ]
                .iter()
                .enumerate()
                {
                    r.render(&vm, &b, &data(state, false), i as f64 * 30., 0.1)
                        .unwrap();
                    let frame = r
                        .render(&vm, &b, &data(state, false), i as f64 * 30. + 1., 0.1)
                        .unwrap();
                    assert!(frame.errors.is_empty(), "{:?}", frame.errors);
                    fs::write(
                        out.join("snapshots")
                            .join(format!("{palette}-{style:?}-{variant:?}-{state}.png")),
                        png(&frame.pixmap).unwrap(),
                    )
                    .unwrap();
                    snapshots += 1;
                }
            }
        }
    }
    scene.theme = Some(trofeo_lcd::studio::theme::Selection {
        palette: "macos-dark".into(),
        style: trofeo_lcd::studio::theme::Style::Macos,
    });
    scene.components[0].width = 480.;
    scene.components[0].height = 320.;
    scene.components[0].variant = Some(SizeVariant::Large);
    scene.components[0].opacity = 1.;
    b.source = toml::to_string_pretty(&scene).unwrap();
    // Compare the same scene with only pet visibility toggled; include cold and warm frames.
    let mut results = BTreeMap::new();
    for visible in [false, true] {
        scene.components[0].visible = visible;
        b.source = toml::to_string_pretty(&scene).unwrap();
        let vm = SceneVm::new(&b).unwrap();
        let mut r = Renderer::new().unwrap();
        let mut encoder = trofeo_lcd::studio::jpeg::Encoder::default();
        encoder.configure(trofeo_lcd::studio::acceleration::Encoding::Software);
        let mut render = Vec::new();
        let mut jpeg = Vec::new();
        let mut total = Vec::new();
        let mut peak_cache = 0;
        for i in 0..60 {
            let start = Instant::now();
            let frame = r
                .render(&vm, &b, &data("running", false), i as f64 / 6., 1. / 6.)
                .unwrap();
            assert!(frame.errors.is_empty());
            let rendered = start.elapsed().as_secs_f64() * 1000.;
            encoder.encode(&frame.pixmap, 88).unwrap();
            let elapsed = start.elapsed().as_secs_f64() * 1000.;
            render.push(rendered);
            jpeg.push(elapsed - rendered);
            total.push(elapsed);
            peak_cache = peak_cache.max(r.image_cache_bytes());
        }
        let rss = std::process::Command::new("/bin/ps")
            .args(["-o", "rss=", "-p", &std::process::id().to_string()])
            .output()
            .unwrap();
        let rss_bytes = String::from_utf8(rss.stdout)
            .unwrap()
            .trim()
            .parse::<u64>()
            .unwrap()
            * 1024;
        let cold = total[0];
        let avg = total.iter().sum::<f64>() / 60.;
        total.sort_by(f64::total_cmp);
        let p95 = total[56];
        assert!(p95 < 83.33, "{p95}");
        results.insert(if visible{"pet_on"}else{"pet_off"},json!({"frames":60,"resident_bytes_after_60":rss_bytes,"render_mean_ms":render.iter().sum::<f64>()/60.,"jpeg_mean_ms":jpeg.iter().sum::<f64>()/60.,"total_mean_ms":avg,"p95_ms":p95,"cold_total_ms":cold,"peak_image_cache_bytes":peak_cache,"compressed_asset_bytes":b.assets.values().map(Vec::len).sum::<usize>()}));
    }
    let report = json!({"snapshots":snapshots,"clips":m.clips,"benchmark":results});
    fs::write(
        out.join("benchmark.json"),
        serde_json::to_vec_pretty(&report).unwrap(),
    )
    .unwrap();
    println!("{}", serde_json::to_string(&report["benchmark"]).unwrap());
}

#[tokio::test]
async fn isolated_engine_blackout_freezes_animation_clock_and_resume_has_no_backlog() {
    use std::time::Duration;
    use trofeo_lcd::studio::{
        runtime::Mode,
        server::{Options, Service},
    };
    let work = WorkDir::new().unwrap();
    let b = fixture();
    b.save_snapshot(&work.0.join("project.zip")).unwrap();
    let service = Service::start(Options {
        port: 0,
        data_dir: work.0.clone(),
        project: None,
        demo: true,
        allow_usb: false,
        mode: Some(Mode::Webserver),
        studio_available: false,
    })
    .await
    .unwrap();
    let engine = service.engine.clone();
    engine.state.lock().unwrap().preview_clients = 1;
    let (stop, done) = tokio::sync::oneshot::channel();
    let task = tokio::spawn(service.run(async {
        let _ = done.await;
    }));
    for _ in 0..100 {
        if engine.state.lock().unwrap().preview.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    engine.state.lock().unwrap().display.screen_off = true;
    tokio::time::sleep(Duration::from_millis(200)).await;
    let before = {
        let s = engine.state.lock().unwrap();
        (
            s.values["studio.animation_elapsed"].as_f64().unwrap(),
            s.preview.as_ref().unwrap().bytes.clone(),
        )
    };
    tokio::time::sleep(Duration::from_millis(650)).await;
    let during = {
        let s = engine.state.lock().unwrap();
        (
            s.values["studio.animation_elapsed"].as_f64().unwrap(),
            s.preview.as_ref().unwrap().bytes.clone(),
        )
    };
    engine.state.lock().unwrap().display.screen_off = false;
    tokio::time::sleep(Duration::from_millis(220)).await;
    let after = {
        let s = engine.state.lock().unwrap();
        (
            s.values["studio.animation_elapsed"].as_f64().unwrap(),
            s.output_requested,
            s.diagnostics.clone(),
        )
    };
    stop.send(()).unwrap();
    task.await.unwrap().unwrap();
    assert_eq!(before.0, during.0);
    assert_eq!(before.1, during.1);
    assert!(after.0 >= during.0 && after.0 - during.0 < 0.35);
    assert!(!after.1);
    assert!(after.2.is_empty(), "{:?}", after.2);
}

#[tokio::test]
async fn new_12fps_engine_blackout_freezes_animation_clock_and_resume_has_no_backlog() {
    use std::time::Duration;
    use trofeo_lcd::studio::{
        runtime::Mode,
        server::{Options, Service},
    };
    let work = WorkDir::new().unwrap();
    let mut b = fixture();
    b.scripts.insert("pet.lua".into(),include_str!("../studio-templates/zen/components/pet.lua").into());
    let mut scene = Scene::parse(&b.source).unwrap();
    scene.components[0].props.insert("pet".into(), json!("builtin:dsh"));
    b.source = toml::to_string(&scene).unwrap();
    b.save_snapshot(&work.0.join("project.zip")).unwrap();
    let service = Service::start(Options {
        port: 0,
        data_dir: work.0.clone(),
        project: None,
        demo: true,
        allow_usb: false,
        mode: Some(Mode::Webserver),
        studio_available: false,
    })
    .await
    .unwrap();
    let engine = service.engine.clone();
    engine.state.lock().unwrap().preview_clients = 1;
    let (stop, done) = tokio::sync::oneshot::channel();
    let task = tokio::spawn(service.run(async {
        let _ = done.await;
    }));
    for _ in 0..100 {
        if engine.state.lock().unwrap().preview.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    engine.state.lock().unwrap().display.screen_off = true;
    tokio::time::sleep(Duration::from_millis(200)).await;
    let before = {
        let s = engine.state.lock().unwrap();
        (
            s.values["studio.animation_elapsed"].as_f64().unwrap(),
            s.preview.as_ref().unwrap().bytes.clone(),
        )
    };
    tokio::time::sleep(Duration::from_millis(650)).await;
    let during = {
        let s = engine.state.lock().unwrap();
        (
            s.values["studio.animation_elapsed"].as_f64().unwrap(),
            s.preview.as_ref().unwrap().bytes.clone(),
        )
    };
    engine.state.lock().unwrap().display.screen_off = false;
    tokio::time::sleep(Duration::from_millis(220)).await;
    let after = {
        let s = engine.state.lock().unwrap();
        (
            s.values["studio.animation_elapsed"].as_f64().unwrap(),
            s.output_requested,
            s.diagnostics.clone(),
        )
    };
    stop.send(()).unwrap();
    task.await.unwrap().unwrap();
    assert_eq!(before.0, during.0);
    assert_eq!(before.1, during.1);
    assert!(after.0 >= during.0 && after.0 - during.0 < 0.35);
    assert!(!after.1);
    assert!(after.2.is_empty(), "{:?}", after.2);
}
