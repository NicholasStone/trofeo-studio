use anyhow::{bail, Context, Result};
use std::path::PathBuf;
use trofeo_lcd::studio::{
    data::Collector,
    lua::SceneVm,
    project::Bundle,
    render::{png, Renderer},
    server::{default_data_dir, Options, Service},
};

#[tokio::main]
async fn main() -> Result<()> {
    if trofeo_lcd::studio::agents::hook_cli(&std::env::args().skip(1).collect::<Vec<_>>()) {
        return Ok(());
    }
    if std::env::args().nth(1).as_deref()==Some("push") {
        return trofeo_lcd::studio::external::cli(&std::env::args().skip(2).collect::<Vec<_>>());
    }
    if std::env::args().nth(1).as_deref()==Some("import-pet") {
        return trofeo_lcd::studio::pet::cli(&std::env::args().skip(2).collect::<Vec<_>>());
    }
    let mut args = std::env::args().skip(1).peekable();
    let mut command = "serve".to_string();
    if args.peek().map(|s| !s.starts_with('-')).unwrap_or(false) {
        command = args.next().unwrap();
    }
    let mut options = Options {
        port: 0,
        data_dir: default_data_dir(),
        project: None,
        demo: false,
        allow_usb: true,
        mode: None,
        studio_available: false,
    };
    let mut scene_id=None;
    let mut hold=false;
    let mut output = None;
    let mut audio = false;
    let mut start_output = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--scene" => scene_id=Some(args.next().context("--scene requires ID")?),
            "--hold" => hold=true,
            "--auto" => scene_id=None,
            "--port" => options.port = args.next().context("--port requires a value")?.parse()?,
            "--data-dir" => {
                options.data_dir = args.next().context("--data-dir requires a path")?.into()
            }
            "--project" => {
                options.project = Some(
                    args.next()
                        .context("--project requires a directory")?
                        .into(),
                )
            }
            "--demo" => options.demo = true,
            "--no-usb" => options.allow_usb = false,
            "--mode" => {
                options.mode = Some(
                    args.next()
                        .context("--mode requires simple / webserver")?
                        .parse()?,
                )
            }
            "--audio" => audio = true,
            "--start-output" => start_output = true,
            "--output" => {
                output = Some(PathBuf::from(
                    args.next().context("--output requires a file")?,
                ))
            }
            "--version" | "-V" => {
                println!("Trofeo Studio {}",env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            "--help" | "-h" => {
                println!("Trofeo Studio\n  import-pet --help (offline local DSH WebM directory)\n  push --help (typed external data; token-file, single value or --stdin)\n  serve [--mode simple|webserver] [--project DIR] [--data-dir DIR] [--port PORT] [--demo] [--no-usb] [--audio] [--start-output]\n  render [--project DIR] [--demo] --output FILE.png\n  switch-scene --data-dir DIR [--scene ID --hold | --auto]\n  agent-hook --provider NAME [--data-dir DIR] < event.json\n  agent-hooks-config --provider codex|claude [--data-dir DIR]\n简洁模式无 HTTP/窗口，播放上次已应用画面；首次运行使用指定项目或 Zen。Studio 独立窗口使用原生 App。");
                return Ok(());
            }
            _ => bail!("Unknown argument: {arg}"),
        }
    }
    if command == "switch-scene" {
        use std::io::{Read,Write};
        let info:serde_json::Value=serde_json::from_slice(&std::fs::read(options.data_dir.join("instance.json"))?)?;
        let url=info["url"].as_str().context("HTTP is closed; start webserver mode first")?;
        let (base,token)=url.strip_prefix("http://").context("Invalid local instance URL")?.split_once("/#token=").context("Invalid instance token")?;
        let body=serde_json::to_string(&serde_json::json!({"scene":scene_id,"hold":hold}))?;
        let mut stream=std::net::TcpStream::connect(base)?;
        stream.set_read_timeout(Some(std::time::Duration::from_secs(5)))?;
        write!(stream,"POST /api/v1/playback HTTP/1.1\r\nHost: {base}\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len())?;
        let mut response=String::new();stream.read_to_string(&mut response)?;
        anyhow::ensure!(response.starts_with("HTTP/1.1 200"),"Scene switch failed: {}",response.split("\r\n\r\n").last().unwrap_or("HTTP error"));
        println!("Playback selection updated");return Ok(());
    }
    if command == "render" {
        let bundle = if let Some(p) = options.project {
            Bundle::load(&p)?
        } else {
            Bundle::zen()
        };
        let vm = SceneVm::new(&bundle)?;
        let mut r = Renderer::new()?;
        let mut collector = Collector::new(
            std::sync::Arc::new(std::sync::Mutex::new(
                trofeo_lcd::studio::media_players::Players::load(&options.data_dir),
            )),
            std::sync::Arc::new(std::sync::Mutex::new(
                trofeo_lcd::studio::location::Settings::load(&options.data_dir),
            )),
        );
        collector.set_agent_dir(options.data_dir.clone());
        collector.set_weather(
            vm.weather_requests(),
            if options.demo {
                Vec::new()
            } else {
                vm.weather_requests()
            },
        );
        collector.set_lyrics(vm.uses_lyrics() && !options.demo, &options.data_dir);
        if !options.demo && vm.uses_media() {
            collector.set_media(true, &options.data_dir);
            let began = std::time::Instant::now();
            while began.elapsed() < std::time::Duration::from_secs(3) {
                let values = collector.collect(false);
                if values
                    .get("media.state")
                    .and_then(serde_json::Value::as_str)
                    != Some("loading")
                {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
        }
        if !options.demo && vm.uses_lyrics() {
            let began = std::time::Instant::now();
            while began.elapsed() < std::time::Duration::from_secs(8) {
                let values = collector.collect(false);
                if values
                    .get("media.lyrics_status")
                    .and_then(serde_json::Value::as_str)
                    != Some("loading")
                {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        }
        let values = collector.collect(options.demo);
        let frame = r.render(&vm, &bundle, &values, 0., 0.)?;
        if !frame.errors.is_empty() {
            bail!("{}", frame.errors.join("\n"));
        }
        let path = output.context("--output is required")?;
        std::fs::write(&path, png(&frame.pixmap)?)?;
        println!("Rendered {}", path.display());
        return Ok(());
    }
    if command != "serve" {
        bail!("Unknown command: {command}");
    }
    let allow_usb = options.allow_usb;
    let service = Service::start(options).await?;
    {
        let mut state = service.engine.state.lock().unwrap();
        if audio {
            state.audio_enabled = true;
        }
        if start_output && allow_usb {
            state.output_requested = true;
        }
    }
    if let Some(url) = &service.url {
        println!("Trofeo Studio: {url}");
    } else {
        println!("Trofeo 简洁模式：HTTP 与窗口已关闭，仅保留数据采集、渲染及 USB 输出。Ctrl+C 退出；重新运行 --mode webserver 可返回浏览器模式。");
    }
    service
        .run(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
}
