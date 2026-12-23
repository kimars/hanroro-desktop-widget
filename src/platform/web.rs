use anyhow::{Result, bail};
use serde_json::{Value, json};
use std::os::windows::process::CommandExt;
use std::{
    io::{self, BufRead, Write},
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
    thread,
};
use tao::{
    dpi::{LogicalPosition, LogicalSize},
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::WindowBuilder,
};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use wry::WebViewBuilder;
#[derive(Clone, Default, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct Playback {
    pub playing: bool,
    pub position: f64,
    pub duration: f64,
    pub error: String,
}
pub struct Widget {
    child: Child,
    state: Arc<Mutex<Playback>>,
}

impl Widget {
    pub fn start(options: Value) -> Result<Self> {
        let mut child = Command::new(std::env::current_exe()?)
            .args(["--web-widget", &options.to_string()])
            .creation_flags(super::NO_WINDOW)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        if let Some(input) = child.stdin.as_mut() {
            writeln!(input, "{}", json!({"action":"keepalive"}))?;
        }
        let state = Arc::new(Mutex::new(Playback::default()));
        let incoming = child.stdout.take().unwrap();
        let data = state.clone();
        thread::spawn(move || {
            for line in std::io::BufReader::new(incoming)
                .lines()
                .map_while(Result::ok)
            {
                if let Ok(v) = serde_json::from_str::<Playback>(&line) {
                    *data.lock().unwrap() = v;
                }
            }
        });
        Ok(Self { child, state })
    }
    pub fn snapshot(&self) -> Playback {
        self.state.lock().unwrap().clone()
    }
    pub fn send(&mut self, command: Value) {
        if let Some(input) = self.child.stdin.as_mut() {
            let _ = writeln!(input, "{command}");
        }
    }
    pub fn alive(&mut self) -> bool {
        self.child.try_wait().ok().flatten().is_none()
    }
}
impl Drop for Widget {
    fn drop(&mut self) {
        self.send(json!({"action":"quit"}));
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
pub fn run(args: &[String]) -> Result<()> {
    let index = args.iter().position(|s| s == "--web-widget").unwrap();
    let options: Value = serde_json::from_str(&args[index + 1])?;
    let is_video = options["kind"] == "wallpaper";
    let video = options["video"].as_str().unwrap_or("");
    let probe = options["kind"] == "probe";
    if !is_video && !probe && !crate::model::valid_video(video) {
        bail!("잘못된 영상 ID")
    }
    let origin = options["path"].as_str().unwrap_or("");
    let html = if probe {
        r#"<!doctype html><meta charset="utf-8"><p>한로로 내부 재생 검사</p><script>window.ipc.postMessage(JSON.stringify({duration:1}));</script>"#.to_string()
    } else if is_video {
        let _url =
            url::Url::from_file_path(origin).map_err(|_| anyhow::anyhow!("잘못된 배경 경로"))?;
        format!(
            r#"<!doctype html><meta charset="utf-8"><style>html,body,video{{margin:0;width:100%;height:100%;background:#16181b;overflow:hidden}}video{{object-fit:cover}}</style><video src={} autoplay loop muted playsinline></video>"#,
            serde_json::to_string("/media")?
        )
    } else {
        r#"<!doctype html><meta name="referrer" content="strict-origin-when-cross-origin"><meta charset="utf-8"><style>html,body,#player{margin:0;width:100%;height:100%;background:#111;overflow:hidden}</style><div id="player"></div><script src="https://www.youtube.com/iframe_api"></script><script>
let p;const start=__START__,end=__END__;function duration(){return end>start?end-start:Math.max(0,p.getDuration()-start)}function onYouTubeIframeAPIReady(){p=new YT.Player('player',{videoId:__VIDEO__,playerVars:{autoplay:1,playsinline:1,start:start,...(end>0?{end:end}:{})},events:{onError:e=>window.ipc.postMessage(JSON.stringify({error:'공식 영상 재생 오류 '+e.data}))}})}function cmd(action,value){if(!p)return;if(action==='toggle'){p.getPlayerState()===1?p.pauseVideo():p.playVideo()}if(action==='seek')p.seekTo(start+Math.max(0,Math.min(1,value))*duration(),true);if(action==='volume')p.setVolume(value*100)}setInterval(()=>{if(p&&p.getCurrentTime)window.ipc.postMessage(JSON.stringify({playing:p.getPlayerState()===1,position:Math.max(0,p.getCurrentTime()-start),duration:duration()}));},250);</script>"#.replace("__VIDEO__",&serde_json::to_string(video)?).replace("__START__",&options["start"].as_f64().unwrap_or(0.).max(0.).to_string()).replace("__END__",&options["end"].as_f64().unwrap_or(0.).max(0.).to_string())
    };
    // The official iframe receives a normal HTTP origin and Referer, required for YouTube embeds.
    let server = tiny_http::Server::http("127.0.0.1:0").map_err(|e| anyhow::anyhow!("{e}"))?;
    let addr = server.server_addr();
    let url = format!("http://{addr}/player");
    let content = html.into_bytes();
    let media_path = std::path::PathBuf::from(origin);
    thread::spawn(move || {
        for request in server.incoming_requests() {
            if is_video && request.url() == "/media" {
                use std::io::{Read, Seek, SeekFrom};
                if let Ok(mut file) = std::fs::File::open(&media_path) {
                    let total = file.metadata().map(|m| m.len()).unwrap_or(0);
                    let range = request
                        .headers()
                        .iter()
                        .find(|h| h.field.equiv("Range"))
                        .map(|h| h.value.as_str().to_string());
                    let bounds = range
                        .as_deref()
                        .and_then(|r| r.strip_prefix("bytes="))
                        .and_then(|r| r.split_once('-'));
                    let start = bounds
                        .and_then(|r| r.0.parse::<u64>().ok())
                        .unwrap_or(0)
                        .min(total.saturating_sub(1));
                    let end = bounds
                        .and_then(|r| r.1.parse::<u64>().ok())
                        .unwrap_or(total.saturating_sub(1))
                        .clamp(start, total.saturating_sub(1));
                    let length = if total == 0 { 0 } else { end - start + 1 };
                    let mut headers = vec![
                        tiny_http::Header::from_bytes(
                            "Content-Type",
                            if media_path.extension().is_some_and(|s| s == "webm") {
                                "video/webm"
                            } else {
                                "video/mp4"
                            },
                        )
                        .unwrap(),
                        tiny_http::Header::from_bytes("Accept-Ranges", "bytes").unwrap(),
                    ];
                    let status = if range.is_some() {
                        headers.push(
                            tiny_http::Header::from_bytes(
                                "Content-Range",
                                format!("bytes {start}-{end}/{total}"),
                            )
                            .unwrap(),
                        );
                        206
                    } else {
                        200
                    };
                    let _ = file.seek(SeekFrom::Start(start));
                    let response = tiny_http::Response::new(
                        tiny_http::StatusCode(status),
                        headers,
                        file.take(length),
                        Some(length as usize),
                        None,
                    );
                    let _ = request.respond(response);
                    continue;
                }
            }
            let mut response = tiny_http::Response::from_data(content.clone());
            response.add_header(
                tiny_http::Header::from_bytes("Content-Type", "text/html; charset=utf-8").unwrap(),
            );
            let _ = request.respond(response);
        }
    });
    let event_loop = EventLoopBuilder::<Value>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    thread::spawn(move || {
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            if let Ok(v) = serde_json::from_str::<Value>(&line) {
                let _ = proxy.send_event(v);
            }
        }
        let _ = proxy.send_event(json!({"action":"quit"}));
    });
    let x = options["x"].as_f64().unwrap_or(820.);
    let y = options["y"].as_f64().unwrap_or(60.);
    let width = options["width"].as_f64().unwrap_or(340.);
    let height = options["height"].as_f64().unwrap_or(220.);
    let window = WindowBuilder::new()
        .with_title(if is_video {
            "한로로 영상 배경"
        } else {
            "한로로 재생"
        })
        .with_decorations(false)
        .with_inner_size(LogicalSize::new(width, height))
        .with_position(LogicalPosition::new(x, y))
        .build(&event_loop)?;
    let view = WebViewBuilder::new()
        .with_ipc_handler(|request| {
            if request.body().len() < 4096 {
                if let Ok(v) = serde_json::from_str::<Playback>(request.body()) {
                    let _ = serde_json::to_writer(std::io::stdout().lock(), &v);
                    println!();
                    let _ = std::io::stdout().flush();
                }
            }
        })
        .with_url(&url)
        .with_autoplay(true)
        .with_navigation_handler(|url| {
            url.starts_with("http://127.0.0.1:") || url.starts_with("https://www.youtube.com/")
        })
        .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
        .build(&window)?;
    if is_video {
        use tao::platform::windows::WindowExtWindows;
        let hwnd = windows::Win32::Foundation::HWND(window.hwnd() as *mut _);
        unsafe {
            use windows::Win32::UI::WindowsAndMessaging::*;
            if let Ok(progman) = FindWindowW(windows::core::w!("Progman"), None) {
                let mut result = 0;
                let _ = SendMessageTimeoutW(
                    progman,
                    0x052c,
                    WPARAM(0),
                    LPARAM(0),
                    SMTO_ABORTIFHUNG,
                    1200,
                    Some(&mut result),
                );
                if let Ok(worker) =
                    FindWindowExW(Some(progman), None, windows::core::w!("WorkerW"), None)
                {
                    let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
                    SetWindowLongPtrW(
                        hwnd,
                        GWL_STYLE,
                        (style | WS_CHILD.0 as isize) & !(WS_POPUP.0 as isize),
                    );
                    let _ = SetParent(hwnd, Some(worker));
                    let _ = SetWindowPos(
                        hwnd,
                        None,
                        0,
                        0,
                        width as i32,
                        height as i32,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
            }
        }
    }
    if !is_video && !probe {
        use tao::platform::windows::WindowExtWindows;
        use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};
        unsafe {
            let hwnd = HWND(window.hwnd() as *mut _);
            if let Ok(root) = FindWindowW(None, windows::core::w!("한로로 바탕화면 위젯"))
            {
                let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
                SetWindowLongPtrW(
                    hwnd,
                    GWL_STYLE,
                    (style | WS_CHILD.0 as isize) & !(WS_POPUP.0 as isize),
                );
                let _ = SetParent(hwnd, Some(root));
                let ppp = options["ppp"].as_f64().unwrap_or(1.);
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    (x * ppp) as i32,
                    (y * ppp) as i32,
                    (width * ppp) as i32,
                    (height * ppp) as i32,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
        }
    }

    event_loop.run(move |event, _, control| {
        *control = ControlFlow::Wait;
        match event {
            Event::UserEvent(v) => match v["action"].as_str().unwrap_or("") {
                "quit" => *control = ControlFlow::Exit,
                "bounds" => {
                    use tao::platform::windows::WindowExtWindows;
                    use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};
                    unsafe {
                        let hwnd = HWND(window.hwnd() as *mut _);
                        let d = v["ppp"].as_f64().unwrap_or(1.);
                        let _ = SetWindowPos(
                            hwnd,
                            None,
                            (v["x"].as_f64().unwrap_or(0.) * d) as i32,
                            (v["y"].as_f64().unwrap_or(0.) * d) as i32,
                            (v["width"].as_f64().unwrap_or(320.) * d) as i32,
                            (v["height"].as_f64().unwrap_or(180.) * d) as i32,
                            SWP_NOZORDER | SWP_NOACTIVATE,
                        );
                        let _ = ShowWindow(
                            hwnd,
                            if v["visible"].as_bool().unwrap_or(true) {
                                SW_SHOWNOACTIVATE
                            } else {
                                SW_HIDE
                            },
                        );
                    }
                }
                "toggle" | "seek" | "volume" => {
                    let action = serde_json::to_string(&v["action"]).unwrap();
                    let value = v["value"].as_f64().unwrap_or(0.);
                    let _ = view.evaluate_script(&format!("cmd({action},{value})"));
                }
                _ => {}
            },
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *control = ControlFlow::Exit,
            _ => {}
        }
    });
}
