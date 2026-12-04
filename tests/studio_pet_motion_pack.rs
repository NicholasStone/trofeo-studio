#![cfg(feature = "studio")]
use serde_json::{json, Value};
use std::{collections::{BTreeMap, BTreeSet}, fs};
use trofeo_lcd::studio::{lua::SceneVm, model::{CellRect, GridMode, Scene, SizeVariant}, pet, project::Bundle, render::{png, rotate_output, Renderer}};

// No collectors, user homes, services or hardware: actual SceneVm + Renderer only.
fn fixture(force: Option<&str>) -> Bundle {
    let mut b = Bundle::zen();
    let source = b.scripts.get_mut("pet.lua").unwrap();
    *source = source.replace(" render=function(c)", " init=function(s) s.rng=17 end,\n render=function(c)");
    if let Some(action) = force {
        *source = source.replace("local pool_key=group or \"idle\"", &format!("pool={{\"{action}\"}}\n  local pool_key=group or \"idle\""));
    }
    let mut s = Scene::parse(&b.source).unwrap();
    s.theme = None; s.canvas.background = "#00000000".into();
    s.canvas.grid.mode = GridMode::Pixel; s.canvas.grid.enabled = false;
    let mut c = s.components[0].clone();
    c.id = "pet".into(); c.component = "pet.dsh".into(); c.cell = None;
    c.x = 0.; c.y = 0.; c.width = 320.; c.height = 308.;
    c.background = None; c.show_border = false;
    c.props = BTreeMap::from([("show_status".into(), json!(false))]);
    c.bindings = BTreeMap::from([("state".into(), "@default".into()), ("needs_attention".into(), "@default".into())]);
    s.components = vec![c]; b.source = toml::to_string_pretty(&s).unwrap(); b
}
// Pre-0.18 timing regressions execute the copied Lua and immutable old frames.
fn legacy_fixture(force: Option<&str>) -> Bundle {
    let mut b=fixture(None);
    let mut source=include_str!("../studio-templates/zen/legacy/pet-fit-v0171.lua")
        .replace(" render=function(c)", " init=function(s) s.rng=17 end,\n render=function(c)");
    if let Some(action)=force { source=source.replace("local pool_key=group or \"idle\"", &format!("pool={{\"{action}\"}}\n  local pool_key=group or \"idle\"")); }
    b.scripts.insert("pet.lua".into(),source);b
}
fn data(state: &str) -> BTreeMap<String, Value> {
    BTreeMap::from([("agents.any.state".into(), json!(state)), ("agents.any.needs_attention".into(), json!(false))])
}
fn node(vm: &SceneVm, d: &BTreeMap<String, Value>, t: f64) -> Value { vm.widgets[0].nodes(d, t, 0.).unwrap()[0].clone() }
fn action(n: &Value) -> &str { n["asset"].as_str().unwrap().rsplit('/').nth(1).unwrap() }
fn frame(n: &Value) -> u32 { n["asset"].as_str().unwrap().rsplit('/').next().unwrap()[..3].parse().unwrap() }

#[test]
fn idle_interval_default_bounds_and_zero_based_last_frame_assets() {
    let b = legacy_fixture(None);
    let descriptors = trofeo_lcd::studio::lua::descriptors(&b).unwrap();
    let prop = &descriptors["pet.dsh"].properties["idle_interval"];
    assert_eq!(prop.default, 5);
    let vm = SceneVm::new(&b).unwrap();
    assert_eq!(vm.widgets[0].instance.props["idle_interval"], 5);
    let first = node(&vm, &BTreeMap::new(), 0.);
    for (t, expected) in [(9.499,18), (9.5,19), (9.999,19), (10.,19), (12.5,19), (14.999,19)] {
        let n = node(&vm, &BTreeMap::new(), t);
        assert_eq!(action(&n), "idle"); assert_eq!(frame(&n), expected);
        assert_eq!(n["crop"], first["crop"]);
        assert!(pet::builtin_asset(n["asset"].as_str().unwrap()).is_some());
    }
    let next = node(&vm, &BTreeMap::new(), 15.);
    assert_ne!(action(&next), "idle"); assert_eq!(frame(&next), 0);
    assert!(pet::builtin_asset(next["asset"].as_str().unwrap()).is_some());
    assert_eq!(next["crop"], json!(pet::legacy_builtin_manifest().clips[action(&next)].crop));
    for (value, valid) in [(0.,true), (0.25,true), (60.,true), (-0.1,false), (60.1,false)] {
        let mut b = b.clone(); let mut s = Scene::parse(&b.source).unwrap();
        s.components[0].props.insert("idle_interval".into(), json!(value));
        b.source = toml::to_string_pretty(&s).unwrap();
        assert_eq!(SceneVm::new(&b).is_ok(), valid, "{value}");
    }
}

#[test]
fn zero_interval_matches_previous_shipped_nodes_pixels_and_late_timing() {
    let mut b = legacy_fixture(None); let mut s = Scene::parse(&b.source).unwrap();
    s.components[0].props.insert("idle_interval".into(), json!(0));
    b.source = toml::to_string_pretty(&s).unwrap();
    let vm = SceneVm::new(&b).unwrap();
    let mut old = b.clone(); s.components[0].props.remove("idle_interval");
    old.source = toml::to_string_pretty(&s).unwrap();
    // The deterministic init is a customization, so the exact old source is
    // executed here instead of being upgraded by component_source.
    old.scripts.insert("pet.lua".into(), include_str!("../studio-templates/zen/legacy/pet-motion-pack-v015.lua")
        .replace(" render=function(c)", " init=function(s) s.rng=17 end,\n render=function(c)"));
    let old_vm = SceneVm::new(&old).unwrap();
    let mut render = Renderer::new().unwrap(); let mut old_render = Renderer::new().unwrap();
    for (state, times) in [("idle", vec![0.,0.5,9.999,10.,10.5,20.,1_000_003.25]),
        ("running", vec![1_000_004.,1_000_004.5,1_000_014.,1_000_027.25]),
        ("completed", vec![1_000_030.,1_000_040.,1_000_100.])] {
        for t in times {
            let d = data(state);
            assert_eq!(node(&vm,&d,t), node(&old_vm,&d,t), "{state} {t}");
            let a = render.render(&vm,&b,&d,t,0.).unwrap();
            let z = old_render.render(&old_vm,&old,&d,t,0.).unwrap();
            assert!(a.errors.is_empty() && z.errors.is_empty());
            assert_eq!(a.pixmap.data(),z.pixmap.data(), "{state} {t}");
        }
    }
}

