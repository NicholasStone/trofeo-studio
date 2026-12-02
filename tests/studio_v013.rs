#![cfg(feature = "studio")]
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    sync::atomic::Ordering,
    time::{Duration, Instant},
};
use trofeo_lcd::studio::{
    acceleration::{Encoding, Gpu},
    engine::Engine,
    lua::SceneVm,
    model::Scene,
    project::Bundle,
    render::Renderer,
    scenes::*,
};

fn project() -> Project {
    let b = Bundle::zen();
    let mut p = b.scene_project();
    p.scenes.push(Entry {
        id: "work".into(),
        name: "工作".into(),
        source: b.source.clone(),
    });
    p.scenes.push(Entry {
        id: "done".into(),
        name: "完成".into(),
        source: b.source,
    });
    p
}
fn time_rule(id: &str, target: &str, priority: i32) -> Rule {
    Rule {
        id: id.into(),
        enabled: true,
        target: target.into(),
        priority,
        trigger: Trigger::Time {
            start_minute: 1380,
            end_minute: 480,
        },
        temporary_seconds: None,
    }
}
fn playback() -> Playback {
    Playback {
        current: "default".into(),
        source: "default".into(),
        ..Default::default()
    }
}
fn values(state: &str, stamp: u64) -> BTreeMap<String, Value> {
    BTreeMap::from([(
        "agents.snapshots".into(),
        json!([{"provider":"codex","state":state,"updated_at":stamp,"session_id":"session-a","client_running":state!="offline"}]),
    )])
}

#[test]
fn legacy_and_multiscene_roundtrip_limits_and_invalid_manifests() {
    let mut b = Bundle::zen();
    let old = b.source.clone();
    b.assets.insert("one.png".into(), vec![1, 2, 3]);
    let legacy = Bundle::import(&b.export().unwrap()).unwrap();
    assert_eq!(legacy.source, old);
    assert!(legacy.scenes.is_none());
    assert!(legacy.scene_project().rules.is_empty());
    b.scenes = Some(project());
    b.select_scene("work").unwrap();
    b.source.push_str("\n# pending work\n");
    let copy = b.scene_project().scenes[1].clone();
    let mut p = b.scene_project();
    p.scenes.push(Entry {
        id: "copy".into(),
        ..copy
    });
    p.scenes.reverse();
    b.scenes = Some(p);
    let exported = b.export().unwrap();
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&exported)).unwrap();
    assert_eq!(zip.len(), b.scripts.len()+3);
    assert!(zip.by_name("assets/one.png").is_ok());
    let recovered = Bundle::import(&exported).unwrap();
    assert!(b.same_project(&recovered));
    let dir = std::env::temp_dir().join(format!("trofeo-v013-model-{}", rand::random::<u64>()));
    b.write_directory(&dir).unwrap();
    assert!(b.same_project(&Bundle::load(&dir).unwrap()));
    let stamp = Bundle::stamp(&dir).unwrap();
    fs::write(dir.join("scenes.json"), "{}").unwrap();
    assert_ne!(stamp, Bundle::stamp(&dir).unwrap());
    assert!(Bundle::load(&dir).is_err());
    fs::remove_dir_all(dir).unwrap();
    let mut p = project();
    p.scenes[1].id = "default".into();
    assert!(p.validate().is_err());
    let mut p = project();
    p.preview = "missing".into();
    assert!(p.validate().is_err());
    let mut p = project();
    p.scenes.clear();
    assert!(p.validate().is_err());
    let mut p = project();
    p.scenes[0].id = "../unsafe".into();
    assert!(p.validate().is_err());
    let mut value = serde_json::to_value(project()).unwrap();
    value["unexpected"] = json!(true);
    assert!(serde_json::from_value::<Project>(value).is_err());
    b.assets.insert("../escape".into(), vec![]);
    assert!(b.export().is_err());
    b.assets.remove("../escape");
    b.assets
        .insert("huge".into(), vec![0; 12 * 1024 * 1024 + 1]);
    assert!(b.validate_size().is_err());
    b.assets.remove("huge");
    for i in 0..4 {
        b.assets
            .insert(format!("bulk-{i}"), vec![0; 11 * 1024 * 1024]);
    }
    assert!(b.validate_size().is_err());
}
#[test]
fn time_priority_dwell_manual_hold_and_no_repeated_switch() {
    let mut p = project();
    p.rules = vec![time_rule("low", "work", 1), time_rule("high", "done", 2)];
    let mut s = playback();
    s.tick(&p, &BTreeMap::new(), 1430, 10_000);
    assert_eq!(s.current, "done");
    let stamp = s.switched_at_ms;
    s.tick(&p, &BTreeMap::new(), 2, 11_000);
    assert_eq!(s.switched_at_ms, stamp);
    p.rules[1].enabled = false;
    s.tick(&p, &BTreeMap::new(), 2, 12_000);
    assert_eq!(s.current, "done");
    s.tick(&p, &BTreeMap::new(), 2, 16_000);
    assert_eq!(s.current, "work");
    s.tick(&p, &BTreeMap::new(), 500, 22_000);
    assert_eq!(s.current, "default");
    s.manual("done".into(), true, 23_000);
    s.tick(&p, &BTreeMap::new(), 1430, 30_000);
    assert_eq!(s.current, "done");
    assert_eq!(s.reasons["low"], "手动保持");
    s.manual_hold = false;
    s.switched_at_ms = 0;
    s.tick(&p, &BTreeMap::new(), 1430, 31_000);
    assert_eq!(s.current, "work");
    p.rules[1].enabled = true;
    p.rules[1].priority = 1;
    s.current = "default".into();
    s.switched_at_ms = 0;
    s.tick(&p, &BTreeMap::new(), 1, 40_000);
    assert_eq!(s.current, "work");
    p.rules.swap(0, 1);
    s.tick(&p, &BTreeMap::new(), 1, 46_000);
    assert_eq!(s.current, "done");
}
#[test]
fn completion_latch_requires_event_and_dwell_keeps_pending_event() {
    let mut p = project();
    let event = Rule {
        id: "event".into(),
        enabled: true,
        target: "work".into(),
        priority: 20,
        trigger: Trigger::Agent {
            provider: Provider::Codex,
            state: AgentState::Completed,
        },
        temporary_seconds: None,
    };
    p.rules = vec![time_rule("time", "work", 1), event];
    let mut s = playback();
    s.tick(&p, &BTreeMap::new(), 1400, 10_000);
    assert_eq!(s.current, "work");
    s.tick(&p, &BTreeMap::new(), 500, 20_000);
    assert_eq!(s.current, "default");
    s.switched_at_ms = 21_000;
    let d = values("completed", 21_000);
    s.tick(&p, &d, 500, 22_000);
    assert_eq!(s.current, "default");
    s.tick(&p, &d, 500, 27_000);
    assert_eq!(s.current, "work");
    assert!(s.completion_latched);
    s.tick(&p, &d, 500, 40_000);
    assert_eq!(s.current, "work");
    s.manual("default".into(), false, 41_000);
    assert!(!s.completion_latched);
}

