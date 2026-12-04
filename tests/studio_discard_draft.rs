#![cfg(feature = "studio")]
use serde_json::json;
use std::{fs, path::PathBuf, sync::atomic::Ordering, thread, time::{Duration, Instant}};
use trofeo_lcd::studio::{engine::{Engine, Workers}, model::Scene, project::Bundle, scenes::Entry};

// All instances are temporary, audio off and output_requested=false throughout.
struct Isolated {
    engine: Engine,
    workers: Option<Workers>,
    dir: PathBuf,
}
impl Isolated {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("trofeo-discard-{}", rand::random::<u64>()));
        fs::create_dir_all(&dir).unwrap();
        let (engine, workers) = Engine::start(fixture(), dir.clone(), true).unwrap();
        Self {engine, workers: Some(workers), dir}
    }
    fn stop(&mut self) {
        self.engine.stop.store(true, Ordering::Relaxed);
        if let Some(workers) = self.workers.take() { workers.join(); }
    }
}
impl Drop for Isolated {
    fn drop(&mut self) { self.stop(); fs::remove_dir_all(&self.dir).unwrap(); }
}
fn wait(mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(15);
    while !condition() {
        assert!(Instant::now() < deadline, "isolated engine timed out");
        thread::sleep(Duration::from_millis(20));
    }
}
fn fixture() -> Bundle {
    let mut b = Bundle::zen();
    let mut s = Scene::parse(&b.source).unwrap();
    s.canvas.width = 320; s.canvas.height = 160;
    s.canvas.grid.enabled = false;
    s.canvas.grid.mode = trofeo_lcd::studio::model::GridMode::Pixel;
    s.components.truncate(1);
    let c = &mut s.components[0];
    c.component = "counter".into(); c.x=0.; c.y=0.; c.width=320.; c.height=160.;
    c.background=None; c.corner_radii=Some([0.;4]); c.show_border=false; c.props.clear(); c.bindings.clear();
    c.bindings.insert("clock".into(), "clock.time".into());
    b.source = toml::to_string_pretty(&s).unwrap();
    b.scripts.insert("counter.lua".into(), r##"return {
      api_version=1,id="counter",name="连续性计数",animated=true,
      inputs={clock={type="string"}},
      update=function(c) c.state.n=(c.state.n or 0)+1 end,
      render=function(c) return {{type="rect",x=0,y=0,width=320,height=160,
        color=string.format("#%02x0000",math.min(c.state.n*8,248))}} end
    }"##.into());
    b.assets.insert("nested/original.bin".into(), vec![0, 1, 2, 255]);
    let mut p = b.scene_project();
    p.scenes.push(Entry {id:"second".into(),name:"第二场景".into(),source:b.source.replace("Zen", "Second")});
    b.scenes=Some(p);
    b
}
fn snapshots(test: &Isolated) -> Vec<Vec<u8>> {
    ["draft.zip", "project.zip", "applied.zip"].iter()
        .map(|p| fs::read(test.dir.join(p)).unwrap_or_default()).collect()
}

#[test]
fn discard_rejections_preserve_draft_snapshots_and_revision() {
    let mut test = Isolated::new();
    test.stop();
    test.engine.save().unwrap();
    let before = test.engine.view();
    let files = snapshots(&test);
    assert!(test.engine.discard_draft(1).unwrap_err().to_string().contains("尚无已应用"));
    assert_eq!(snapshots(&test), files);
    assert_eq!(test.engine.view(), before);
    let good = fixture();
    good.save_snapshot(&test.dir.join("applied.zip")).unwrap();
    test.engine.state.lock().unwrap().applied = Some(good.clone());
    let before = test.engine.view();
    let files = snapshots(&test);
    assert!(test.engine.discard_draft(0).unwrap_err().to_string().contains("REVISION_CONFLICT"));
    assert_eq!(test.engine.view(), before);
    assert_eq!(snapshots(&test), files);
    // A non-preview scene must also validate, including errors raised at render time.
    for failure in ["size", "toml", "lua", "render", "asset"] {
        let mut bad = good.clone();
        match failure {
            "size" => {bad.assets.insert("../escape".into(),vec![1]);},
            "toml" => bad.scenes.as_mut().unwrap().scenes[1].source = "broken = [".into(),
            "lua" => {bad.scripts.insert("counter.lua".into(),"broken Lua".into());},
            "render" => {
                let source=bad.scenes.as_mut().unwrap().scenes[1].source.replace("component = \"counter\"", "component = \"broken\"");
                bad.scenes.as_mut().unwrap().scenes[1].source=source;
                bad.scripts.insert("bad.lua".into(),"return {api_version=1,id='broken',name='bad',inputs={clock={type='string'}},render=function() error('bad render') end}".into());
            },
            "asset" => {bad.assets.insert("pets/bad/manifest.json".into(), b"{}".to_vec());},
            _ => unreachable!(),
        }
        test.engine.state.lock().unwrap().applied=Some(bad);
        let before = test.engine.view();
        assert!(test.engine.discard_draft(1).is_err(), "{failure}");
        assert_eq!(test.engine.view(), before, "{failure}");
        assert_eq!(snapshots(&test), files, "{failure}");
    }
}

