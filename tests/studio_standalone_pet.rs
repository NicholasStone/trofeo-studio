#![cfg(feature = "studio")]
use serde_json::{json, Value};
use std::{collections::BTreeMap, fs};
use trofeo_lcd::studio::{lua::{descriptors, SceneVm}, model::{CellRect, GridMode, Scene, SizeVariant}, pet, project::Bundle, render::{png, rotate_output, Renderer}};

fn fixture() -> Bundle {
    let mut b=Bundle::zen();
    let mut s=Scene::parse(&b.source).unwrap();
    s.theme=None; s.canvas.background="#00000000".into(); s.canvas.grid.mode=GridMode::Pixel; s.canvas.grid.enabled=false;
    let mut c=s.components[0].clone();
    c.id="pet".into(); c.component="pet.dsh".into(); c.cell=None;
    c.x=0.; c.y=0.; c.width=320.; c.height=308.; c.background=None; c.show_border=false;
    c.props=BTreeMap::from([("show_status".into(),json!(false))]);
    c.bindings=BTreeMap::from([("state".into(),"@default".into()),("needs_attention".into(),"@default".into())]);
    s.components=vec![c]; b.source=toml::to_string_pretty(&s).unwrap(); b
}
fn data(state: &str) -> BTreeMap<String,Value> {
    BTreeMap::from([("agents.any.state".into(),json!(state)),("agents.any.needs_attention".into(),json!(false))])
}
fn node(vm: &SceneVm, d: &BTreeMap<String,Value>, t:f64) -> Value { vm.widgets[0].nodes(d,t,0.).unwrap()[0].clone() }
fn action(n:&Value)->&str {n["asset"].as_str().unwrap().split('/').nth(3).unwrap()}

#[test]
fn default_any_actual_vm_manual_bindings_disabled_and_legacy_bytes() {
    let b=fixture(); let bytes=b.export().unwrap();
    let d=descriptors(&b).unwrap();
    assert_eq!(d["pet.dsh"].properties["provider"].default,"any");
    assert_eq!(d["pet.dsh"].inputs["state"].default_binding.as_deref(),Some("agents.any.state"));
    let vm=SceneVm::new(&b).unwrap();
    assert_eq!(action(&node(&vm,&data("running"),0.)),"working");
    assert_eq!(vm.widgets[0].instance.props["framing"],"自动主体裁剪");
    assert_eq!(b.export().unwrap(),bytes);
    for provider in ["dsh","codex","kimi","claude","cursor"] {
        let mut s=Scene::parse(&b.source).unwrap();
        s.components[0].props.insert("provider".into(),json!(provider));
        let mut bound=b.clone(); bound.source=toml::to_string_pretty(&s).unwrap();
        let d=BTreeMap::from([(format!("agents.{provider}.state"),json!("reviewing"))]);
        assert_eq!(action(&node(&SceneVm::new(&bound).unwrap(),&d,0.)),"result");
        s.components[0].bindings.insert("state".into(),"manual.state".into());
        bound.source=toml::to_string_pretty(&s).unwrap();
        let mut d=data("error");d.insert("manual.state".into(),json!("thinking"));
        assert_eq!(action(&node(&SceneVm::new(&bound).unwrap(),&d,0.)),"thinking");
        s.components[0].props.insert("react_to_agents".into(),json!(false));
        bound.source=toml::to_string_pretty(&s).unwrap();
        assert_eq!(action(&node(&SceneVm::new(&bound).unwrap(),&d,0.)),"idle");
        s.components[0].props.insert("react_to_agents".into(),json!(true));
        s.components[0].bindings.clear();bound.source=toml::to_string_pretty(&s).unwrap();
        assert_eq!(action(&node(&SceneVm::new(&bound).unwrap(),&d,0.)),"idle");
    }
    let mut old=b.clone(); old.scripts.insert("pet.lua".into(),include_str!("../studio-templates/zen/legacy/pet-v015.lua").into());
    let original=old.export().unwrap();
    assert_eq!(SceneVm::new(&old).unwrap().widgets[0].instance.props["provider"],"any");
    assert_eq!(old.export().unwrap(),original);
    let mut s=Scene::parse(&old.source).unwrap();
    s.components[0].props.insert("provider".into(),json!("dsh"));
    s.components[0].props.insert("framing".into(),json!("完整画面"));
    s.components[0].props.insert("scale".into(),json!(0.8));old.source=toml::to_string_pretty(&s).unwrap();
    let work=pet::WorkDir::new().unwrap();old.save_snapshot(&work.0.join("project.zip")).unwrap();
    let round=Bundle::from_snapshot(&work.0.join("project.zip")).unwrap();
    assert!(old.same_project(&round));
    let vm=SceneVm::new(&round).unwrap();assert_eq!(vm.widgets[0].instance.props["provider"],"dsh");
    assert!(node(&vm,&BTreeMap::new(),0.).get("crop").is_none());
}

