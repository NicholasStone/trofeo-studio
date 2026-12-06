#![cfg(feature = "studio")]
use std::collections::BTreeMap;
use serde_json::{json, Value};
use trofeo_lcd::studio::{lua::{descriptors, SceneVm}, model::{Scene, GridMode, SizeVariant}, project::Bundle, render::{Renderer, png}};

fn fixture(component: &str, variant: SizeVariant, width: f32, height: f32) -> (Bundle, SceneVm, BTreeMap<String,Value>) {
    let mut b=Bundle::zen();
    let mut scene=Scene::parse(&b.source).unwrap();
    scene.canvas.grid.mode=GridMode::Pixel; scene.canvas.grid.enabled=false;
    scene.components.truncate(1);
    let c=&mut scene.components[0]; c.cell=None; c.x=0.; c.y=0.; c.width=width; c.height=height;
    c.component=component.into(); c.variant=Some(variant); c.props.clear(); c.bindings=descriptors(&b).unwrap()[component].inputs.keys().map(|k|(k.clone(),"@default".into())).collect();
    b.source=toml::to_string(&scene).unwrap();
    let data=BTreeMap::from([
        ("clock.time".into(),json!("22:08")), ("clock.date".into(),json!("12月02日 周三")), ("clock.parts".into(),json!([22,8,30])),
        ("weather.locations".into(),trofeo_lcd::studio::weather::demo(&["上海".into()])),
        ("media.lyrics".into(),json!((0..20).map(|i|json!({"time":i*5,"text":format!("原创示例歌词第{i}行\nExample translation {i}")})).collect::<Vec<_>>())),
        ("media.lyrics_status".into(),json!("synced")), ("media.position".into(),json!(45.)), ("media.state".into(),json!("paused")),
    ]);
    let vm=SceneVm::new(&b).unwrap(); (b,vm,data)
}
#[test]
fn responsive_components_render_every_tier_at_wide_standard_and_tall_sizes() {
    let mut r=Renderer::new().unwrap();
    let out=std::env::var_os("TROFEO_V011_ARTIFACTS").map(std::path::PathBuf::from);
    if let Some(p)=&out {std::fs::create_dir_all(p).unwrap();}
    for (variant,base) in [(SizeVariant::Nano,(80_f32,40_f32)),(SizeVariant::Mini,(160.,80.)),(SizeVariant::Normal,(240.,160.)),(SizeVariant::Large,(480.,320.))] {
        for (shape,(w,h)) in [("wide",(base.0*2.,base.1*0.7)),("standard",base),("tall",(base.0*0.75,(base.1*2.).min(440.)))] {
            for component in ["clock.card","clock.analog","weather.current","media.lyrics"] {
                let (b,vm,data)=fixture(component,variant,w,h);
                let rendered=r.render(&vm,&b,&data,0.,0.).unwrap();
                assert!(rendered.errors.is_empty(),"{component} {variant:?} {shape}: {:?}",rendered.errors);
                let nodes=vm.widgets[0].nodes(&data,0.,0.).unwrap();
                for node in &nodes {
                    if node["type"]=="text" {
                        let x=node["x"].as_f64().unwrap(); let y=node["y"].as_f64().unwrap();
                        assert!(x>=0. && x<w as f64 && y>=-1. && y<h as f64,"{component} {variant:?} {shape}: {node}");
                        assert!(node["width"].as_f64().unwrap()>0.);
                    }
                }
                if let Some(out)=&out {std::fs::write(out.join(format!("{component}-{variant:?}-{shape}.png")),png(&rendered.pixmap).unwrap()).unwrap();}
            }
        }
    }
}
#[test]
fn aspect_threshold_and_lyric_height_change_layout_without_changing_variant() {
    for (w,inline) in [(219.,false),(220.,true),(221.,true)] {
        let (_,vm,data)=fixture("clock.card",SizeVariant::Normal,w,100.);
        let nodes=vm.widgets[0].nodes(&data,0.,0.).unwrap();
        assert_eq!(nodes[0]["y"]==0,inline);
        assert_eq!(vm.widgets[0].instance.variant,Some(SizeVariant::Normal));
    }
    let counts=[80.,160.,400.].map(|h|{
        let (_,vm,data)=fixture("media.lyrics",SizeVariant::Normal,400.,h);
        vm.widgets[0].nodes(&data,0.,0.).unwrap().iter().filter(|n|n["text"].as_str().is_some_and(|t|t.starts_with("原创"))).count()
    });
    assert!(counts[0]<counts[1] && counts[1]<counts[2],"{counts:?}");
    for w in [219.,220.,221.] {
        let (b,vm,data)=fixture("weather.current",SizeVariant::Normal,w,100.);
        assert!(Renderer::new().unwrap().render(&vm,&b,&data,0.,0.).unwrap().errors.is_empty());
    }
}