#[test]
fn late_idle_tick_skips_whole_playback_and_hold_cycles_without_catchup() {
    let b = legacy_fixture(None); let vm = SceneVm::new(&b).unwrap(); let reference = SceneVm::new(&b).unwrap();
    let d = BTreeMap::new(); node(&vm,&d,0.); node(&reference,&d,0.);
    let second = node(&reference,&d,15.);
    // One million skipped cycles still consumes only one random selection.
    let late = node(&vm,&d,15_000_017.5);
    assert_eq!(action(&late),action(&second)); assert_eq!(frame(&late),5);
    for t in [15_000_025.,15_000_027.5,15_000_029.999] {
        let n = node(&vm,&d,t); assert_eq!(action(&n),action(&second)); assert_eq!(frame(&n),19);
        assert_eq!(n,node(&vm,&d,t));
    }
    let next = node(&vm,&d,15_000_030.);
    assert_ne!(action(&next),action(&second)); assert_eq!(frame(&next),0);
    assert_eq!(next,node(&reference,&d,30.));
    // A first late tick landing inside the hold must also stay at frames-1.
    let vm = SceneVm::new(&b).unwrap(); node(&vm,&d,0.);
    assert_eq!(frame(&node(&vm,&d,15_000_027.5)),19);
    assert_eq!(frame(&node(&vm,&d,15_000_030.)),0);
}

#[test]
fn idle_interval_changes_and_instances_keep_independent_timelines() {
    let b = legacy_fixture(None); let mut vm = SceneVm::new(&b).unwrap(); let d = BTreeMap::new();
    node(&vm,&d,0.); assert_eq!(frame(&node(&vm,&d,12.)),19);
    vm.widgets[0].instance.props.insert("idle_interval".into(),json!(60));
    assert_eq!(action(&node(&vm,&d,15.)),"idle");
    assert_eq!(frame(&node(&vm,&d,69.999)),19);
    let next = node(&vm,&d,70.); assert_ne!(action(&next),"idle"); assert_eq!(frame(&next),0);
    assert_eq!(frame(&node(&vm,&d,80.)),19);
    vm.widgets[0].instance.props.insert("idle_interval".into(),json!(0));
    let immediate = node(&vm,&d,80.); assert_ne!(action(&immediate),action(&next)); assert_eq!(frame(&immediate),0);
    vm.widgets[0].instance.props.insert("idle_interval".into(),json!(5));
    assert_eq!(action(&node(&vm,&d,90.)),action(&immediate));
    assert_ne!(action(&node(&vm,&d,95.)),action(&immediate));
    let mut multi = b.clone(); let mut s = Scene::parse(&b.source).unwrap();
    let mut other = s.components[0].clone(); other.id="other".into(); other.x=400.;
    other.props.insert("idle_interval".into(),json!(0)); s.components.push(other);
    multi.source=toml::to_string_pretty(&s).unwrap(); let vm=SceneVm::new(&multi).unwrap();
    for w in &vm.widgets { w.nodes(&d,0.,0.).unwrap(); }
    assert_eq!(action(&node(&vm,&d,10.)),"idle");
    assert_ne!(action(&vm.widgets[1].nodes(&d,10.,0.).unwrap()[0]),"idle");
    assert_eq!(frame(&node(&vm,&d,12.)),19);
    assert_eq!(frame(&vm.widgets[1].nodes(&d,12.,0.).unwrap()[0]),4);
}

#[test]
fn legacy_no_groups_mixed_rest_pool_holds_each_complete_segment() {
    let mut b=legacy_fixture(None); let mut m=pet::legacy_builtin_manifest().clone();
    m.groups.clear(); m.clips.retain(|a,_| ["idle","thinking","working","result"].contains(&a.as_str()));
    for (a,clip) in &m.clips { for f in 0..clip.frames {
        b.assets.insert(m.frame(a,f),pet::builtin_asset(&format!("pets/@builtin/dsh-v0171/{a}/{f:03}.png")).unwrap().to_vec());
    }}
    b.assets.insert("pets/dsh/manifest.json".into(),serde_json::to_vec(&m).unwrap());
    b.assets.insert("pets/dsh/NOTICE.txt".into(),pet::NOTICE.as_bytes().to_vec());
    let original=b.export().unwrap(); let vm=SceneVm::new(&b).unwrap();
    let mut t=0.; let mut previous=String::new(); let mut seen=BTreeSet::new();
    for _ in 0..40 {
        let n=node(&vm,&BTreeMap::new(),t); let a=action(&n).to_string();
        assert_ne!(a,previous); assert_eq!(frame(&n),0); let clip=&m.clips[&a];
        let end=t+clip.frames as f64/2.;
        for hold in [end-0.001,end,end+2.5,end+4.999] {
            let n=node(&vm,&BTreeMap::new(),hold); assert_eq!(action(&n),a); assert_eq!(frame(&n),clip.frames-1);
        }
        seen.insert(a.clone()); previous=a; t=end+5.;
    }
    assert_eq!(seen,m.clips.keys().cloned().collect()); assert_eq!(original,b.export().unwrap());
}

