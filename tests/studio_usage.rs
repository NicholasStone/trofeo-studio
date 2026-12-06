#![cfg(feature = "studio")]
use serde_json::{json, Value};
use std::{collections::BTreeMap, fs};
use trofeo_lcd::studio::{
    lua::{descriptors, SceneVm},
    model::{GridMode, Scene, SizeVariant},
    project::Bundle,
    render::{png, rotate_output, Renderer},
    theme::{Selection, Style},
    usage,
};

fn bundle() -> Bundle {
    let mut b = Bundle::zen();
    let mut s = Scene::parse(&b.source).unwrap();
    s.canvas.grid.mode = GridMode::Pixel;
    s.canvas.grid.enabled = false;
    s.canvas.width = 520;
    s.canvas.height = 360;
    let mut c = s.components[0].clone();
    c.component = "usage.subscription".into();
    c.props.clear();
    c.bindings = BTreeMap::from([("providers".into(), "@default".into())]);
    c.cell = None;
    c.x = 10.;
    c.y = 10.;
    c.width = 480.;
    c.height = 320.;
    c.variant = Some(SizeVariant::Large);
    c.background = Some("#121217".into());
    s.components = vec![c];
    b.source = toml::to_string_pretty(&s).unwrap();
    b
}
fn synthetic() -> Value {
    // Fictional product/percentages only. Identity appears solely in parser input, never output.
    let raw = json!({"accountId":"FICTIONAL-ACCOUNT-DO-NOT-EXPORT","rateLimits":{},"rateLimitsByLimitId":{
        "codex":{"planType":"plus","primary":{"usedPercent":27,"windowDurationMins":300,"resetsAt":2000000000},"secondary":{"usedPercent":78,"windowDurationMins":10080,"resetsAt":2000100000}},
        "codex_spark":{"planType":"plus","limitId":"spark","primary":{"usedPercent":48,"windowDurationMins":43200,"resetsAt":2000200000},"secondary":{"usedPercent":9,"windowDurationMins":37,"resetsAt":2000300000}},
        "fictional-bucket-3":{"primary":{"usedPercent":18,"windowDurationMins":60},"secondary":{"usedPercent":0,"windowDurationMins":120}},
        "fictional-bucket-4":{"primary":{"usedPercent":100,"windowDurationMins":180},"secondary":{"usedPercent":1,"windowDurationMins":240}}
    }});
    let mut parsed = usage::parse_codex(&serde_json::to_vec(&raw).unwrap(), 1900000000).unwrap();
    parsed.plan = "虚构测试套餐".into();
    parsed.message = "合成测试 · 所有百分比均为虚构".into();
    json!([parsed])
}
#[test]
fn optional_library_leaves_existing_project_bytes_and_instances_unchanged() {
    let b = Bundle::zen();
    let before = b.export().unwrap();
    let source = b.source.clone();
    let scripts = b.scripts.clone();
    assert!(!b.scripts.contains_key("subscription_usage.lua"));
    let d = descriptors(&b).unwrap();
    assert_eq!(
        d["usage.subscription"].inputs["providers"]
            .default_binding
            .as_deref(),
        Some("usage.providers")
    );
    let vm = SceneVm::new(&b).unwrap();
    assert!(vm.usage_requests().is_empty());
    assert_eq!(before, b.export().unwrap());
    assert_eq!(source, b.source);
    assert_eq!(scripts, b.scripts);
    // Project-owned Lua wins, including its original file bytes, without a migration.
    let mut custom = b.clone();
    custom.scripts.insert(
        "custom.lua".into(),
        usage::LUA.replace("name=\"订阅用量\"", "name=\"定制订阅\""),
    );
    assert_eq!(
        descriptors(&custom).unwrap()["usage.subscription"].name,
        "定制订阅"
    );
}
#[test]
fn requests_only_from_visible_enabled_bound_components_and_multiscene_roundtrip() {
    let mut b = bundle();
    assert_eq!(SceneVm::new(&b).unwrap().usage_requests().len(), 1);
    for mode in ["invisible", "disabled", "unbound", "different"] {
        let mut s = Scene::parse(&b.source).unwrap();
        match mode {
            "invisible" => s.components[0].visible = false,
            "disabled" => {
                s.components[0].props.insert("enabled".into(), json!(false));
            }
            "unbound" => s.components[0].bindings.clear(),
            _ => {
                s.components[0]
                    .bindings
                    .insert("providers".into(), "external.fixture.array".into());
            }
        }
        let mut trial = b.clone();
        trial.source = toml::to_string(&s).unwrap();
        assert!(SceneVm::new(&trial).unwrap().usage_requests().is_empty());
    }
    let mut project = b.scene_project();
    project.scenes.push(trofeo_lcd::studio::scenes::Entry {
        id: "empty".into(),
        name: "无订阅".into(),
        source: Bundle::zen().source,
    });
    b.scenes = Some(project);
    let bytes = b.export().unwrap();
    let recovered = Bundle::import(&bytes).unwrap();
    assert!(b.same_project(&recovered));
    assert_eq!(bytes, recovered.export().unwrap());
    assert!(SceneVm::new(&recovered.scene_bundle("empty").unwrap())
        .unwrap()
        .usage_requests()
        .is_empty());
    assert_eq!(
        SceneVm::new(&recovered.scene_bundle("default").unwrap())
            .unwrap()
            .usage_requests()[0]
            .interval,
        300
    );
    assert!(!String::from_utf8_lossy(&bytes).contains("FICTIONAL-ACCOUNT"));
}
#[test]
fn scenevm_pixels_nodes_four_variants_themes_rotations_empty_stale_multibucket_and_long_text() {
    let out = std::env::var_os("TROFEO_TEST_OUTPUT").map(std::path::PathBuf::from);
    if let Some(p) = &out {
        fs::create_dir_all(p).unwrap();
        fs::write(
            p.join("synthetic-providers.json"),
            serde_json::to_vec_pretty(&synthetic()).unwrap(),
        )
        .unwrap();
    }
    let mut renderer = Renderer::new().unwrap();
    let base = bundle();
    let mut metrics = vec![];
    for (label, variant, w, h) in [
        ("nano", SizeVariant::Nano, 80., 40.),
        ("mini", SizeVariant::Mini, 160., 80.),
        ("normal", SizeVariant::Normal, 320., 160.),
        ("large", SizeVariant::Large, 480., 320.),
    ] {
        for palette in ["macos-dark", "macos-light"] {
            for state in ["empty", "ok", "stale", "long"] {
                let mut b = base.clone();
                let mut s = Scene::parse(&b.source).unwrap();
                s.theme = Some(Selection {
                    palette: palette.into(),
                    style: Style::Macos,
                });
                let c = &mut s.components[0];
                c.width = w;
                c.height = h;
                c.variant = Some(variant);
                c.background = None;
                c.props.insert("show_reset".into(), json!(false));
                b.source = toml::to_string(&s).unwrap();
                let mut providers = if state == "empty" {
                    json!([])
                } else {
                    synthetic()
                };
                if state == "stale" {
                    providers[0]["stale"] = json!(true);
                    providers[0]["status"] = json!("stale");
                    providers[0]["message"] = json!("合成查询超时；保留上次成功值");
                }
                if state == "long" {
                    providers[0]["plan"] = json!("虚构套餐长文本".repeat(50));
                    providers[0]["windows"][0]["name"] = json!("虚构窗口长文本".repeat(50));
                    providers[0]["message"] = json!("虚构消息".repeat(100));
                }
                let data = BTreeMap::from([("usage.providers".into(), providers.clone())]);
                let vm = SceneVm::new(&b).unwrap();
                let nodes = vm.widgets[0].nodes(&data, 0., 0.).unwrap();
                assert!(!nodes.is_empty());
                for n in &nodes {
                    let x = n["x"].as_f64().unwrap();
                    let y = n["y"].as_f64().unwrap();
                    let nw = n["width"].as_f64().unwrap();
                    let nh = n["height"].as_f64().unwrap();
                    assert!(
                        x >= 0.
                            && y >= 0.
                            && nw >= 0.
                            && nh >= 0.
                            && x + nw <= w as f64 + 0.1
                            && y + nh <= h as f64 + 0.1,
                        "{label}/{state}: {n}"
                    );
                }
                let text = nodes
                    .iter()
                    .filter_map(|n| n["text"].as_str())
                    .collect::<Vec<_>>()
                    .join(" ");
                if state == "empty" {
                    assert!(!text.contains("0%") && !text.contains("100%"));
                }
                if state == "stale" {
                    assert!(text.contains(if variant==SizeVariant::Nano {"过期"} else {"STALE"}));
                }
                if state == "ok" {
                    if variant == SizeVariant::Nano {
                        assert!(text.contains("0%") && text.contains(if variant==SizeVariant::Nano {"余"} else {"剩余"}));
                    } else {
                        // 圆环主读数取最长/最短时长，中间窗口才按 used 排序。
                        assert!(text.contains("37分钟") && !text.contains("重置"));
                        if variant != SizeVariant::Mini { assert!(text.contains("30天")); }
                    }
                    if variant == SizeVariant::Large {
                        assert!(text.contains("30天") && text.contains("3小时") && text.contains("+3"));
                    }
                }
                let rendered = renderer.render(&vm, &b, &data, 0., 0.).unwrap();
                assert!(rendered.errors.is_empty(), "{:?}", rendered.errors);
                let bg = rendered.pixmap.pixel(0, 0).unwrap();
                assert!(
                    (12..h as u32 + 8).any(|y| (12..w as u32 + 8).any(|x| rendered
                        .pixmap
                        .pixel(x, y)
                        .unwrap()
                        != bg))
                );
                for rotation in [0, 90, 180, 270] {
                    let pm = rotate_output(&rendered.pixmap, rotation);
                    let expected = if rotation == 90 || rotation == 270 {
                        (360, 520)
                    } else {
                        (520, 360)
                    };
                    assert_eq!((pm.width(), pm.height()), expected);
                    if let Some(p) = &out {
                        fs::write(
                            p.join(format!("{label}-{palette}-{state}-r{rotation}.png")),
                            png(&pm).unwrap(),
                        )
                        .unwrap();
                    }
                    metrics.push(json!({"variant":label,"palette":palette,"state":state,"rotation":rotation,"nodes":nodes.len()}));
                }
                // Used/remaining are independent settings with the same bounded layout.
                let mut used = Scene::parse(&b.source).unwrap();
                used.components[0]
                    .props
                    .insert("display".into(), json!("已用"));
                b.source = toml::to_string(&used).unwrap();
                let vm = SceneVm::new(&b).unwrap();
                assert!(renderer
                    .render(&vm, &b, &data, 0., 0.)
                    .unwrap()
                    .errors
                    .is_empty());
            }
        }
    }
    if let Some(p) = out {
        fs::write(
            p.join("pixels.json"),
            serde_json::to_vec_pretty(&metrics).unwrap(),
        )
        .unwrap();
    }
}