#[test]
fn weather_portrait_redesign_keeps_hero_and_optional_details_inside_the_card() {
    let output=std::env::var_os("TROFEO_WEATHER_ARTIFACTS").map(std::path::PathBuf::from);
    if let Some(dir)=&output {std::fs::create_dir_all(dir).unwrap();}
    let mut renderer=Renderer::new().unwrap();
    for (label,variant,w,h) in [("device",SizeVariant::Mini,191.,295.),("normal",SizeVariant::Normal,231.,371.),("large",SizeVariant::Large,311.,447.)] {
        for palette in ["macos-dark","macos-light"] {
            for state in ["ok","night","stale","loading","unavailable"] {
                for show_icon in [true,false] {
                    let (mut b,_,mut data)=fixture("weather.current",variant,w,h);
                    let mut scene=Scene::parse(&b.source).unwrap();
                    scene.theme.as_mut().unwrap().palette=palette.into();
                    scene.components[0].props.insert("show_icon".into(),json!(show_icon));
                    b.source=toml::to_string(&scene).unwrap();
                    let mut weather=data["weather.locations"][0].clone();
                    weather["name"]=json!("上海");weather["status"]=json!(state);
                    weather["source"]=json!("CMA · Open-Meteo");weather["updated"]=json!("2026-12-05T18:00");
                    if state=="night" {weather["code"]=json!(1);weather["is_day"]=json!(false);weather["description"]=json!("大部晴朗");weather["status"]=json!("ok");}
                    if matches!(state,"loading"|"unavailable") {
                        for key in ["temperature","feels_like","humidity","wind","code","description"] {weather.as_object_mut().unwrap().remove(key);}
                        weather["daily"]=json!([]);
                    } else {weather["temperature"]=json!(20.);weather["feels_like"]=json!(21.);}
                    data.insert("weather.locations".into(),json!([weather]));
                    let vm=SceneVm::new(&b).unwrap();let nodes=vm.widgets[0].nodes(&data,0.,0.).unwrap();
                    let texts=nodes.iter().filter_map(|n|n["text"].as_str()).collect::<Vec<_>>().join("\n");
                    assert!(texts.contains("上海"));
                    for n in &nodes {
                        if n["type"]=="line" {
                            for point in n["points"].as_array().unwrap() {
                                assert!(point[0].as_f64().unwrap()>=0. && point[0].as_f64().unwrap()<=w as f64);
                                assert!(point[1].as_f64().unwrap()>=0. && point[1].as_f64().unwrap()<=h as f64);
                            }
                        } else {
                            let (x,y,nw,nh)=(n["x"].as_f64().unwrap(),n["y"].as_f64().unwrap(),n["width"].as_f64().unwrap(),n["height"].as_f64().unwrap());
                            assert!(x>=0. && y>=0. && nw>0. && nh>0. && x+nw<=w as f64+0.01 && y+nh<=h as f64+0.01,"{label}/{state}: {n}");
                        }
                    }
                    let hero=nodes.iter().find(|n|n["type"]=="text"&&n["font_size"].as_f64().unwrap()>=50.).unwrap();
                    if matches!(state,"ok"|"night"|"stale") {
                        assert_eq!(hero["text"],json!("20°"));
                        assert!(texts.contains("体感 21°")&&texts.contains("最高")&&texts.contains("最低"));
                    } else {
                        assert_eq!(hero["text"],json!("--"));
                        assert!(!texts.contains("体感")&&!texts.contains("湿度")&&!texts.contains("最高"));
                    }
                    assert_eq!(texts.contains("更新延迟"),state=="stale");
                    assert_eq!(nodes.iter().any(|n|n["type"]!="text"),show_icon);
                    let rendered=renderer.render(&vm,&b,&data,0.,0.).unwrap();assert!(rendered.errors.is_empty());
                    if let Some(dir)=&output {
                        if show_icon {std::fs::write(dir.join(format!("{label}-{palette}-{state}.png")),png(&rendered.pixmap).unwrap()).unwrap();}
                    }
                }
            }
        }
    }
}

