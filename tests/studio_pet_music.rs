#![cfg(feature = "studio")]

use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use trofeo_lcd::studio::{
    lua::{descriptors, SceneVm},
    migrate,
    model::{GridMode, Scene},
    pet,
    project::Bundle,
    render::Renderer,
};

const CURRENT: &str = include_str!("../studio-templates/zen/components/pet.lua");
const BEFORE: &str = include_str!("../studio-templates/zen/legacy/pet-native-v0181.lua");

// 固定 RNG，仅运行真实 VM/渲染器，不启动采集器、服务或硬件。
fn fixture(source: &str) -> Bundle {
    let mut b = Bundle::zen();
    b.scripts.insert(
        "pet.lua".into(),
        source.replace(
            " render=function(c)",
            " init=function(s) s.rng=17 end,\n render=function(c)",
        ),
    );
    let d = descriptors(&b).unwrap().remove("pet.dsh").unwrap();
    let mut s = Scene::parse(&b.source).unwrap();
    s.theme = None;
    s.canvas.grid.mode = GridMode::Pixel;
    s.canvas.grid.enabled = false;
    let mut c = s.components[0].clone();
    c.id = "pet".into();
    c.component = d.id;
    c.cell = None;
    c.x = 0.;
    c.y = 0.;
    c.width = 320.;
    c.height = 160.;
    c.background = None;
    c.show_border = false;
    c.props.clear();
    c.bindings = d
        .inputs
        .keys()
        .map(|key| (key.clone(), "@default".into()))
        .collect();
    s.components = vec![c];
    b.source = toml::to_string(&s).unwrap();
    b
}

fn nodes(vm: &SceneVm, data: &BTreeMap<String, Value>, t: f64) -> Vec<Value> {
    vm.widgets[0].nodes(data, t, 0.).unwrap()
}

fn action(n: &[Value]) -> &str {
    n[0]["asset"].as_str().unwrap().rsplit('/').nth(1).unwrap()
}

fn frame(n: &[Value]) -> u32 {
    n[0]["asset"].as_str().unwrap().rsplit('/').next().unwrap()[..3]
        .parse()
        .unwrap()
}

#[test]
fn playing_weights_five_complete_segments_without_repeats_and_with_real_pixels() {
    let b = fixture(CURRENT);
    let before = b.export().unwrap();
    let vm = SceneVm::new(&b).unwrap();
    let repeat = SceneVm::new(&b).unwrap();
    assert!(vm.uses_media());
    assert_eq!(vm.widgets[0].instance.props["follow_music"], true);
    assert_eq!(
        vm.metadata["pet.dsh"].inputs["media_state"]
            .default_binding
            .as_deref(),
        Some("media.state")
    );
    let d = BTreeMap::from([("media.state".into(), json!("playing"))]);
    let mut renderer = Renderer::new().unwrap();
    let mut sequence = Vec::new();
    let mut t = 0.;
    for i in 0..40 {
        let first = nodes(&vm, &d, t);
        let a = action(&first).to_string();
        assert!(matches!(
            a.as_str(),
            "idle" | "idle_hum" | "idle_sway" | "idle_flute" | "idle_violin"
        ));
        if i < 4 {
            assert_eq!(a, ["idle", "idle_violin", "idle_sway", "idle"][i]);
        }
        if let Some(previous) = sequence.last() {
            assert_ne!(&a, previous);
        }
        assert_eq!(frame(&first), 0);
        assert_eq!(first, nodes(&repeat, &d, t));
        let clip = &pet::builtin_manifest().clips[&a];
        for f in 0..clip.frames {
            let n = nodes(&vm, &d, t + f as f64 / 12.);
            assert_eq!(action(&n), a);
            assert_eq!(frame(&n), f);
            assert!(vm.animated());
        }
        let out = renderer.render(&vm, &b, &d, t + 5., 0.).unwrap();
        assert!(out.errors.is_empty());
        let bg = out.pixmap.pixel(0, 0).unwrap();
        assert!((10..130).any(|y| (30..290).any(|x| out.pixmap.pixel(x, y).unwrap() != bg)));
        let end = t + clip.frames as f64 / 12.;
        for held_at in [end, end + 4.999] {
            let held = nodes(&vm, &d, held_at);
            assert_eq!(action(&held), a);
            assert_eq!(frame(&held), clip.frames - 1);
            assert!(!vm.animated());
        }
        sequence.push(a);
        t = end + 5.;
    }
    let old = SceneVm::new(&fixture(BEFORE)).unwrap();
    let mut old_t = 0.;
    let mut old_hums = 0;
    let mut old_pool = BTreeSet::new();
    for _ in 0..40 {
        let n = nodes(&old, &d, old_t);
        old_hums += usize::from(action(&n) == "idle_hum");
        old_pool.insert(action(&n).to_string());
        old_t += pet::builtin_manifest().clips[action(&n)].frames as f64 / 12. + 5.;
    }
    assert_eq!(
        old_pool,
        pet::builtin_manifest().groups["idle"]
            .iter()
            .cloned()
            .collect()
    );
    for (a, count) in [
        ("idle", 6),
        ("idle_hum", 11),
        ("idle_sway", 12),
        ("idle_flute", 6),
        ("idle_violin", 5),
    ] {
        assert_eq!(sequence.iter().filter(|item| *item == a).count(), count);
    }
    assert!(old_hums < sequence.iter().filter(|a| *a == "idle_hum").count());
    assert_eq!(b.export().unwrap(), before);
}