#[test]
fn codexbar_requests_sanitized_scenevm_four_variants_and_snapshot_privacy() {
    let raw=json!([{"provider":"claude","account":"SCENE-FICTIONAL@example.invalid","displayName":"PRIVATE-SCENE","source":"oauth","usage":{"updatedAt":"2030-03-17T17:46:40Z","planObservation":{"rawPlan":"pro"},"primary":{"usedPercent":31,"windowMinutes":300},"secondary":{"usedPercent":67,"windowMinutes":10080}}}]);
    let parsed=usage::parse_codexbar(&serde_json::to_vec(&raw).unwrap(),"claude",1900000000).unwrap();
    let values=BTreeMap::from([("usage.providers".into(),json!([parsed]))]);
    let out=std::env::var_os("TROFEO_TEST_OUTPUT").map(std::path::PathBuf::from);
    if let Some(out)=&out {fs::create_dir_all(out).unwrap();fs::write(out.join("synthetic-codexbar.json"),serde_json::to_vec_pretty(&values["usage.providers"]).unwrap()).unwrap();}
    let mut renderer=Renderer::new().unwrap();
    for (label,variant,w,h) in [("nano",SizeVariant::Nano,80.,40.),("mini",SizeVariant::Mini,160.,80.),("normal",SizeVariant::Normal,320.,160.),("large",SizeVariant::Large,480.,320.)] {
        let mut b=bundle();let mut s=Scene::parse(&b.source).unwrap();let c=&mut s.components[0];c.props.insert("source".into(),json!("CodexBar"));c.props.insert("provider".into(),json!("claude"));c.width=w;c.height=h;c.variant=Some(variant);
        b.source=toml::to_string_pretty(&s).unwrap();let original=b.export().unwrap();let vm=SceneVm::new(&b).unwrap();
        assert_eq!(vm.usage_requests()[0].source,"codexbar");assert_eq!(vm.usage_requests()[0].provider,"claude");
        let nodes=vm.widgets[0].nodes(&values,0.,0.).unwrap();let text=serde_json::to_string(&nodes).unwrap();
        assert_eq!(text.contains("Claude"),!matches!(variant,SizeVariant::Nano|SizeVariant::Mini));assert!(!text.contains("PRIVATE")&&!text.contains("SCENE-FICTIONAL"));
        let result=renderer.render(&vm,&b,&values,0.,0.).unwrap();assert!(result.errors.is_empty());
        if let Some(out)=&out {fs::write(out.join(format!("codexbar-{label}.png")),png(&result.pixmap).unwrap()).unwrap();}
        assert_eq!(original,b.export().unwrap());let recovered=Bundle::import(&original).unwrap();assert!(b.same_project(&recovered));
        s.components[0].props.insert("enabled".into(),json!(false));b.source=toml::to_string_pretty(&s).unwrap();assert!(SceneVm::new(&b).unwrap().usage_requests().is_empty());
        s.components[0].visible=false;b.source=toml::to_string_pretty(&s).unwrap();assert!(SceneVm::new(&b).unwrap().usage_requests().is_empty());
    }
}

