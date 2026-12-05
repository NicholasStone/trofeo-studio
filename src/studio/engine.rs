use super::{
    data::Collector,
    lua::{Descriptor, SceneVm},
    model::Scene,
    project::Bundle,
    render::{jpeg, png, Renderer},
};
use anyhow::{ensure, Result};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Clone)]
pub struct Frame {
    pub bytes: Arc<Vec<u8>>,
    pub output: Option<Arc<Vec<u8>>>,
    pub rotation: u16,
    pub seq: u64,
    pub revision: u64,
    pub width: u32,
    pub height: u32,
    pub brightness: u8,
}
pub struct State {
    pub draft: Bundle,
    pub applied: Option<Bundle>,
    pub playback: super::scenes::Playback,
    pub revision: u64,
    pub saved_revision: u64,
    pub valid_revision: Option<u64>,
    pub applied_revision: Option<u64>,
    pub diagnostics: Vec<String>,
    pub metadata: BTreeMap<String, Descriptor>,
    pub preview: Option<Frame>,
    preview_pixels: Option<Arc<tiny_skia::Pixmap>>,
    pub live: Option<Frame>,
    pub demo: bool,
    pub audio_enabled: bool,
    pub output_requested: bool,
    pub output_status: String,
    pub display: super::display::Settings,
    pub ui: super::theme::UiSettings,
    pub acceleration: super::acceleration::Settings,
    pub encoding_status: super::acceleration::Status,
    pub gpu_status: super::acceleration::Status,
    pub media_players: Arc<Mutex<super::media_players::Players>>,
    pub location: Arc<Mutex<super::location::Settings>>,
    pub apply_request: Option<u64>,
    pub render_ms: f64,
    pub values: BTreeMap<String, Value>,
    pub data_dir: PathBuf,
    pub workspace: Option<PathBuf>,
    pub disk_conflict: bool,
    pub workspace_stamp: Option<u64>,
    pub preview_clients: u32,
    pub presentation_enabled: bool,
}
#[derive(Clone)]
pub struct Engine {
    pub state: Arc<Mutex<State>>,
    pub stop: Arc<AtomicBool>,
    project_io: Arc<Mutex<()>>,
    pub native_location: Arc<super::location::Native>,
    pub external: Arc<super::external::Runtime>,
}
pub struct Workers {
    external: Option<thread::JoinHandle<()>>,
    render: Option<thread::JoinHandle<()>>,
    usb: Option<thread::JoinHandle<()>>,
}
impl Workers {
    pub fn join(mut self) {
        if let Some(t) = self.external.take() { let _ = t.join(); }
        if let Some(t) = self.render.take() {
            let _ = t.join();
        }
        if let Some(t) = self.usb.take() {
            let _ = t.join();
        }
    }
}
impl Engine {
    pub fn start(bundle: Bundle, data_dir: PathBuf, demo: bool) -> Result<(Self, Workers)> {
        bundle.validate_size()?;
        let external=Arc::new(super::external::Runtime::new(data_dir.clone())?);
        let e = Self {
            state: Arc::new(Mutex::new(State {
                draft: bundle,
                applied: None,
                playback: Default::default(),
                revision: 1,
                saved_revision: 1,
                valid_revision: None,
                applied_revision: None,
                diagnostics: vec![],
                metadata: BTreeMap::new(),
                preview: None,
                preview_pixels: None,
                live: None,
                demo,
                audio_enabled: false,
                output_requested: false,
                output_status: "已停止".into(),
                display: super::display::Settings::load(&data_dir),
                ui: super::theme::UiSettings::load(&data_dir),
                acceleration: super::acceleration::Settings::load(&data_dir),
                encoding_status: super::acceleration::Status::new(super::acceleration::Health::Unavailable,"pending","等待编码"),
                gpu_status: super::acceleration::Status::new(super::acceleration::Health::Unavailable,"cached_cpu","等待毛玻璃组件"),
                media_players: Arc::new(Mutex::new(super::media_players::Players::load(&data_dir))),
                location: Arc::new(Mutex::new(super::location::Settings::load(&data_dir))),
                apply_request: None,
                render_ms: 0.,
                values: BTreeMap::new(),
                data_dir,
                workspace: None,
                disk_conflict: false,
                workspace_stamp: None,
                preview_clients: 0,
                presentation_enabled: true,
            })),
            stop: Arc::new(AtomicBool::new(false)),
            project_io: Arc::new(Mutex::new(())),
            native_location: Arc::default(),
            external,
        };
        // Font/renderer setup errors are startup errors, not silent worker death.
        let renderer = Renderer::new()?;
        let r = e.clone();
        let render = thread::Builder::new()
            .name("studio-render".into())
            .spawn(move || r.run(renderer))?;
        let u = e.clone();
        let usb = thread::Builder::new()
            .name("studio-usb".into())
            .spawn(move || u.usb())?;
        let external=e.external.watch(e.stop.clone())?;
        Ok((
            e,
            Workers {
                external: Some(external),
                render: Some(render),
                usb: Some(usb),
            },
        ))
    }
    pub fn view(&self) -> Value {
        let s = self.state.lock().unwrap();
        json!({"revision":s.revision,"saved_revision":s.saved_revision,"valid_revision":s.valid_revision,"applied_revision":s.applied_revision,
            "scenes":s.draft.scene_project(),"playback":s.playback,"applied_scenes":s.applied.as_ref().map(|b|b.scene_project().scenes.into_iter().map(|e|json!({"id":e.id,"name":e.name})).collect::<Vec<_>>()).unwrap_or_default(),
            "pets":super::pet::catalog(&s.draft),"source":s.draft.source,"scripts":s.draft.scripts,"assets":s.draft.assets.keys().collect::<Vec<_>>(),"scene":Scene::parse(&s.draft.source).ok(),
            "components":s.metadata,"diagnostics":s.diagnostics,"demo":s.demo,"audio_enabled":s.audio_enabled,"output":{"requested":s.output_requested,"status":s.output_status},"display":s.display.view(),"ui":s.ui,"media_players":s.media_players.lock().unwrap().view(),"location":self.native_location.view(&s.location.lock().unwrap()),"acceleration":{"settings":s.acceleration,"encoding":s.encoding_status,"gpu":s.gpu_status},"render_ms":s.render_ms,"data":s.values,"workspace":s.workspace,"disk_conflict":s.disk_conflict,"frame_seq":s.live.as_ref().map(|f|f.seq),"preview_clients":s.preview_clients})
    }
    pub fn switch_scene(&self, id:Option<String>, hold:bool) -> Result<()> {
        let mut s=self.state.lock().unwrap();
        let applied=s.applied.as_ref().ok_or_else(||anyhow::anyhow!("Apply a project first"))?;
        if let Some(id)=id {
            ensure!(applied.scene_project().scenes.iter().any(|e|e.id==id), "Scene is not applied");
            s.playback.manual(id,hold,super::scenes::now_ms());
        } else {s.playback.manual_hold=false;s.playback.switched_at_ms=0;}
        s.playback.save(&s.data_dir)?; Ok(())
    }
    pub fn replace(&self, revision: u64, bundle: Bundle) -> Result<u64> {
        self.replace_inner(revision, bundle, false)
    }
    /// Editor changes enforce current component minima; opening/importing a
    /// legacy project uses replace and does not migrate its old nano instances.
    pub fn replace_edited(&self, revision: u64, bundle: Bundle) -> Result<u64> {
        self.replace_inner(revision, bundle, true)
    }
    fn replace_inner(&self, revision: u64, bundle: Bundle, editing: bool) -> Result<u64> {
        bundle.validate_size()?;
        let mut s = self.state.lock().unwrap();
        ensure!(s.revision == revision, "REVISION_CONFLICT");
        let before=s.draft.scene_project(); let after=bundle.scene_project();
        // Parse scene boundaries once; partially typed source retains the existing
        // asynchronous diagnostic behavior, while valid instance edits are checked.
        let old_scenes: BTreeMap<_,_>=before.scenes.iter().filter_map(|e| super::model::Scene::parse(&e.source).ok().map(|scene|(e.id.clone(),scene))).collect();
        let new_scenes: BTreeMap<_,_>=after.scenes.iter().filter_map(|e| super::model::Scene::parse(&e.source).ok().map(|scene|(e.id.clone(),scene))).collect();
        if editing { for (id,scene) in &new_scenes { SceneVm::validate_edit_sizes(old_scenes.get(id),scene)?; } }
        if old_scenes.get(&before.preview).is_some_and(|v| v.canvas.grid.mode == super::model::GridMode::Pixel)
            && new_scenes.get(&after.preview).is_some_and(|v| v.canvas.grid.mode == super::model::GridMode::Logical)
        {
            s.draft.save_snapshot(
                &s.data_dir
                    .join("backups")
                    .join(format!("pre-logical-{}.zip", rand::random::<u64>())),
            )?;
        }
        s.revision += 1;
        s.draft = bundle;
        s.valid_revision = None;
        Ok(s.revision)
    }
    pub fn save(&self) -> Result<()> {
        let _io = self.project_io.lock().unwrap();
        let (bundle, rev, dir, workspace) = {
            let s = self.state.lock().unwrap();
            (
                s.draft.clone(),
                s.revision,
                s.data_dir.clone(),
                s.workspace.clone(),
            )
        };
        bundle.save_snapshot(&dir.join("project.zip"))?;
        bundle.save_snapshot(&dir.join("draft.zip"))?;
        if let Some(path) = &workspace {
            bundle.write_directory(path)?;
        }
        let stamp=workspace.as_ref().map(|p|Bundle::stamp(p)).transpose()?;
        let mut s = self.state.lock().unwrap();
        s.saved_revision = rev;
        s.workspace_stamp=stamp;
        s.disk_conflict = false;
        Ok(())
    }
    pub fn apply(&self, revision: u64) -> Result<()> {
        let mut s = self.state.lock().unwrap();
        ensure!(
            s.revision == revision && s.valid_revision == Some(revision),
            "Draft not validated or revision changed"
        );
        s.apply_request = Some(revision);
        Ok(())
    }
    /// Restore the applied project as a saved draft, without touching live playback.
    pub fn discard_draft(&self, revision: u64) -> Result<u64> {
        let _io = self.project_io.lock().unwrap();
        let (bundle, values) = {
            let s = self.state.lock().unwrap();
            ensure!(s.revision == revision, "REVISION_CONFLICT");
            let bundle = s.applied.clone().ok_or_else(|| anyhow::anyhow!("尚无已应用版本，无法恢复草稿"))?;
            (bundle, s.values.clone())
        };
        // Validate every scene before writing anything, including non-preview scenes.
        bundle.validate_size()?;
        let mut renderer = Renderer::new()?;
        for entry in &bundle.scene_project().scenes {
            let selected = bundle.scene_bundle(&entry.id)?;
            let vm = SceneVm::new(&selected)?;
            let trial = renderer.render(&vm, &selected, &values, 0., 0.)?;
            ensure!(trial.errors.is_empty(), "Scene {}: {}", entry.name, trial.errors.join("\n"));
        }
        let mut s = self.state.lock().unwrap();
        ensure!(s.revision == revision, "REVISION_CONFLICT");
        // Use the existing save destinations and workspace semantics. Holding the
        // state at this boundary prevents edits being committed between check/write.
        if let Some(path) = &s.workspace {
            bundle.write_directory(path)?;
        }
        let stamp = s.workspace.as_ref().map(|p| Bundle::stamp(p)).transpose()?;
        bundle.save_snapshot(&s.data_dir.join("project.zip"))?;
        bundle.save_snapshot(&s.data_dir.join("draft.zip"))?;
        s.draft = bundle;
        s.revision += 1;
        s.saved_revision = s.revision;
        s.valid_revision = Some(s.revision);
        // These revisions describe content equality; the live Frame/VM keeps its
        // original generation and Lua state. This is deliberately not an apply.
        s.applied_revision = Some(s.revision);
        s.apply_request = None;
        s.preview = None;
        s.preview_pixels = None;
        s.diagnostics.clear();
        s.workspace_stamp = stamp;
        s.disk_conflict = false;
        Ok(s.revision)
    }
    fn run(&self, mut renderer: Renderer) {
        let mut encoder=super::jpeg::Encoder::default();
        let mut acceleration=None;
        let mut draft: Option<(u64, Bundle, SceneVm)> = None;
        let mut live: Option<(u64, Bundle, SceneVm)> = None;
        let mut live_scene=String::new();
        let mut seen = 0;
        let mut seq = 0;
        let (players, location) = {
            let s = self.state.lock().unwrap();
            (s.media_players.clone(), s.location.clone())
        };
        let mut data = Collector::new(players, location);
        data.set_agent_dir(self.state.lock().unwrap().data_dir.clone());
        let boot = Instant::now();
        let mut last_tick = Instant::now();
        let mut animation_elapsed = 0.;
        let mut animation_was_off = false;
        let mut recovered = 0;
        let mut last_recovery = Instant::now();
        let mut last_disk = Instant::now();
        let restore = self.state.lock().unwrap().data_dir.join("applied.zip");
        if let Ok(bundle) = Bundle::from_snapshot(&restore) {
            let project=bundle.scene_project();
            let playback=super::scenes::Playback::load(restore.parent().unwrap(),&project);
            if let Ok(selected)=bundle.scene_bundle(&playback.current) {
                if let Ok(vm)=SceneVm::new(&selected) {
                    let mut s=self.state.lock().unwrap();
                    let rev=if bundle.same_project(&s.draft) {1}else{0};
                    live_scene=playback.current.clone();s.playback=playback;
                    s.applied=Some(bundle);s.applied_revision=Some(rev);
                    live=Some((rev,selected,vm));
                }
            }
        }
        while !self.stop.load(Ordering::Relaxed) {
            let start = Instant::now();
            let settings=self.state.lock().unwrap().acceleration;
            let acceleration_changed=acceleration!=Some(settings);
            if acceleration_changed {
                encoder.configure(settings.encoding);
                renderer.configure_gpu(settings.gpu);
                acceleration=Some(settings);
            }
            let dt = last_tick.elapsed().as_secs_f64();
            last_tick = start;
            if {
                let s = self.state.lock().unwrap();
                !s.presentation_enabled && s.apply_request.is_none()
            } {
                draft = None;
            } else if draft.is_none() {
                seen = 0;
            }
            let (revision, bundle, demo, apply) = {
                let mut s = self.state.lock().unwrap();
                (
                    s.revision,
                    if s.presentation_enabled && s.revision != seen {
                        Some(s.draft.clone())
                    } else {
                        None
                    },
                    s.demo,
                    s.apply_request.take(),
                )
            };
            if last_recovery.elapsed() > Duration::from_secs(2) && recovered != revision {
                // Serialize with save/discard so an older recovery write cannot
                // overwrite the freshly restored draft snapshot.
                if let Ok(_io) = self.project_io.try_lock() {
                    let (b, rev, path) = {
                        let s = self.state.lock().unwrap();
                        (s.draft.clone(), s.revision, s.data_dir.join("draft.zip"))
                    };
                    if b.save_snapshot(&path).is_ok() {
                        recovered = rev;
                    }
                }
                last_recovery = Instant::now();
            }
            if last_disk.elapsed() > Duration::from_secs(1) {
                if let Ok(_io) = self.project_io.try_lock() {
                    let path = self.state.lock().unwrap().workspace.clone();
                    if let Some(path) = path {
                        if let Ok(stamp) = Bundle::stamp(&path) {
                            let disk_stamp=self.state.lock().unwrap().workspace_stamp;
                            if disk_stamp.is_some() && disk_stamp != Some(stamp) {
                                if let Ok(b) = Bundle::load(&path) {
                                    let mut s = self.state.lock().unwrap();
                                    if !b.same_project(&s.draft)
                                    {
                                        if s.revision == s.saved_revision {
                                            s.draft = b;
                                            s.revision += 1;
                                            s.saved_revision = s.revision;
                                            s.valid_revision = None;
                                        } else {
                                            s.disk_conflict = true;
                                        }
                                    }
                                }
                            }
                            self.state.lock().unwrap().workspace_stamp=Some(stamp);
                        }
                    }
                }
                last_disk = Instant::now();
            }
            if let Some(bundle) = bundle {
                seen = revision;
                match SceneVm::new(&bundle) {
                    Ok(vm) => {
                        let mut s = self.state.lock().unwrap();
                        if s.revision == revision {
                            s.metadata = vm.metadata.clone();
                            s.diagnostics.clear();
                        }
                        drop(s);
                        draft = Some((revision, bundle, vm));
                    }
                    Err(err) => {
                        let mut s = self.state.lock().unwrap();
                        if s.revision == revision {
                            s.diagnostics = vec![format!("{err:#}")];
                            s.valid_revision = None;
                        }
                    }
                }
            }
            let (audio_enabled, media_consumed, data_dir) = {
                let s = self.state.lock().unwrap();
                (
                    s.audio_enabled,
                    s.preview_clients > 0 || (s.output_requested && !s.display.screen_off_now()),
                    s.data_dir.clone(),
                )
            };
            let media_rule = self.state.lock().unwrap().applied.as_ref().is_some_and(|b|b.scene_project().rules.iter().any(|r|r.enabled && matches!(r.trigger,super::scenes::Trigger::Media{..})));
            let media_needed = media_rule || media_consumed
                && ((!demo
                    && draft
                        .as_ref()
                        .map(|(_, _, vm)| vm.uses_media())
                        .unwrap_or(false))
                    || live
                        .as_ref()
                        .map(|(_, _, vm)| vm.uses_media())
                        .unwrap_or(false));
            data.set_media(media_needed, &data_dir);
            let lyrics_needed = media_consumed
                && ((!demo && draft.as_ref().is_some_and(|(_, _, vm)| vm.uses_lyrics()))
                    || live.as_ref().is_some_and(|(_, _, vm)| vm.uses_lyrics()));
            data.set_lyrics(lyrics_needed, &data_dir);
            let draft_cities = draft
                .as_ref()
                .map(|(_, _, vm)| vm.weather_requests())
                .unwrap_or_default();
            let live_cities = live
                .as_ref()
                .map(|(_, _, vm)| vm.weather_requests())
                .unwrap_or_default();
            let queries: Vec<_> = draft_cities
                .into_iter()
                .chain(live_cities.clone())
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .take(8)
                .collect();
            let active = if !media_consumed {
                Vec::new()
            } else if demo {
                live_cities
            } else {
                queries.clone()
            };
            self.native_location.needed.store(active.iter().any(|q| q.use_device_location), Ordering::Relaxed);
            data.set_weather(queries, active);
            data.set_audio(audio_enabled);
            let external=self.external.snapshot();
            let external_now=super::external::now_ms();
            let mut values = data.collect(demo);
            external.insert(&mut values,external_now);
            let mut external_sampled=false;
            let t = boot.elapsed().as_secs_f64();
            let animation_off = self.state.lock().unwrap().display.screen_off_now();
            if !animation_off && !animation_was_off { animation_elapsed += dt; }
            animation_was_off = animation_off;
            values.insert("studio.animation_elapsed".into(), serde_json::json!(animation_elapsed));
            // One wall-clock sample serves preview and playback, independent of animation freeze.
            values.insert("studio.now".into(), serde_json::json!(external_now as f64 / 1000.0));
            if let Some((rev, bundle, vm)) = &draft {
                let needs_preview = {
                    let s = self.state.lock().unwrap();
                    s.preview_clients > 0
                        || acceleration_changed
                        || s.preview
                            .as_ref()
                            .map(|f| f.revision != revision)
                            .unwrap_or(true)
                };
                if *rev == revision && needs_preview {
                    external_sampled=true;
                    let result = renderer.render(vm, bundle, &values, t, dt).and_then(|r| {
                        Ok((
                            encoder.encode(&r.pixmap, vm.scene.render.jpeg_quality)?,
                            r.errors,
                            Arc::new(r.pixmap),
                        ))
                    });
                    let mut s = self.state.lock().unwrap();
                    if s.revision == *rev && s.presentation_enabled {
                        match result {
                            Ok((bytes, errors, pixels)) => {
                                seq += 1;
                                s.preview = Some(Frame {
                                    bytes,
                                    output: None,
                                    rotation: 0,
                                    seq,
                                    revision: *rev,
                                    width: vm.scene.canvas.width,
                                    height: vm.scene.canvas.height,
                                    brightness: 100,
                                });
                                s.valid_revision =
                                    if errors.is_empty() { Some(*rev) } else { None };
                                s.diagnostics = errors;
                                s.preview_pixels = Some(pixels);
                            }
                            Err(e) => {
                                s.valid_revision = None;
                                s.diagnostics = vec![format!("{e:#}")];
                            }
                        }
                    }
                }
            }
            if let Some(want) = apply {
                if let Some((rev, bundle, _)) = &draft {
                    if *rev == want {
                        let _io = self.project_io.lock().unwrap();
                        let valid = {
                            let s = self.state.lock().unwrap();
                            s.revision == want && s.valid_revision == Some(want)
                        };
                        if valid {
                            let result = (|| -> Result<SceneVm> {
                                let project=bundle.scene_project();
                                // Applying validates every scene, including unselected drafts.
                                for entry in &project.scenes {
                                    let b=bundle.scene_bundle(&entry.id)?;
                                    let vm=SceneVm::new(&b)?;
                                    let trial=renderer.render(&vm,&b,&values,t,dt)?;
                                    ensure!(trial.errors.is_empty(), "Scene {}: {}",entry.name,trial.errors.join("\n"));
                                }
                                let selected=bundle.scene_bundle(&project.default)?;
                                let vm=SceneVm::new(&selected)?;
                                let dir = self.state.lock().unwrap().data_dir.clone();
                                bundle.save_snapshot(&dir.join("applied.zip"))?;
                                Ok(vm)
                            })();
                            match result {
                                Ok(vm) => {
                                    let project=bundle.scene_project();
                                    live_scene=project.default.clone();
                                    let selected=bundle.scene_bundle(&live_scene).unwrap();
                                    live = Some((*rev, selected, vm));
                                    let mut s=self.state.lock().unwrap();
                                    s.applied=Some(bundle.clone());s.applied_revision=Some(*rev);
                                    s.playback=super::scenes::Playback{current:live_scene.clone(),source:"default".into(),switched_at_ms:super::scenes::now_ms(),..Default::default()};
                                    s.live=None;
                                    if let Err(e)=s.playback.save(&s.data_dir) {s.diagnostics.push(format!("Playback state: {e}"));}
                                }
                                Err(e) => self
                                    .state
                                    .lock()
                                    .unwrap()
                                    .diagnostics
                                    .push(format!("Apply: {e:#}")),
                            }
                        }
                    }
                }
            }
            // Actual playback always receives live data, even when the editor previews demo data.
            let mut live_values = if demo && live.is_some() {
                data.collect(false)
            } else {
                values.clone()
            };
            external.insert(&mut live_values,external_now);
            live_values.insert("studio.animation_elapsed".into(), serde_json::json!(animation_elapsed));
            live_values.insert("studio.now".into(), serde_json::json!(external_now as f64 / 1000.0));
            let next = {
                use chrono::Timelike;
                let mut s=self.state.lock().unwrap();
                if let Some(applied)=s.applied.as_ref() {
                    let project=applied.scene_project();
                    let before=s.playback.clone();let now=chrono::Local::now();
                    s.playback.tick(&project,&live_values,(now.hour()*60+now.minute()) as u16,super::scenes::now_ms());
                    let mut persisted=before;persisted.reasons=s.playback.reasons.clone();
                    if persisted!=s.playback {if let Err(e)=s.playback.save(&s.data_dir) {s.diagnostics.push(format!("Playback state: {e}"));}}
                    if s.playback.current!=live_scene {Some((s.applied_revision.unwrap_or(0),s.applied.as_ref().unwrap().clone(),s.playback.current.clone()))} else {None}
                } else {None}
            };
            if let Some((rev,bundle,id))=next {
                let result=bundle.scene_bundle(&id).and_then(|b|Ok((SceneVm::new(&b)?,b)));
                match result {
                    Ok((vm,b))=>{live=Some((rev,b,vm));live_scene=id;self.state.lock().unwrap().live=None;},
                    Err(e)=>self.state.lock().unwrap().diagnostics.push(format!("Switch: {e:#}")),
                }
            }
            // Reconcile after apply/automatic switching, before pacing, so a removed
            // source is cancelled in the same render turn. Only the currently applied/playing VM authorizes account access. Draft
            // previews and components in other applied scenes cannot start collectors.
            let usage_queries = {
                let s = self.state.lock().unwrap();
                if s.playback.current == live_scene { live.as_ref().map(|(_,_,vm)| vm.usage_requests()).unwrap_or_default() } else { vec![] }
            };
            data.set_usage(usage_queries);
            if let Some((rev, bundle, vm)) = &live {
                let display = self.state.lock().unwrap().display;
                let brightness = display.effective_now();
                let needs_live = {
                    let s = self.state.lock().unwrap();
                    !s.display.screen_off_now() && (acceleration_changed || s.output_requested
                        || s.preview_clients > 0
                        || s.live.as_ref().map(|f| f.revision != *rev).unwrap_or(true))
                };
                if needs_live {
                    external_sampled=true;
                    match renderer
                        .render(vm, bundle, &live_values, t, dt)
                        .and_then(|mut r| {
                            super::display::dim(&mut r.pixmap, brightness);
                            let output = if vm.scene.canvas.rotation == 0 {
                                None
                            } else {
                                Some(encoder.encode(
                                    &super::render::rotate_output(
                                        &r.pixmap,
                                        vm.scene.canvas.rotation,
                                    ),
                                    vm.scene.render.jpeg_quality,
                                )?)
                            };
                            Ok((encoder.encode(&r.pixmap, vm.scene.render.jpeg_quality)?, output))
                        }) {
                        Ok((bytes, output)) => {
                            seq += 1;
                            self.state.lock().unwrap().live = Some(Frame {
                                bytes,
                                output,
                                rotation: vm.scene.canvas.rotation,
                                seq,
                                revision: *rev,
                                width: vm.scene.canvas.width,
                                height: vm.scene.canvas.height,
                                brightness,
                            });
                        }
                        Err(e) => {
                            self.state
                                .lock()
                                .unwrap()
                                .diagnostics
                                .push(format!("Playback: {e:#}"));
                        }
                    }
                }
            }
            {
                let mut s = self.state.lock().unwrap();
                if external_sampled {self.external.consume(&external);}
                s.encoding_status=encoder.status.clone();
                s.gpu_status=renderer.gpu.status.clone();
                s.values = values;
                s.render_ms = start.elapsed().as_secs_f64() * 1000.;
                if s.diagnostics.len() > 16 {
                    s.diagnostics.truncate(16);
                }
            }
            let sound = {
                let s = self.state.lock().unwrap();
                s.values
                    .get("audio.spectrum")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().any(|v| v.as_f64().unwrap_or(0.) > 0.02))
                    .unwrap_or(false)
            };
            let pacing = self.state.lock().unwrap().display;
            let fps = draft
                .as_ref()
                .or(live.as_ref())
                .map(|(_, _, vm)| {
                    // Demo/audio data exists even in a pet-only scene. Only
                    // consumers request continuous redraw; holds/blackout can sleep.
                    let demand = |vm: &SceneVm| vm.animated()
                        || (demo && vm.uses_source("system."))
                        || (sound && vm.uses_source("audio.spectrum"));
                    let active = !animation_off && (demand(vm)
                        || live
                            .as_ref()
                            .map(|(_, _, vm)| demand(vm))
                            .unwrap_or(false));
                    pacing.refresh_rate(
                        active,
                        vm.scene.render.active_fps,
                        vm.scene.render.idle_fps,
                    )
                })
                .unwrap_or(2);
            let wait = Duration::from_secs_f64(1. / fps as f64).saturating_sub(start.elapsed());
            let deadline = Instant::now() + wait;
            while Instant::now() < deadline {
                if self.stop.load(Ordering::Relaxed) {
                    break;
                }
                {
                    let s = self.state.lock().unwrap();
                    if s.revision != seen || s.apply_request.is_some() || s.display != pacing || s.acceleration != settings || s.playback.current != live_scene {
                        break;
                    }
                }
                thread::sleep(
                    deadline
                        .saturating_duration_since(Instant::now())
                        .min(Duration::from_millis(10)),
                );
            }
        }
    }
    fn usb(&self) {
        let black = (|| -> Result<Frame> {
            let mut pixels = tiny_skia::Pixmap::new(1920, 462)
                .ok_or_else(|| anyhow::anyhow!("Black frame allocation failed"))?;
            pixels.fill(tiny_skia::Color::BLACK);
            Ok(Frame {
                bytes: jpeg(&pixels, 88)?,
                output: None,
                rotation: 0,
                seq: 0,
                revision: 0,
                width: 1920,
                height: 462,
                brightness: 100,
            })
        })();
        let black = match black {
            Ok(f) => f,
            Err(e) => {
                self.state.lock().unwrap().output_status = format!("黑屏初始化失败：{e}");
                return;
            }
        };
        let mut lcd: Option<crate::LyLcd> = None;
        let mut last_seq = u64::MAX;
        let mut last_send = Instant::now();
        let mut last_try = Instant::now() - Duration::from_secs(10);
        while !self.stop.load(Ordering::Relaxed) {
            let (requested, frame, display, blacked_out) = {
                let s = self.state.lock().unwrap();
                let off = s.display.screen_off_now();
                (
                    s.output_requested,
                    if off {
                        Some(black.clone())
                    } else {
                        s.live.clone()
                    },
                    s.display,
                    off,
                )
            };
            if !requested {
                if let Some(l) = lcd.take() {
                    let _ = l.release();
                }
                self.state.lock().unwrap().output_status = "已停止".into();
            } else if let Some(frame) = frame {
                if !blacked_out && frame.brightness != display.effective_now() {
                    self.state.lock().unwrap().output_status = "正在调节软件亮度".into();
                } else if (if frame.rotation == 90 || frame.rotation == 270 {
                    (frame.height, frame.width)
                } else {
                    (frame.width, frame.height)
                }) != (1920, 462)
                {
                    self.state.lock().unwrap().output_status = "尺寸不匹配：需要 1920 × 462".into();
                } else {
                    if lcd.is_none() && last_try.elapsed() >= Duration::from_secs(3) {
                        last_try = Instant::now();
                        match crate::LyLcd::open() {
                            Ok(l) => {
                                lcd = Some(l);
                                last_seq = u64::MAX;
                            }
                            Err(e) => {
                                self.state.lock().unwrap().output_status = format!("连接失败：{e}")
                            }
                        }
                    }
                    if let Some(l) = &lcd {
                        // LY firmware returns to its built-in logo after a few seconds
                        // without frames. Keep the cached black JPEG alive even though
                        // its sequence stays 0; no scene render or re-encode is needed.
                        if frame.seq != last_seq
                            || (blacked_out
                                && last_send.elapsed() >= super::display::BLACKOUT_KEEPALIVE)
                        {
                            match l.send_frame(frame.output.as_ref().unwrap_or(&frame.bytes)) {
                                Ok(()) => {
                                    last_seq = frame.seq;
                                    last_send = Instant::now();
                                    self.state.lock().unwrap().output_status = if blacked_out {
                                        if display.screen_off {
                                            "已黑屏（背光仍开启）"
                                        } else {
                                            "定时黑屏（背光仍开启）"
                                        }
                                    } else {
                                        "输出中"
                                    }
                                    .into();
                                }
                                Err(e) => {
                                    self.state.lock().unwrap().output_status = format!("断线：{e}");
                                    if let Some(l) = lcd.take() {
                                        let _ = l.release();
                                    }
                                    last_try = Instant::now();
                                }
                            }
                        } else if blacked_out {
                            self.state.lock().unwrap().output_status = if display.screen_off {
                                "已黑屏（背光仍开启）"
                            } else {
                                "定时黑屏（背光仍开启）"
                            }
                            .into();
                        }
                    }
                }
            } else {
                self.state.lock().unwrap().output_status = "请先应用一个有效场景".into();
            }
            thread::sleep(Duration::from_millis(30));
        }
        if let Some(l) = lcd {
            let _ = l.release();
        }
    }
    pub fn set_display(&self, update: super::display::Update) -> Result<super::display::Settings> {
        let mut state = self.state.lock().unwrap();
        let next = state.display.updated(update)?;
        next.save(&state.data_dir)?;
        state.display = next;
        if update.screen_off.is_some() {
            state.output_requested = true;
        }
        Ok(next)
    }
    pub fn snapshot(&self) -> Result<Vec<u8>> {
        let pixels = self
            .state
            .lock()
            .unwrap()
            .preview_pixels
            .clone()
            .ok_or_else(|| anyhow::anyhow!("Preview not ready"))?;
        png(&pixels)
    }
    pub fn set_presentation(&self, enabled: bool) {
        let mut state = self.state.lock().unwrap();
        state.presentation_enabled = enabled;
        if !enabled {
            state.preview = None;
            state.preview_pixels = None;
        }
    }
}