#[test]
fn no_media_paused_stopped_empty_and_disabled_match_original_frame_by_frame() {
    for mode in [
        "missing", "paused", "stopped", "empty", "null", "disabled", "unbound",
    ] {
        let mut b = fixture(CURRENT);
        let old = fixture(BEFORE);
        let mut scene = Scene::parse(&b.source).unwrap();
        if mode == "disabled" {
            scene.components[0]
                .props
                .insert("follow_music".into(), json!(false));
        }
        if mode == "unbound" {
            scene.components[0].bindings.remove("media_state");
        }
        b.source = toml::to_string(&scene).unwrap();
        let vm = SceneVm::new(&b).unwrap();
        let old_vm = SceneVm::new(&old).unwrap();
        let mut renderer = Renderer::new().unwrap();
        let mut old_renderer = Renderer::new().unwrap();
        for i in 0..=960 {
            let t = i as f64 / 12.;
            let mut d = BTreeMap::new();
            if mode != "missing" {
                d.insert(
                    "media.state".into(),
                    match mode {
                        "null" => Value::Null,
                        "empty" => json!(""),
                        "disabled" => json!(["playing", "paused", "stopped"][i % 3]),
                        "unbound" => json!("playing"),
                        other => json!(other),
                    },
                );
            }
            assert_eq!(nodes(&vm, &d, t), nodes(&old_vm, &d, t), "{mode} {t}");
            assert_eq!(vm.animated(), old_vm.animated(), "{mode} {t}");
            if i % 240 == 0 {
                let a = renderer.render(&vm, &b, &d, t, 0.).unwrap();
                let z = old_renderer.render(&old_vm, &old, &d, t, 0.).unwrap();
                assert!(a.errors.is_empty() && z.errors.is_empty());
                assert_eq!(a.pixmap.data(), z.pixmap.data(), "{mode} {t}");
            }
        }
    }
}