#[test]
fn codexbar_extensions_four_variants_balance_is_money_not_percentage() {
    let out=std::env::var_os("TROFEO_TEST_OUTPUT").map(std::path::PathBuf::from);
    let mut renderer=Renderer::new().unwrap();
    for provider in ["kimi","opencodego","deepseek"] {
        let primary=if provider=="deepseek" {json!({"usedPercent":0,"resetDescription":"¥23.45 (Paid: ¥20.00 / Granted: ¥3.45 PRIVATE)"})}
            else {json!({"usedPercent":37.25,"windowMinutes":300})};
        let raw=json!([{"provider":provider,"account":"PRIVATE@example.invalid","usage":{"updatedAt":"2030-03-17T17:46:40Z","primary":primary}}]);
        let parsed=usage::parse_codexbar(&serde_json::to_vec(&raw).unwrap(),provider,1900000000).unwrap();
        for (label,variant,w,h) in [("nano",SizeVariant::Nano,80.,40.),("mini",SizeVariant::Mini,160.,80.),("normal",SizeVariant::Normal,320.,160.),("large",SizeVariant::Large,480.,320.)] {
            for state in ["ok","stale","disabled"] {
                let mut b=bundle();let mut s=Scene::parse(&b.source).unwrap();
                let c=&mut s.components[0];c.width=w;c.height=h;c.variant=Some(variant);
                c.props=BTreeMap::from([("source".into(),json!("CodexBar")),("provider".into(),json!(provider)),("enabled".into(),json!(state!="disabled"))]);
                b.source=toml::to_string_pretty(&s).unwrap();let original=b.export().unwrap();
                let vm=SceneVm::new(&b).unwrap();
                assert_eq!(vm.usage_requests().len(),if state=="disabled" {0} else {1});
                for display in ["剩余","已用"] {
                    s.components[0].props.insert("display".into(),json!(display));b.source=toml::to_string(&s).unwrap();
                    let vm=SceneVm::new(&b).unwrap();
                    let mut p=parsed.clone();p.stale=state=="stale";
                    let values=BTreeMap::from([("usage.providers".into(),json!([p]))]);
                    let nodes=vm.widgets[0].nodes(&values,0.,0.).unwrap();let serialized=serde_json::to_string(&nodes).unwrap();
                    assert!(!serialized.contains("PRIVATE")&&!serialized.contains("Paid")&&!serialized.contains('@'));
                    if state=="stale" {assert!(serialized.contains(if variant==SizeVariant::Nano {"过期"} else {"STALE"}));}
                    if state=="disabled" {assert!(!serialized.contains("23.45"));}
                    else if provider=="deepseek" {
                        assert!(serialized.contains("¥23.45"));assert!(!serialized.contains('%'));
                        assert!(nodes.iter().all(|n|n["type"]=="text"));
                    } else {
                        assert_eq!(serialized.contains('%'),matches!(variant,SizeVariant::Nano|SizeVariant::Mini));
                        if !matches!(variant,SizeVariant::Nano|SizeVariant::Mini) {assert!(serialized.contains("重置时间"));}
                    }
                    for n in &nodes {
                        let (x,y,nw,nh)=(n["x"].as_f64().unwrap(),n["y"].as_f64().unwrap(),n["width"].as_f64().unwrap(),n["height"].as_f64().unwrap());
                        assert!(x>=0. && y>=0. && nw>=0. && nh>=0. && x+nw<=w as f64+0.1 && y+nh<=h as f64+0.1,"{provider}/{label}/{state}: {n}");
                    }
                    let rendered=renderer.render(&vm,&b,&values,0.,0.).unwrap();assert!(rendered.errors.is_empty());
                    if let Some(out)=&out {if state=="ok" && display=="剩余" {fs::create_dir_all(out).unwrap();fs::write(out.join(format!("{provider}-{label}.png")),png(&rendered.pixmap).unwrap()).unwrap();}}
                }
                let recovered=Bundle::import(&original).unwrap();assert_eq!(recovered.export().unwrap(),original);
                // Even a valid Lua enum cannot widen another source's query boundary.
                for source in ["OpenUsage","Codex 原生"] {
                    s.components[0].props.insert("source".into(),json!(source));b.source=toml::to_string(&s).unwrap();
                    assert!(SceneVm::new(&b).unwrap().usage_requests().is_empty());
                }
            }
        }
    }
}

