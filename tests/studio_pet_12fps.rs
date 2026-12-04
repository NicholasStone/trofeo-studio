#![cfg(feature="studio")]
use serde_json::{json,Value};
use std::collections::BTreeMap;
use trofeo_lcd::studio::{lua::{SceneVm,descriptors},model::{Scene,GridMode},pet,project::Bundle};
fn fixture()->Bundle {
 let mut b=Bundle::zen();let mut s=Scene::parse(&b.source).unwrap();s.theme=None;s.canvas.grid.mode=GridMode::Pixel;s.canvas.grid.enabled=false;
 let mut c=s.components[0].clone();c.component="pet.dsh".into();c.cell=None;c.x=0.;c.y=0.;c.width=320.;c.height=308.;c.props.clear();c.bindings=BTreeMap::from([("state".into(),"@default".into())]);s.components=vec![c];b.source=toml::to_string(&s).unwrap();b
}
fn nodes(vm:&SceneVm,t:f64)->Vec<Value>{vm.widgets[0].nodes(&BTreeMap::new(),t,0.).unwrap()}
fn frame(n:&Value)->u32{n["asset"].as_str().unwrap().rsplit('/').next().unwrap()[..3].parse().unwrap()}
#[test]
fn new_clock_default_twelve_hold_render_demand_and_agent_caption_are_separate(){
 let b=fixture();let bytes=b.export().unwrap();assert_eq!(descriptors(&b).unwrap()["pet.dsh"].properties["fps"].default,12);
 let vm=SceneVm::new(&b).unwrap();assert_eq!(frame(&nodes(&vm,0.)[0]),0);assert!(vm.animated());
 for i in 1..120{assert_eq!(frame(&nodes(&vm,i as f64/12.)[0]),i);assert!(vm.animated());}
 assert_eq!(nodes(&vm,1.)[1]["text"],"休闲");assert_eq!(nodes(&vm,1.)[1]["color"],"#B8B8C2");
 for t in [10.,12.,14.999]{assert_eq!(frame(&nodes(&vm,t)[0]),119);assert!(!vm.animated());}
 assert_eq!(frame(&nodes(&vm,15.)[0]),0);assert!(vm.animated());assert_eq!(bytes,b.export().unwrap());
 let settings=trofeo_lcd::studio::display::Settings::default();assert_eq!(settings.refresh_rate(true,12,2),12);assert_eq!(settings.refresh_rate(false,12,2),2);
 let capped=trofeo_lcd::studio::display::Settings{refresh_fps:Some(5),..settings};assert_eq!(capped.refresh_rate(true,12,2),5);
}
#[test]
fn explicit_fps_is_preserved_and_frozen_clock_does_not_drift(){
 let mut b=fixture();let mut s=Scene::parse(&b.source).unwrap();s.components[0].props.insert("fps".into(),json!(6));b.source=toml::to_string(&s).unwrap();let original=b.export().unwrap();let vm=SceneVm::new(&b).unwrap();
 assert_eq!(vm.widgets[0].instance.props["fps"],6);nodes(&vm,0.);assert_eq!(frame(&nodes(&vm,0.5)[0]),3);
 assert_eq!(frame(&nodes(&vm,19.999)[0]),119);assert!(vm.animated());assert_eq!(frame(&nodes(&vm,20.)[0]),119);assert!(!vm.animated());
 assert_eq!(b.export().unwrap(),original);
 let vm=SceneVm::new(&fixture()).unwrap();let mut data=BTreeMap::from([("studio.animation_elapsed".into(),json!(0.))]);
 let a=vm.widgets[0].nodes(&data,0.,0.).unwrap();assert_eq!(a,vm.widgets[0].nodes(&data,1000000.,0.).unwrap());
 data.insert("studio.animation_elapsed".into(),json!(0.5));assert_eq!(frame(&vm.widgets[0].nodes(&data,1000001.,0.).unwrap()[0]),6);
 data.insert("studio.animation_elapsed".into(),json!(10.));let held=vm.widgets[0].nodes(&data,1000002.,0.).unwrap();assert!(!vm.animated());assert_eq!(held,vm.widgets[0].nodes(&data,2000000.,0.).unwrap());
}
#[test]
fn copied_0171_lua_and_embedded_old_material_keep_their_clock_and_bytes(){
 let mut b=fixture();let source=include_str!("../studio-templates/zen/legacy/pet-fit-v0171.lua");b.scripts.insert("pet.lua".into(),source.into());let original=b.export().unwrap();let vm=SceneVm::new(&b).unwrap();
 assert!(!vm.widgets[0].descriptor.pet_native_timing);assert_eq!(vm.widgets[0].instance.props["fps"],6);
 let a=nodes(&vm,0.);assert!(a[0]["asset"].as_str().unwrap().starts_with("pets/@builtin/dsh-v0171/"));assert!(!vm.animated());
 assert_eq!(frame(&nodes(&vm,0.5)[0]),1);assert_eq!(frame(&nodes(&vm,9.999)[0]),19);assert_eq!(frame(&nodes(&vm,12.)[0]),19);
 assert_eq!(pet::component_source(source),source);assert_eq!(b.export().unwrap(),original);
 assert_eq!(pet::legacy_builtin_manifest().clips.values().map(|c|c.frames).sum::<u32>(),845);
}
#[test]
fn old_project_pack_idle_speed_and_import_budgets_do_not_expand(){
 let mut b=fixture();let mut m=pet::legacy_builtin_manifest().clone();m.id="test".into();m.clips.retain(|k,_|k=="idle");m.groups=BTreeMap::from([("idle".into(),vec!["idle".into()])]);m.clips.get_mut("idle").unwrap().frames=2;
 for i in 0..2{b.assets.insert(m.frame("idle",i),pet::builtin_asset(&format!("pets/@builtin/dsh-v0171/idle/{i:03}.png")).unwrap().to_vec());}
 b.assets.insert("pets/test/NOTICE.txt".into(),pet::NOTICE.as_bytes().to_vec());b.assets.insert("pets/test/manifest.json".into(),serde_json::to_vec(&m).unwrap());
 let mut s=Scene::parse(&b.source).unwrap();s.components[0].props.insert("pet".into(),json!("test"));s.components[0].props.insert("fps".into(),json!(1));b.source=toml::to_string(&s).unwrap();let vm=SceneVm::new(&b).unwrap();nodes(&vm,0.);assert_eq!(frame(&nodes(&vm,0.5)[0]),1);
 assert_eq!(pet::MAX_PACK_BYTES,32*1024*1024);m.clips.get_mut("idle").unwrap().fps=12;b.assets.insert("pets/test/manifest.json".into(),serde_json::to_vec(&m).unwrap());assert!(pet::manifests(&b).is_err());
 let mut too_many=Bundle::zen();for i in 0..1025{too_many.assets.insert(format!("x{i}"),vec![]);}assert!(too_many.validate_size().is_err());
}
#[test]
fn every_new_clip_preserves_original_duration_and_shared_source_anchors(){
 let new=pet::builtin_manifest();let old=pet::legacy_builtin_manifest();assert_eq!(old.clips.len(),22);assert_eq!(new.clips.len(),25);let mut count=0;
 for (key,previous) in &old.clips{let c=&new.clips[key];assert_eq!(c.fps,12);assert_eq!(c.frames*previous.fps,previous.frames*12);assert_eq!(c.crop,Some([71,0,178,175]));assert_eq!(c.source_sha256,previous.source_sha256);count+=c.frames;}
 assert_eq!(count,2506);assert_eq!(71*2+178,320);assert!(!new.clips.contains_key("thinking_deep"));
 assert_eq!(new.groups["music"],vec!["idle_sway","idle_flute","idle_violin"]);
 for key in &new.groups["music"] {let c=&new.clips[key];assert_eq!(c.frames,120);assert_eq!(c.fps,12);assert_eq!(c.source_duration_ms,10042);}
 assert_eq!(new.clips.values().map(|c|c.frames).sum::<u32>(),2866);
}