#[test]
fn idle_hold_freezes_and_resumes_at_the_same_animation_age() {
    let b=fixture(None); let vm=SceneVm::new(&b).unwrap(); let mut d=BTreeMap::new();
    let m=pet::builtin_manifest(); let idle=&m.clips["idle"];
    let duration=idle.frames as f64/idle.fps as f64;
    let interval=vm.widgets[0].instance.props["idle_interval"].as_f64().unwrap();
    let boundary=duration+interval;
    d.insert("studio.animation_elapsed".into(),json!(0.)); node(&vm,&d,100.);
    // Test the last playback frame and the hold separately: the same image can
    // still belong to an active clip; only the actual hold stops render demand.
    for age in [(idle.frames-1) as f64/idle.fps as f64,duration,duration+interval/2.,boundary-0.001] {
        d.insert("studio.animation_elapsed".into(),json!(age));
        let before=node(&vm,&d,100.+age); assert_eq!(frame(&before),idle.frames-1);
        assert_eq!(vm.animated(),age<duration);
        assert_eq!(before,node(&vm,&d,100_000.+age));
        assert_eq!(vm.animated(),age<duration);
    }
    d.insert("studio.animation_elapsed".into(),json!(boundary));
    let next=node(&vm,&d,100_000.+boundary); assert_ne!(action(&next),"idle"); assert_eq!(frame(&next),0); assert!(vm.animated());
    let elapsed=0.5;
    d.insert("studio.animation_elapsed".into(),json!(boundary+elapsed));
    let resumed=node(&vm,&d,100_000.+boundary+elapsed); assert_eq!(action(&resumed),action(&next));
    assert_eq!(frame(&resumed),(elapsed*m.clips[action(&next)].fps as f64).floor() as u32); assert!(vm.animated());
}

#[test]
fn agent_and_exclusive_transitions_preempt_holds_and_never_delay_active_or_terminal_clips() {
    let mut b=legacy_fixture(None); let mut s=Scene::parse(&b.source).unwrap();
    s.components[0].props.insert("idle_interval".into(),json!(60)); b.source=toml::to_string_pretty(&s).unwrap();
    let vm=SceneVm::new(&b).unwrap(); node(&vm,&data("idle"),0.);
    assert_eq!(frame(&node(&vm,&data("idle"),12.)),19);
    for (i,(state,group)) in [("thinking","thinking"),("running","working"),("reviewing","result"),("waiting_input","waiting")].iter().enumerate() {
        let t=100.+i as f64*50.; let d=data(state); let first=node(&vm,&d,t);
        assert_eq!(action(&first),*group); assert_eq!(frame(&first),0);
        let clip=&pet::legacy_builtin_manifest().clips[*group]; let end=t+clip.frames as f64/clip.fps as f64;
        let next=node(&vm,&d,end); assert_ne!(action(&next),*group); assert_eq!(frame(&next),0);
    }
    for (i,(state,group)) in [("completed","success"),("error","error")].iter().enumerate() {
        let t=400.+i as f64*200.; let d=data(state); let first=node(&vm,&d,t);
        let clip=&pet::legacy_builtin_manifest().clips[action(&first)]; assert!(pet::legacy_builtin_manifest().groups[*group].contains(&action(&first).to_string()));
        let end=t+clip.frames as f64/clip.fps as f64;
        assert_eq!(action(&node(&vm,&d,end)),"idle");
        assert_eq!(frame(&node(&vm,&d,end+12.)),19); assert!(!vm.animated());
    }
    let mut exclusive=data("running");
    exclusive.insert("studio.pet_control".into(),json!({"enabled":true,"state":"idle","needs_attention":false,"status":"stale"}));
    assert_eq!(frame(&node(&vm,&exclusive,900.)),0);
    for (t,f) in [(909.999,19),(910.,19),(969.999,19),(970.,0)] {
        let n=node(&vm,&exclusive,t); assert_eq!(action(&n),"idle"); assert_eq!(frame(&n),f); assert!(!vm.animated());
    }
    exclusive.insert("studio.pet_control".into(),json!({"enabled":true,"state":"thinking","needs_attention":false,"status":"fresh"}));
    let thinking=node(&vm,&exclusive,971.);
    assert!(pet::legacy_builtin_manifest().groups["thinking"].contains(&action(&thinking).to_string())); assert_eq!(frame(&thinking),0);
    let working=node(&vm,&data("running"),972.);
    assert!(pet::legacy_builtin_manifest().groups["working"].contains(&action(&working).to_string())); assert_eq!(frame(&working),0);
    let mut independent=SceneVm::new(&b).unwrap(); node(&independent,&data("running"),0.);
    independent.widgets[0].instance.props.insert("react_to_agents".into(),json!(false));
    assert_eq!(action(&node(&independent,&data("running"),1.)),"idle");
    assert_eq!(frame(&node(&independent,&data("error"),13.)),19); assert!(!independent.animated());
}