#[test]
fn music_transitions_reset_the_pool_immediately_and_restore_every_idle_action() {
    let b = fixture(CURRENT);
    let vm = SceneVm::new(&b).unwrap();
    let mut d = BTreeMap::new();
    nodes(&vm, &d, 0.);
    assert_eq!(frame(&nodes(&vm, &d, 3.)), 36);
    d.insert("media.state".into(), json!("playing"));
    assert_eq!(frame(&nodes(&vm, &d, 3.1)), 0);
    assert_eq!(frame(&nodes(&vm, &d, 3.6)), 6);
    assert_eq!(action(&nodes(&vm, &d, 18.1)), "idle_violin");
    // 切歌仍为 playing，不能重置完整片段。
    d.insert("media.title".into(), json!("另一首测试歌曲"));
    assert_eq!(frame(&nodes(&vm, &d, 18.6)), 6);
    let mut t = 19.;
    for stopped in [Some("paused"), Some("stopped"), Some(""), None] {
        if let Some(state) = stopped {
            d.insert("media.state".into(), json!(state));
        } else {
            d.remove("media.state");
        }
        let reset = nodes(&vm, &d, t);
        assert_eq!(action(&reset), "idle");
        assert_eq!(frame(&reset), 0);
        let mut seen = BTreeSet::new();
        for _ in 0..40 {
            let n = nodes(&vm, &d, t);
            assert_eq!(frame(&n), 0);
            seen.insert(action(&n).to_string());
            t += pet::builtin_manifest().clips[action(&n)].frames as f64 / 12. + 5.;
        }
        assert_eq!(
            seen,
            pet::builtin_manifest().groups["idle"]
                .iter()
                .cloned()
                .collect()
        );
        d.insert("media.state".into(), json!("playing"));
        assert_eq!(frame(&nodes(&vm, &d, t)), 0);
        assert!(matches!(
            action(&nodes(&vm, &d, t + 15.)),
            "idle_hum" | "idle_sway" | "idle_flute" | "idle_violin"
        ));
        t += 16.;
    }
}

#[test]
fn agent_groups_and_terminal_playback_ignore_music_changes_without_replaying_terminal() {
    let b = fixture(CURRENT);
    let old = fixture(BEFORE);
    for (state, group) in [
        ("thinking", "thinking"),
        ("running", "working"),
        ("working", "working"),
        ("tool", "working"),
        ("tool_result", "result"),
        ("result", "result"),
        ("reviewing", "result"),
        ("waiting_approval", "waiting"),
        ("waiting_input", "waiting"),
        ("completed", "success"),
        ("error", "error"),
    ] {
        let vm = SceneVm::new(&b).unwrap();
        let old_vm = SceneVm::new(&old).unwrap();
        let mut d = BTreeMap::from([("agents.any.state".into(), json!(state))]);
        let first = nodes(&vm, &d, 0.);
        assert!(pet::builtin_manifest().groups[group]
            .iter()
            .any(|a| a == action(&first)));
        let clip = &pet::builtin_manifest().clips[action(&first)];
        for f in 0..clip.frames {
            let t = f as f64 / 12.;
            d.insert(
                "media.state".into(),
                json!(["playing", "paused", "stopped"][f as usize % 3]),
            );
            assert_eq!(nodes(&vm, &d, t), nodes(&old_vm, &d, t), "{state} {t}");
        }
        let end = clip.frames as f64 / 12.;
        if matches!(group, "success" | "error") {
            // 终态结束的首个 tick 迟到时，进入音乐池仍保留原回待机边界。
            let late = SceneVm::new(&b).unwrap();
            let late_old = SceneVm::new(&old).unwrap();
            d.insert("media.state".into(), json!("playing"));
            nodes(&late, &d, 0.);
            nodes(&late_old, &d, 0.);
            let late_nodes = nodes(&late, &d, end + 0.5);
            assert_eq!(late_nodes, nodes(&late_old, &d, end + 0.5));
            assert_eq!(frame(&late_nodes), 6);
            d.insert("media.state".into(), json!("playing"));
            assert_eq!(action(&nodes(&vm, &d, end)), "idle");
            assert_eq!(action(&nodes(&vm, &d, end + 15.)), "idle_violin");
            for (i, media) in ["paused", "playing", "stopped", "playing"]
                .iter()
                .enumerate()
            {
                d.insert("media.state".into(), json!(media));
                let n = nodes(&vm, &d, end + 16. + i as f64);
                assert_eq!(action(&n), "idle");
                assert_eq!(frame(&n), 0);
                assert_eq!(n[1]["text"], "休闲");
            }
        }
    }
    let vm = SceneVm::new(&b).unwrap();
    let mut d = BTreeMap::from([("media.state".into(), json!("playing"))]);
    nodes(&vm, &d, 0.);
    assert_eq!(action(&nodes(&vm, &d, 15.)), "idle_violin");
    d.insert("agents.any.state".into(), json!("running"));
    assert_eq!(action(&nodes(&vm, &d, 15.1)), "working");
    d.insert("agents.any.needs_attention".into(), json!(true));
    assert_eq!(action(&nodes(&vm, &d, 15.2)), "waiting");
}