fn redesign_data(provider:&str)->Value {
    // Same 3/4-window and balance shapes used by provider-extend; fictional
    // amounts/timestamps. Every optional raw string is hostile on purpose.
    let primary=match provider {
        "kimi"=>json!({"usedPercent":0,"windowMinutes":10080,"resetsAt":"2030-03-18T00:00:00Z"}),
        "deepseek"=>json!({"usedPercent":0,"resetDescription":"¥23.45 (Paid: ¥20.00 / Granted: ¥3.45)"}),
        _=>json!({"usedPercent":0,"windowMinutes":300}),
    };
    let raw=json!([{"provider":provider,"account":"PRIVATE@example.invalid","identity":{"accountID":"PRIVATE"},"displayName":"PRIVATE","pace":{"primary":{"stage":"onTrack","expectedUsedPercent":0,"deltaPercent":0,"willLastToReset":true,"summary":"PRIVATE@example.invalid"}},"usage":{
        "updatedAt":"2030-03-17T17:46:40Z","primary":primary,
        "secondary":if provider=="deepseek" {Value::Null} else {json!({"usedPercent":if provider=="kimi" {0.} else {0.83},"windowMinutes":if provider=="kimi" {300} else {10080},"resetsAt":"2030-03-18T00:00:00Z"})},
        "tertiary":if provider=="opencodego" {json!({"usedPercent":2.37,"windowMinutes":43200,"resetsAt":"2030-03-18T00:00:00Z"})} else {Value::Null},
        "extraRateWindows":if provider=="deepseek" {json!([])} else {json!([{"title":"PRIVATE","window":if provider=="kimi" {json!({"usedPercent":82.33,"windowMinutes":43200,"resetsAt":"2030-03-18T00:00:00Z"})} else {json!({"usedPercent":0,"resetsAt":"2030-03-18T00:00:00Z"})}}])},
        "details":[{"title":"Total usage","rows":[{"label":"Kimi Code","value":"PRIVATE","progress":{"used":0.25,"total":1}},{"label":"Other features","progress":{"used":0.5733,"total":1}}],"bars":{"PRIVATE":"PRIVATE"}},{"title":"Usage","rows":[{"label":"Requests","value":"9876"},{"label":"API keys","value":"PRIVATE"},{"label":"Top model","value":"PRIVATE@example.invalid"}],"line":{"PRIVATE":"PRIVATE"}}]
    }}]);
    let p=usage::parse_codexbar(&serde_json::to_vec(&raw).unwrap(),provider,1900000000).unwrap();
    let text=serde_json::to_string(&p).unwrap();for secret in ["PRIVATE","@","identity","displayName","accountID","API keys","Top model"] {assert!(!text.contains(secret),"{secret}");}
    json!([p])
}

#[test]
fn redesign_information_budget_all_switches_providers_sizes_states_and_displays() {
    let switches=["show_reset","show_updated","show_pace","show_source","show_breakdown","show_details"];
    for prop in switches {assert_eq!(descriptors(&bundle()).unwrap()["usage.subscription"].properties[prop].default,json!(prop=="show_reset"));}
    let mut cases=0;
    for provider in ["kimi","opencodego","deepseek"] {
        for (variant,w,h) in [(SizeVariant::Nano,80.,40.),(SizeVariant::Mini,160.,80.),(SizeVariant::Normal,320.,160.),(SizeVariant::Large,480.,320.),(SizeVariant::Normal,320.,308.)] {
            for state in ["ok","stale","disabled","waiting","unavailable"] {
                for display in ["剩余","已用"] {
                    for mask in 0..64 {
                        let mut b=bundle();let mut scene=Scene::parse(&b.source).unwrap();let c=&mut scene.components[0];
                        c.width=w;c.height=h;c.variant=Some(variant);c.props.insert("source".into(),json!("CodexBar"));c.props.insert("provider".into(),json!(provider));c.props.insert("display".into(),json!(display));c.props.insert("enabled".into(),json!(state!="disabled"));
                        for (i,key) in switches.iter().enumerate(){c.props.insert((*key).into(),json!(mask&(1<<i)!=0));}
                        b.source=toml::to_string(&scene).unwrap();let original=b.export().unwrap();let vm=SceneVm::new(&b).unwrap();assert_eq!(vm.usage_requests().len(),usize::from(state!="disabled"));
                        let mut p=redesign_data(provider);p[0]["stale"]=json!(state=="stale");
                        if ["waiting","unavailable"].contains(&state) {p[0]["status"]=json!(state);p[0]["windows"]=json!([]);p[0]["balances"]=json!([]);p[0]["metrics"]=json!([]);}
                        let nodes=vm.widgets[0].nodes(&BTreeMap::from([("usage.providers".into(),p)]),0.,0.).unwrap();let text=serde_json::to_string(&nodes).unwrap();
                        let compact=matches!(variant,SizeVariant::Nano|SizeVariant::Mini);let live=matches!(state,"ok"|"stale");let big=variant==SizeVariant::Large;
                        for n in &nodes {
                            let (x,y,nw,nh)=(n["x"].as_f64().unwrap(),n["y"].as_f64().unwrap(),n["width"].as_f64().unwrap(),n["height"].as_f64().unwrap());
                            assert!(x>=0. && y>=0. && nw>0. && nh>0. && x+nw<=w as f64+0.01 && y+nh<=h as f64+0.01,"{provider}/{variant:?}/{state}/{mask}: {n}");
                            if n["type"]=="text" { assert!(n["font_size"].as_f64().unwrap()>=if variant==SizeVariant::Nano {12.} else if variant==SizeVariant::Mini {14.} else {16.}); }
                        }
                        if live {let largest=nodes.iter().filter_map(|n|n["font_size"].as_f64()).fold(0.,f64::max);assert!(largest>=if !compact && provider!="deepseek" && mask&1!=0 {18.} else {match variant {SizeVariant::Nano=>20.,SizeVariant::Mini=>28.,SizeVariant::Normal=>32.,SizeVariant::Large=>44.}});}
                        assert_eq!(text.contains("重置时间"),live && !compact && provider!="deepseek" && mask&1!=0);
                        assert_eq!(text.contains("更新 "),live && big && mask&2!=0);
                        assert_eq!(text.contains("配速 ·"),live && !compact && provider!="deepseek" && mask&4!=0);
                        assert_eq!(text.contains("CLI可刷新"),live && big && mask&8!=0);
                        assert_eq!(text.contains("充值 "),live && big && provider=="deepseek" && mask&16!=0);
                        assert_eq!(text.contains("请求 ")||text.contains("代码 "),live && big && provider!="opencodego" && mask&32!=0);
                        assert!(!text.contains("账号1") && !text.contains("窗口1") && !text.contains("PRIVATE") && !text.contains('@'));
                        if compact {assert_eq!(nodes.iter().filter(|n| n["type"]=="text").count(),2);}
                        if state=="stale" {assert!(text.contains(if variant==SizeVariant::Nano {"过期"} else {"STALE"}));}
                        if state=="disabled" {assert!(text.contains("已关闭"));assert!(!text.contains("23.45")&&!text.contains('%'));}
                        if state=="waiting" {assert!(text.contains("待采集"));}
                        if live && provider=="deepseek" {assert!(text.contains("¥23.45")&&!text.contains('%'));}
                        assert_eq!(original,b.export().unwrap());cases+=1;
                    }
                }
            }
        }
    }
    assert_eq!(cases,9600);
}