#[test]
fn v1_optional_groups_crops_roundtrip_and_invalid_boundaries() {
    let mut b = fixture(None);
    let mut m = pet::legacy_builtin_manifest().clone();
    m.clips.retain(|key, _| ["idle", "idle_cat"].contains(&key.as_str()));
    m.groups.retain(|key, _| key == "idle");
    m.groups.insert("idle".into(), vec!["idle".into(), "idle_cat".into()]);
    for (a, c) in &mut m.clips {
        c.frames = 1;
        b.assets.insert(format!("pets/dsh/{a}/000.png"), pet::builtin_asset(&format!("pets/@builtin/dsh-v0171/{a}/000.png")).unwrap().to_vec());
    }
    b.assets.insert("pets/dsh/NOTICE.txt".into(), pet::NOTICE.as_bytes().to_vec());
    b.assets.insert("pets/dsh/manifest.json".into(), serde_json::to_vec(&m).unwrap());
    assert_eq!(pet::manifests(&b).unwrap()["dsh"].groups["idle"].len(), 2);
    let zip = b.export().unwrap(); assert!(b.same_project(&Bundle::import(&zip).unwrap()));
    for kind in ["missing", "duplicate", "empty", "unknown", "crop_zero", "crop_out", "crop_cut", "key", "commit", "unknown_field"] {
        let mut value = serde_json::to_value(&m).unwrap();
        match kind {
            "missing" => value["groups"]["idle"] = json!(["missing"]),
            "duplicate" => value["groups"]["idle"] = json!(["idle", "idle"]),
            "empty" => value["groups"]["idle"] = json!([]),
            "unknown" => value["groups"]["surprise"] = json!(["idle"]),
            "crop_zero" => value["clips"]["idle"]["crop"] = json!([0, 0, 0, 1]),
            "crop_out" => value["clips"]["idle"]["crop"] = json!([319, 0, 10, 180]),
            "crop_cut" => value["clips"]["idle"]["crop"] = json!([150, 80, 5, 5]),
            "key" => value["clips"]["../bad"] = value["clips"]["idle"].clone(),
            "commit" => value["source_commit"] = json!("bad"),
            _ => value["extra"] = json!(1),
        }
        let mut bad = b.clone(); bad.assets.insert("pets/dsh/manifest.json".into(), serde_json::to_vec(&value).unwrap());
        assert!(pet::manifests(&bad).is_err(), "{kind}");
    }
    // Older v1 has neither extension nor commit; infer each action once, keep bytes.
    m.groups.clear(); m.source_commit = None;
    for c in m.clips.values_mut() { c.crop = None; }
    b.assets.insert("pets/dsh/manifest.json".into(), serde_json::to_vec(&m).unwrap());
    let bytes = b.export().unwrap(); let vm = SceneVm::new(&b).unwrap();
    let n = node(&vm, &data("idle"), 0.);
    assert!(n.get("crop").is_some()); assert_eq!(bytes, b.export().unwrap());
}

#[test]
fn early_stock_exact_migration_uses_groups_and_action_crops_without_rewriting_bundle() {
    let legacy = include_str!("../studio-templates/zen/legacy/pet-v015.lua");
    let early = legacy.replacen(
        "-- DSH artwork: CC BY-NC-SA 4.0; bundled default or project-owned import.",
        "-- DSH artwork is imported by the user; no third-party animation is bundled here.",
        1,
    );
    let current = include_str!("../studio-templates/zen/legacy/pet-fit-v0171.lua");
    let latest = include_str!("../studio-templates/zen/legacy/pet-motion-pack-v015.lua");
    for stock in [legacy, include_str!("../studio-templates/zen/legacy/pet-standalone-v015.lua"), &early, latest] {
        let sources = if stock == latest { vec![stock.to_string()] } else {
            vec![stock.to_string(), stock.replace("label=\"宠物素材\",default=\"dsh\"", "label=\"宠物素材\",default=\"\"")]
        };
        for source in sources {
            assert_eq!(pet::component_source(&source), current);
            let mut b = legacy_fixture(None);
            b.scripts.insert("pet.lua".into(), source.clone());
            let mut scene = Scene::parse(&b.source).unwrap();
            scene.components[0].props.insert("pet".into(), json!(pet::BUILTIN_SELECTION));
            b.source = toml::to_string_pretty(&scene).unwrap();
            let before = b.export().unwrap();
            let vm = SceneVm::new(&b).unwrap();
            assert_eq!(vm.widgets[0].instance.props["provider"], "any");
            assert_eq!(vm.widgets[0].instance.props["react_to_agents"], true);
            assert_eq!(vm.widgets[0].instance.props["idle_interval"], 5);
            let m = pet::legacy_builtin_manifest();
            // Only inspect the first two segments: every RNG choice after the
            // first must be another member of this group, so the test cannot flake.
            for (state, group) in [("idle", "idle"), ("running", "working")] {
                let vm = SceneVm::new(&b).unwrap();
                let first = node(&vm, &data(state), 0.);
                assert_eq!(action(&first), m.groups[group][0]);
                assert_eq!(first["crop"], json!(m.clips[action(&first)].crop));
                let clip = &m.clips[action(&first)];
                let rate = clip.fps;
                let end = clip.frames as f64 / rate as f64;
                let interval = if group == "idle" { 5. } else { 0. };
                if group == "idle" {
                    for t in [end, end + 2.5, end + 4.999] {
                        let held = node(&vm, &data(state), t);
                        assert_eq!(action(&held), action(&first));
                        assert_eq!(frame(&held), clip.frames - 1);
                    }
                }
                let next = node(&vm, &data(state), end + interval);
                assert!(m.groups[group].iter().any(|a| a == action(&next)));
                assert_ne!(action(&next), action(&first));
                assert_eq!(frame(&next), 0);
                assert_eq!(next["crop"], json!(m.clips[action(&next)].crop));
            }
            scene.components[0].props.insert("react_to_agents".into(), json!(false));
            let mut independent = b.clone();
            independent.source = toml::to_string_pretty(&scene).unwrap();
            let vm = SceneVm::new(&independent).unwrap();
            assert_eq!(action(&node(&vm, &data("error"), 0.)), "idle");
            assert!(!vm.animated());
            assert_eq!(b.export().unwrap(), before);
            assert_eq!(b.scripts["pet.lua"], source);
            // Even a one-line customization with a recognized header stays owned
            // by the project; neither comments nor executable logic are normalized.
            for custom in [format!("{source}\n-- user customization\n"), source.replace("default=6", "default=5")] {
                assert_ne!(custom, source);
                assert_eq!(pet::component_source(&custom), custom);
                let mut customized = b.clone(); customized.scripts.insert("pet.lua".into(),custom.clone());
                let bytes = customized.export().unwrap();
                let custom_vm = SceneVm::new(&customized).unwrap();
                assert!(!custom_vm.widgets[0].instance.props.contains_key("idle_interval"));
                assert_eq!(customized.scripts["pet.lua"],custom);
                assert_eq!(customized.export().unwrap(),bytes);
            }
        }
    }
}


