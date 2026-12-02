#![cfg(feature = "studio")]
use serde_json::{json, Value};
use std::{collections::BTreeMap, time::Instant};
use tiny_skia::Pixmap;
use trofeo_lcd::studio::{
    acceleration::{Encoding, Gpu, Health, Settings},
    gpu_glass::{Failure as GpuFailure, Glass},
    jpeg::{Encoder, Failure as JpegFailure},
    lua::SceneVm,
    model::{GridMode, Scene, SizeVariant},
    project::Bundle,
    render::{png, rotate_output, Renderer},
};

fn fixture() -> (Bundle, SceneVm, BTreeMap<String, Value>) {
    let mut b = Bundle::zen();
    b.scripts.insert("benchmark-backdrop.lua".into(), r##"return {api_version=1,id="test.backdrop",name="背景",render=function(c)
      local n={}
      for x=0,c.size.width-1,16 do
        local v=math.floor(60+50*math.sin(x/100+c.time.elapsed*2))
        n[#n+1]={type="rect",x=x,y=0,width=16,height=c.size.height,fill=string.format("#%02X%02X%02X",v,40,140-v)}
      end
      for j=0,63 do
        local h=80+60*math.sin(j*.8+c.time.elapsed*3)
        n[#n+1]={type="rect",x=j*30,y=c.size.height-h,width=18,height=h,fill="#27ABC7"}
      end
      return n end}"##.into());
    let mut s = Scene::parse(&b.source).unwrap();
    s.canvas.grid.mode = GridMode::Pixel;
    s.canvas.grid.enabled = false;
    let mut c = s.components[0].clone();
    c.cell = None;
    c.bindings.clear();
    c.props.clear();
    c.id = "backdrop".into();
    c.component = "test.backdrop".into();
    c.x = 0.;
    c.y = 0.;
    c.width = 1920.;
    c.height = 462.;
    c.background = Some("#181A22".into());
    s.components = vec![c.clone()];
    for (i, variant) in [
        SizeVariant::Nano,
        SizeVariant::Mini,
        SizeVariant::Normal,
        SizeVariant::Large,
    ]
    .into_iter()
    .enumerate()
    {
        c.id = format!("glass{i}");
        c.bindings = BTreeMap::from([
            ("time".into(), "clock.time".into()),
            ("date".into(), "clock.date".into()),
        ]);
        c.component = "clock.card".into();
        c.variant = Some(variant);
        c.x = 16. + i as f32 * 474.;
        c.y = 24.;
        c.width = 440.;
        c.height = 400.;
        c.frosted_glass = true;
        c.background = Some("#242630".into());
        c.corner_radii = Some([0., 12., 24., 8.]);
        s.components.push(c.clone());
    }
    b.source = toml::to_string(&s).unwrap();
    let vm = SceneVm::new(&b).unwrap();
    let data = BTreeMap::from([
        ("clock.time".into(), json!("12:34")),
        ("clock.date".into(), json!("12月02日 周三")),
    ]);
    (b, vm, data)
}

#[test]
fn preferences_validate_at_api_boundary_and_persist_independently() {
    let dir = std::env::temp_dir().join(format!("trofeo-v012-settings-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    assert_eq!(Settings::load(&dir), Settings::default());
    for encoding in [Encoding::Auto, Encoding::Hardware, Encoding::Software] {
        for gpu in [Gpu::Auto, Gpu::On, Gpu::Off] {
            let settings = Settings { encoding, gpu };
            settings.save(&dir).unwrap();
            assert_eq!(Settings::load(&dir), settings);
        }
    }
    assert!(serde_json::from_value::<Settings>(json!({"gpu":"unknown"})).is_err());
    assert!(serde_json::from_value::<Settings>(json!({"encoding":"unknown"})).is_err());
    assert!(serde_json::from_value::<Settings>(json!({"unexpected":true})).is_err());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn hardware_errors_fall_back_to_same_software_frame_without_stopping_output() {
    let mut pm = Pixmap::new(1920, 462).unwrap();
    pm.fill(tiny_skia::Color::from_rgba8(27, 60, 110, 255));
    let software = Encoder::new(Encoding::Software).encode(&pm, 85).unwrap();
    for mode in [Encoding::Auto, Encoding::Hardware] {
        let mut failures = vec![JpegFailure::Create, JpegFailure::Oversized];
        #[cfg(target_os = "macos")]
        failures.push(JpegFailure::Encode);
        for failure in failures {
            let mut encoder = Encoder::with_failure(mode, failure);
            for _ in 0..2 {
                assert_eq!(encoder.encode(&pm, 85).unwrap(), software);
                assert_eq!(encoder.status.state, Health::Degraded);
                assert_eq!(encoder.status.backend, "software");
                assert!(!encoder.status.message.is_empty());
            }
            encoder.configure(Encoding::Software);
            assert_eq!(encoder.encode(&pm, 85).unwrap(), software);
            assert_eq!(encoder.status.state, Health::Ok);
        }
    }
}

#[test]
fn gpu_failures_use_v011_cache_and_preserve_idle_and_settings_changes() {
    let (b, vm, data) = fixture();
    let mut cpu = Renderer::new().unwrap();
    let expected = cpu.render(&vm, &b, &data, 0., 1. / 12.).unwrap().pixmap;
    let mut failures = vec![GpuFailure::Unavailable, GpuFailure::Init];
    #[cfg(target_os = "macos")]
    failures.push(GpuFailure::Runtime);
    for failure in failures {
        let mut r = Renderer::new().unwrap();
        r.gpu = Glass::with_failure(Gpu::Auto, failure);
        let image = r.render(&vm, &b, &data, 0., 1. / 12.).unwrap();
        assert!(image.errors.is_empty());
        assert_eq!(image.pixmap.data(), expected.data());
        assert_eq!(r.gpu.status.state, Health::Degraded);
        let active = r.render(&vm, &b, &data, 1., 1. / 12.).unwrap().pixmap;
        let idle = r.render(&vm, &b, &data, 0., 0.5).unwrap().pixmap;
        assert_eq!(active.pixel(50, 50), idle.pixel(50, 50));
        r.configure_gpu(Gpu::Off);
        r.render(&vm, &b, &data, 0., 0.5).unwrap();
        assert_eq!(r.gpu.status.state, Health::Unavailable);
    }
}

#[test]
#[cfg(target_os = "macos")]
#[ignore = "Requires access to a Metal device; run separately from headless CI"]
fn full_resolution_gpu_preserves_alpha_corners_order_and_two_scene_idle_cache() {
    let (mut b, _, data) = fixture();
    let mut s = Scene::parse(&b.source).unwrap();
    s.components[1].opacity = 0.6;
    // Include the canvas edge and fractional geometry used by pixel projects.
    s.components[1].x = 0.;
    s.components[1].y = 0.;
    s.components[2].x = 1400.4;
    s.components[2].y = 200.4;
    s.components[2].height = 262.;
    b.source = toml::to_string(&s).unwrap();
    let vm = SceneVm::new(&b).unwrap();
    let mut r = Renderer::new().unwrap();
    r.configure_gpu(Gpu::On);
    let first = r.render(&vm, &b, &data, 0., 1. / 12.).unwrap();
    assert!(first.errors.is_empty());
    assert_eq!(r.gpu.status.state, Health::Ok, "{}", r.gpu.status.message);
    let active = r.render(&vm, &b, &data, 1., 1. / 12.).unwrap().pixmap;
    assert_ne!(first.pixmap.pixel(1500, 80), active.pixel(1500, 80));
    assert_eq!(
        r.render(&vm, &b, &data, 0., 0.5)
            .unwrap()
            .pixmap
            .pixel(1500, 80),
        active.pixel(1500, 80)
    );
    let mut draft = b.clone();
    s.name = "Draft".into();
    draft.source = toml::to_string(&s).unwrap();
    let draft_vm = SceneVm::new(&draft).unwrap();
    r.render(&draft_vm, &draft, &data, 0., 1. / 12.).unwrap();
    assert_eq!(
        r.render(&vm, &b, &data, 0., 0.5)
            .unwrap()
            .pixmap
            .pixel(1500, 80),
        active.pixel(1500, 80)
    );
    // A runtime error after successful frames must discard old GPU surfaces.
    r.gpu = Glass::with_failure(Gpu::On, GpuFailure::Runtime);
    let failed = r.render(&vm, &b, &data, 2., 1. / 12.).unwrap();
    let expected = Renderer::new()
        .unwrap()
        .render(&vm, &b, &data, 2., 1. / 12.)
        .unwrap();
    assert_eq!(failed.pixmap.data(), expected.pixmap.data());
    assert_eq!(r.gpu.status.state, Health::Degraded);
    r.configure_gpu(Gpu::Off);
    r.configure_gpu(Gpu::On);
    // Pixel mode allows clipped and fully off-canvas layers.
    s.components[2].x = -50.;
    s.components[2].y = -50.;
    s.components[3].x = 2000.;
    b.source = toml::to_string(&s).unwrap();
    let vm = SceneVm::new(&b).unwrap();
    assert!(r
        .render(&vm, &b, &data, 0., 1. / 12.)
        .unwrap()
        .errors
        .is_empty());
    assert_eq!(r.gpu.status.state, Health::Ok, "{}", r.gpu.status.message);
    // Transparent glass is identical to the ordinary transparent card path.
    for c in s.components.iter_mut().skip(1) {
        c.background = Some("#24263000".into());
    }
    b.source = toml::to_string(&s).unwrap();
    let vm = SceneVm::new(&b).unwrap();
    let transparent = r.render(&vm, &b, &data, 0., 1. / 12.).unwrap().pixmap;
    for c in s.components.iter_mut().skip(1) {
        c.frosted_glass = false;
    }
    b.source = toml::to_string(&s).unwrap();
    let vm = SceneVm::new(&b).unwrap();
    assert_eq!(
        transparent.data(),
        r.render(&vm, &b, &data, 0., 1. / 12.)
            .unwrap()
            .pixmap
            .data()
    );
}

#[test]
#[ignore = "macOS release 60-frame performance measurement; no USB"]
#[cfg(target_os = "macos")]
fn acceleration_frame_benchmark() {
    let out = std::path::PathBuf::from(
        std::env::var_os("TROFEO_V012_ARTIFACTS").unwrap_or_else(|| "artifacts/v0.12".into()),
    );
    std::fs::create_dir_all(&out).unwrap();
    let (b, vm, data) = fixture();
    let mut results = Vec::new();
    for (gpu, encoding, name) in [
        (Gpu::Off, Encoding::Software, "cpu-software"),
        (Gpu::On, Encoding::Software, "gpu-software"),
        (Gpu::On, Encoding::Hardware, "gpu-hardware"),
    ] {
        let mut r = Renderer::new().unwrap();
        r.configure_gpu(gpu);
        let mut encoder = Encoder::new(encoding);
        for (idle, dt) in [(false, 1. / 12.), (true, 0.5)] {
            let mut times = Vec::new();
            let mut renders = Vec::new();
            let mut encodes = Vec::new();
            for frame in 0..65 {
                let start = Instant::now();
                let image = r.render(&vm, &b, &data, frame as f64 * dt, dt).unwrap();
                assert!(image.errors.is_empty());
                let render = start.elapsed().as_secs_f64() * 1000.;
                let jpeg = encoder.encode(&image.pixmap, 85).unwrap();
                let total = start.elapsed().as_secs_f64() * 1000.;
                assert!(jpeg.len() <= 450_000);
                if gpu == Gpu::On {
                    assert_eq!(r.gpu.status.state, Health::Ok, "{}", r.gpu.status.message);
                }
                if encoding == Encoding::Hardware {
                    assert_eq!(
                        encoder.status.backend, "videotoolbox",
                        "{}",
                        encoder.status.message
                    );
                }
                if frame >= 5 {
                    times.push(total);
                    renders.push(render);
                    encodes.push(total - render);
                }
                if frame == 64 {
                    std::fs::write(
                        out.join(format!("{name}-idle{idle}.png")),
                        png(&image.pixmap).unwrap(),
                    )
                    .unwrap();
                    std::fs::write(out.join(format!("{name}-idle{idle}.jpg")), jpeg.as_slice())
                        .unwrap();
                }
            }
            times.sort_by(f64::total_cmp);
            assert!(
                times[56] < 1000. / if idle { 2. } else { 12. },
                "Frame rate budget exceeded: {name}"
            );
            let mean = |v: &Vec<f64>| v.iter().sum::<f64>() / v.len() as f64;
            results.push(json!({"path":name,"fps":if idle{2}else{12},"frames":60,"render_ms":mean(&renders),"encode_ms":mean(&encodes),"total_ms":mean(&times),"p95_ms":times[56],"max_ms":times[59],"target_ms":if idle{500.}else{15.},"target_met":mean(&times)<=if idle{500.}else{15.}}));
        }
    }
    std::fs::write(
        out.join("benchmark.json"),
        serde_json::to_vec_pretty(&results).unwrap(),
    )
    .unwrap();
    println!("{}", json!(results));
}

#[test]
#[ignore = "macOS VideoToolbox quality calibration and Metal snapshots; no USB"]
#[cfg(target_os = "macos")]
fn jpeg_quality_and_gpu_snapshots() {
    let out = std::path::PathBuf::from(
        std::env::var_os("TROFEO_V012_ARTIFACTS").unwrap_or_else(|| "artifacts/v0.12".into()),
    );
    std::fs::create_dir_all(&out).unwrap();
    let (b, vm, data) = fixture();
    let mut r = Renderer::new().unwrap();
    r.configure_gpu(Gpu::On);
    let pm = r.render(&vm, &b, &data, 1., 1. / 12.).unwrap().pixmap;
    std::fs::write(out.join("jpeg-reference.png"), png(&pm).unwrap()).unwrap();
    let mut quality = Vec::new();
    let mut quality_ok = true;
    for q in [20, 35, 55, 75, 85, 88, 89, 95] {
        let mut scores = Vec::new();
        for (encoding, name) in [
            (Encoding::Software, "software"),
            (Encoding::Hardware, "hardware"),
        ] {
            let mut e = Encoder::new(encoding);
            let jpg = e.encode(&pm, q).unwrap();
            let decoded = image::load_from_memory(&jpg).unwrap().to_rgb8();
            assert_eq!(decoded.dimensions(), (1920, 462));
            let mse = pm
                .data()
                .chunks_exact(4)
                .zip(decoded.pixels())
                .flat_map(|(a, b)| (0..3).map(move |i| (a[i] as f64 - b[i] as f64).powi(2)))
                .sum::<f64>()
                / (1920. * 462. * 3.);
            let psnr = 10. * (255_f64.powi(2) / mse).log10();
            scores.push(psnr);
            std::fs::write(out.join(format!("jpeg-{name}-q{q}.jpg")), jpg.as_slice()).unwrap();
            decoded
                .save(out.join(format!("jpeg-{name}-q{q}-decoded.png")))
                .unwrap();
            quality.push(json!({"requested_backend":name,"backend":e.status.backend,"quality":q,"psnr_db":psnr,"bytes":jpg.len()}));
        }
        quality_ok &= scores[1] >= scores[0] - 0.3;
    }
    std::fs::write(
        out.join("quality.json"),
        serde_json::to_vec_pretty(&quality).unwrap(),
    )
    .unwrap();
    println!("{}", json!(quality));
    assert!(quality_ok, "Hardware JPEG quality regressed: {quality:?}");
    // Four tiers at their own sizes, both palette appearances, same CPU text/Lua path.
    for (variant, w, h) in [
        (SizeVariant::Nano, 80., 40.),
        (SizeVariant::Mini, 160., 80.),
        (SizeVariant::Normal, 320., 160.),
        (SizeVariant::Large, 480., 320.),
    ] {
        for palette in ["macos-dark", "macos-light"] {
            let mut sample = b.clone();
            let mut s = Scene::parse(&b.source).unwrap();
            s.components.truncate(2);
            s.theme.as_mut().unwrap().palette = palette.into();
            let c = &mut s.components[1];
            c.variant = Some(variant);
            c.width = w;
            c.height = h;
            sample.source = toml::to_string(&s).unwrap();
            let vm = SceneVm::new(&sample).unwrap();
            let frame = r.render(&vm, &sample, &data, 1., 1. / 12.).unwrap();
            assert!(frame.errors.is_empty());
            std::fs::write(
                out.join(format!("glass-{variant:?}-{palette}.png")),
                png(&frame.pixmap).unwrap(),
            )
            .unwrap();
        }
    }
    // Real high-entropy input exercises the frame length boundary, then recovers.
    let mut noisy = pm.clone();
    let mut seed = 7_u32;
    for pixel in noisy.data_mut().chunks_exact_mut(4) {
        for channel in &mut pixel[..3] {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            *channel = (seed >> 24) as u8;
        }
        pixel[3] = 255;
    }
    let mut encoder = Encoder::new(Encoding::Hardware);
    let jpg = encoder.encode(&noisy, 89).unwrap();
    assert!(jpg.len() <= 450_000);
    assert_eq!(encoder.status.backend, "software");
    assert!(encoder.status.message.starts_with("JPEG_SIZE:"));
    encoder.encode(&pm, 85).unwrap();
    assert_eq!(encoder.status.backend, "videotoolbox");
    // Portrait output must initialize a second hardware session and decode correctly.
    let portrait = rotate_output(&pm, 90);
    let jpg = Encoder::new(Encoding::Hardware)
        .encode(&portrait, 85)
        .unwrap();
    assert_eq!(
        image::load_from_memory(&jpg)
            .unwrap()
            .to_rgb8()
            .dimensions(),
        (462, 1920)
    );
}