#[test]
fn media_default_binding_is_independent_of_provider_and_manual_binding_is_respected() {
    for provider in ["any", "dsh", "codex", "kimi", "claude", "cursor"] {
        for binding in ["@default", "media.state", "manual.music"] {
            let mut b = fixture(CURRENT);
            let mut s = Scene::parse(&b.source).unwrap();
            s.components[0]
                .props
                .insert("provider".into(), json!(provider));
            s.components[0]
                .bindings
                .insert("media_state".into(), binding.into());
            b.source = toml::to_string(&s).unwrap();
            let vm = SceneVm::new(&b).unwrap();
            let source = if binding == "@default" {
                "media.state"
            } else {
                binding
            };
            let mut d = BTreeMap::from([
                (source.into(), json!("playing")),
                (format!("agents.{provider}.media_state"), json!("paused")),
            ]);
            nodes(&vm, &d, 0.);
            assert_eq!(
                action(&nodes(&vm, &d, 15.)),
                "idle_violin",
                "{provider} {binding}"
            );
            d.insert(format!("agents.{provider}.state"), json!("running"));
            assert_eq!(action(&nodes(&vm, &d, 15.1)), "working");
        }
    }
    let mut b = fixture(CURRENT);
    let mut s = Scene::parse(&b.source).unwrap();
    s.components[0]
        .props
        .insert("react_to_agents".into(), json!(false));
    b.source = toml::to_string(&s).unwrap();
    let vm = SceneVm::new(&b).unwrap();
    let d = BTreeMap::from([
        ("media.state".into(), json!("playing")),
        ("agents.any.state".into(), json!("error")),
    ]);
    nodes(&vm, &d, 0.);
    assert_eq!(action(&nodes(&vm, &d, 15.)), "idle_violin");
}

#[test]
fn exclusive_control_preserves_idle_and_its_own_actions_when_music_changes() {
    let vm = SceneVm::new(&fixture(CURRENT)).unwrap();
    let old_vm = SceneVm::new(&fixture(BEFORE)).unwrap();
    for (i, (state, status)) in [
        ("idle", "ok"),
        ("idle", "stale"),
        ("idle", "unavailable"),
        ("running", "ok"),
        ("completed", "ok"),
        ("idle", "unavailable"),
    ]
    .iter()
    .enumerate()
    {
        for f in 0..360 {
            let t = (i * 360 + f) as f64 / 12.;
            let d = BTreeMap::from([
                (
                    "studio.pet_control".into(),
                    json!({"enabled":true,"state":state,"needs_attention":false,"status":status}),
                ),
                ("agents.any.state".into(), json!("error")),
                (
                    "media.state".into(),
                    json!(["playing", "paused", "stopped"][f % 3]),
                ),
            ]);
            let n = nodes(&vm, &d, t);
            assert_eq!(n, nodes(&old_vm, &d, t));
            assert_eq!(vm.animated(), old_vm.animated());
            if *state == "idle" {
                assert_eq!(action(&n), "idle");
            }
        }
    }
}