#[test]
fn deterministic_every_pool_complete_segments_nonrepeat_preemption_and_terminal_idle() {
    let m = pet::builtin_manifest();
    let mut signatures = Vec::new();
    for _ in 0..2 {
        let vm = SceneVm::new(&fixture(None)).unwrap();
        let mut sequence = Vec::new(); let mut t = 0.;
        for (state, group) in [("idle", "idle"), ("thinking", "thinking"), ("running", "working"), ("reviewing", "result"), ("waiting_input", "waiting")] {
            let d = data(state); let mut seen = BTreeSet::new(); let mut previous = String::new();
            for _ in 0..48 {
                let n = node(&vm, &d, t); let a = action(&n).to_string();
                assert!(m.groups[group].contains(&a)); assert_ne!(a, previous);
                assert_eq!(frame(&n), 0); let clip = &m.clips[&a];
                let rate = clip.fps;
                for f in 0..clip.frames {
                    let next = node(&vm, &d, t + f as f64 / rate as f64);
                    assert_eq!(action(&next), a); assert_eq!(frame(&next), f); assert!(vm.animated());
                }
                let end = t + clip.frames as f64 / rate as f64;
                assert_eq!(action(&node(&vm, &d, end - 0.00001)), a);
                let interval = if group == "idle" { 5. } else { 0. };
                if interval > 0. {
                    assert_eq!(frame(&node(&vm, &d, end + interval - 0.00001)), clip.frames - 1);
                    assert!(!vm.animated());
                }
                seen.insert(a.clone()); sequence.push(a.clone()); previous = a; t = end + interval;
            }
            assert_eq!(seen, m.groups[group].iter().cloned().collect(), "{group}");
            t += 0.01;
        }
        // Activity preempts a new idle motion on the same tick, before its end.
        node(&vm, &data("idle"), t); let n = node(&vm, &data("running"), t + 0.01);
        assert!(m.groups["working"].iter().any(|a| a == action(&n))); assert_eq!(frame(&n), 0);
        let alias=node(&vm,&data("tool"),t+0.21);assert_eq!(action(&alias),action(&n));
        assert_eq!(frame(&alias),(0.2*m.clips[action(&n)].fps as f64).floor() as u32);
        t += 1.;
        for (state, group) in [("completed", "success"), ("error", "error")] {
            let mut seen = BTreeSet::new(); let mut previous = String::new();
            for _ in 0..40 {
                node(&vm, &data("idle"), t); t += 0.01;
                let d = data(state); let n = node(&vm, &d, t); let a = action(&n).to_string();
                assert!(m.groups[group].contains(&a)); assert_ne!(a, previous);
                let clip = &m.clips[&a]; let rate = clip.fps as f64;
                for f in 0..clip.frames { let n = node(&vm, &d, t + f as f64/rate); assert_eq!(action(&n), a); assert_eq!(frame(&n), f); }
                t += clip.frames as f64/rate;
                assert_eq!(action(&node(&vm, &d, t)), "idle");
                // Returning from a terminal state starts a fresh idle clip;
                // its Agent caption is idle, but redraw stays active until hold.
                assert!(vm.animated());
                let idle=&m.clips["idle"];
                let held=node(&vm,&d,t+idle.frames as f64/idle.fps as f64+2.5);
                assert_eq!(action(&held),"idle"); assert_eq!(frame(&held),idle.frames-1);
                assert!(!vm.animated());
                let later = node(&vm, &d, t + 1000.); assert!(m.groups["idle"].iter().any(|a| a == action(&later)));
                seen.insert(a.clone()); sequence.push(a.clone()); previous = a; t += 1001.;
            }
            assert_eq!(seen, m.groups[group].iter().cloned().collect());
        }
        signatures.push(sequence);
    }
    assert_eq!(signatures[0], signatures[1]);
}

#[test]
fn frozen_clock_skip_disabled_reactions_exclusive_idle_and_multi_scene() {
    let b = legacy_fixture(None); let vm = SceneVm::new(&b).unwrap();
    let mut d = data("running"); d.insert("studio.animation_elapsed".into(), json!(1.));
    let first = node(&vm, &d, 100.); assert_eq!(first, node(&vm, &d, 10_000.));
    d.insert("studio.animation_elapsed".into(), json!(1.5)); assert_eq!(frame(&node(&vm, &d, 10_001.)), 3);
    d.insert("studio.animation_elapsed".into(), json!(1_000_000.25));
    let late = node(&vm, &d, 10_002.); assert!(frame(&late) < pet::legacy_builtin_manifest().clips[action(&late)].frames);
    d.insert("studio.pet_control".into(), json!({"enabled":true,"state":"idle","needs_attention":false,"status":"stale"}));
    for t in [2., 10., 1000., 1_000_000.] {
        d.insert("studio.animation_elapsed".into(), json!(t));
        assert_eq!(action(&node(&vm, &d, t)), "idle"); assert!(!vm.animated());
    }
    let mut s = Scene::parse(&b.source).unwrap(); s.components[0].props.insert("react_to_agents".into(), json!(false));
    let mut independent = b.clone(); independent.source = toml::to_string_pretty(&s).unwrap();
    let vm = SceneVm::new(&independent).unwrap();
    for t in [0., 10., 20., 100.] { let n = node(&vm, &data("error"), t); assert!(pet::legacy_builtin_manifest().groups["idle"].iter().any(|a| a == action(&n))); assert!(!vm.animated()); }
    let mut project = independent.scene_project();
    let mut reactive = s.clone(); reactive.components[0].props.insert("react_to_agents".into(), json!(true));
    reactive.components[0].props.insert("provider".into(), json!("kimi"));
    project.scenes.push(trofeo_lcd::studio::scenes::Entry { id:"reactive".into(), name:"响应Kimi".into(), source:toml::to_string_pretty(&reactive).unwrap() });
    independent.scenes = Some(project);
    let original = independent.export().unwrap();
    let work = pet::WorkDir::new().unwrap(); independent.save_snapshot(&work.0.join("applied.zip")).unwrap();
    let restored = Bundle::from_snapshot(&work.0.join("applied.zip")).unwrap();
    assert_eq!(original, restored.export().unwrap());
    let reactive = restored.scene_bundle("reactive").unwrap();
    let reactive_vm = SceneVm::new(&reactive).unwrap();
    let values = BTreeMap::from([("agents.kimi.state".into(),json!("running"))]);
    assert_eq!(action(&node(&reactive_vm,&values,400.)),"working");
    assert!(reactive.assets.is_empty());
    let other = SceneVm::new(&restored).unwrap(); assert_eq!(frame(&node(&other, &data("error"), 400.)), 0);
}

