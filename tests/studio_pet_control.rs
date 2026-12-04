#![cfg(feature = "studio")]
use serde_json::{json, Value};
use std::collections::BTreeMap;
use trofeo_lcd::studio::{external::{self, PetControl, Snapshot}, lua::SceneVm, model::{GridMode, Scene}, pet::WorkDir, project::Bundle};

fn setup() -> (Snapshot, String, PetControl) {
    let mut snapshot = Snapshot::default();
    let result = snapshot.manage(serde_json::from_value(json!({"action":"create","app_id":"dsh","fields":{
        "state":{"type":"string"},"attention":{"type":"boolean"},"number":{"type":"number"}
    }})).unwrap()).unwrap();
    let config = PetControl { enabled:true, app_id:"dsh".into(), state_field:"state".into(), attention_field:Some("attention".into()) };
    (snapshot, result["token"].as_str().unwrap().into(), config)
}
fn push(snapshot: &mut Snapshot, token: &str, state: &str, attention: bool, now: u64) {
    snapshot.push(token, Some("dsh"), external::decode(&serde_json::to_vec(&json!({"values":{
        "state":{"type":"string","value":state,"ttl_ms":1000},
        "attention":{"type":"boolean","value":attention,"ttl_ms":30000}
    }})).unwrap()).unwrap(), now).unwrap();
}
fn fixture() -> Bundle {
    let mut bundle = Bundle::zen();
    let mut scene = Scene::parse(&bundle.source).unwrap();
    scene.canvas.grid.mode=GridMode::Pixel;scene.canvas.grid.enabled=false;
    let mut pet = scene.components[0].clone();
    pet.id="default".into();pet.component="pet.dsh".into();pet.cell=None;pet.x=0.;pet.y=0.;pet.width=160.;pet.height=160.;
    pet.props=BTreeMap::from([("show_status".into(),json!(false))]);
    pet.bindings=BTreeMap::from([("state".into(),"@default".into()),("needs_attention".into(),"@default".into())]);
    let mut manual=pet.clone();manual.id="manual".into();manual.x=200.;
    manual.bindings=BTreeMap::from([("state".into(),"manual.state".into()),("needs_attention".into(),"manual.attention".into())]);
    let mut independent=pet.clone();independent.id="independent".into();independent.x=400.;independent.bindings.clear();
    independent.props.insert("react_to_agents".into(),json!(false));
    let mut agent=pet.clone();agent.id="agent".into();agent.x=600.;agent.component="agent.card".into();agent.width=400.;agent.height=260.;
    agent.props=BTreeMap::from([("provider".into(),json!("Codex"))]);
    agent.bindings=BTreeMap::from([("agents".into(),"@default".into()),("status".into(),"secret.status".into())]);
    scene.components=vec![pet,manual,independent,agent];bundle.source=toml::to_string_pretty(&scene).unwrap();bundle
}

#[test]
fn management_validates_declared_fields_and_persists_policy_without_project_data() {
    let (mut snapshot, token, config)=setup();
    for bad in [json!({"enabled":true,"app_id":"missing","state_field":"state"}),json!({"enabled":true,"app_id":"dsh","state_field":"number"}),json!({"enabled":true,"app_id":"dsh","state_field":"state","attention_field":"state"})] {
        assert!(snapshot.set_pet_control(serde_json::from_value(bad).unwrap()).is_err());
        assert!(!snapshot.pet_control.enabled);
    }
    assert!(serde_json::from_value::<PetControl>(json!({"enabled":true,"scene":{}})).is_err());
    snapshot.set_pet_control(config.clone()).unwrap();
    let work=WorkDir::new().unwrap();
    let (_, persisted)=external::transaction(&work.0, |s| { *s=snapshot.clone();Ok(()) }).unwrap();
    assert!(persisted.pet_control.enabled);
    let restored=Snapshot::read(&work.0).unwrap();
    assert_eq!(restored.pet_control.app_id,"dsh");assert_eq!(restored.authenticate(&token).unwrap(),"dsh");
    let disk=std::fs::read_to_string(work.0.join("external/state.json")).unwrap();assert!(!disk.contains(&token));
    let mut legacy=serde_json::to_value(&snapshot).unwrap();legacy.as_object_mut().unwrap().remove("pet_control");
    assert!(!serde_json::from_value::<Snapshot>(legacy).unwrap().pet_control.enabled);
    snapshot.manage(serde_json::from_value(json!({"action":"revoke","app_id":"dsh"})).unwrap()).unwrap();
    assert!(snapshot.set_pet_control(config).is_err());
    snapshot.set_pet_control(serde_json::from_value(json!({"enabled":false})).unwrap()).unwrap();
    assert!(!snapshot.pet_control.enabled);
}