#[test]
fn legacy_v1_and_grouped_packs_without_humming_keep_their_original_timing_and_pool() {
    for grouped in [false, true] {
        let mut b = fixture(CURRENT);
        let mut m = pet::legacy_builtin_manifest().clone();
        m.id = "test".into();
        m.clips
            .retain(|key, _| ["idle", "thinking", "working", "result"].contains(&key.as_str()));
        m.groups = if grouped {
            BTreeMap::from([("idle".into(), vec!["idle".into(), "thinking".into()])])
        } else {
            BTreeMap::new()
        };
        for (a, clip) in &mut m.clips {
            clip.frames = 2;
            if grouped && a == "thinking" {
                clip.fps = 2;
            }
            for f in 0..2 {
                b.assets.insert(
                    format!("pets/test/{a}/{f:03}.png"),
                    pet::builtin_asset(&format!("pets/@builtin/dsh-v0171/{a}/{f:03}.png"))
                        .unwrap()
                        .to_vec(),
                );
            }
        }
        b.assets.insert(
            "pets/test/manifest.json".into(),
            serde_json::to_vec(&m).unwrap(),
        );
        b.assets.insert(
            "pets/test/NOTICE.txt".into(),
            pet::NOTICE.as_bytes().to_vec(),
        );
        let mut s = Scene::parse(&b.source).unwrap();
        s.components[0].props.insert("pet".into(), json!("test"));
        b.source = toml::to_string(&s).unwrap();
        let mut old = b.clone();
        old.scripts = fixture(BEFORE).scripts;
        s.components[0].bindings.remove("media_state");
        old.source = toml::to_string(&s).unwrap();
        let original = b.export().unwrap();
        let vm = SceneVm::new(&b).unwrap();
        let old_vm = SceneVm::new(&old).unwrap();
        let mut renderer = Renderer::new().unwrap();
        let mut old_renderer = Renderer::new().unwrap();
        let mut seen = BTreeSet::new();
        for f in 0..=1440 {
            let t = f as f64 / 12.;
            let d = BTreeMap::from([(
                "media.state".into(),
                json!(["playing", "paused", "stopped"][f % 3]),
            )]);
            let n = nodes(&vm, &d, t);
            seen.insert(action(&n).to_string());
            assert_eq!(n, nodes(&old_vm, &d, t));
            assert_eq!(vm.animated(), old_vm.animated());
            if f % 240 == 0 {
                let a = renderer.render(&vm, &b, &d, t, 0.).unwrap();
                let z = old_renderer.render(&old_vm, &old, &d, t, 0.).unwrap();
                assert!(a.errors.is_empty() && z.errors.is_empty());
                assert_eq!(a.pixmap.data(), z.pixmap.data());
            }
        }
        let expected = if grouped {
            vec!["idle", "thinking"]
        } else {
            vec!["idle", "thinking", "working", "result"]
        };
        assert_eq!(seen, expected.into_iter().map(String::from).collect());
        assert_eq!(b.export().unwrap(), original);
    }
}

#[test]
fn music_playback_hold_and_blackout_resume_use_only_the_frozen_animation_clock() {
    let b = fixture(CURRENT);
    let vm = SceneVm::new(&b).unwrap();
    let mut d = BTreeMap::from([
        ("media.state".into(), json!("playing")),
        ("studio.animation_elapsed".into(), json!(0.)),
    ]);
    let start = nodes(&vm, &d, 0.);
    assert_eq!(start, nodes(&vm, &d, 1_000_000.));
    d.insert("studio.animation_elapsed".into(), json!(15.));
    let hum = nodes(&vm, &d, 1_000_001.);
    assert_eq!(action(&hum), "idle_violin");
    assert_eq!(frame(&hum), 0);
    d.insert("studio.animation_elapsed".into(), json!(15.5));
    let playing = nodes(&vm, &d, 1_000_002.);
    assert_eq!(frame(&playing), 6);
    assert_eq!(playing, nodes(&vm, &d, 2_000_000.));
    d.insert("studio.animation_elapsed".into(), json!(25.));
    let held = nodes(&vm, &d, 2_000_001.);
    assert_eq!(frame(&held), 119);
    assert!(!vm.animated());
    assert_eq!(held, nodes(&vm, &d, 3_000_000.));
    d.insert("studio.animation_elapsed".into(), json!(30.));
    let resumed = nodes(&vm, &d, 3_000_001.);
    assert_eq!(action(&resumed), "idle_sway");
    assert_eq!(frame(&resumed), 0);
    assert!(vm.animated());
    // 迟到 tick 只选一次，不积压补播。
    d.insert("studio.animation_elapsed".into(), json!(1_000_000.25));
    let late = nodes(&vm, &d, 3_000_002.);
    assert_eq!(action(&late), "idle");
    assert_eq!(late, nodes(&vm, &d, 4_000_000.));
}