#[test]
fn discard_restores_complete_bundle_and_keeps_live_vm_and_outputs() {
    let test = Isolated::new();
    let e=&test.engine;
    // Request rendering/frames only, never USB or audio.
    e.state.lock().unwrap().preview_clients=1;
    wait(|| e.view()["valid_revision"]==1);
    e.apply(1).unwrap();
    wait(|| e.view()["applied_revision"]==1 && e.state.lock().unwrap().live.is_some());
    e.switch_scene(Some("second".into()),true).unwrap();
    wait(|| e.view()["playback"]["current"]=="second");
    thread::sleep(Duration::from_millis(300));
    let applied = fs::read(test.dir.join("applied.zip")).unwrap();
    let playback_file = fs::read(test.dir.join("playback.json")).unwrap();
    let mut draft=fixture();
    draft.scripts.get_mut("counter.lua").unwrap().push_str("\n-- unsaved");
    draft.assets.clear(); draft.assets.insert("discard.bin".into(),vec![42]);
    draft.scenes.as_mut().unwrap().scenes.pop();
    let rev=e.replace(1,draft).unwrap();
    e.save().unwrap();
    let mut unsaved=e.state.lock().unwrap().draft.clone();
    unsaved.source = "broken = [ # unsaved and not valid TOML".into();
    let rev=e.replace(rev,unsaved).unwrap();
    let before=e.view();
    let frame=e.state.lock().unwrap().live.clone().unwrap();
    let red=|bytes: &[u8]| image::load_from_memory(bytes).unwrap().to_rgb8().get_pixel(100,80)[0];
    let color=red(&frame.bytes);
    let restored=e.discard_draft(rev).unwrap();
    assert_eq!(restored,rev+1);
    let after=e.view();
    assert_eq!(after["revision"],json!(restored));
    assert_eq!(after["saved_revision"],json!(restored));
    assert_eq!(after["applied_revision"],json!(restored));
    assert_eq!(after["valid_revision"],json!(restored));
    for key in ["playback","output","audio_enabled","demo","display","ui","acceleration"] {
        // Acceleration health can update on render; settings must remain identical.
        if key=="acceleration" {assert_eq!(after[key]["settings"],before[key]["settings"]);}
        else {assert_eq!(after[key],before[key],"{key}");}
    }
    let expected=fixture();
    assert!(e.state.lock().unwrap().draft.same_project(&expected));
    assert!(e.state.lock().unwrap().apply_request.is_none());
    assert_eq!(fs::read(test.dir.join("applied.zip")).unwrap(),applied);
    assert_eq!(fs::read(test.dir.join("playback.json")).unwrap(),playback_file);
    for name in ["project.zip","draft.zip"] {
        assert!(Bundle::from_snapshot(&test.dir.join(name)).unwrap().same_project(&expected));
    }
    wait(|| e.state.lock().unwrap().live.as_ref().is_some_and(|f| f.seq>frame.seq));
    let next=e.state.lock().unwrap().live.clone().unwrap();
    assert_eq!(next.revision,frame.revision, "live generation was preserved");
    assert!(red(&next.bytes)>color, "live Lua counter restarted");
    assert!(!e.state.lock().unwrap().output_requested);
    // Wait through recovery cadence to catch a stale autosave replacing the restore.
    thread::sleep(Duration::from_millis(2200));
    assert!(Bundle::from_snapshot(&test.dir.join("draft.zip")).unwrap().same_project(&expected));
    assert_eq!(fs::read(test.dir.join("applied.zip")).unwrap(),applied);
}

#[test]
fn discard_updates_workspace_and_can_be_recovered_after_restart() {
    let mut test=Isolated::new(); test.stop();
    let e=&test.engine;
    let expected=fixture();
    let workspace=test.dir.join("workspace");
    let mut draft=expected.clone();
    draft.assets.insert("remove.bin".into(),vec![9]);
    draft.scripts.get_mut("counter.lua").unwrap().push_str("\n-- saved only");
    e.replace(1,draft).unwrap();
    e.state.lock().unwrap().workspace=Some(workspace.clone());
    e.save().unwrap();
    expected.save_snapshot(&test.dir.join("applied.zip")).unwrap();
    e.state.lock().unwrap().applied=Some(expected.clone());
    let mut unsaved=e.state.lock().unwrap().draft.clone();
    unsaved.source.push_str("\n# unsaved");
    e.replace(2,unsaved).unwrap();
    e.state.lock().unwrap().valid_revision=Some(3);
    e.apply(3).unwrap();
    e.discard_draft(3).unwrap();
    assert!(e.state.lock().unwrap().apply_request.is_none(), "stale queued apply must be cancelled");
    assert!(Bundle::load(&workspace).unwrap().same_project(&expected));
    assert_eq!(e.state.lock().unwrap().workspace_stamp,Some(Bundle::stamp(&workspace).unwrap()));
    assert!(!workspace.join("assets/remove.bin").exists());
    assert!(workspace.join(".studio/removed").exists());
    // Recovery uses the same saved bundle; startup restores applied without apply.
    let (restarted,workers)=Engine::start(Bundle::from_snapshot(&test.dir.join("draft.zip")).unwrap(),test.dir.clone(),true).unwrap();
    wait(|| restarted.view()["applied_revision"]==1);
    assert!(restarted.state.lock().unwrap().draft.same_project(&expected));
    assert!(!restarted.state.lock().unwrap().output_requested);
    restarted.stop.store(true,Ordering::Relaxed); workers.join();
}