#[test]
fn redesign_before_after_exact_same_synthetic_data_and_legacy_bundle_roundtrip() {
    let out=std::env::var_os("TROFEO_TEST_OUTPUT").map(std::path::PathBuf::from);let mut renderer=Renderer::new().unwrap();
    let legacy=include_str!("fixtures/subscription-usage-v0171.lua");
    for provider in ["kimi","opencodego","deepseek"] {
        let data=BTreeMap::from([("usage.providers".into(),redesign_data(provider))]);
        for (label,variant,w,h) in [("nano",SizeVariant::Nano,80.,40.),("mini",SizeVariant::Mini,160.,80.),("normal",SizeVariant::Normal,320.,160.),("large",SizeVariant::Large,480.,320.),("4x4",SizeVariant::Normal,320.,308.)] {
            let mut pictures=Vec::new();
            for (phase,script) in [("before",legacy),("after",usage::LUA),("options",usage::LUA)] {
                let mut b=bundle();let mut s=Scene::parse(&b.source).unwrap();s.canvas.width=w as u32;
                // Canvas height has a 64px minimum; nano is still an 80x40
                // component. Preview composition crops its exact component box.
                s.canvas.height=(h as u32).max(64);
                let c=&mut s.components[0];c.x=0.;c.y=0.;c.width=w;c.height=h;c.variant=Some(variant);c.props.insert("source".into(),json!("CodexBar"));c.props.insert("provider".into(),json!(provider));
                if phase=="options" {for prop in ["show_reset","show_updated","show_pace","show_source","show_breakdown","show_details"] {c.props.insert(prop.into(),json!(true));}}
                b.source=toml::to_string(&s).unwrap();b.scripts.insert("subscription_usage.lua".into(),script.into());
                let snapshot=b.export().unwrap();let vm=SceneVm::new(&b).unwrap();let rendered=renderer.render(&vm,&b,&data,0.,0.).unwrap();assert!(rendered.errors.is_empty());let bytes=png(&rendered.pixmap).unwrap();pictures.push(bytes.clone());
                let recovered=Bundle::import(&snapshot).unwrap();assert_eq!(recovered.scripts["subscription_usage.lua"].as_bytes(),script.as_bytes());assert_eq!(recovered.export().unwrap(),snapshot);
                if let Some(out)=&out {fs::create_dir_all(out).unwrap();fs::write(out.join(format!("{provider}-{label}-{phase}.png")),bytes).unwrap();fs::write(out.join(format!("{provider}-synthetic.json")),serde_json::to_vec_pretty(&data["usage.providers"]).unwrap()).unwrap();}
            }
            assert_ne!(pictures[0],pictures[1]);
        }
    }
}

#[test]
fn redesign_multiaccount_prefixes_and_stale_dont_hide_values() {
    let mut p=redesign_data("kimi");let mut second=p[0]["windows"][0].clone();second["name"]=json!("账号2 · 窗口1 · 7天");second["duration_minutes"]=json!(1);second["used_percent"]=json!(99.);second["remaining_percent"]=json!(1.);p[0]["windows"].as_array_mut().unwrap().push(second);p[0]["stale"]=json!(true);
    for variant in [SizeVariant::Nano,SizeVariant::Mini,SizeVariant::Normal,SizeVariant::Large] {
        let mut b=bundle();let mut s=Scene::parse(&b.source).unwrap();let c=&mut s.components[0];c.variant=Some(variant);c.props.insert("source".into(),json!("CodexBar"));c.props.insert("provider".into(),json!("kimi"));if variant==SizeVariant::Nano {c.width=80.;c.height=40.;}else if variant==SizeVariant::Mini {c.width=160.;c.height=80.;}
        c.props.insert("show_reset".into(),json!(false));
        b.source=toml::to_string(&s).unwrap();let vm=SceneVm::new(&b).unwrap();let text=serde_json::to_string(&vm.widgets[0].nodes(&BTreeMap::from([("usage.providers".into(),p.clone())]),0.,0.).unwrap()).unwrap();
        assert!(text.contains(if variant==SizeVariant::Nano {"过期"} else {"STALE"})&&text.contains("1%"));assert!(text.contains(if variant==SizeVariant::Nano {"2号"} else {"账号2"}));assert!(!text.contains("窗口1"));
    }
}

