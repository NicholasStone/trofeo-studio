#![cfg(feature = "studio")]
use serde_json::json;
use std::collections::BTreeMap;
use trofeo_lcd::studio::{lua::{SceneVm,descriptors},model::{Scene,GridMode,SizeVariant},pet,project::Bundle,render::Renderer};
fn fixture(width:f32,height:f32,variant:SizeVariant)->Bundle {
 let mut b=Bundle::zen();let mut s=Scene::parse(&b.source).unwrap();s.theme=None;s.canvas.background="#00000000".into();s.canvas.grid.mode=GridMode::Pixel;s.canvas.grid.enabled=false;
 let mut c=s.components[0].clone();c.component="pet.dsh".into();c.props.clear();c.bindings.clear();c.cell=None;c.x=0.;c.y=0.;c.width=width;c.height=height;c.variant=Some(variant);s.components=vec![c];b.source=toml::to_string_pretty(&s).unwrap();b
}
#[test]
fn pet_presets_start_at_mini_and_scenevm_rejects_new_or_changed_undersize_edits(){
 let b=fixture(160.,80.,SizeVariant::Mini);let meta=descriptors(&b).unwrap();let pet_meta=&meta["pet.dsh"];
 assert_eq!(pet_meta.sizes.keys().copied().collect::<Vec<_>>(),vec![SizeVariant::Mini,SizeVariant::Normal,SizeVariant::Large]);assert_eq!((pet_meta.minimum_size.as_ref().unwrap().width,pet_meta.minimum_size.as_ref().unwrap().height),(160,80));
 assert!(meta["clock.card"].sizes.contains_key(&SizeVariant::Nano));
 let empty=Scene{components:vec![],..Scene::parse(&b.source).unwrap()};
 for (w,h,v,valid) in [(160.,80.,SizeVariant::Mini,true),(200.,100.,SizeVariant::Mini,true),(159.,80.,SizeVariant::Mini,false),(160.,79.,SizeVariant::Mini,false),(80.,40.,SizeVariant::Nano,false),(160.,80.,SizeVariant::Nano,false)] {
  let candidate=fixture(w,h,v);let scene=Scene::parse(&candidate.source).unwrap();assert_eq!(SceneVm::validate_edit_sizes(Some(&empty),&scene).is_ok(),valid,"{w}x{h}/{v:?}");
 }
}
#[test]
fn existing_nano_loads_and_roundtrips_without_migration_but_edits_require_mini(){
 let mut b=fixture(80.,40.,SizeVariant::Nano);b.scripts.insert("pet.lua".into(),include_str!("../studio-templates/zen/legacy/pet-fit-v0171.lua").into());let bytes=b.export().unwrap();let old=Scene::parse(&b.source).unwrap();let vm=SceneVm::new(&b).unwrap();
 assert_eq!(vm.widgets[0].instance.variant,Some(SizeVariant::Nano));assert_eq!((vm.widgets[0].instance.width,vm.widgets[0].instance.height),(80.,40.));
 let nodes=vm.widgets[0].nodes(&BTreeMap::new(),0.,0.).unwrap();assert!(nodes[0]["asset"].as_str().unwrap().starts_with("pets/@builtin/dsh-v0171/"));
 let mut renderer=Renderer::new().unwrap();let first=renderer.render(&vm,&b,&BTreeMap::new(),0.,0.).unwrap();assert!(first.errors.is_empty());assert!(first.pixmap.pixels().iter().any(|p|p.alpha()>0));
 let work=pet::WorkDir::new().unwrap();b.save_snapshot(&work.0.join("project.zip")).unwrap();let round=Bundle::from_snapshot(&work.0.join("project.zip")).unwrap();let other=SceneVm::new(&round).unwrap();let second=renderer.render(&other,&round,&BTreeMap::new(),0.,0.).unwrap();assert_eq!(first.pixmap.data(),second.pixmap.data());assert_eq!(bytes,round.export().unwrap());
 assert!(SceneVm::validate_edit_sizes(Some(&old),&old).is_ok());
 let mut decimals=old.clone();decimals.components[0].props.insert("scale".into(),json!(1.0));let mut numeric_roundtrip=decimals.clone();numeric_roundtrip.components[0].props.insert("scale".into(),json!(1));assert!(SceneVm::validate_edit_sizes(Some(&decimals),&numeric_roundtrip).is_ok());
 let mut changed=old.clone();changed.components[0].props.insert("fps".into(),json!(5));assert!(SceneVm::validate_edit_sizes(Some(&old),&changed).is_err());
 changed=old.clone();changed.components[0].x+=1.;assert!(SceneVm::validate_edit_sizes(Some(&old),&changed).is_err());
 changed=old.clone();changed.components[0].id="copied-nano".into();assert!(SceneVm::validate_edit_sizes(Some(&old),&changed).is_err());
 changed=old.clone();changed.components[0].width=160.;changed.components[0].height=80.;changed.components[0].variant=Some(SizeVariant::Mini);assert!(SceneVm::validate_edit_sizes(Some(&old),&changed).is_ok());assert_eq!(bytes,b.export().unwrap());
}
#[test]
fn untouched_nano_survives_another_widget_edit_and_physical_logical_minimum_is_enforced(){
 let b=fixture(80.,40.,SizeVariant::Nano);let mut old=Scene::parse(&b.source).unwrap();let mut text=old.components[0].clone();text.id="other".into();text.component="text.label".into();old.components.push(text);
 let mut next=old.clone();next.components[1].width+=1.;assert!(SceneVm::validate_edit_sizes(Some(&old),&next).is_ok());
 let mut b=fixture(160.,80.,SizeVariant::Mini);let mut scene=Scene::parse(&b.source).unwrap();
 scene.canvas.grid.mode=GridMode::Logical;scene.canvas.grid.enabled=true;scene.canvas.grid.columns=24;scene.canvas.grid.rows=6;scene.canvas.grid.gap=8;
 // At origin0, k cells span round(k*(length-gap)/count)-gap.
 // gap8: 2x1 cells are151x68; mini needs ceil((160+8)/79.666)=3
 // columns and ceil((80+8)/75.666)=2 rows, yielding231x143.
 let gap=scene.canvas.grid.gap as f64;
 let pitch_x=(scene.canvas.width as f64-gap)/scene.canvas.grid.columns as f64;
 let pitch_y=(scene.canvas.height as f64-gap)/scene.canvas.grid.rows as f64;
 scene.components[0].cell=Some(trofeo_lcd::studio::model::CellRect{col:0,row:0,columns:2,rows:1});
 b.source=toml::to_string(&scene).unwrap();let parsed=Scene::parse(&b.source).unwrap();
 assert_eq!(parsed.components[0].width,(2.*pitch_x).round() as f32-gap as f32);
 assert_eq!(parsed.components[0].height,pitch_y.round() as f32-gap as f32);
 assert!(SceneVm::validate_edit_sizes(None,&parsed).is_err());
 let columns=((pet::MINIMUM_SIZE[0] as f64+gap)/pitch_x).ceil() as u32;
 let rows=((pet::MINIMUM_SIZE[1] as f64+gap)/pitch_y).ceil() as u32;
 let cell=scene.components[0].cell.as_mut().unwrap();cell.columns=columns;cell.rows=rows;
 b.source=toml::to_string(&scene).unwrap();let parsed=Scene::parse(&b.source).unwrap();
 assert_eq!(parsed.components[0].width,(columns as f64*pitch_x).round() as f32-gap as f32);
 assert_eq!(parsed.components[0].height,(rows as f64*pitch_y).round() as f32-gap as f32);
 assert!(parsed.components[0].width>=160.&&parsed.components[0].height>=80.);
 assert!(SceneVm::validate_edit_sizes(None,&parsed).is_ok());
}