#[test]
fn actual_pet_and_agent_vms_ignore_all_agent_activity_and_restore_original_bindings() {
    let (mut snapshot, token, config)=setup();let bundle=fixture();let original=bundle.export().unwrap();let vm=SceneVm::new(&bundle).unwrap();
    let mut values=BTreeMap::from([("agents.any.state".into(),json!("running")),("agents.any.needs_attention".into(),json!(true)),
        ("manual.state".into(),json!("error")),("manual.attention".into(),json!(false)),("secret.status".into(),json!("SECRET AGENT")),
        ("agents.snapshots".into(),json!([{"name":"Codex","state":"running","status":"SECRET AGENT","updated_at":9999999999u64}]))]);
    // Enter exclusive mode while an unbound pet is already in a random rest motion.
    vm.widgets[2].nodes(&values,0.,0.).unwrap();
    assert!(!vm.widgets[2].nodes(&values,15.,0.).unwrap()[0]["asset"].as_str().unwrap().contains("/idle/"));
    snapshot.set_pet_control(config).unwrap();snapshot.insert(&mut values,10_000);
    for t in [15.,20.,300.] { for widget in &vm.widgets[..3] {
        assert!(widget.nodes(&values,t,0.).unwrap()[0]["asset"].as_str().unwrap().contains("/idle/"));
    }}
    for (i,(state,clip)) in [("thinking","thinking"),("running","working"),("reviewing","result"),("waiting_input","waiting"),("completed","success"),("error","error")].iter().enumerate() {
        let now=11_000+i as u64*1000;push(&mut snapshot,&token,state,false,now);snapshot.insert(&mut values,now);
        for widget in &vm.widgets[..3] {
            assert!(widget.nodes(&values,301.+i as f64,0.).unwrap()[0]["asset"].as_str().unwrap().contains(&format!("/{clip}/")),"{state}");
        }
        let nodes=serde_json::to_string(&vm.widgets[3].nodes(&values,301.+i as f64,0.).unwrap()).unwrap();
        assert!(!nodes.contains("SECRET AGENT"));assert!(nodes.contains(&format!("第三方 · {state}")));
    }
    push(&mut snapshot,&token,"running",true,20_000);snapshot.insert(&mut values,20_000);
    assert!(trofeo_lcd::studio::pet::builtin_manifest().groups["waiting"].iter().any(|a| vm.widgets[0].nodes(&values,310.,0.).unwrap()[0]["asset"].as_str().unwrap().contains(&format!("/{a}/"))));
    assert!(serde_json::to_string(&vm.widgets[3].nodes(&values,310.,0.).unwrap()).unwrap().contains("第三方 · waiting_approval"));
    snapshot.insert(&mut values,21_000);
    assert_eq!(values["studio.pet_control"]["status"],"stale");
    assert_eq!(values["studio.pet_control"]["needs_attention"],false);
    for t in [311.,400.,1000.] {for widget in &vm.widgets[..3] {assert!(widget.nodes(&values,t,0.).unwrap()[0]["asset"].as_str().unwrap().contains("/idle/"));}}
    snapshot.set_pet_control(PetControl::default()).unwrap();snapshot.insert(&mut values,21_001);
    assert!(trofeo_lcd::studio::pet::builtin_manifest().groups["waiting"].iter().any(|a| vm.widgets[0].nodes(&values,1001.,0.).unwrap()[0]["asset"].as_str().unwrap().contains(&format!("/{a}/"))));
    assert!(trofeo_lcd::studio::pet::builtin_manifest().groups["error"].iter().any(|a| vm.widgets[1].nodes(&values,1001.,0.).unwrap()[0]["asset"].as_str().unwrap().contains(&format!("/{a}/"))));
    assert!(serde_json::to_string(&vm.widgets[3].nodes(&values,1001.,0.).unwrap()).unwrap().contains("SECRET AGENT"));
    assert_eq!(bundle.export().unwrap(),original);
    assert_eq!(vm.widgets[2].instance.props["react_to_agents"],false);
    assert_eq!(vm.widgets[1].instance.bindings["state"],"manual.state");
}

#[test]
fn expiry_deletion_revocation_and_field_changes_stay_exclusive_and_idle() {
    let (mut snapshot, token, config)=setup();snapshot.set_pet_control(config).unwrap();
    push(&mut snapshot,&token,"running",true,10_000);
    assert_eq!(snapshot.pet_control_status(10_999).state,"running");
    let expired=snapshot.pet_control_status(11_000);assert_eq!(expired.status,"stale");assert_eq!(expired.state,"idle");assert!(!expired.needs_attention);
    snapshot.delete(&token,"state",11_001).unwrap();assert_eq!(snapshot.pet_control_status(11_001).status,"unavailable");
    push(&mut snapshot,&token,"unknown",true,12_000);assert_eq!(snapshot.pet_control_status(12_000).state,"idle");
    snapshot.manage(serde_json::from_value(json!({"action":"update","app_id":"dsh","fields":{"state":{"type":"number"},"attention":{"type":"boolean"}}})).unwrap()).unwrap();
    assert_eq!(snapshot.pet_control_status(12_000).status,"unavailable");assert!(snapshot.pet_control.enabled);
    snapshot.manage(serde_json::from_value(json!({"action":"revoke","app_id":"dsh"})).unwrap()).unwrap();
    let revoked=snapshot.pet_control_status(12_001);assert!(revoked.config.enabled);assert_eq!(revoked.state,"idle");assert_eq!(revoked.status,"unavailable");
    assert_eq!(snapshot.authenticate(&token).unwrap_err().code,401);
}