#[test]
fn rings_select_duration_extremes_fractions_geometry_and_fallbacks() {
    assert!(!usage::LUA.contains("track_color"));
    for (label,variant,w,h,cap) in [
        ("mini",SizeVariant::Mini,160.,80.,60.),
        ("normal",SizeVariant::Normal,320.,160.,84.),
        ("large",SizeVariant::Large,480.,320.,112.),
        ("4x4",SizeVariant::Normal,320.,308.,128.),
    ] {
        for display in ["剩余","已用"] {
            for case in ["extremes","single","one-known","unknown","equal"] {
                let mut b=bundle();
                let mut scene=Scene::parse(&b.source).unwrap();
                let c=&mut scene.components[0];c.width=w;c.height=h;c.variant=Some(variant);
                c.props.insert("display".into(),json!(display));
                c.props.insert("show_reset".into(),json!(false));
                if matches!(case,"single"|"one-known"|"unknown") {
                    c.props.insert("show_pace".into(),json!(true));
                }
                b.source=toml::to_string(&scene).unwrap();
                let mut p=synthetic();
                // 最高 used 故意在中间时长，避免错误地沿用旧排序选外环。
                let mut windows=vec![];
                for (i,(minutes,used)) in [(Some(300),31.),(Some(1440),99.),(Some(10080),67.),(None,99.)].into_iter().enumerate() {
                    let mut v=p[0]["windows"][0].clone();
                    v["name"]=json!(format!("窗口{}",i+1));v["duration_minutes"]=json!(minutes);
                    v["used_percent"]=json!(used);v["remaining_percent"]=json!(100.-used);
                    windows.push(v);
                }
                match case {
                    "single"=>windows.truncate(1),
                    "one-known"=>{windows.truncate(2);windows[1]["duration_minutes"]=Value::Null;},
                    "unknown"=>for v in &mut windows {v["duration_minutes"]=Value::Null;},
                    "equal"=>for v in &mut windows {v["duration_minutes"]=json!(300);},
                    _=>{},
                }
                p[0]["windows"]=json!(windows);
                let palette=trofeo_lcd::studio::theme::widget_palette(scene.theme.as_ref().unwrap());
                let nodes=SceneVm::new(&b).unwrap().widgets[0].nodes(&BTreeMap::from([("usage.providers".into(),p)]),0.,0.).unwrap();
                let rings=nodes.iter().filter(|n|n["type"]=="ring").collect::<Vec<_>>();
                let two=matches!(case,"extremes"|"equal");
                assert_eq!(rings.len(),if two {2} else {1},"{label}/{case}");
                if !two {
                    assert!(!nodes.iter().any(|n|n["text"].as_str().is_some_and(|s|s.starts_with("配速 ·"))));
                    assert!(!nodes.iter().any(|n|n["text"].as_str().is_some_and(|s|s.starts_with("重置"))));
                }
                let expected=match case {"extremes"=>vec![67.,31.],"unknown"=>vec![99.],"equal"=>vec![31.,99.],_=>vec![31.]};
                for (ring,used) in rings.iter().zip(expected) {
                    let fraction=if display=="已用" {used/100.} else {(100.-used)/100.};
                    assert!((ring["fraction"].as_f64().unwrap()-fraction).abs()<1e-9);
                    // 现有主题层会补轨道色；模板自身不覆盖它。
                    assert_eq!(ring["track_color"],json!(palette.track));
                }
                assert_eq!(rings[0]["color"],json!(palette.accent));
                let side=rings[0]["width"].as_f64().unwrap();
                assert_eq!(side,cap);
                let thick=(side*0.11).round().clamp(6.,12.);
                let gap=(side*0.055).round().max(3.);
                assert_eq!(rings[0]["thickness"].as_f64().unwrap(),thick);
                if two {
                    let inside=side-2.*(thick+gap);
                    assert_eq!(rings[1]["width"].as_f64().unwrap(),inside);
                    assert_eq!(rings[1]["thickness"].as_f64().unwrap(),(inside*0.13).round().clamp(5.,10.));
                    for axis in ["x","y"] {assert_eq!(rings[0][axis].as_f64().unwrap()+side/2.,rings[1][axis].as_f64().unwrap()+inside/2.);}
                    assert_eq!(rings[1]["color"],json!(palette.foreground));
                }
                let readings=nodes.iter().filter(|n|n["type"]=="text"&&n["font_size"].as_f64().unwrap()>=if label=="mini" {28.} else if label=="normal" {22.} else {28.}).collect::<Vec<_>>();
                assert_eq!(readings.len(),if label=="mini"||!two {1} else {2});
                let primary=if label=="mini"&&two {if case=="equal" {99.} else {31.}} else if case=="unknown" {99.} else if case=="extremes" {67.} else {31.};
                assert_eq!(readings[0]["text"],json!(format!("{:.0}%",if display=="已用" {primary} else {100.-primary})));
                assert_eq!(readings[0]["color"],rings[0]["color"]);
                assert_eq!(readings[0]["font_size"],json!(if label=="mini" {28} else if label=="normal" {32} else {44}));
                if !two && case=="unknown" {assert!(nodes.iter().any(|n|n["text"].as_str().is_some_and(|s|s.contains("周期未知"))));}
                if label=="normal"&&case=="extremes" {
                    let extra=nodes.iter().filter_map(|n|n["text"].as_str()).filter(|s|s.ends_with(" 99%")||s.ends_with(" 1%")).collect::<Vec<_>>();
                    assert!(extra[0].contains("1天")&&extra[1].contains("周期未知"),"同值 used 必须保持原序：{extra:?}");
                }
            }
        }
    }
}