#[test]
fn exact_migration_targets_and_old_project_scripts_are_unchanged() {
    let fit = include_str!("../studio-templates/zen/legacy/pet-fit-v0171.lua");
    for source in [
        include_str!("../studio-templates/zen/legacy/pet-v015.lua"),
        include_str!("../studio-templates/zen/legacy/pet-standalone-v015.lua"),
        include_str!("../studio-templates/zen/legacy/pet-motion-pack-v015.lua"),
        include_str!("../studio-templates/zen/legacy/pet-unified-v0161.lua"),
        fit,
        BEFORE,
    ] {
        let expected = if source == BEFORE { BEFORE } else { fit };
        assert_eq!(pet::component_source(source), expected);
        let mut b = fixture(BEFORE);
        b.scripts.insert("pet.lua".into(), source.into());
        let original = b.export().unwrap();
        assert!(!migrate::upgrade(&mut b).unwrap());
        let vm = SceneVm::new(&b).unwrap();
        assert!(!vm.metadata["pet.dsh"]
            .properties
            .contains_key("follow_music"));
        assert!(!vm.metadata["pet.dsh"].inputs.contains_key("media_state"));
        assert_eq!(b.export().unwrap(), original);
        let custom = format!("{source}\n-- 保留用户定制\n");
        assert_eq!(pet::component_source(&custom), custom);
    }
}

#[test]
fn music_weights_apply_to_each_eligible_pool_and_never_repeat_the_previous_clip() {
    let vm = SceneVm::new(&fixture(CURRENT)).unwrap();
    let d = BTreeMap::from([("media.state".into(), json!("playing"))]);
    let weights = BTreeMap::from([
        ("idle", 2),
        ("idle_hum", 5),
        ("idle_sway", 5),
        ("idle_flute", 1),
        ("idle_violin", 1),
    ]);
    let mut transitions = BTreeMap::new();
    let mut previous = String::new();
    let mut t = 0.;
    for _ in 0..20_000 {
        let n = nodes(&vm, &d, t);
        let current = action(&n);
        assert!(weights.contains_key(current));
        if !previous.is_empty() {
            assert_ne!(current, previous);
            *transitions
                .entry((previous.clone(), current.to_string()))
                .or_insert(0_u32) += 1;
        }
        previous = current.to_string();
        t += pet::builtin_manifest().clips[current].frames as f64 / 12. + 5.;
    }
    // 排除上一整段后的条件概率应符合权重，固定种子下容许 3% 采样偏差。
    for (from, from_weight) in &weights {
        let total: u32 = transitions
            .iter()
            .filter(|((a, _), _)| a == from)
            .map(|(_, n)| n)
            .sum();
        assert!(total > 1000);
        for (to, weight) in &weights {
            if from == to {
                continue;
            }
            let actual = transitions[&(from.to_string(), to.to_string())] as f64 / total as f64;
            let expected = *weight as f64 / (14 - from_weight) as f64;
            assert!(
                (actual - expected).abs() < 0.03,
                "{from} -> {to}: {actual} / {expected}"
            );
        }
    }
}

#[test]
fn copied_0182_applied_template_keeps_two_clip_music_pool_without_bundle_migration() {
    let source = include_str!("../studio-templates/zen/legacy/pet-native-v0182.lua");
    assert_eq!(source.len(), 8200);
    assert_eq!(pet::component_source(source), source);
    let mut b = fixture(source);
    let original = b.export().unwrap();
    assert!(!migrate::upgrade(&mut b).unwrap());
    let vm = SceneVm::new(&b).unwrap();
    let d = BTreeMap::from([("media.state".into(), json!("playing"))]);
    let mut t = 0.;
    for i in 0..40 {
        let n = nodes(&vm, &d, t);
        assert_eq!(action(&n), if i % 2 == 0 { "idle" } else { "idle_hum" });
        assert_eq!(frame(&n), 0);
        t += pet::builtin_manifest().clips[action(&n)].frames as f64 / 12. + 5.;
    }
    let old = SceneVm::new(&b).unwrap();
    let new = SceneVm::new(&fixture(CURRENT)).unwrap();
    for f in 0..960 {
        let t = f as f64 / 12.;
        let data = BTreeMap::from([("media.state".into(), json!("paused"))]);
        assert_eq!(nodes(&new, &data, t), nodes(&old, &data, t));
    }
    assert_eq!(b.export().unwrap(), original);
}