fn glass_fixture(variant: SizeVariant,width: f32,height: f32)->(Bundle,SceneVm,BTreeMap<String,Value>) {
    let (mut b,_,data)=fixture("clock.card",variant,width,height);
    b.scripts.insert("backdrop.lua".into(),r##"return {api_version=1,id="test.backdrop",name="测试背景",render=function(c)
        local n={} for x=0,c.size.width,12 do n[#n+1]={type="rect",x=x,y=0,width=6,height=c.size.height,fill=c.time.elapsed<1 and "#AD4A20" or "#2065BD"} end return n end}"##.into());
    let mut scene=Scene::parse(&b.source).unwrap();
    let mut under=scene.components[0].clone();under.id="under".into();under.component="test.backdrop".into();under.width=1920.;under.height=462.;under.props.clear();under.bindings.clear();under.background=Some("#242630".into());
    scene.components.insert(0,under);
    scene.components[1].background=Some("#121217".into());scene.components[1].frosted_glass=true;
    b.source=toml::to_string(&scene).unwrap();let vm=SceneVm::new(&b).unwrap();(b,vm,data)
}
#[test]
fn frosted_background_respects_tiers_theme_alpha_corners_and_idle_freeze() {
    let out=std::env::var_os("TROFEO_V011_ARTIFACTS").map(std::path::PathBuf::from);
    if let Some(p)=&out {std::fs::create_dir_all(p).unwrap();}
    for variant in [SizeVariant::Nano,SizeVariant::Mini,SizeVariant::Normal,SizeVariant::Large] {
        for palette in ["macos-dark","macos-light"] {
            let (mut b,_,data)=glass_fixture(variant,320.,160.);
            let mut s=Scene::parse(&b.source).unwrap();s.theme.as_mut().unwrap().palette=palette.into();s.components[1].corner_radii=Some([0.,12.,24.,8.]);s.components[1].show_border=false;
            b.source=toml::to_string(&s).unwrap();let vm=SceneVm::new(&b).unwrap();let mut r=Renderer::new().unwrap();
            let first=r.render(&vm,&b,&data,0.,0.083).unwrap();assert!(first.errors.is_empty());
            let active=r.render(&vm,&b,&data,1.,0.083).unwrap();assert_ne!(first.pixmap.pixel(50,50),active.pixmap.pixel(50,50));
            let idle=r.render(&vm,&b,&data,0.,0.5).unwrap();assert_eq!(idle.pixmap.pixel(50,50),active.pixmap.pixel(50,50));
            let mut other=b.clone();let mut other_scene=s.clone();other_scene.name="Unapplied draft".into();other.source=toml::to_string(&other_scene).unwrap();
            let other_vm=SceneVm::new(&other).unwrap();r.render(&other_vm,&other,&data,0.,0.083).unwrap();
            assert_eq!(r.render(&vm,&b,&data,0.,0.5).unwrap().pixmap.pixel(50,50),active.pixmap.pixel(50,50),"draft and playback must keep separate idle caches");
            if let Some(out)=&out {std::fs::write(out.join(format!("glass-{variant:?}-{palette}.png")),png(&first.pixmap).unwrap()).unwrap();std::fs::write(out.join(format!("glass-{variant:?}-{palette}.jpg")),trofeo_lcd::studio::render::jpeg(&first.pixmap,85).unwrap().as_slice()).unwrap();}
            s.components[1].background=Some("#12121700".into());b.source=toml::to_string(&s).unwrap();let vm=SceneVm::new(&b).unwrap();let transparent=r.render(&vm,&b,&data,0.,0.083).unwrap().pixmap;
            s.components[1].frosted_glass=false;b.source=toml::to_string(&s).unwrap();let vm=SceneVm::new(&b).unwrap();assert_eq!(transparent.data(),r.render(&vm,&b,&data,0.,0.083).unwrap().pixmap.data());
        }
    }
}
#[test] #[ignore="Release-mode 60-frame performance measurement; no USB"]
fn frosted_dynamic_frame_budget() {
    let (mut b,_,data)=glass_fixture(SizeVariant::Large,440.,400.);
    let mut s=Scene::parse(&b.source).unwrap();
    let original=s.components[1].clone();
    s.components.truncate(1);
    for i in 0..4 {let mut c=original.clone();c.id=format!("glass{i}");c.x=16.+i as f32*474.;c.y=24.;s.components.push(c);}
    let mut results=Vec::new();
    for enabled in [false,true] {
        for c in s.components.iter_mut().skip(1) {c.frosted_glass=enabled;}
        b.source=toml::to_string(&s).unwrap();let vm=SceneVm::new(&b).unwrap();let mut r=Renderer::new().unwrap();
        let mut render=Vec::new();let mut encode=Vec::new();let mut total=Vec::new();
        for frame in 0..65 {
            let start=std::time::Instant::now();let image=r.render(&vm,&b,&data,(frame%2) as f64,1./12.).unwrap();let rt=start.elapsed().as_secs_f64()*1000.;
            let start_encode=std::time::Instant::now();let jpg=trofeo_lcd::studio::render::jpeg(&image.pixmap,85).unwrap();let et=start_encode.elapsed().as_secs_f64()*1000.;
            if frame>=5 {render.push(rt);encode.push(et);total.push(rt+et);}
            if frame==64 {if let Some(dir)=std::env::var_os("TROFEO_V011_ARTIFACTS") {let dir=std::path::Path::new(&dir);std::fs::create_dir_all(dir).unwrap();std::fs::write(dir.join(format!("glass-benchmark-{enabled}.png")),png(&image.pixmap).unwrap()).unwrap();std::fs::write(dir.join(format!("glass-benchmark-{enabled}.jpg")),jpg.as_slice()).unwrap();}}
        }
        total.sort_by(f64::total_cmp);let avg=|v:&Vec<f64>|v.iter().sum::<f64>()/v.len() as f64;
        results.push(json!({"frosted_glass":enabled,"frames":60,"render_ms":avg(&render),"encode_ms":avg(&encode),"total_ms":avg(&total),"p95_ms":total[56],"max_ms":total[59]}));
        assert!(total[56]<1000./12.,"12fps budget exceeded: {:?}",results.last());
    }
    if let Some(dir)=std::env::var_os("TROFEO_V011_ARTIFACTS") {std::fs::write(std::path::Path::new(&dir).join("glass-benchmark.json"),serde_json::to_vec_pretty(&results).unwrap()).unwrap();}
    println!("{}",json!(results));
}
