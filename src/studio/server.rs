use super::{
    engine::{Engine, Workers},
    model::{rewrite, Scene},
    project::{safe_path, Bundle, MAX_PROJECT_BYTES},
    runtime::{Control, Mode, Settings, Status},
};
use anyhow::{Context, Result};
use axum::{
    body::{Body, Bytes},
    extract::{DefaultBodyLimit, Path, Query, State, WebSocketUpgrade},
    http::{HeaderValue, Request, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post, put},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    net::SocketAddr,
    path::PathBuf,
    time::Duration,
    sync::atomic::Ordering,
};

static WEB: include_dir::Dir<'_> = include_dir::include_dir!("$CARGO_MANIFEST_DIR/studio-web/dist");
#[derive(Clone)]
struct App {
    engine: Engine,
    token: String,
    host: String,
    allow_usb: bool,
    runtime: Control,
    http_stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
}
pub struct Options {
    pub port: u16,
    pub data_dir: PathBuf,
    pub project: Option<PathBuf>,
    pub demo: bool,
    pub allow_usb: bool,
    pub mode: Option<Mode>,
    pub studio_available: bool,
}
pub struct Service {
    pub engine: Engine,
    pub address: Option<SocketAddr>,
    pub url: Option<String>,
    pub runtime: Control,
    listener: Option<tokio::net::TcpListener>,
    app: App,
    workers: Workers,
    _lock: File,
    port: u16,
}
impl Service {
    pub async fn start(options: Options) -> Result<Self> {
        fs::create_dir_all(&options.data_dir)?;
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(options.data_dir.join("service.lock"))?;
        fs2::FileExt::try_lock_exclusive(&lock)
            .context("A Studio service is already running in this data directory")?;
        let recover = options.project.is_none() && options.data_dir.join("draft.zip").exists();
        let mut bundle = if let Some(path) = &options.project {
            Bundle::load(path)?
        } else if recover {
            Bundle::from_snapshot(&options.data_dir.join("draft.zip"))
                .or_else(|_| Bundle::from_snapshot(&options.data_dir.join("project.zip")))
                .unwrap_or_else(|_| Bundle::zen())
        } else if options.data_dir.join("project.zip").exists() {
            Bundle::from_snapshot(&options.data_dir.join("project.zip"))?
        } else {
            Bundle::zen()
        };
        let original = bundle.clone();
        let added=bundle.add_external_components()? | bundle.add_pet_component()?;
        let upgraded = added | if bundle.scenes.is_none() {super::migrate::upgrade(&mut bundle)?}else{false};
        if upgraded {
            let backups = options.data_dir.join("backups");
            fs::create_dir_all(&backups)?;
            original.save_snapshot(
                &backups.join(format!("pre-upgrade-{}.zip", rand::random::<u64>())),
            )?;
        }
        let workspace = options
            .project
            .clone()
            .unwrap_or_else(|| options.data_dir.join("workspace"));
        if !workspace.join("project.toml").exists() {
            bundle.write_directory(&workspace)?;
        }
        let settings = Settings::load(&options.data_dir);
        let mode = options.mode.unwrap_or_else(|| {
            let mode = settings.mode.unwrap_or(if options.studio_available {
                Mode::Studio
            } else {
                Mode::Webserver
            });
            if mode == Mode::Studio && !options.studio_available {
                Mode::Webserver
            } else {
                mode
            }
        });
        anyhow::ensure!(
            mode != Mode::Studio || options.studio_available,
            "Studio 独立窗口请使用原生 App；CLI 支持 simple / webserver"
        );
        let listener = if mode == Mode::Simple {
            None
        } else {
            Some(
                tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, options.port))
                    .await?,
            )
        };
        let address = listener
            .as_ref()
            .map(|listener| listener.local_addr())
            .transpose()?;
        let token = (0..32)
            .map(|_| format!("{:02x}", rand::random::<u8>()))
            .collect::<String>();
        let (engine, workers) = Engine::start(bundle, options.data_dir.clone(), options.demo)?;
        {
            let mut s = engine.state.lock().unwrap();
            s.audio_enabled = settings.audio_enabled;
            s.output_requested =
                options.allow_usb && (settings.output_requested || mode == Mode::Simple);
            s.workspace_stamp=Bundle::stamp(&workspace).ok();
            s.workspace = Some(workspace);
            if recover || upgraded {
                let saved = Bundle::from_snapshot(&s.data_dir.join("project.zip")).ok();
                if !saved
                    .map(|b| {
                        b.same_project(&s.draft)
                    })
                    .unwrap_or(false)
                {
                    s.saved_revision = 0;
                }
            }
        }
        // A first headless run has no editor to apply a scene. Existing playback
        // always wins over an un-applied draft.
        if mode == Mode::Simple && !options.data_dir.join("applied.zip").exists() {
            for _ in 0..100 {
                let valid = engine.state.lock().unwrap().valid_revision;
                if let Some(revision) = valid {
                    engine.apply(revision)?;
                    break;
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            for _ in 0..100 {
                if engine.state.lock().unwrap().applied_revision.is_some() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            if engine.state.lock().unwrap().applied_revision.is_none() {
                engine
                    .stop
                    .store(true, std::sync::atomic::Ordering::Relaxed);
                tokio::task::spawn_blocking(move || workers.join()).await?;
                anyhow::bail!("简洁模式启动失败：没有可播放的有效场景");
            }
        }
        engine.set_presentation(mode != Mode::Simple);
        let url = address.map(|address| format!("http://{address}/#token={token}"));
        let runtime = Control::new(engine.clone(), mode, options.studio_available, url.clone());
        let app = App {
            engine: engine.clone(),
            token,
            host: address
                .map(|address| address.to_string())
                .unwrap_or_default(),
            allow_usb: options.allow_usb,
            runtime: runtime.clone(),
            http_stop: Default::default(),
        };
        write_instance(&app)?;
        Ok(Self {
            engine,
            address,
            url,
            listener,
            app,
            workers,
            _lock: lock,
            port: address
                .map(|address| address.port())
                .unwrap_or(options.port),
            runtime,
        })
    }
    pub async fn run(
        self,
        shutdown: impl std::future::Future<Output = ()> + Send + 'static,
    ) -> Result<()> {
        let mut app = self.app;
        let mut listener = self.listener;
        let mut changes = self.runtime.changes.subscribe();
        let mut shutdown = std::pin::pin!(shutdown);
        let mut port = self.port;
        let studio_available = self.runtime.status.borrow().studio_available;
        let mut server = None;
        loop {
            if let Some(listener) = listener.take() {
                let router = router(app.clone());
                let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
                let handle = tokio::spawn(async move {
                    axum::serve(listener, router)
                        .with_graceful_shutdown(async {
                            let _ = stopped.await;
                        })
                        .await
                });
                server = Some((stop, handle));
            }
            tokio::select! {
                _ = &mut shutdown => break,
                result = changes.changed() => { if result.is_err() { break; } }
            }
            let mode = *changes.borrow_and_update();
            if mode == Mode::Simple {
                app.http_stop
                    .store(true, std::sync::atomic::Ordering::Relaxed);
                if let Some((stop, handle)) = server.take() {
                    let _ = stop.send(());
                    handle.await??;
                }
                self.engine.set_presentation(false);
                app.host.clear();
                self.runtime.status.send_replace(Status {
                    mode,
                    studio_available,
                    url: None,
                });
            } else {
                if server.is_none() {
                    let bound =
                        tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port))
                            .await?;
                    let address = bound.local_addr()?;
                    port = address.port();
                    app.host = address.to_string();
                    app.http_stop = Default::default();
                    listener = Some(bound);
                }
                self.engine.set_presentation(true);
                self.runtime.status.send_replace(Status {
                    mode,
                    studio_available,
                    url: Some(format!("http://{}/#token={}", app.host, app.token)),
                });
            }
            write_instance(&app)?;
        }
        app.http_stop
            .store(true, std::sync::atomic::Ordering::Relaxed);
        self.engine
            .stop
            .store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some((stop, handle)) = server.take() {
            let _ = stop.send(());
            handle.await??;
        }
        let dir = self.engine.state.lock().unwrap().data_dir.clone();
        let _ = fs::remove_file(dir.join("instance.json"));
        tokio::task::spawn_blocking(move || self.workers.join()).await?;
        Ok(())
    }
}
fn write_instance(app: &App) -> Result<()> {
    let state = app.engine.state.lock().unwrap();
    let status = app.runtime.status.borrow();
    let mut options = OpenOptions::new();
    options.create(true).truncate(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(state.data_dir.join("instance.json"))?;
    use std::io::Write;
    file.write_all(&serde_json::to_vec(&json!({"url":status.url,"address":if app.host.is_empty(){None}else{Some(&app.host)},"pid":std::process::id(),"mode":status.mode}))?)?;
    Ok(())
}
fn router(app: App) -> Router {
    Router::new()
        .route(
            "/api/v1/health",
            get(|| async { Json(json!({"version":1,"name":"Trofeo Studio"})) }),
        )
        .route("/api/v1/external/values", put(external_push).layer(DefaultBodyLimit::max(super::external::MAX_BYTES)))
        .route("/api/v1/external/status", get(external_status))
        .route("/api/v1/external/values/{key}", axum::routing::delete(external_delete))
        .route("/api/v1/external/apps", get(external_apps).post(external_manage).layer(DefaultBodyLimit::max(super::external::MAX_BYTES)))
        .route("/api/v1/external/pet-control", get(pet_control).put(set_pet_control))
        .route("/api/v1/session", post(session))
        .route("/api/v1/project", get(project).put(draft))
        .route("/api/v1/layout", put(layout))
        .route("/api/v1/scenes", post(scenes))
        .route("/api/v1/playback", post(playback))
        .route("/api/v1/rules", put(rules))
        .route("/api/v1/ui", get(ui).put(set_ui))
        .route("/api/v1/acceleration", put(set_acceleration))
        .route("/api/v1/save", post(save))
        .route("/api/v1/reload", post(reload))
        .route("/api/v1/apply", post(apply))
        .route("/api/v1/discard-draft", post(discard_draft))
        .route("/api/v1/mode", post(mode))
        .route("/api/v1/runtime", post(runtime))
        .route("/api/v1/audio", post(audio))
        .route("/api/v1/template", post(template))
        .route("/api/v1/import", post(import))
        .route("/api/v1/export", get(export))
        .route("/api/v1/pets", post(pet_import).layer(DefaultBodyLimit::max(7 * super::pet::MAX_INPUT_FILE + 64 * 1024)))
        .route("/api/v1/assets", post(asset_upload))
        .route("/api/v1/assets/{*path}", get(asset))
        .route(
            "/api/v1/sources",
            get(sources),
        )
        .route("/api/v1/output", post(output))
        .route("/api/v1/display", post(display))
        .route("/api/v1/location", axum::routing::put(set_location))
        .route("/api/v1/location/request", post(request_native_location))
        .route(
            "/api/v1/media/players",
            get(media_players).put(set_media_players),
        )
        .route(
            "/api/v1/agents/hooks",
            get(agent_hooks).post(install_agent_hooks),
        )
        .route("/api/v1/frames", get(frames))
        .route("/api/v1/snapshot", get(snapshot))
        .fallback(get(static_file))
        .layer(DefaultBodyLimit::max(MAX_PROJECT_BYTES + 1024))
        .layer(middleware::from_fn_with_state(app.clone(), guard))
        .with_state(app)
}

#[cfg(test)]
mod runtime_tests {
    use super::*;

    #[tokio::test]
    async fn runtime_switches_close_http_release_preview_and_keep_playback_and_draft() {
        let dir = std::env::temp_dir().join(format!("trofeo-modes-{}", rand::random::<u64>()));
        fs::create_dir_all(&dir).unwrap();
        let mut live = Bundle::zen();
        let mut scenes=live.scene_project();
        scenes.scenes.push(super::super::scenes::Entry{id:"other".into(),name:"另一场景".into(),source:live.source.clone()});
        live.scenes=Some(scenes);
        live.save_snapshot(&dir.join("applied.zip")).unwrap();
        let mut draft = live.clone();
        draft
            .scripts
            .get_mut("text.lua")
            .unwrap()
            .push_str("\n-- pending editor change\n");
        draft.save_snapshot(&dir.join("draft.zip")).unwrap();
        let service = Service::start(Options {
            port: 0,
            data_dir: dir.clone(),
            project: None,
            demo: true,
            allow_usb: false,
            mode: Some(Mode::Studio),
            studio_available: true,
        })
        .await
        .unwrap();
        let engine = service.engine.clone();
        let runtime = service.runtime.clone();
        let address = service.address.unwrap();
        let (stop, stopped) = tokio::sync::oneshot::channel();
        let task = tokio::spawn(service.run(async {
            let _ = stopped.await;
        }));
        for _ in 0..100 {
            if {
                let state = engine.state.lock().unwrap();
                state.preview.is_some() && state.live.is_some()
            } {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(engine.state.lock().unwrap().preview.is_some());
        let previous_seq=engine.state.lock().unwrap().live.as_ref().unwrap().seq;
        engine.switch_scene(Some("other".into()),true).unwrap();
        // Scene selection precedes its render tick. Wait for the selected scene's
        // actual frame before testing whether mode changes preserve that frame.
        for _ in 0..100 {
            if engine.state.lock().unwrap().live.as_ref().is_some_and(|f|f.seq>previous_seq) {break;}
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(engine.state.lock().unwrap().live.as_ref().is_some_and(|f|f.seq>previous_seq));
        let before = engine.view();
        let applied = fs::read(dir.join("applied.zip")).unwrap();
        runtime.request(Mode::Webserver).unwrap();
        for _ in 0..100 {
            if runtime.status.borrow().mode == Mode::Webserver {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert!(tokio::net::TcpStream::connect(address).await.is_ok());
        runtime.request(Mode::Simple).unwrap();
        for _ in 0..100 {
            if runtime.status.borrow().mode == Mode::Simple {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert_eq!(runtime.status.borrow().mode, Mode::Simple);
        assert!(tokio::net::TcpStream::connect(address).await.is_err());
        assert!(!engine.stop.load(std::sync::atomic::Ordering::Relaxed));
        assert!(!engine.state.lock().unwrap().presentation_enabled);
        assert!(engine.state.lock().unwrap().preview.is_none());
        assert!(engine.snapshot().is_err());
        assert!(engine.state.lock().unwrap().live.is_some());
        runtime.request(Mode::Studio).unwrap();
        for _ in 0..100 {
            if runtime.status.borrow().mode == Mode::Studio
                && engine.state.lock().unwrap().preview.is_some()
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
        assert_eq!(runtime.status.borrow().mode, Mode::Studio);
        assert!(tokio::net::TcpStream::connect(address).await.is_ok());
        assert!(engine.state.lock().unwrap().preview.is_some());
        let after = engine.view();
        for key in [
            "source",
            "scripts",
            "revision",
            "applied_revision",
            "demo",
            "audio_enabled",
            "display",
            "ui",
            "playback",
            "scenes",
        ] {
            assert_eq!(after[key], before[key], "{key}");
        }
        assert_eq!(fs::read(dir.join("applied.zip")).unwrap(), applied);
        assert_eq!(
            Bundle::from_snapshot(&dir.join("draft.zip"))
                .unwrap()
                .scripts,
            draft.scripts
        );
        stop.send(()).unwrap();
        task.await.unwrap().unwrap();
        assert!(!dir.join("instance.json").exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
struct ApiError(StatusCode, String);
impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({"error":self.1}))).into_response()
    }
}
impl From<anyhow::Error> for ApiError {
    fn from(e: anyhow::Error) -> Self {
        let msg = format!("{e:#}");
        Self(
            if msg.contains("REVISION_CONFLICT") {
                StatusCode::CONFLICT
            } else {
                StatusCode::UNPROCESSABLE_ENTITY
            },
            msg,
        )
    }
}
type Api<T> = std::result::Result<T, ApiError>;

async fn guard(State(a): State<App>, mut req: Request<Body>, next: Next) -> Response {
    let h = req.headers();
    if h.get("host").and_then(|v| v.to_str().ok()) != Some(a.host.as_str()) {
        return (StatusCode::FORBIDDEN, "Invalid Host").into_response();
    }
    if let Some(origin) = h.get("origin").and_then(|v| v.to_str().ok()) {
        if origin != format!("http://{}", a.host) {
            return (StatusCode::FORBIDDEN, "Invalid Origin").into_response();
        }
    }
    if h.get("sec-fetch-site").and_then(|v| v.to_str().ok()) == Some("cross-site") {
        return (StatusCode::FORBIDDEN, "Cross-site request rejected").into_response();
    }
    let path = req.uri().path();
    let bearer = h.get("authorization").and_then(|v|v.to_str().ok()).and_then(|v|v.strip_prefix("Bearer "));
    let external_route=matches!(path,"/api/v1/external/values"|"/api/v1/external/status")||path.starts_with("/api/v1/external/values/");
    if external_route {
        match a.engine.external.snapshot().authenticate(bearer.unwrap_or("")) {
            Ok(id)=>{let auth=ExternalAuth{app_id:id,token:bearer.unwrap().to_string()};req.extensions_mut().insert(auth);},
            Err(e)=>return external_error(e),
        }
    } else if path.starts_with("/api/") && path != "/api/v1/session" && path != "/api/v1/health" {
        let cookie=h.get("cookie").and_then(|v|v.to_str().ok()).is_some_and(|s|s.split(';').any(|c|c.trim()==format!("trofeo_session={}",a.token)));
        if bearer.is_some_and(|t|a.engine.external.snapshot().authenticate(t).is_ok()) {
            return (StatusCode::FORBIDDEN,Json(json!({"error":"External credentials cannot access management endpoints"}))).into_response();
        }
        if bearer != Some(a.token.as_str()) && !cookie {
            return (StatusCode::UNAUTHORIZED,Json(json!({"error":"请使用 App 或终端提供的完整 Studio 链接打开页面"}))).into_response();
        }
    }
    let mut response = next.run(req).await;
    let hdr = response.headers_mut();
    hdr.insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    hdr.insert("x-frame-options", HeaderValue::from_static("DENY"));
    hdr.insert("referrer-policy", HeaderValue::from_static("no-referrer"));
    hdr.insert("cache-control", HeaderValue::from_static("no-store"));
    hdr.insert("content-security-policy",HeaderValue::from_static("default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' blob: data:; connect-src 'self' ws://127.0.0.1:*; font-src 'self'; frame-ancestors 'none'"));
    response
}
#[derive(Clone)]
struct ExternalAuth { app_id:String, token:String }
fn external_error(e:super::external::Error)->Response {
    let mut r=(StatusCode::from_u16(e.code).unwrap(),Json(json!({"error":e.message}))).into_response();
    if e.code==429 {r.headers_mut().insert("retry-after",HeaderValue::from_static("1"));} r
}
async fn external_transaction(a:App,op:impl FnOnce(&mut super::external::Snapshot)->std::result::Result<std::result::Result<Value,super::external::Error>,super::external::Error>+Send+'static)->Response {
    let runtime=a.engine.external.clone();
    match tokio::task::spawn_blocking(move|| {
        let (result,state)=super::external::transaction(&runtime.dir,op)?;runtime.publish(state);result
    }).await {
        Ok(Ok(v))=>Json(v).into_response(),
        Ok(Err(e))=>external_error(e),
        Err(_)=>(StatusCode::INTERNAL_SERVER_ERROR,Json(json!({"error":"External worker unavailable"}))).into_response(),
    }
}
async fn external_push(State(a):State<App>,axum::Extension(auth):axum::Extension<ExternalAuth>,body:Bytes)->Response {
    external_transaction(a,move|s|{let now=super::external::now_ms();s.request(&auth.token,Some(&auth.app_id),now,|s,id|s.write_values(id,super::external::decode(&body)?,now))}).await
}
async fn external_status(State(a):State<App>,axum::Extension(auth):axum::Extension<ExternalAuth>)->Response {
    let consumed=a.engine.external.consumed(&auth.app_id);
    external_transaction(a,move|s| {let now=super::external::now_ms();s.request(&auth.token,Some(&auth.app_id),now,|s,id|Ok(s.status(id,now,consumed)))}).await
}
async fn external_delete(State(a):State<App>,axum::Extension(auth):axum::Extension<ExternalAuth>,Path(key):Path<String>)->Response {
    external_transaction(a,move|s|{let now=super::external::now_ms();s.request(&auth.token,Some(&auth.app_id),now,|s,id|s.delete_value(id,&key,now))}).await
}
async fn external_apps(State(a):State<App>)->Json<Value> {
    let s=a.engine.external.snapshot();
    Json(json!({"apps":s.apps.keys().map(|id|s.status(id,super::external::now_ms(),a.engine.external.consumed(id))).collect::<Vec<_>>(),"error":*a.engine.external.error.lock().unwrap()}))
}
async fn external_manage(State(a):State<App>,body:Bytes)->Response {
    if body.len()>super::external::MAX_BYTES {return external_error(super::external::Error{code:413,message:"Request exceeds 64 KiB"});}
    let request=match serde_json::from_slice::<super::external::Manage>(&body){Ok(m)=>m,Err(_)=>return external_error(super::external::Error{code:422,message:"Invalid management JSON"})};
    external_transaction(a,move|s|Ok(s.manage(request))).await
}
async fn pet_control(State(a):State<App>)->Json<Value> {
    Json(serde_json::to_value(a.engine.external.snapshot().pet_control_status(super::external::now_ms())).unwrap())
}
async fn set_pet_control(State(a):State<App>,body:Bytes)->Response {
    let config = match serde_json::from_slice::<super::external::PetControl>(&body) {
        Ok(config) => config,
        Err(_) => return external_error(super::external::Error { code:422, message:"Invalid pet control configuration" }),
    };
    external_transaction(a,move|s|s.set_pet_control(config).map(Ok)).await
}
async fn sources(State(a):State<App>)->Json<Value> {
    let mut sources=super::data::sources();sources.as_array_mut().unwrap().extend(a.engine.external.snapshot().sources());Json(sources)
}
async fn session(State(a): State<App>, Json(v): Json<Value>) -> Response {
    if v.get("token").and_then(Value::as_str) != Some(&a.token) {
        return (StatusCode::UNAUTHORIZED, "Invalid startup token").into_response();
    }
    let mut r = Json(json!({"ok":true})).into_response();
    r.headers_mut().insert(
        "set-cookie",
        HeaderValue::from_str(&format!(
            "trofeo_session={}; HttpOnly; SameSite=Strict; Path=/",
            a.token
        ))
        .unwrap(),
    );
    r
}
async fn project(State(a): State<App>) -> Json<Value> {
    let mut view = a.engine.view();
    view["pet_control"] = serde_json::to_value(a.engine.external.snapshot().pet_control_status(super::external::now_ms())).unwrap();
    view["runtime"] = serde_json::to_value(a.runtime.status.borrow().clone()).unwrap();
    Json(view)
}
#[derive(Deserialize)]
struct RuntimeUpdate {
    mode: Mode,
}
async fn runtime(State(a): State<App>, Json(update): Json<RuntimeUpdate>) -> Api<Json<Value>> {
    a.runtime.request(update.mode)?;
    Ok(Json(json!({"ok":true,"mode":update.mode})))
}
#[derive(Deserialize)]
struct Draft {
    revision: u64,
    source: String,
    scripts: BTreeMap<String, String>,
}
async fn draft(State(a): State<App>, Json(v): Json<Draft>) -> Api<Json<Value>> {
    let mut b = a.engine.state.lock().unwrap().draft.clone();
    b.source = v.source;
    b.scripts = v.scripts;
    let rev = a.engine.replace_edited(v.revision, b)?;
    Ok(Json(json!({"revision":rev})))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneUpdate {
    revision:u64,
    action:SceneAction,
    #[serde(default)] id:String,
    #[serde(default)] name:String,
    #[serde(default)] order:Vec<String>,
}
#[derive(Deserialize)]
#[serde(rename_all="snake_case")]
enum SceneAction { New, Copy, Rename, Delete, Reorder, Preview, Default }
async fn scenes(State(a):State<App>,Json(v):Json<SceneUpdate>)->Api<Json<Value>> {
    let mut b=a.engine.state.lock().unwrap().draft.clone();
    let mut p=b.scene_project();
    match v.action {
        SceneAction::New | SceneAction::Copy => {
            let source=if matches!(v.action,SceneAction::Copy) {
                p.scenes.iter().find(|e|e.id==v.id).context("Unknown scene")?.source.clone()
            } else {
                let mut scene=Scene::parse(&Bundle::zen().source)?;scene.name="新场景".into();scene.components.clear();
                toml::to_string_pretty(&scene).map_err(anyhow::Error::from)?
            };
            let id=format!("scene-{:016x}",rand::random::<u64>());
            p.scenes.push(super::scenes::Entry{id:id.clone(),name:if v.name.is_empty(){"新场景".into()}else{v.name},source});
            b.scenes=Some(p);b.select_scene(&id)?;
        },
        SceneAction::Preview=>{b.select_scene(&v.id)?;},
        SceneAction::Rename=>{p.scenes.iter_mut().find(|e|e.id==v.id).context("Unknown scene")?.name=v.name;b.scenes=Some(p);},
        SceneAction::Delete=>{
            if !(p.scenes.len()>1 && p.scenes.iter().any(|e|e.id==v.id)) {return Err(anyhow::anyhow!("Cannot delete the last/unknown scene").into());}
            p.scenes.retain(|e|e.id!=v.id);
            if p.default==v.id {p.default=p.scenes[0].id.clone();}
            if p.preview==v.id {p.preview=p.default.clone();b.source=p.scenes.iter().find(|e|e.id==p.preview).unwrap().source.clone();}
            p.rules.retain(|r|r.target!=v.id);b.scenes=Some(p);
        },
        SceneAction::Default=>{p.default=v.id;b.scenes=Some(p);},
        SceneAction::Reorder=>{
            if v.order.len()!=p.scenes.len() {return Err(anyhow::anyhow!("Incomplete scene order").into());}
            let mut ordered=Vec::new();
            for id in v.order {let i=p.scenes.iter().position(|e|e.id==id).context("Duplicate/unknown scene order")?;ordered.push(p.scenes.remove(i));}
            p.scenes=ordered;b.scenes=Some(p);
        }
    }
    let revision=a.engine.replace_edited(v.revision,b)?;
    {let s=a.engine.state.lock().unwrap();s.draft.save_snapshot(&s.data_dir.join("draft.zip"))?;}
    Ok(Json(json!({"revision":revision})))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlaybackUpdate { #[serde(default)] scene:Option<String>, #[serde(default)] hold:bool }
async fn playback(State(a):State<App>,Json(v):Json<PlaybackUpdate>)->Api<Json<Value>> {
    a.engine.switch_scene(v.scene,v.hold)?;Ok(Json(json!({"ok":true})))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RulesUpdate {revision:u64,rules:Vec<super::scenes::Rule>,minimum_dwell_seconds:u32}
async fn rules(State(a):State<App>,Json(v):Json<RulesUpdate>)->Api<Json<Value>> {
    let mut b=a.engine.state.lock().unwrap().draft.clone();let mut p=b.scene_project();
    p.rules=v.rules;p.minimum_dwell_seconds=v.minimum_dwell_seconds;b.scenes=Some(p);
    let revision=a.engine.replace(v.revision,b)?;Ok(Json(json!({"revision":revision})))
}
#[derive(Deserialize)]
struct Layout {
    revision: u64,
    scene: Scene,
}
async fn layout(State(a): State<App>, Json(mut v): Json<Layout>) -> Api<Json<Value>> {
    let mut b = a.engine.state.lock().unwrap().draft.clone();
    v.scene.snap_to_grid();
    b.source = rewrite(&b.source, &v.scene)?;
    // Only an explicit layout edit can materialize the optional library script.
    // Opening a project leaves its bytes alone; project-owned/custom Lua wins.
    let mut library_script = None;
    if v.scene.components.iter().any(|c| c.component == "usage.subscription")
        && super::lua::descriptors(&b)?["usage.subscription"].file == super::usage::LIBRARY_FILE {
        let mut file = "subscription_usage.lua".to_string();
        let mut suffix = 1;
        while b.scripts.contains_key(&file) { file = format!("trofeo-{suffix}-subscription_usage.lua"); suffix += 1; }
        b.scripts.insert(file.clone(), super::usage::LUA.into());
        library_script = Some(json!({"file":file,"source":super::usage::LUA}));
    }
    let source = b.source.clone();
    let rev = a.engine.replace_edited(v.revision, b)?;
    Ok(Json(
        json!({"revision":rev,"source":source,"scene":v.scene,"library_script":library_script}),
    ))
}
async fn save(State(a): State<App>) -> Api<Json<Value>> {
    a.engine.save()?;
    Ok(Json(json!({"ok":true})))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DiscardDraft {
    revision: u64,
}
async fn discard_draft(State(a): State<App>, Json(v): Json<DiscardDraft>) -> Api<Json<Value>> {
    let engine = a.engine.clone();
    tokio::task::spawn_blocking(move || engine.discard_draft(v.revision))
        .await.map_err(anyhow::Error::from)??;
    Ok(project(State(a)).await)
}
async fn reload(State(a): State<App>, Json(v): Json<Value>) -> Api<Json<Value>> {
    let path = a
        .engine
        .state
        .lock()
        .unwrap()
        .workspace
        .clone()
        .ok_or_else(|| ApiError(StatusCode::NOT_FOUND, "No workspace".into()))?;
    let b = Bundle::load(&path)?;
    let rev = a.engine.replace(v["revision"].as_u64().unwrap_or(0), b)?;
    Ok(Json(json!({"revision":rev})))
}
async fn apply(State(a): State<App>, Json(v): Json<Value>) -> Api<Json<Value>> {
    a.engine.apply(
        v["revision"]
            .as_u64()
            .ok_or_else(|| ApiError(StatusCode::BAD_REQUEST, "revision required".into()))?,
    )?;
    Ok(Json(json!({"ok":true})))
}
async fn mode(State(a): State<App>, Json(v): Json<Value>) -> Json<Value> {
    a.engine.state.lock().unwrap().demo = v["demo"].as_bool().unwrap_or(false);
    Json(json!({"ok":true}))
}
async fn audio(State(a): State<App>, Json(v): Json<Value>) -> Json<Value> {
    a.engine.state.lock().unwrap().audio_enabled = v["enabled"].as_bool().unwrap_or(false);
    Json(json!({"ok":true}))
}
async fn template(State(a): State<App>, Json(v): Json<Value>) -> Api<Json<Value>> {
    let rev = v["revision"].as_u64().unwrap_or(0);
    let mut b = Bundle::zen();
    if v["blank"] == true {
        let mut s = Scene::parse(&b.source)?;
        s.name = "空白项目".into();
        s.components.clear();
        b.source = toml::to_string_pretty(&s).map_err(anyhow::Error::from)?;
    }
    let revision = a.engine.replace(rev, b)?;
    Ok(Json(json!({"revision":revision})))
}
async fn import(
    State(a): State<App>,
    Query(q): Query<BTreeMap<String, String>>,
    body: Bytes,
) -> Api<Json<Value>> {
    let rev = q.get("revision").and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut b = Bundle::import(&body)?;
    b.add_external_components()?;
    b.add_pet_component()?;
    if b.scenes.is_none() {super::migrate::upgrade(&mut b)?;}
    for entry in &b.scene_project().scenes {Scene::parse(&entry.source)?;}
    let revision = a.engine.replace(rev, b)?;
    Ok(Json(json!({"revision":revision})))
}
async fn export(State(a): State<App>) -> Api<Response> {
    let b = a.engine.state.lock().unwrap().draft.clone();
    let data = b.export()?;
    Ok((
        [
            ("content-type", "application/zip"),
            (
                "content-disposition",
                "attachment; filename=trofeo-project.zip",
            ),
        ],
        data,
    )
        .into_response())
}
async fn pet_import(
    State(a): State<App>,
    Query(q): Query<BTreeMap<String, String>>,
    mut multipart: axum::extract::Multipart,
) -> Api<Json<Value>> {
    let rev = q.get("revision").and_then(|v| v.parse().ok()).unwrap_or(0);
    let id = q.get("id").cloned().unwrap_or_else(|| "dsh".into());
    let fps = q.get("fps").map(|v| v.parse::<u32>()).transpose().map_err(anyhow::Error::from)?.unwrap_or(6);
    let mut bundle = a.engine.state.lock().unwrap().draft.clone();
    if bundle.assets.keys().any(|p| p.starts_with(&format!("pets/{id}/"))) { return Err(anyhow::anyhow!("Pet id already exists; choose a new id").into()); }
    let work = super::pet::WorkDir::new()?;
    let mut seen = std::collections::BTreeSet::new();
    while let Some(mut field) = multipart.next_field().await.map_err(anyhow::Error::from)? {
        let name = field.file_name().context("Animation filename missing")?.to_string();
        if !super::pet::CLIPS.iter().any(|(_,n)| name == format!("{n}.webm")) || !seen.insert(name.clone()) { return Err(anyhow::anyhow!("Only the seven configured DSH WebM files are accepted, once each").into()); }
        let mut bytes = Vec::new();
        while let Some(chunk) = field.chunk().await.map_err(anyhow::Error::from)? {
            if bytes.len() + chunk.len() > super::pet::MAX_INPUT_FILE { return Err(anyhow::anyhow!("Animation exceeds 16 MiB").into()); }
            bytes.extend_from_slice(&chunk);
        }
        fs::write(work.0.join(name), bytes).context("Writing isolated animation upload")?;
    }
    if seen.len() != 7 { return Err(anyhow::anyhow!("Select a directory containing all seven configured DSH WebM files").into()); }
    let (manifest, assets) = tokio::task::spawn_blocking(move || super::pet::convert(&work.0, &id, fps)).await.context("Pet conversion task failed")??;
    bundle.add_pet_component()?;
    bundle.assets.extend(assets);
    super::pet::manifests(&bundle)?;
    let revision = a.engine.replace(rev, bundle)?;
    Ok(Json(json!({"revision":revision,"pet":manifest})))
}

async fn asset_upload(
    State(a): State<App>,
    Query(q): Query<BTreeMap<String, String>>,
    body: Bytes,
) -> Api<Json<Value>> {
    let name = q
        .get("name")
        .filter(|n| safe_path(n) && !n.contains('/'))
        .ok_or_else(|| ApiError(StatusCode::BAD_REQUEST, "Invalid asset name".into()))?
        .clone();
    let rev = q.get("revision").and_then(|v| v.parse().ok()).unwrap_or(0);
    let format = image::guess_format(&body).map_err(anyhow::Error::from)?;
    if !matches!(format, image::ImageFormat::Png | image::ImageFormat::Jpeg) {
        return Err(ApiError(
            StatusCode::BAD_REQUEST,
            "Only PNG/JPEG supported".into(),
        ));
    }
    let mut reader = image::ImageReader::with_format(std::io::Cursor::new(&body), format);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    reader.decode().map_err(anyhow::Error::from)?;
    let mut b = a.engine.state.lock().unwrap().draft.clone();
    b.assets.insert(name.clone(), body.to_vec());
    let revision = a.engine.replace(rev, b)?;
    Ok(Json(json!({"revision":revision,"name":name})))
}
async fn asset(State(a): State<App>, Path(path): Path<String>) -> Api<Response> {
    let s = a.engine.state.lock().unwrap();
    let data = if path.starts_with(super::pet::BUILTIN_PREFIX) {
        super::pet::builtin_asset(&path)
    } else {
        s.draft.assets.get(&path).map(Vec::as_slice)
    }.ok_or_else(|| ApiError(StatusCode::NOT_FOUND, "Asset not found".into()))?.to_vec();
    let mime = if data.starts_with(b"\x89PNG") {
        "image/png"
    } else {
        "image/jpeg"
    };
    Ok(([("content-type", mime)], data).into_response())
}
async fn output(State(a): State<App>, Json(v): Json<Value>) -> Api<Json<Value>> {
    let enabled = v["enabled"].as_bool().unwrap_or(false);
    if enabled && !a.allow_usb {
        return Err(ApiError(
            StatusCode::FORBIDDEN,
            "This server was started with --no-usb".into(),
        ));
    }
    let mut s = a.engine.state.lock().unwrap();
    if enabled && s.applied_revision.is_none() {
        return Err(ApiError(
            StatusCode::CONFLICT,
            "请先应用一个有效场景".into(),
        ));
    }
    s.output_requested = enabled;
    Ok(Json(json!({"ok":true})))
}
async fn set_acceleration(
    State(a): State<App>,
    Json(settings): Json<super::acceleration::Settings>,
) -> Api<Json<Value>> {
    let mut s=a.engine.state.lock().unwrap();
    settings.save(&s.data_dir)?;
    s.acceleration=settings;
    Ok(Json(serde_json::to_value(settings).unwrap()))
}
async fn ui(State(a): State<App>) -> Json<Value> {
    Json(serde_json::to_value(&a.engine.state.lock().unwrap().ui).unwrap())
}
async fn set_ui(
    State(a): State<App>,
    Json(settings): Json<super::theme::UiSettings>,
) -> Api<Json<Value>> {
    settings
        .validate()
        .map_err(|e| ApiError(StatusCode::UNPROCESSABLE_ENTITY, e.to_string()))?;
    let mut s = a.engine.state.lock().unwrap();
    settings.save(&s.data_dir)?;
    s.ui = settings;
    Ok(Json(serde_json::to_value(&s.ui).unwrap()))
}
async fn set_location(
    State(a): State<App>,
    Json(update): Json<super::location::Update>,
) -> Api<Json<Value>> {
    let next = super::location::Settings::from_update(update)
        .map_err(|e| ApiError(StatusCode::UNPROCESSABLE_ENTITY, e.to_string()))?;
    let (location, dir) = {
        let s = a.engine.state.lock().unwrap();
        (s.location.clone(), s.data_dir.clone())
    };
    tokio::task::spawn_blocking(move || -> anyhow::Result<()> {
        let mut location = location.lock().unwrap();
        next.save(&dir)?;
        *location = next;
        Ok(())
    })
    .await
    .map_err(anyhow::Error::from)??;
    a.engine.native_location.pending.store(false, Ordering::Relaxed);
    a.engine.native_location.commands.send_replace(super::location::NativeCommand::Stop);
    let s = a.engine.state.lock().unwrap();
    let view = a.engine.native_location.view(&s.location.lock().unwrap());
    Ok(Json(view))
}
async fn request_native_location(State(a): State<App>) -> Api<Json<Value>> {
    let native = &a.engine.native_location;
    if !native.available.load(Ordering::Relaxed) {
        return Err(ApiError(StatusCode::CONFLICT, "当前服务没有原生定位能力，请使用浏览器单次定位".into()));
    }
    let s = a.engine.state.lock().unwrap();
    let mut location = s.location.lock().unwrap();
    let mut next = location.clone();
    next.native_enabled = true;
    next.timezone = None; // Native fallback always follows this Mac, not a remote browser.
    next.save(&s.data_dir)?;
    *location = next;
    native.pending.store(true, Ordering::Relaxed);
    native.commands.send_replace(super::location::NativeCommand::Request);
    Ok(Json(native.view(&location)))
}
async fn media_players(State(a): State<App>) -> Json<Value> {
    Json(
        a.engine
            .state
            .lock()
            .unwrap()
            .media_players
            .lock()
            .unwrap()
            .view(),
    )
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MediaPlayersUpdate {
    allowed: std::collections::BTreeSet<String>,
}
async fn set_media_players(
    State(a): State<App>,
    Json(update): Json<MediaPlayersUpdate>,
) -> Api<Json<Value>> {
    let (players, dir) = {
        let s = a.engine.state.lock().unwrap();
        (s.media_players.clone(), s.data_dir.clone())
    };
    let view = tokio::task::spawn_blocking(move || -> anyhow::Result<Value> {
        let mut players = players.lock().unwrap();
        players.update(update.allowed, &dir)?;
        Ok(players.view())
    })
    .await
    .map_err(anyhow::Error::from)?
    .map_err(|e| ApiError(StatusCode::UNPROCESSABLE_ENTITY, e.to_string()))?;
    Ok(Json(view))
}
async fn display(State(a): State<App>, Json(v): Json<Value>) -> Api<Json<Value>> {
    if !a.allow_usb && v.get("screen_off").is_some() {
        return Err(ApiError(
            StatusCode::FORBIDDEN,
            "This server was started with --no-usb".into(),
        ));
    }
    let off = match v.get("screen_off") {
        Some(v) => Some(v.as_bool().ok_or_else(|| {
            ApiError(
                StatusCode::UNPROCESSABLE_ENTITY,
                "screen_off 必须为布尔值".into(),
            )
        })?),
        None => None,
    };
    let brightness = match v.get("brightness") {
        Some(v) => Some(
            v.as_u64()
                .filter(|v| (1..=100).contains(v))
                .ok_or_else(|| {
                    ApiError(StatusCode::UNPROCESSABLE_ENTITY, "亮度范围为 1–100%".into())
                })? as u8,
        ),
        None => None,
    };
    let schedule = if let Some(v) = v.get("schedule") {
        let object = v.as_object().ok_or_else(|| {
            ApiError(
                StatusCode::UNPROCESSABLE_ENTITY,
                "schedule 必须为对象".into(),
            )
        })?;
        let mut next = a.engine.state.lock().unwrap().display.schedule;
        if let Some(v) = object.get("enabled") {
            next.enabled = v.as_bool().ok_or_else(|| {
                ApiError(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "定时开关必须为布尔值".into(),
                )
            })?;
        }
        for (key, target) in [
            ("start_minute", &mut next.start_minute),
            ("end_minute", &mut next.end_minute),
        ] {
            if let Some(v) = object.get(key) {
                *target = v.as_u64().filter(|v| *v < 1440).ok_or_else(|| {
                    ApiError(
                        StatusCode::UNPROCESSABLE_ENTITY,
                        "定时时间必须在 00:00–23:59 内".into(),
                    )
                })? as u16;
            }
        }
        if let Some(v) = object.get("brightness") {
            next.brightness = v
                .as_u64()
                .filter(|v| (1..=100).contains(v))
                .ok_or_else(|| {
                    ApiError(
                        StatusCode::UNPROCESSABLE_ENTITY,
                        "定时亮度范围为 1–100%".into(),
                    )
                })? as u8;
        }
        next.validate()
            .map_err(|e| ApiError(StatusCode::UNPROCESSABLE_ENTITY, e.to_string()))?;
        Some(next)
    } else {
        None
    };
    let off_schedule = if let Some(v) = v.get("off_schedule") {
        let object = v.as_object().ok_or_else(|| {
            ApiError(
                StatusCode::UNPROCESSABLE_ENTITY,
                "off_schedule 必须为对象".into(),
            )
        })?;
        let mut next = a.engine.state.lock().unwrap().display.off_schedule;
        if let Some(v) = object.get("enabled") {
            next.enabled = v.as_bool().ok_or_else(|| {
                ApiError(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "定时黑屏开关必须为布尔值".into(),
                )
            })?;
        }
        for (key, target) in [
            ("start_minute", &mut next.start_minute),
            ("end_minute", &mut next.end_minute),
        ] {
            if let Some(v) = object.get(key) {
                *target = v.as_u64().filter(|v| *v < 1440).ok_or_else(|| {
                    ApiError(
                        StatusCode::UNPROCESSABLE_ENTITY,
                        "定时黑屏时间必须在 00:00–23:59 内".into(),
                    )
                })? as u16;
            }
        }
        next.validate()
            .map_err(|e| ApiError(StatusCode::UNPROCESSABLE_ENTITY, e.to_string()))?;
        Some(next)
    } else {
        None
    };
    let refresh = match v.get("refresh_fps") {
        None => None,
        Some(v) if v.is_null() => Some(None),
        Some(v) => Some(Some(
            v.as_u64().filter(|v| (1..=30).contains(v)).ok_or_else(|| {
                ApiError(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "刷新频率范围为 1–30 FPS".into(),
                )
            })? as u8,
        )),
    };
    let adaptive = match v.get("adaptive_refresh") {
        None => None,
        Some(v) => Some(v.as_bool().ok_or_else(|| {
            ApiError(
                StatusCode::UNPROCESSABLE_ENTITY,
                "自动降帧开关必须为布尔值".into(),
            )
        })?),
    };
    let settings = a.engine.set_display(super::display::Update {
        screen_off: off,
        brightness,
        schedule,
        off_schedule,
        refresh_fps: refresh,
        adaptive_refresh: adaptive,
    })?;
    Ok(Json(json!({"ok":true,"display":settings.view()})))
}
async fn frames(
    State(a): State<App>,
    Query(q): Query<BTreeMap<String, String>>,
    ws: WebSocketUpgrade,
) -> Response {
    ws.on_upgrade(move|mut socket|async move{
        struct Subscription(Engine);
        impl Drop for Subscription{fn drop(&mut self){if let Ok(mut s)=self.0.state.lock(){s.preview_clients=s.preview_clients.saturating_sub(1);}}}
        a.engine.state.lock().unwrap().preview_clients+=1;
        let _subscription=Subscription(a.engine.clone());
        let mut last=0;let mut timer=tokio::time::interval(Duration::from_millis(166));
        loop{tokio::select!{
            _=timer.tick()=>{
                if a.engine.stop.load(std::sync::atomic::Ordering::Relaxed)||a.http_stop.load(std::sync::atomic::Ordering::Relaxed){break;}
                let frame={let s=a.engine.state.lock().unwrap();if q.get("live")==Some(&"1".into()){s.live.clone()}else{s.preview.clone()}};
                if let Some(f)=frame{if f.seq!=last{last=f.seq;let meta=json!({"revision":f.revision,"seq":f.seq,"width":f.width,"height":f.height}).to_string();
                    let send=async{socket.send(axum::extract::ws::Message::Text(meta.into())).await?;socket.send(axum::extract::ws::Message::Binary(f.bytes.as_ref().clone().into())).await};
                    if !matches!(tokio::time::timeout(Duration::from_secs(2),send).await,Ok(Ok(()))){break;}
                }}
            },
            msg=socket.recv()=>{match msg{None|Some(Err(_))|Some(Ok(axum::extract::ws::Message::Close(_)))=>break,_=>{}}}
        }}
    })
}
async fn agent_hooks(
    State(a): State<App>,
    Query(q): Query<BTreeMap<String, String>>,
) -> Api<Json<Value>> {
    let provider = q.get("provider").map(String::as_str).unwrap_or("codex");
    let exe = std::env::current_exe().map_err(anyhow::Error::from)?;
    let app = exe.file_stem().is_some_and(|s| s == "trofeo-studio-app");
    let dir = a.engine.state.lock().unwrap().data_dir.clone();
    let config = super::agents::hook_config(provider, &exe, &dir, app)
        .map_err(|e| ApiError(StatusCode::UNPROCESSABLE_ENTITY, e.to_string()))?;
    Ok(Json(config))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HookInstall {
    provider: String,
}
async fn install_agent_hooks(
    State(a): State<App>,
    Json(input): Json<HookInstall>,
) -> Api<Json<Value>> {
    let exe = std::env::current_exe().map_err(anyhow::Error::from)?;
    let app = exe.file_stem().is_some_and(|s| s == "trofeo-studio-app");
    let dir = a.engine.state.lock().unwrap().data_dir.clone();
    let home = std::env::var_os("TROFEO_AGENT_HOME")
        .or_else(|| std::env::var_os("HOME"))
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .ok_or_else(|| anyhow::anyhow!("无法确定客户端配置所在的用户目录"))?;
    let installed = tokio::task::spawn_blocking(move || {
        super::agents::install_hooks(&input.provider, &exe, &dir, &home, app)
    })
    .await
    .map_err(anyhow::Error::from)?
    .map_err(|error| ApiError(StatusCode::UNPROCESSABLE_ENTITY, error.to_string()))?;
    Ok(Json(installed))
}
async fn snapshot(State(a): State<App>) -> Api<Response> {
    let e = a.engine.clone();
    let data = tokio::task::spawn_blocking(move || e.snapshot())
        .await
        .map_err(anyhow::Error::from)??;
    Ok((
        [
            ("content-type", "image/png"),
            (
                "content-disposition",
                "attachment; filename=trofeo-preview.png",
            ),
        ],
        data,
    )
        .into_response())
}
async fn static_file(req: Request<Body>) -> Response {
    let path = req.uri().path().trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    if let Some(f) = WEB.get_file(path) {
        let mime = if path.ends_with(".js") {
            "text/javascript"
        } else if path.ends_with(".css") {
            "text/css"
        } else if path.ends_with(".ttf") {
            "font/ttf"
        } else if path.ends_with(".svg") {
            "image/svg+xml"
        } else {
            "text/html; charset=utf-8"
        };
        ([("content-type", mime)], f.contents()).into_response()
    } else {
        StatusCode::NOT_FOUND.into_response()
    }
}

pub fn default_data_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("TROFEO_STUDIO_DATA") {
        return p.into();
    }
    #[cfg(target_os = "macos")]
    {
        return std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| ".".into())
            .join("Library/Application Support/Trofeo Studio");
    }
    #[cfg(windows)]
    {
        return std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| ".".into())
            .join("Trofeo Studio");
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| ".".into())
                    .join(".local/share")
            })
            .join("trofeo-studio")
    }
}