#[test]
fn full_frame_all_actions_and_default_status_layout() {
    let m = pet::builtin_manifest(); let out=std::path::PathBuf::from(std::env::var("TROFEO_TEST_OUTPUT").unwrap_or_else(|_| "artifacts/pet-visual-consistency/pixels".into())); fs::create_dir_all(&out).unwrap();
    let mut renderer=Renderer::new().unwrap();
    for (group,pool) in &m.groups { for a in pool {
        let mut b=fixture(Some(a)); let mut s=Scene::parse(&b.source).unwrap();
        s.components[0].props.insert("framing".into(),json!("完整画面"));
        b.source=toml::to_string_pretty(&s).unwrap(); let vm=SceneVm::new(&b).unwrap();
        let state=match group.as_str(){"working"=>"running","result"=>"reviewing","waiting"=>"waiting_input","success"=>"completed",other=>other};
        let n=node(&vm,&data(state),0.);assert!(n.get("crop").is_none()); assert_eq!(action(&n),a);
        let result=renderer.render(&vm,&b,&data(state),0.,0.).unwrap();assert!(result.errors.is_empty());
    }}
    for (label,variant,w,h) in [("mini-roomy",SizeVariant::Mini,200,100),("mini",SizeVariant::Mini,160,80),("normal",SizeVariant::Normal,320,160),("large",SizeVariant::Large,480,320)] {
        let mut b=fixture(Some("idle"));let mut s=Scene::parse(&b.source).unwrap();
        s.components[0].width=w as f32;s.components[0].height=h as f32;s.components[0].variant=Some(variant);s.components[0].props.insert("show_status".into(),json!(true));
        b.source=toml::to_string_pretty(&s).unwrap();let vm=SceneVm::new(&b).unwrap();let nodes=vm.widgets[0].nodes(&data("idle"),0.,0.).unwrap();
        assert_eq!(nodes.len(),2);assert!(nodes[0]["height"].as_f64().unwrap()<h as f64);
        let result=renderer.render(&vm,&b,&data("idle"),0.,0.).unwrap();assert!(result.errors.is_empty());
        image::load_from_memory(&png(&result.pixmap).unwrap()).unwrap().crop_imm(0,0,w,h).save(out.join(format!("{label}-idle-status.png"))).unwrap();
    }
    let mut old=fixture(None);old.scripts.insert("pet.lua".into(),include_str!("../studio-templates/zen/legacy/pet-standalone-v015.lua").into());
    let bytes=old.export().unwrap();let vm=SceneVm::new(&old).unwrap();let n=node(&vm,&data("idle"),0.);
    // Exact old Lua migrates only to the frozen 0.17.1 clock and material.
    // The expanded 0.18 viewport belongs exclusively to the new native path.
    assert_eq!(n["crop"],json!(pet::legacy_builtin_manifest().clips["idle"].crop));
    assert!(n["asset"].as_str().unwrap().starts_with("pets/@builtin/dsh-v0171/"));
    assert_eq!(bytes,old.export().unwrap());
}