#[test]
fn media_and_all_agent_states_unknown_stale_do_not_match() {
    let mut p = project();
    p.rules = vec![Rule {
        id: "media".into(),
        enabled: true,
        target: "work".into(),
        priority: 0,
        trigger: Trigger::Media {
            state: MediaState::Playing,
        },
        temporary_seconds: None,
    }];
    for (target, text) in [
        (MediaState::Playing, "playing"),
        (MediaState::Paused, "paused"),
        (MediaState::Stopped, "stopped"),
    ] {
        p.rules[0].trigger = Trigger::Media { state: target };
        let mut s = playback();
        let mut d = BTreeMap::from([
            ("media.state".into(), json!(text)),
            ("media.automation_status".into(), json!("ok")),
        ]);
        s.tick(&p, &d, 0, 20_000);
        assert_eq!(s.current, "work");
        for unknown in ["unknown", "unavailable", "stale"] {
            s = playback();
            d.insert("media.automation_status".into(), json!(unknown));
            s.tick(&p, &d, 0, 30_000);
            assert_eq!(s.current, "default");
        }
    }
    for (state, text) in [
        (AgentState::Busy, "running"),
        (AgentState::Busy, "thinking"),
        (AgentState::WaitingApproval, "waiting_approval"),
        (AgentState::WaitingInput, "waiting_input"),
        (AgentState::Completed, "completed"),
        (AgentState::Error, "error"),
        (AgentState::Offline, "offline"),
    ] {
        p.rules[0].trigger = Trigger::Agent {
            provider: Provider::Codex,
            state,
        };
        let mut s = playback();
        s.tick(&p, &values(text, 20_000), 0, 21_000);
        assert_eq!(s.current, "work", "{text}");
        let mut s = playback();
        s.tick(&p, &values("unknown", 20_000), 0, 21_000);
        assert_eq!(s.current, "default");
        if state != AgentState::Offline {
            let mut s = playback();
            s.tick(&p, &values(text, 20_000), 0, 150_000);
            assert_eq!(s.current, "default");
        }
        let mut s = playback();
        s.tick(&p, &BTreeMap::new(), 0, 21_000);
        assert_eq!(s.current, "default");
    }
}
#[test]
fn completion_once_ttl_return_restart_and_hold() {
    let mut p = project();
    p.rules = vec![Rule {
        id: "event".into(),
        enabled: true,
        target: "done".into(),
        priority: 5,
        trigger: Trigger::Agent {
            provider: Provider::Codex,
            state: AgentState::Completed,
        },
        temporary_seconds: Some(5),
    }];
    let mut s = playback();
    s.current = "work".into();
    let d = values("completed", 10_000);
    s.tick(&p, &d, 0, 11_000);
    assert_eq!(s.current, "done");
    assert_eq!(s.expires_at_ms, Some(16_000));
    s.tick(&p, &d, 0, 15_999);
    assert_eq!(s.expires_at_ms, Some(16_000));
    let dir = std::env::temp_dir().join(format!("trofeo-v013-state-{}", rand::random::<u64>()));
    fs::create_dir_all(&dir).unwrap();
    s.save(&dir).unwrap();
    s = Playback::load(&dir, &p);
    s.tick(&p, &d, 0, 16_000);
    assert_eq!(s.current, "work");
    s.tick(&p, &d, 0, 30_000);
    assert_eq!(s.current, "work");
    s.manual("work".into(), true, 30_000);
    let d = values("completed", 31_000);
    s.tick(&p, &d, 0, 32_000);
    s.manual_hold = false;
    s.tick(&p, &d, 0, 40_000);
    assert_eq!(s.current, "work");
    let d = values("completed", 41_000);
    s.tick(&p, &d, 0, 42_000);
    assert_eq!(s.current, "done");
    p.scenes.retain(|e| e.id != "done");
    s.save(&dir).unwrap();
    assert_eq!(Playback::load(&dir, &p).current, "default");
    fs::write(dir.join("playback.json"), "broken").unwrap();
    assert_eq!(Playback::load(&dir, &p).current, "default");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn engine_preview_apply_manual_restart_blackout_and_deleted_scene() {
    let dir = std::env::temp_dir().join(format!("trofeo-v013-engine-{}", rand::random::<u64>()));
    fs::create_dir_all(&dir).unwrap();
    let mut b = Bundle::zen();
    let mut p = project();
    p.default = "work".into();
    p.preview = "work".into();
    let mut rotated = Scene::parse(&p.scenes[2].source).unwrap();
    rotated.canvas.rotation = 180;
    p.scenes[2].source = toml::to_string(&rotated).unwrap();
    b.scenes = Some(p);
    b.save_snapshot(&dir.join("applied.zip")).unwrap();
    let (e, w) = Engine::start(b.clone(), dir.clone(), true).unwrap();
    let wait = |test: &dyn Fn() -> bool| {
        let start = Instant::now();
        while !test() {
            assert!(
                start.elapsed() < Duration::from_secs(15),
                "engine timeout: {}",
                e.view()
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    wait(&|| e.view()["valid_revision"] == 1 && e.state.lock().unwrap().live.is_some());
    assert_eq!(e.view()["playback"]["current"], "work");
    let mut draft = b.clone();
    draft.select_scene("done").unwrap();
    draft.source.push_str("\n# un-applied edit\n");
    let rev = e.replace(1, draft).unwrap();
    wait(&|| e.view()["valid_revision"] == rev);
    assert_eq!(e.view()["playback"]["current"], "work");
    e.save().unwrap();
    assert_eq!(e.view()["playback"]["current"], "work");
    assert!(e.switch_scene(Some("missing".into()), true).is_err());
    e.switch_scene(Some("done".into()), true).unwrap();
    wait(&|| {
        e.state
            .lock()
            .unwrap()
            .live
            .as_ref()
            .is_some_and(|f| f.rotation == 180)
    });
    assert_eq!(e.view()["applied_revision"], 1);
    assert_eq!(e.view()["revision"], rev);
    assert!(!e.view()["output"]["requested"].as_bool().unwrap());
    // No physical output is requested: set only the in-memory blackout policy.
    {
        let mut s = e.state.lock().unwrap();
        s.display.screen_off = true;
    }
    std::thread::sleep(Duration::from_millis(600));
    let seq = e.view()["frame_seq"].clone();
    e.switch_scene(Some("work".into()), true).unwrap();
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(e.view()["frame_seq"], Value::Null);
    assert_eq!(e.view()["playback"]["current"], "work");
    let _ = seq;
    {
        e.state.lock().unwrap().display.screen_off = false;
    }
    wait(&|| e.state.lock().unwrap().live.is_some());
    e.set_presentation(false);
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(e.view()["playback"]["current"], "work");
    e.set_presentation(true);
    e.stop.store(true, Ordering::Relaxed);
    w.join();
    let (e, w) = Engine::start(b.clone(), dir.clone(), true).unwrap();
    let start = Instant::now();
    while e.view()["applied_revision"].is_null() {
        assert!(start.elapsed() < Duration::from_secs(15));
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(e.view()["playback"]["current"], "work");
    assert_eq!(e.view()["playback"]["manual_hold"], true);
    e.stop.store(true, Ordering::Relaxed);
    w.join();
    fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "release benchmark; explicitly run with --ignored --nocapture"]
fn direct_switch_and_rules_release_budget() {
    let dir = std::env::temp_dir().join(format!("trofeo-v013-bench-{}", rand::random::<u64>()));
    fs::create_dir_all(&dir).unwrap();
    let mut b = Bundle::zen();
    let mut p = project();
    p.rules = vec![time_rule("time", "work", 1)];
    b.scenes = Some(p.clone());
    let mut renderer = Renderer::new().unwrap();
    renderer.configure_gpu(Gpu::Off);
    let mut encoder = trofeo_lcd::studio::jpeg::Encoder::default();
    encoder.configure(Encoding::Software);
    let mut collector = trofeo_lcd::studio::data::Collector::new(
        std::sync::Arc::new(std::sync::Mutex::new(
            trofeo_lcd::studio::media_players::Players::load(&dir),
        )),
        std::sync::Arc::new(std::sync::Mutex::new(
            trofeo_lcd::studio::location::Settings::load(&dir),
        )),
    );
    collector.set_agent_dir(dir.clone());
    let data = collector.collect(true);
    let mut playback = playback();
    let mut results = Vec::new();
    for switching in [false, true] {
        let mut frames = Vec::new();
        let mut switch_ms = Vec::new();
        let mut bundle = b.scene_bundle("default").unwrap();
        let mut vm = SceneVm::new(&bundle).unwrap();
        for i in 0..65 {
            let began = Instant::now();
            playback.tick(&p, &data, 1400, 100_000 + i * 6000);
            if switching {
                bundle = b
                    .scene_bundle(if i % 2 == 0 { "work" } else { "default" })
                    .unwrap();
                vm = SceneVm::new(&bundle).unwrap();
            }
            let switched = began.elapsed().as_secs_f64() * 1000.;
            let image = renderer
                .render(&vm, &bundle, &data, i as f64 / 12., 1. / 12.)
                .unwrap();
            assert!(image.errors.is_empty(), "{:?}", image.errors);
            encoder.encode(&image.pixmap, 88).unwrap();
            if i >= 5 {
                frames.push(began.elapsed().as_secs_f64() * 1000.);
                switch_ms.push(switched);
            }
        }
        frames.sort_by(f64::total_cmp);
        let avg = frames.iter().sum::<f64>() / frames.len() as f64;
        let p95 = frames[56];
        assert!(p95 < 83.33, "frame p95 {p95}");
        results.push(json!({"switch_each_frame":switching,"frames":60,"mean_ms":avg,"p95_ms":p95,"selection_vm_rules_mean_ms":switch_ms.iter().sum::<f64>()/60.}));
    }
    let out = std::path::Path::new("artifacts/v0.13");
    fs::create_dir_all(out).unwrap();
    fs::write(
        out.join("benchmark.json"),
        serde_json::to_vec_pretty(&results).unwrap(),
    )
    .unwrap();
    println!("{}", serde_json::to_string_pretty(&results).unwrap());
    fs::remove_dir_all(dir).unwrap();
}
