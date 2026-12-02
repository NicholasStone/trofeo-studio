#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[cfg(target_os="macos")]
mod location_macos;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, Submenu},
    tray::TrayIconBuilder,
    Manager,
};
use trofeo_lcd::studio::{
    runtime::{Control, Mode},
    server::{default_data_dir, Options, Service},
};

#[derive(Default)]
struct Lifecycle {
    stop: Mutex<Option<tokio::sync::oneshot::Sender<()>>>,
    done: AtomicBool,
    quitting: AtomicBool,
    open_controls: AtomicBool,
    destroying_window: AtomicBool,
    url: Mutex<String>,
    engine: Mutex<Option<trofeo_lcd::studio::engine::Engine>>,
    runtime: Mutex<Option<Control>>,
}
fn quit(app: &tauri::AppHandle) {
    let life = app.state::<Arc<Lifecycle>>().inner().clone();
    if life.quitting.swap(true, Ordering::Relaxed) {
        return;
    }
    if let Some(tx) = life.stop.lock().unwrap().take() {
        let _ = tx.send(());
    }
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        for _ in 0..200 {
            if life.done.load(Ordering::Relaxed) {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        handle.exit(0);
    });
}
fn show(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("studio") {
        let _ = w.show();
        let _ = w.set_focus();
        let _ = w.eval("window.dispatchEvent(new Event('trofeo-resume-preview'))");
    } else {
        set_mode(app, Mode::Studio);
    }
}
fn set_mode(app: &tauri::AppHandle, mode: Mode) {
    if mode != Mode::Studio {
        if let Some(window) = app.get_webview_window("studio") {
            let value = if mode == Mode::Simple {
                "simple"
            } else {
                "webserver"
            };
            let _ = window.eval(format!(
                "window.dispatchEvent(new CustomEvent('trofeo-runtime-mode',{{detail:'{value}'}}))"
            ));
            return;
        }
    }
    let runtime = app
        .state::<Arc<Lifecycle>>()
        .runtime
        .lock()
        .unwrap()
        .clone();
    if let Some(runtime) = runtime {
        if let Err(error) = runtime.request(mode) {
            eprintln!("运行模式：{error:#}");
        }
    }
}
fn open_browser(url: &str) {
    #[cfg(target_os = "macos")]
    let command = std::process::Command::new("/usr/bin/open").arg(url).spawn();
    #[cfg(target_os = "windows")]
    let command = std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", url])
        .spawn();
    #[cfg(target_os = "linux")]
    let command = std::process::Command::new("xdg-open").arg(url).spawn();
    if let Err(error) = command {
        eprintln!("打开浏览器：{error}");
    }
}
fn main() {
    if trofeo_lcd::studio::agents::hook_cli(&std::env::args().skip(1).collect::<Vec<_>>()) {
        return;
    }
    let mut mode = None;
    let mut allow_usb = true;
    let mut data_dir = default_data_dir();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--no-usb" => allow_usb = false,
            "--mode" => match args.next().and_then(|value| value.parse().ok()) {
                Some(value) => mode = Some(value),
                None => {
                    eprintln!("--mode 需要 simple / webserver / studio");
                    return;
                }
            },
            "--data-dir" => match args.next() {
                Some(value) => data_dir = value.into(),
                None => {
                    eprintln!("--data-dir 需要路径");
                    return;
                }
            },
            _ => {}
        }
    }
    let life = Arc::new(Lifecycle::default());
    tauri::Builder::default().manage(life.clone())
        .setup(move|app|{
            let open=MenuItem::with_id(app,"open","打开 Studio",true,None::<&str>)?;
            let browser=MenuItem::with_id(app,"browser","在浏览器中打开",true,None::<&str>)?;
            let stop=MenuItem::with_id(app,"stop","停止屏幕输出",true,None::<&str>)?;
            let settings=trofeo_lcd::studio::display::Settings::load(&data_dir);
            let off=CheckMenuItem::with_id(app,"display-off","关闭屏幕（黑屏）",true,settings.screen_off,None::<&str>)?;
            let b25=CheckMenuItem::with_id(app,"brightness-25","25%",true,settings.brightness==25,None::<&str>)?;
            let b50=CheckMenuItem::with_id(app,"brightness-50","50%",true,settings.brightness==50,None::<&str>)?;
            let b75=CheckMenuItem::with_id(app,"brightness-75","75%",true,settings.brightness==75,None::<&str>)?;
            let b100=CheckMenuItem::with_id(app,"brightness-100","100%",true,settings.brightness==100,None::<&str>)?;
            let brightness=Submenu::with_items(app,"常规亮度（软件）",true,&[&b25,&b50,&b75,&b100])?;
            let schedule=CheckMenuItem::with_id(app,"brightness-schedule",settings.schedule.menu_label(),true,settings.schedule.enabled,None::<&str>)?;
            let off_schedule=CheckMenuItem::with_id(app,"screen-off-schedule",settings.off_schedule.menu_label(),true,settings.off_schedule.enabled,None::<&str>)?;
            let controls=MenuItem::with_id(app,"panel-controls","面板控制…",true,None::<&str>)?;
            let exit=MenuItem::with_id(app,"quit","退出 Trofeo Studio",true,None::<&str>)?;
            let simple=CheckMenuItem::with_id(app,"mode-simple","简洁 · 仅 USB 渲染",true,false,None::<&str>)?;
            let webserver=CheckMenuItem::with_id(app,"mode-webserver","Web Server · 浏览器",true,false,None::<&str>)?;
            let studio=CheckMenuItem::with_id(app,"mode-studio","Studio · 独立窗口",true,false,None::<&str>)?;
            let modes=Submenu::with_items(app,"运行模式",true,&[&simple,&webserver,&studio])?;
            let mode_items=vec![(Mode::Simple,simple),(Mode::Webserver,webserver),(Mode::Studio,studio)];
            let menu=Menu::with_items(app,&[&modes,&open,&browser,&controls,&off,&brightness,&schedule,&off_schedule,&stop,&exit])?;
            let levels=vec![(25,b25),(50,b50),(75,b75),(100,b100)];
            let (sync_off,sync_schedule,sync_levels)=(off.clone(),schedule.clone(),levels.clone());
            let sync_off_schedule=off_schedule.clone();
            let sync_life=life.clone();
            tauri::async_runtime::spawn(async move {
                let mut previous=None;
                while !sync_life.quitting.load(Ordering::Relaxed) {
                    if let Some(runtime)=sync_life.runtime.lock().unwrap().as_ref() {
                        let current=runtime.status.borrow().mode;
                        for (mode,item) in &mode_items { let _=item.set_checked(*mode==current); }
                    }
                    let engine=sync_life.engine.lock().unwrap().clone();
                    if let Some(engine)=engine {
                        let current=engine.state.lock().unwrap().display;
                        if previous!=Some(current) {
                            let _=sync_off.set_checked(current.screen_off);
                            let _=sync_schedule.set_checked(current.schedule.enabled);
                            let _=sync_schedule.set_text(current.schedule.menu_label());
                            let _=sync_off_schedule.set_checked(current.off_schedule.enabled);
                            let _=sync_off_schedule.set_text(current.off_schedule.menu_label());
                            for (level,item) in &sync_levels {let _=item.set_checked(*level==current.brightness);}
                            previous=Some(current);
                        }
                    }
                    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                }
            });
            let mut pixels=vec![0u8;32*32*4];for y in 3..29{for x in 3..29{let i=(y*32+x)*4;let ink=(x>=8&&x<=22&&y>=8&&y<=11)||(x>=14&&x<=17&&y>=8&&y<=24)||(x>=22&&x<=25&&y>=21&&y<=24);if ink{pixels[i..i+4].copy_from_slice(&[151,205,255,255]);}}}
            TrayIconBuilder::new().icon(tauri::image::Image::new_owned(pixels,32,32)).tooltip("Trofeo Studio").menu(&menu).on_menu_event(move |app,event|match event.id.as_ref(){
                "open"=>show(app),
                "mode-simple"=>set_mode(app,Mode::Simple),
                "mode-webserver"=>set_mode(app,Mode::Webserver),
                "mode-studio"=>set_mode(app,Mode::Studio),
                "panel-controls"=>{if let Some(w)=app.get_webview_window("studio"){show(app);let _=w.eval("window.dispatchEvent(new Event('trofeo-open-panel-controls'))");}else{app.state::<Arc<Lifecycle>>().open_controls.store(true,Ordering::Relaxed);show(app);}},
                "browser"=>{
                    let runtime=app.state::<Arc<Lifecycle>>().runtime.lock().unwrap().clone();
                    if let Some(runtime)=runtime {
                        let mut status=runtime.status.subscribe();
                        set_mode(app,Mode::Webserver);
                        // This task exists only after an explicit menu click.
                        tauri::async_runtime::spawn(async move {
                            loop {
                                let current=status.borrow_and_update().clone();
                                if current.mode==Mode::Webserver {
                                    if let Some(url)=current.url {open_browser(&url);}
                                    break;
                                }
                                if status.changed().await.is_err(){break;}
                            }
                        });
                    }
                },
                "stop"=>{let state=app.state::<Arc<Lifecycle>>();if let Some(e)=state.engine.lock().unwrap().as_ref(){e.state.lock().unwrap().output_requested=false;};},
                id if id=="display-off" || id=="screen-off-schedule" || id.starts_with("brightness-") => {
                    let state=app.state::<Arc<Lifecycle>>();
                    let engine=state.engine.lock().unwrap().clone();
                    if let Some(engine)=engine {
                        let current=engine.state.lock().unwrap().display;
                        let screen_off=if id=="display-off" {Some(!current.screen_off)} else {None};
                        let brightness=id.strip_prefix("brightness-").and_then(|n|n.parse::<u8>().ok());
                        let night=if id=="brightness-schedule" {let mut night=current.schedule;night.enabled=!night.enabled;Some(night)} else {None};
                        let timed_off=if id=="screen-off-schedule" {let mut timed_off=current.off_schedule;timed_off.enabled=!timed_off.enabled;Some(timed_off)} else {None};
                        if let Err(e)=engine.set_display(trofeo_lcd::studio::display::Update {screen_off,brightness,schedule:night,off_schedule:timed_off,..Default::default()}) { engine.state.lock().unwrap().diagnostics.push(format!("屏幕设置：{e}")); }
                        let current=engine.state.lock().unwrap().display;
                        let _=off.set_checked(current.screen_off);
                        let _=schedule.set_checked(current.schedule.enabled);
                        let _=off_schedule.set_checked(current.off_schedule.enabled);
                        for (level,item) in &levels { let _=item.set_checked(*level==current.brightness); }
                    }
                },
                "quit"=>quit(app),_=>{}
            }).build(app)?;
            let handle=app.handle().clone();let life=life.clone();
            tauri::async_runtime::spawn(async move{
                let options=Options{port:0,data_dir:data_dir.clone(),project:None,demo:false,allow_usb,mode,studio_available:true};
                match Service::start(options).await {
                    Ok(service)=>{
                        #[cfg(target_os="macos")]
                        location_macos::install(service.engine.clone());
                        *life.engine.lock().unwrap()=Some(service.engine.clone());
                        *life.runtime.lock().unwrap()=Some(service.runtime.clone());
                        let mut modes=service.runtime.status.subscribe();
                        let window_handle=handle.clone();
                        let window_life=life.clone();
                        tauri::async_runtime::spawn(async move {
                            loop {
                                let status=modes.borrow_and_update().clone();
                                *window_life.url.lock().unwrap()=status.url.clone().unwrap_or_default();
                                if status.mode==Mode::Studio {
                                    if let Some(mut url)=status.url {
                                        if window_life.open_controls.swap(false,Ordering::Relaxed) { url.push_str("&panel=1"); }
                                        if window_handle.get_webview_window("studio").is_none() {
                                            let parsed:tauri::Url=url.parse().unwrap();
                                            let expected=parsed.port();
                                            let window=tauri::WebviewWindowBuilder::new(&window_handle,"studio",tauri::WebviewUrl::External(parsed))
                                                .title("Trofeo Studio").inner_size(1440.,900.).min_inner_size(1080.,640.)
                                                .on_navigation(move|url|url.host_str()==Some("127.0.0.1")&&url.port()==expected).build();
                                            if let Err(error)=window { eprintln!("Studio window: {error}"); }
                                        } else { show(&window_handle); }
                                    }
                                } else {
                                    if let Some(window)=window_handle.get_webview_window("studio") {
                                        window_life.destroying_window.store(true,Ordering::Relaxed);
                                        if let Err(error)=window.destroy() { window_life.destroying_window.store(false,Ordering::Relaxed);eprintln!("关闭 Studio 窗口：{error}"); }
                                    }
                                }
                                if modes.changed().await.is_err() { break; }
                            }
                        });
                        let (tx,rx)=tokio::sync::oneshot::channel();*life.stop.lock().unwrap()=Some(tx);
                        if let Err(e)=service.run(async{let _=rx.await;}).await{eprintln!("Studio service: {e:#}");}
                        life.done.store(true,Ordering::Relaxed);
                    },
                    Err(e)=>{
                        eprintln!("Studio startup: {e:#}");life.done.store(true,Ordering::Relaxed);
                        let message=format!("Trofeo Studio 无法启动：{e:#}").replace('&',"&amp;").replace('<',"&lt;").replace('>',"&gt;");
                        let html=format!("data:text/html,<meta charset=utf-8><body style='background:%23131820;color:%23cbd6e8;font:16px system-ui;padding:60px'><h2>Trofeo Studio</h2><p>{message}</p><p>如果已有服务运行，请使用其 Studio 页面。</p>");
                        let _=tauri::WebviewWindowBuilder::new(&handle,"studio",tauri::WebviewUrl::External(html.parse().unwrap())).title("Trofeo Studio").inner_size(700.,350.).build();
                    }
                }
            });Ok(())
        })
        .on_window_event(|window,event|{if let tauri::WindowEvent::CloseRequested{api,..}=event{api.prevent_close();set_mode(window.app_handle(),Mode::Webserver);}})
        .build(tauri::generate_context!()).expect("Build Trofeo Studio")
        .run(|app,event|{match event{
            // Both macOS Quit and last-window destruction emit code=None.
            // Suppress only the request caused by our own window destruction.
            tauri::RunEvent::ExitRequested{api,code,..}=>{let life=app.state::<Arc<Lifecycle>>();if !life.quitting.load(Ordering::Relaxed){api.prevent_exit();if !(code.is_none()&&life.destroying_window.swap(false,Ordering::Relaxed)){quit(app);}}},
            tauri::RunEvent::Exit=>{
                // macOS applicationWillTerminate may bypass ExitRequested.
                let life=app.state::<Arc<Lifecycle>>();
                if let Some(stop)=life.stop.lock().unwrap().take(){let _=stop.send(());}
                for _ in 0..200 {if life.done.load(Ordering::Relaxed){break;}std::thread::sleep(std::time::Duration::from_millis(50));}
            },
            #[cfg(target_os="macos")]
            tauri::RunEvent::Reopen{..}=>show(app),
            _=>{}
        }});
}