#[test]
fn all_frames_safe_rgba_all_actions_sizes_rotations_actual_4x4_and_budget() {
    let m = pet::builtin_manifest(); assert_eq!(m.clips.len(), m.groups.values().map(Vec::len).sum::<usize>());
    assert!(!m.clips.contains_key("thinking_deep"));
    let before_crops: BTreeMap<String, [u32; 4]> = serde_json::from_str(include_str!("fixtures/pet-v0160-crops.json")).unwrap();
    assert_eq!(m.groups["idle"].len(), 5);
    for pool in m.groups.values() { assert!(pool.len() >= 2); }
    let out = std::path::PathBuf::from(std::env::var("TROFEO_TEST_OUTPUT").unwrap_or_else(|_| "artifacts/pet-visual-consistency/pixels".into())); fs::create_dir_all(&out).unwrap();
    let mut renderer = Renderer::new().unwrap(); let mut metrics = Vec::new(); let mut total = 0; let mut frames = 0;
    let states = [("idle", "idle"), ("thinking", "thinking"), ("working", "running"), ("result", "reviewing"), ("waiting", "waiting_input"), ("success", "completed"), ("error", "error"), ("music", "idle")];
    for (group, state) in states {
        for a in &m.groups[group] {
            let clip = &m.clips[a]; let [cx, cy, cw, ch] = clip.crop.unwrap();
            assert_eq!(clip.crop, Some([71,0,178,175]), "all actions retain the shared viewport");
            assert_eq!(cx * 2 + cw, 320, "fixed horizontal center");
            assert!((174..=175).contains(&(cy + ch)), "fixed ground");
            let rate = clip.fps as f64;
            // Every RGBA frame, including all newly added sequences, and cache eviction.
            let mut minimum = fixture(Some(a)); let mut s = Scene::parse(&minimum.source).unwrap();
            s.components[0].width = 160.; s.components[0].height = 80.; s.components[0].variant = Some(SizeVariant::Mini);
            minimum.source = toml::to_string_pretty(&s).unwrap(); let vm = SceneVm::new(&minimum).unwrap();
            for f in 0..clip.frames {
                let path = format!("pets/@builtin/dsh/{a}/{f:03}.png"); let bytes = pet::builtin_asset(&path).unwrap();
                let im = image::load_from_memory(bytes).unwrap(); assert_eq!(im.color(), image::ColorType::Rgba8);
                let im = im.to_rgba8(); assert!(im.pixels().any(|p| p[3] == 0)); assert!(im.pixels().any(|p| p[3] > 0 && p[3] < 255));
                // 音乐段画面可被共享视口截断（装饰音符，以及吹笛子乐句的短暂侧身），
                // 仅这两段改查冻结包络，几何仍完全相同。
                for (x, y, p) in im.enumerate_pixels() { if p[3] > 4 {
                    if let Some([left,top,right,bottom]) = match a.as_str() {
                        "idle_flute" => Some([36,11,273,169]), "idle_violin" => Some([68,29,235,173]), _ => None,
                    } {
                        assert!(x >= left && y >= top && x < right && y < bottom, "音乐段越界包络 {a}/{f}: {x},{y}");
                    } else { assert!(x >= cx && y >= cy && x < cx+cw && y < cy+ch, "{a}/{f}: {x},{y}"); }
                } }
                let rendered = renderer.render(&vm, &minimum, &data(state), f as f64/rate, 1./rate).unwrap();
                assert!(rendered.errors.is_empty()); assert!(renderer.image_cache_bytes() <= 8*320*180*4);
                assert!(rendered.pixmap.pixels().iter().filter(|p| p.alpha() == 0).count() > 800_000);
                total += bytes.len(); frames += 1;
            }
            for (label, variant, w, h, logical) in [("mini-roomy", SizeVariant::Mini,200,100,false), ("mini",SizeVariant::Mini,160,80,false), ("normal",SizeVariant::Normal,320,160,false), ("large",SizeVariant::Large,480,320,false), ("4x4",SizeVariant::Normal,320,308,true), ("4x4-gap8",SizeVariant::Normal,311,295,true)] {
                let mut b = fixture(Some(a)); let mut s = Scene::parse(&b.source).unwrap();
                s.components[0].width = w as f32; s.components[0].height = h as f32; s.components[0].variant = Some(variant);
                if logical { s.canvas.grid.mode = GridMode::Logical; s.canvas.grid.enabled = true; s.canvas.grid.columns = 24; s.canvas.grid.rows = 6; s.canvas.grid.gap = if label == "4x4" { 0 } else { 8 }; s.components[0].cell = Some(CellRect{col:0,row:0,columns:4,rows:4}); }
                b.source = toml::to_string_pretty(&s).unwrap(); let vm = SceneVm::new(&b).unwrap();
                assert_eq!((vm.widgets[0].instance.width,vm.widgets[0].instance.height),(w as f32,h as f32));
                node(&vm, &data(state), 0.); let t = (clip.frames/2) as f64/rate;
                let n = node(&vm, &data(state), t); assert_eq!(action(&n), a); assert_eq!(n["crop"], json!(clip.crop.unwrap()));
                let fit=n["height"].as_f64().unwrap()/ch as f64;
                let center=n["x"].as_f64().unwrap()+(160-cx) as f64*fit;
                let ground=n["y"].as_f64().unwrap()+(174-cy) as f64*fit;
                assert!((center-w as f64/2.).abs()<0.001,"{a}/{label}: horizontal anchor");
                assert!((ground-h as f64).abs()<3.,"{a}/{label}: ground anchor");
                let result = renderer.render(&vm, &b, &data(state), t, 0.).unwrap(); assert!(result.errors.is_empty());
                let image = image::load_from_memory(&png(&result.pixmap).unwrap()).unwrap().crop_imm(0,0,w,h).to_rgba8();
                image.save(out.join(format!("{label}-{a}.png"))).unwrap();
                let opaque = image.enumerate_pixels().filter(|(_,_,p)| p[3] > 16).collect::<Vec<_>>();
                let bounds = [opaque.iter().map(|(x,_,_)| *x).min().unwrap(),opaque.iter().map(|(_,y,_)| *y).min().unwrap(),opaque.iter().map(|(x,_,_)| *x).max().unwrap()+1,opaque.iter().map(|(_,y,_)| *y).max().unwrap()+1];
                let mut metric = json!({"action":a,"state":group,"size":label,"width":w,"height":h,"visible_alpha_pixels":opaque.len(),"occupancy":opaque.len() as f64/(w*h) as f64,"bounds":bounds,"crop":clip.crop});
                if group != "music" {
                    // Same source frame and SceneVm against the actual v0.16.0 action crop.
                    let mut old = b.clone(); let src = old.scripts.get_mut("pet.lua").unwrap(); let crop=before_crops[a];
                    *src=src.replace("c.pet_crop[action]", &format!("{{{},{},{},{}}}",crop[0],crop[1],crop[2],crop[3]));
                    let old_vm=SceneVm::new(&old).unwrap(); node(&old_vm,&data(state),0.);
                    let before=renderer.render(&old_vm,&old,&data(state),t,0.).unwrap();
                    let old_image=image::load_from_memory(&png(&before.pixmap).unwrap()).unwrap().crop_imm(0,0,w,h).to_rgba8();
                    old_image.save(out.join(format!("{label}-{a}-before.png"))).unwrap();
                    let count=old_image.pixels().filter(|p|p[3]>16).count(); metric["previous_visible_alpha_pixels"]=json!(count);
                    if a == group && label == "4x4" { for rotation in [0,90,180,270] { let rotated=rotate_output(&result.pixmap,rotation); assert_eq!(rotated.pixels().iter().filter(|p|p.alpha()>16).count(),opaque.len()); fs::write(out.join(format!("canvas-4x4-{group}-rot{rotation}.png")),png(&rotated).unwrap()).unwrap(); } }
                }
                // 新音乐段没有旧版裁剪基线，仍逐段核验四向旋转的可见像素守恒。
                if group == "music" && label == "4x4" { for rotation in [0,90,180,270] { let rotated=rotate_output(&result.pixmap,rotation); assert_eq!(rotated.pixels().iter().filter(|p|p.alpha()>16).count(),opaque.len()); fs::write(out.join(format!("canvas-4x4-{a}-rot{rotation}.png")),png(&rotated).unwrap()).unwrap(); } }
                metrics.push(metric);
            }
        }
    }
    assert_eq!(frames, m.clips.values().map(|c| c.frames).sum::<u32>()); assert!(total < pet::MAX_BUILTIN_PACK_BYTES);
    assert!(Bundle::zen().assets.is_empty()); assert!(Bundle::zen().export().unwrap().len()<100_000);
    fs::write(out.parent().unwrap().join("pixels.json"),serde_json::to_vec_pretty(&json!({"frames":frames,"asset_png_bytes":total,"cache_limit_bytes":8*320*180*4,"metrics":metrics})).unwrap()).unwrap();
}