#[test]
fn rest_full_segments_nonrepeat_preempt_terminal_once_freeze_and_instances() {
    let b=fixture();let vm=SceneVm::new(&b).unwrap();
    let mut d=BTreeMap::new(); let first=node(&vm,&d,0.);
    assert_eq!(action(&first),"idle");
    assert!(node(&vm,&d,0.5)["asset"].as_str().unwrap().ends_with("006.png"));
    assert!(node(&vm,&d,9.999)["asset"].as_str().unwrap().ends_with("119.png"));
    for t in [10.,12.5,14.999] { assert!(node(&vm,&d,t)["asset"].as_str().unwrap().ends_with("idle/119.png")); }
    let next=node(&vm,&d,15.); assert_ne!(action(&next),"idle");
    assert!(next["asset"].as_str().unwrap().ends_with("000.png"));
    let duration=pet::builtin_manifest().clips[action(&next)].frames as f64/12.;
    assert_eq!(action(&node(&vm,&d,15.+duration+5.-0.001)),action(&next));
    assert_ne!(action(&node(&vm,&d,15.+duration+5.)),action(&next));
    for state in ["offline","unknown","stale","idle","interrupted"] {
        d.insert("agents.any.state".into(),json!(state));d.insert("agents.any.needs_attention".into(),json!(true));
        let n=node(&vm,&d,60.); assert!(!["error","waiting","success"].contains(&action(&n))); assert!(vm.animated());
    }
    assert_eq!(action(&node(&vm,&data("running"),60.1)),"working");assert!(vm.animated());
    assert!(node(&vm,&data("running"),60.3)["asset"].as_str().unwrap().ends_with("002.png"));
    assert_eq!(action(&node(&vm,&data("idle"),60.4)),"idle");
    for (state,clip) in [("completed","success"),("error","error")] {
        assert_eq!(action(&node(&vm,&data(state),100.)),clip);
        let end=100.+pet::builtin_manifest().clips[clip].frames as f64/12.;
        assert_eq!(action(&node(&vm,&data(state),end-0.001)),clip);
        assert_eq!(action(&node(&vm,&data(state),end)),"idle");
        assert!(!["success","error","waiting"].contains(&action(&node(&vm,&data(state),end+100.))));
        node(&vm,&data("idle"),99.);
    }
    // A second widget has never rendered, so its first segment still starts at 0.
    let mut multi=b.clone();let mut scene=Scene::parse(&b.source).unwrap();
    let mut c=scene.components[0].clone();c.id="other".into();c.x=400.;scene.components.push(c);multi.source=toml::to_string_pretty(&scene).unwrap();
    let multi_vm=SceneVm::new(&multi).unwrap();node(&multi_vm,&data("running"),0.);
    assert!(multi_vm.widgets[1].nodes(&BTreeMap::new(),400.,0.).unwrap()[0]["asset"].as_str().unwrap().ends_with("idle/000.png"));
    let mut frozen=BTreeMap::from([("studio.animation_elapsed".into(),json!(500.))]);
    let frozen_vm=SceneVm::new(&b).unwrap();
    let before=node(&frozen_vm,&frozen,1000.);let after=node(&frozen_vm,&frozen,2000.);assert_eq!(before,after);
    frozen.insert("studio.animation_elapsed".into(),json!(500.5));assert_ne!(node(&frozen_vm,&frozen,2001.),before);
    // Collect many independent random boundaries, preserving complete segments.
    let mut t=600.;let mut last=String::new();let mut seen=std::collections::BTreeSet::new();
    for _ in 0..50 {
        let n=node(&vm,&BTreeMap::new(),t);let a=action(&n).to_string();
        if !last.is_empty(){assert_ne!(a,last);} seen.insert(a.clone());
        let index=n["asset"].as_str().unwrap().rsplit('/').next().unwrap()[..3].parse::<u32>().unwrap();
        t+=(pet::builtin_manifest().clips[&a].frames-index) as f64/12.+5.;last=a;
    }
    assert!(seen.len()>=3);
}