#[test]
fn reset_list_pairs_each_limit_with_its_local_time_and_keeps_ring_percentages() {
    let output=std::env::var_os("TROFEO_RESET_ARTIFACTS").map(std::path::PathBuf::from);
    if let Some(dir)=&output {fs::create_dir_all(dir).unwrap();}
    let mut renderer=Renderer::new().unwrap();
    for (label,variant,w,h) in [("normal",SizeVariant::Normal,320.,160.),("device",SizeVariant::Normal,310.,143.),("large",SizeVariant::Large,480.,320.),("4x4",SizeVariant::Normal,320.,308.)] {
        for case in ["two","four","eight","missing","accounts","buckets","equal","unknown"] {
            let mut b=bundle();let mut scene=Scene::parse(&b.source).unwrap();
            let c=&mut scene.components[0];c.width=w;c.height=h;c.variant=Some(variant);
            // Absent show_reset must use the new default, including saved instances.
            b.source=toml::to_string(&scene).unwrap();
            let mut p=synthetic();let mut windows=vec![];
            let count=if case=="two" {2} else if case=="eight" {8} else {4};
            for i in 0..count {
                let mut v=p[0]["windows"][0].clone();
                v["duration_minutes"]=json!(if case=="equal" {Some(300)} else if case=="unknown" {None} else {match i {0=>Some(300),1=>Some(10080),2=>Some(43200),_=>None}});
                v["name"]=json!(match case {
                    "accounts"=>format!("账号{} · 窗口{} · 额度",i%2+1,i+1),
                    "buckets"=>format!("{} · 额度",if i%2==0 {"Codex"} else {"Spark"}),
                    _=>format!("窗口{}",i+1),
                });
                v["used_percent"]=json!(10.*(i+1) as f64);v["remaining_percent"]=json!(100.-10.*(i+1) as f64);
                v["reset_text"]=json!(if case=="missing" {"时间未知".into()} else {format!("03-{:02} {:02}:30",18+i,8+i)});
                if case=="missing" {v["resets_at"]=Value::Null;}
                windows.push(v);
            }
            p[0]["windows"]=json!(windows);let data=BTreeMap::from([("usage.providers".into(),p.clone())]);
            let vm=SceneVm::new(&b).unwrap();let nodes=vm.widgets[0].nodes(&data,0.,0.).unwrap();
            let text=nodes.iter().filter_map(|n|n["text"].as_str()).collect::<Vec<_>>().join("\n");
            assert!(text.contains("重置时间")&&!text.contains('%'),"{label}/{case}: {text}");
            assert_eq!(nodes.iter().filter(|n|n["type"]=="ring").count(),if case=="unknown" {1} else {2});
            for n in &nodes {
                let (x,y,nw,nh)=(n["x"].as_f64().unwrap(),n["y"].as_f64().unwrap(),n["width"].as_f64().unwrap(),n["height"].as_f64().unwrap());
                assert!(x>=0. && y>=0. && nw>0. && nh>0. && x+nw<=w as f64+0.01 && y+nh<=h as f64+0.01,"{label}/{case}: {n}");
            }
            if case=="four" {
                let mut previous=0;
                for (limit,time) in [("5小时","03-18 08:30"),("7天","03-19 09:30"),("30天","03-20 10:30"),("周期未知","03-21 11:30")] {
                    let position=nodes.iter().position(|n|n["text"]==time).unwrap();
                    assert_eq!(nodes[position-1]["text"],json!(limit),"{label}: limit must match its own reset time");
                    assert!(position>previous,"{label}: windows must run from shortest to longest, with unknown last");
                    previous=position;
                    let rings=nodes.iter().filter(|n|n["type"]=="ring").collect::<Vec<_>>();
                    if limit=="5小时" {assert_eq!(nodes[position-1]["color"],rings[1]["color"]);}
                    if limit=="30天" {assert_eq!(nodes[position-1]["color"],rings[0]["color"]);}
                }
                assert!(text.contains("5小时")&&text.contains("7天")&&text.contains("30天")&&text.contains("周期未知"));
                assert!(!text.contains("+1"));
            }
            if case=="missing" {assert!(text.contains("时间未知")&&!text.contains("03-"));}
            if matches!(case,"equal"|"unknown") {
                let times=nodes.iter().filter_map(|n|n["text"].as_str()).filter(|s|s.starts_with("03-")).collect::<Vec<_>>();
                assert_eq!(times,["03-18 08:30","03-19 09:30","03-20 10:30","03-21 11:30"],"{label}: equal or unknown windows retain their original order");
            }
            if case=="accounts" {assert!(text.contains("1号")&&text.contains("2号"));}
            if case=="buckets" {assert!(text.contains("Codex")&&text.contains("Spark"));}
            if case=="eight" && label!="large" {assert!(text.contains("+4"),"{label}: {text}");}
            let rendered=renderer.render(&vm,&b,&data,0.,0.).unwrap();assert!(rendered.errors.is_empty());
            if let Some(dir)=&output {fs::write(dir.join(format!("{label}-{case}.png")),png(&rendered.pixmap).unwrap()).unwrap();}
            let mut old_mode=scene.clone();old_mode.components[0].props.insert("show_reset".into(),json!(false));
            b.source=toml::to_string(&old_mode).unwrap();
            let percentages=SceneVm::new(&b).unwrap().widgets[0].nodes(&data,0.,0.).unwrap();
            assert!(percentages.iter().any(|n|n["text"].as_str().is_some_and(|s|s.contains('%'))));
        }
    }
}

#[test]
fn v0181_legacy_copies_keep_project_bytes_nano_money_and_empty_nodes() {
    let old=include_str!("fixtures/subscription-usage-v0181.lua");
    assert_eq!(old.as_bytes(),include_bytes!("../studio-templates/zen/legacy/subscription-usage-v0181.lua"));
    assert_eq!(old.len(),8350);
    let mut renderer=Renderer::new().unwrap();
    for provider in ["kimi","deepseek"] {
        for (variant,w,h) in [(SizeVariant::Nano,80.,40.),(SizeVariant::Mini,160.,80.),(SizeVariant::Normal,320.,160.),(SizeVariant::Large,480.,320.),(SizeVariant::Normal,320.,308.)] {
            for state in ["ok","stale","disabled","waiting"] {
                let mut b=bundle();let mut scene=Scene::parse(&b.source).unwrap();
                let c=&mut scene.components[0];c.variant=Some(variant);c.width=w;c.height=h;
                c.props.insert("source".into(),json!("CodexBar"));c.props.insert("provider".into(),json!(provider));c.props.insert("enabled".into(),json!(state!="disabled"));
                for prop in ["show_reset","show_updated","show_pace","show_source","show_breakdown","show_details"] {c.props.insert(prop.into(),json!(true));}
                b.source=toml::to_string(&scene).unwrap();
                let mut p=redesign_data(provider);p[0]["stale"]=json!(state=="stale");
                if state=="waiting" {p[0]["windows"]=json!([]);p[0]["balances"]=json!([]);p[0]["status"]=json!("waiting");}
                let data=BTreeMap::from([("usage.providers".into(),p)]);
                let current_bundle=b.clone();let current=SceneVm::new(&b).unwrap();let current_nodes=current.widgets[0].nodes(&data,0.,0.).unwrap();
                b.scripts.insert("subscription_usage.lua".into(),old.into());
                let bytes=b.export().unwrap();let recovered=Bundle::import(&bytes).unwrap();
                let legacy=SceneVm::new(&recovered).unwrap();
                assert_eq!(recovered.scripts["subscription_usage.lua"].as_bytes(),old.as_bytes());
                let mut legacy_props=serde_json::to_value(&descriptors(&b).unwrap()["usage.subscription"].properties).unwrap();
                let current_props=serde_json::to_value(&descriptors(&bundle()).unwrap()["usage.subscription"].properties).unwrap();
                assert_eq!(legacy_props["show_reset"]["default"],json!(false));
                assert_eq!(current_props["show_reset"]["default"],json!(true));
                legacy_props["show_reset"]=current_props["show_reset"].clone();
                assert_eq!(legacy_props,current_props);
                let legacy_nodes=legacy.widgets[0].nodes(&data,0.,0.).unwrap();
                assert!(legacy_nodes.iter().all(|n|n["type"]=="text"));
                assert_eq!(bytes,recovered.export().unwrap());
                if variant==SizeVariant::Nano||provider=="deepseek"||matches!(state,"disabled"|"waiting") {
                    assert_eq!(legacy_nodes,current_nodes,"{provider}/{variant:?}/{state}");
                    assert_eq!(png(&renderer.render(&legacy,&recovered,&data,0.,0.).unwrap().pixmap).unwrap(),png(&renderer.render(&current,&current_bundle,&data,0.,0.).unwrap().pixmap).unwrap());
                }
            }
        }
    }
}