#[test]
fn pet_fit_defaults_exact_legacy_migration_preserve_bundle_and_pixels() {
    let old=include_str!("../studio-templates/zen/legacy/pet-unified-v0161.lua");
    let mut b=fixture(None);b.scripts.insert("pet.lua".into(),old.into());
    let original=b.export().unwrap();let current=SceneVm::new(&b).unwrap();
    assert_eq!(current.widgets[0].instance.props["fit"],"contain");
    let mut customized=b.clone();customized.scripts.insert("pet.lua".into(),format!("{old}\n-- keep customized script\n"));
    assert_eq!(pet::component_source(&customized.scripts["pet.lua"]),customized.scripts["pet.lua"]);
    let old_vm=SceneVm::new(&customized).unwrap();assert!(!old_vm.widgets[0].instance.props.contains_key("fit"));
    assert_eq!(node(&current,&BTreeMap::new(),0.),node(&old_vm,&BTreeMap::new(),0.));
    let mut renderer=Renderer::new().unwrap();let a=renderer.render(&current,&b,&BTreeMap::new(),0.,0.).unwrap();
    let z=renderer.render(&old_vm,&customized,&BTreeMap::new(),0.,0.).unwrap();assert_eq!(a.pixmap.data(),z.pixmap.data());
    assert_eq!(b.export().unwrap(),original);
    let mut scene=Scene::parse(&b.source).unwrap();scene.components[0].props.insert("fit".into(),json!("stretch"));b.source=toml::to_string_pretty(&scene).unwrap();assert!(SceneVm::new(&b).is_err());
}

#[test]
fn pet_contain_cover_both_framings_four_variants_4x4_scale_footer_and_pixel_bounds() {
    let out=std::path::PathBuf::from(std::env::var("TROFEO_TEST_OUTPUT").unwrap_or_else(|_|"artifacts/codexbar-fit/pixels".into()));fs::create_dir_all(&out).unwrap();
    let mut renderer=Renderer::new().unwrap();
    for (label,variant,w,h) in [("mini-roomy",SizeVariant::Mini,200,100),("mini",SizeVariant::Mini,160,80),("normal",SizeVariant::Normal,320,160),("large",SizeVariant::Large,480,320),("4x4",SizeVariant::Normal,320,308)] {
        for (mode,framing) in [("crop","自动主体裁剪"),("full","完整画面")] { for scale in [0.65,1.] { for status in [false,true] {
            let mut images=Vec::new();
            for fit in ["contain","cover"] {
                let mut b=fixture(Some("idle"));let mut s=Scene::parse(&b.source).unwrap();s.canvas.width=640;s.canvas.height=400;
                let c=&mut s.components[0];c.x=17.;c.y=19.;c.width=w as f32;c.height=h as f32;c.variant=Some(variant);
                c.props.insert("fit".into(),json!(fit));c.props.insert("framing".into(),json!(framing));c.props.insert("scale".into(),json!(scale));c.props.insert("show_status".into(),json!(status));
                b.source=toml::to_string_pretty(&s).unwrap();let vm=SceneVm::new(&b).unwrap();let nodes=vm.widgets[0].nodes(&BTreeMap::new(),0.,0.).unwrap();
                let footer=if status {if variant==SizeVariant::Mini {14}else{20}}else{0};let area=(h-footer) as f64;
                if mode=="crop" {
                    let expected=if fit=="cover" {(w as f64/178.).max(area/175.)}else{(w as f64/178.).min(area/175.)}*scale;
                    assert!((nodes[0]["height"].as_f64().unwrap()/175.-expected).abs()<0.0001);
                    assert!((nodes[0]["x"].as_f64().unwrap()+nodes[0]["width"].as_f64().unwrap()/2.-w as f64/2.).abs()<0.001);
                }
                let result=renderer.render(&vm,&b,&BTreeMap::new(),0.,0.).unwrap();assert!(result.errors.is_empty(),"{label}/{mode}/{fit}: {:?}",result.errors);
                let image=image::load_from_memory(&png(&result.pixmap).unwrap()).unwrap().to_rgba8();
                for (x,y,p) in image.enumerate_pixels() {if x<17||y<19||x>=17+w||y>=19+h {assert_eq!(p[3],0,"outside component {label}/{mode}/{fit}");}}
                let component=image::imageops::crop_imm(&image,17,19,w,h).to_image();
                if scale==1.&&!status {component.save(out.join(format!("fit-{label}-{mode}-{fit}.png"))).unwrap();}
                images.push(component);
            }
            assert_ne!(images[0],images[1],"fit must affect pixels: {label}/{mode}/{scale}/{status}");
            if status {let footer=if variant==SizeVariant::Mini {14}else{20};assert_eq!(image::imageops::crop_imm(&images[0],0,h-footer,w,footer).to_image(),image::imageops::crop_imm(&images[1],0,h-footer,w,footer).to_image(),"cover cannot paint into status footer");}
        }}}
    }
}