#[test]
fn crop_all_frames_safe_four_variants_actual_4x4_rotation_pixels_and_cache() {
    let b=fixture();let m=pet::resolve("dsh",&BTreeMap::new()).unwrap();
    let crops=pet::subject_crops(&m,&b).unwrap();assert_eq!(crops["idle"],crops["working"]);
    for (a,clip) in &m.clips { let bounds=crops[a]; assert_eq!(bounds,[71,0,178,175]); for f in 0..clip.frames {
        let im=image::load_from_memory(pet::builtin_asset(&m.frame(a,f)).unwrap()).unwrap().to_rgba8();
        // 内置音乐装饰沿用冻结包络；老22段及摇摆舞仍完整包含于共享视口。
        for (x,y,p) in im.enumerate_pixels(){if p[3]>4 {
            if let Some([left,top,right,bottom])=match a.as_str(){
                "idle_flute"=>Some([36,11,273,169]),"idle_violin"=>Some([68,29,235,173]),_=>None,
            } {
                assert!(x>=left&&y>=top&&x<right&&y<bottom,"音乐段越界包络 {a}/{f}: {x},{y}");
            } else {assert!(x>=bounds[0]&&x<bounds[0]+bounds[2]&&y>=bounds[1]&&y<bounds[1]+bounds[3],"{a}/{f}: {x},{y}");}
        }}
    }}
    let out=std::path::Path::new("artifacts/standalone-pet/pixels");fs::create_dir_all(out).unwrap();
    let mut metrics=Vec::new();let mut r=Renderer::new().unwrap();
    for (label,variant,width,height,logical) in [("mini-roomy",SizeVariant::Mini,200.,100.,false),("mini",SizeVariant::Mini,160.,80.,false),("normal",SizeVariant::Normal,320.,160.,false),("large",SizeVariant::Large,480.,320.,false),("4x4",SizeVariant::Normal,320.,308.,true),("4x4-gap8",SizeVariant::Normal,311.,295.,true)] {
        let mut counts=Vec::new();
        for framing in ["完整画面","自动主体裁剪"] {
            let mut b=b.clone();let mut s=Scene::parse(&b.source).unwrap();
            s.components[0].width=width;s.components[0].height=height;s.components[0].variant=Some(variant);
            s.components[0].props.insert("framing".into(),json!(framing));
            if logical {s.canvas.grid.mode=GridMode::Logical;s.canvas.grid.enabled=true;s.canvas.grid.columns=24;s.canvas.grid.rows=6;s.canvas.grid.gap=if label=="4x4-gap8" {8}else{0};s.components[0].cell=Some(CellRect{col:0,row:0,columns:4,rows:4});}
            b.source=toml::to_string_pretty(&s).unwrap();let vm=SceneVm::new(&b).unwrap();
            assert_eq!(vm.widgets[0].instance.width,width);assert_eq!(vm.widgets[0].instance.height,height);
            let frame=r.render(&vm,&b,&BTreeMap::new(),0.,0.).unwrap();assert!(frame.errors.is_empty());
            let count=frame.pixmap.pixels().iter().filter(|p|p.alpha()>16).count();counts.push(count);
            let file=if framing=="完整画面" {"full"}else{"crop"};
            for rotation in [0,90,180,270] {
                let rotated=rotate_output(&frame.pixmap,rotation);
                assert_eq!(rotated.pixels().iter().filter(|p|p.alpha()>16).count(),count);
                fs::write(out.join(format!("{label}-{file}-{rotation}.png")),png(&rotated).unwrap()).unwrap();
            }
            assert!(r.image_cache_bytes()<=8*320*180*4);
        }
        if logical {assert!(counts[1] as f64/counts[0] as f64>2.5);}
        metrics.push(json!({"size":label,"width":width,"height":height,"full_visible_alpha_pixels":counts[0],"crop_visible_alpha_pixels":counts[1],"area_ratio":counts[1] as f64/counts[0] as f64,"full_occupancy":counts[0] as f64/(width*height) as f64,"crop_occupancy":counts[1] as f64/(width*height) as f64}));
    }
    let vm=SceneVm::new(&b).unwrap();for i in 0..60 {r.render(&vm,&b,&data("running"),i as f64/6.,1./6.).unwrap();assert!(r.image_cache_bytes()<=8*320*180*4);}
    fs::write(out.parent().unwrap().join("pixels.json"),serde_json::to_vec_pretty(&metrics).unwrap()).unwrap();
}