#[test]
fn next_recharge_dates_countdowns_and_information_budget() {
    use chrono::{TimeZone, Utc};
    // Current day is March 17; March 18 is tomorrow under the specified UTC-day rule.
    let now=Utc.with_ymd_and_hms(2030,3,17,12,0,0).unwrap().timestamp() as f64;
    let output=std::env::var_os("TROFEO_RECHARGE_ARTIFACTS").map(std::path::PathBuf::from);
    if let Some(dir)=&output {fs::create_dir_all(dir).unwrap();}
    let mut renderer=Renderer::new().unwrap();
    let cases=[
        ("date","2030-03-18","日期",Some(now),"下次充值 · 03-18"),
        ("tomorrow","2030-03-18","时间差",Some(now),"下次充值 · 明天"),
        ("today","2030-03-17","时间差",Some(now),"下次充值 · 今天"),
        ("later","2030-03-20","时间差",Some(now),"下次充值 · 3天后"),
        ("cross-year","2027-01-05","日期",Some(now),"下次充值 · 2027-01-05"),
        ("expired","2030-03-16","时间差",Some(now),"下次充值 · 已到期"),
        ("raw","每月15号","时间差",Some(now),"下次充值 · 每月15号"),
        ("no-now-date","2030-03-18","日期",None,"下次充值 · 2030-03-18"),
        ("no-now-countdown","2030-03-18","时间差",None,"下次充值 · 2030-03-18"),
        ("epoch","1970-01-01","时间差",Some(0.),"下次充值 · 今天"),
        ("leap","2028-03-01","时间差",Some(Utc.with_ymd_and_hms(2028,2,28,12,0,0).unwrap().timestamp() as f64),"下次充值 · 2天后"),
        ("century","2100-03-01","时间差",Some(Utc.with_ymd_and_hms(2100,2,28,12,0,0).unwrap().timestamp() as f64),"下次充值 · 明天"),
        ("empty","","日期",Some(now),""),
    ];
    for provider in ["deepseek","kimi"] {
        for (variant,w,h) in [(SizeVariant::Nano,80.,40.),(SizeVariant::Mini,160.,80.),(SizeVariant::Normal,320.,308.),(SizeVariant::Large,480.,320.)] {
            for (label,raw,style,clock,expected) in cases {
                let mut b=bundle();let mut s=Scene::parse(&b.source).unwrap();let c=&mut s.components[0];
                c.width=w;c.height=h;c.variant=Some(variant);
                c.props.insert("source".into(),json!("CodexBar"));c.props.insert("provider".into(),json!(provider));
                // The empty case leaves both properties absent to exercise their defaults.
                if !raw.is_empty() {c.props.insert("next_recharge".into(),json!(raw));c.props.insert("next_recharge_style".into(),json!(style));}
                c.bindings.insert("now".into(),"@default".into());
                // Options consume height; ensure the new account-level row coexists with them.
                for key in ["show_breakdown","show_details","show_updated","show_source"] {c.props.insert(key.into(),json!(true));}
                b.source=toml::to_string(&s).unwrap();
                let vm=SceneVm::new(&b).unwrap();
                let mut data=BTreeMap::from([("usage.providers".into(),redesign_data(provider))]);
                if let Some(now)=clock {data.insert("studio.now".into(),json!(now));}
                let nodes=vm.widgets[0].nodes(&data,0.,0.).unwrap();
                let recharge=nodes.iter().filter(|n|n["type"]=="text" && n["text"].as_str().unwrap().starts_with("下次充值")).collect::<Vec<_>>();
                let visible=!expected.is_empty() && (variant==SizeVariant::Large || provider=="deepseek" && variant==SizeVariant::Normal);
                assert_eq!(recharge.len(),usize::from(visible),"{provider}/{variant:?}/{label}");
                if visible {assert_eq!(recharge[0]["text"],expected,"{provider}/{variant:?}/{label}");}
                for n in &nodes {
                    let (x,y,nw,nh)=(n["x"].as_f64().unwrap(),n["y"].as_f64().unwrap(),n["width"].as_f64().unwrap(),n["height"].as_f64().unwrap());
                    assert!(x>=0. && y>=0. && nw>0. && nh>0. && x+nw<=w as f64+0.01 && y+nh<=h as f64+0.01,"{provider}/{variant:?}/{label}: {n}");
                }
                for n in recharge {assert!(n["font_size"].as_f64().unwrap()>=16.);}
                let rendered=renderer.render(&vm,&b,&data,0.,0.).unwrap();assert!(rendered.errors.is_empty(),"{:?}",rendered.errors);
                if let Some(dir)=&output {
                    if visible && ["date","tomorrow","raw"].contains(&label) {
                        fs::write(dir.join(format!("{provider}-{variant:?}-{label}.png")),png(&rendered.pixmap).unwrap()).unwrap();
                    }
                }
            }
        }
    }
}
