pub mod desktop;
pub mod media;
pub mod metrics;
pub mod updates;
pub mod wallpaper;
use crate::{
    model::Settings,
    protocol::{Media, MediaCommand, Telemetry},
};
use anyhow::Result;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::json;
use std::os::windows::process::CommandExt;
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Arc, Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE},
        System::Threading::CreateMutexW,
        UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW},
    },
    core::HSTRING,
};
pub const NO_WINDOW: u32 = 0x08000000;
pub fn data_dir() -> PathBuf {
    std::env::args()
        .skip_while(|x| x != "--data-dir")
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default())
                .join("Mars")
                .join("HanroroDesktop")
        })
}
pub fn assets() -> PathBuf {
    std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .join("assets")
}
struct Logger {
    file: Mutex<fs::File>,
}
impl log::Log for Logger {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.level() <= log::Level::Warn || m.target().starts_with("hanroro_widget")
    }
    fn log(&self, r: &log::Record) {
        if !self.enabled(r.metadata()) {
            return;
        }
        if let Ok(mut f) = self.file.lock() {
            let _ = writeln!(
                f,
                "{} {} {}",
                chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
                r.level(),
                r.args()
            );
        }
    }
    fn flush(&self) {}
}
fn logging(dir: &Path) -> Result<()> {
    let file = fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(dir.join("app.log"))?;
    let logger = Box::leak(Box::new(Logger {
        file: Mutex::new(file),
    }));
    let _ = log::set_logger(logger);
    log::set_max_level(log::LevelFilter::Info);
    std::panic::set_hook(Box::new(|p| {
        log::error!(
            "Rust panic: {p}\n{}",
            std::backtrace::Backtrace::force_capture()
        )
    }));
    Ok(())
}
pub fn report_error(text: &str) {
    log::error!("{text}");
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(text),
            windows::core::w!("한로로 위젯"),
            MB_OK | MB_ICONERROR,
        );
    }
}
struct Instance(HANDLE);
impl Drop for Instance {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
fn ipc(dir: &Path, action: &str) -> bool {
    let Ok(b) = fs::read(dir.join("rust-instance.json")) else {
        return false;
    };
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(&b) else {
        return false;
    };
    let Some(port) = v["port"].as_u64() else {
        return false;
    };
    if let Ok(mut s) = TcpStream::connect_timeout(
        &format!("127.0.0.1:{port}").parse().unwrap(),
        Duration::from_millis(300),
    ) {
        return writeln!(s, "{}", json!({"token":v["token"],"action":action})).is_ok();
    }
    false
}
pub fn run() -> Result<()> {
    let args: Vec<_> = std::env::args().collect();
    if let Some(i) = args.iter().position(|s| s == "--wallpaper-worker") {
        return wallpaper::worker(&args[i + 1]);
    }
    if args.iter().any(|s| s == "--media-worker") {
        return media::worker();
    }
    if args.iter().any(|s| s == "--metrics-worker") {
        return metrics::worker();
    }
    if args.iter().any(|s| s == "--media-probe") {
        unsafe {
            windows::Win32::System::Com::CoInitializeEx(
                None,
                windows::Win32::System::Com::COINIT_MULTITHREADED,
            )
            .ok()?;
        }
        let manager=windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.join()?;
        let rows: Vec<_> = manager
            .GetSessions()?
            .into_iter()
            .map(|s| {
                s.SourceAppUserModelId()
                    .map(|s| s.to_string())
                    .unwrap_or_default()
            })
            .collect();
        fs::create_dir_all(data_dir())?;
        fs::write(
            data_dir().join("media-probe.json"),
            serde_json::to_vec(&rows)?,
        )?;
        return Ok(());
    }
    let dir = data_dir();
    fs::create_dir_all(&dir)?;
    logging(&dir)?;
    if args.iter().any(|s| s == "--close-installed") {
        return close_installed(&dir);
    }
    if args.iter().any(|s| s == "--quit") {
        ipc(&dir, "quit");
        return Ok(());
    }
    if args.iter().any(|s| s == "--self-test") {
        let test = dir.join("self-test");
        let s = Settings::load(test.clone())?;
        s.save()?;
        anyhow::ensure!(
            crate::protocol::provider("AppleInc.AppleMusicWin_nzyj5cx40ttqa!App") == "Apple Music"
        );
        fs::write(
            dir.join("self-test.ok"),
            "Rust configuration and Apple Music source mapping passed",
        )?;
        return Ok(());
    }
    use sha2::{Digest, Sha256};
    let name = format!(
        "Local\\HanroroRust-{:x}",
        Sha256::digest(dir.to_string_lossy().as_bytes())
    );
    let handle = unsafe { CreateMutexW(None, false, &HSTRING::from(name)) }?;
    let instance = Instance(handle);
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        ipc(&dir, "settings");
        return Ok(());
    }
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    let token = unsafe { windows::Win32::System::Com::CoCreateGuid() }?
        .to_u128()
        .to_string();
    fs::write(
        dir.join("rust-instance.json"),
        serde_json::to_vec(&json!({"port":port,"token":token,"pid":std::process::id()}))?,
    )?;
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let _ = stream.set_read_timeout(Some(Duration::from_secs(1)));
            let mut line = String::new();
            use std::io::Read;
            let _ = BufReader::new(stream).take(4096).read_line(&mut line);
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) {
                if v["token"].as_str() == Some(&token) {
                    let _ = tx.send(v["action"].as_str().unwrap_or("").to_string());
                }
            }
        }
    });
    log::info!(
        "Startup version={} runtime=Rust data={}",
        crate::model::VERSION,
        dir.display()
    );
    #[cfg(feature = "original-ui")]
    let result =
        crate::qt_ui::run_production(dir.clone(), rx, args.iter().any(|s| s == "--smoke-run"));
    #[cfg(not(feature = "original-ui"))]
    let result = Err(anyhow::anyhow!("원래 UI를 포함해 빌드해야 합니다."));
    drop(instance);
    let _ = fs::remove_file(dir.join("rust-instance.json"));
    result
}
pub struct Worker<T: Clone + Default + Send + 'static> {
    pub value: Arc<Mutex<(T, Instant)>>,
    pub sender: mpsc::Sender<String>,
    stop: mpsc::Sender<()>,
    join: Option<thread::JoinHandle<()>>,
}
impl<T: Clone + Default + Send + DeserializeOwned + 'static> Worker<T> {
    pub fn new(mode: &'static str, initial: String) -> Self {
        let value = Arc::new(Mutex::new((T::default(), Instant::now())));
        let (sender, commands) = mpsc::channel::<String>();
        let (stop, stopped) = mpsc::channel();
        let output = value.clone();
        let join = thread::spawn(move || {
            let mut retry = Duration::from_millis(500);
            let mut initial = initial;
            loop {
                if stopped.try_recv().is_ok() {
                    return;
                }
                let child = Command::new(std::env::current_exe().unwrap())
                    .arg(mode)
                    .arg("--data-dir")
                    .arg(data_dir())
                    .creation_flags(NO_WINDOW)
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .spawn();
                let Ok(mut child) = child else {
                    log::warn!("Worker {mode} failed to launch");
                    if stopped.recv_timeout(retry).is_ok() {
                        return;
                    }
                    retry = (retry * 2).min(Duration::from_secs(15));
                    continue;
                };
                let mut input = child.stdin.take().unwrap();
                let _ = writeln!(input, "{initial}");
                let stdout = child.stdout.take().unwrap();
                let out = output.clone();
                let heartbeat = Arc::new(Mutex::new(Instant::now()));
                let beat = heartbeat.clone();
                let reader = thread::spawn(move || {
                    for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                        if line.len() > 4 * 1024 * 1024 {
                            continue;
                        }
                        if let Ok(v) = serde_json::from_str::<T>(&line) {
                            *out.lock().unwrap() = (v, Instant::now());
                            *beat.lock().unwrap() = Instant::now();
                        }
                    }
                });
                let stderr = child.stderr.take().unwrap();
                thread::spawn(move || {
                    for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                        log::warn!("{mode}: {}", line.chars().take(1000).collect::<String>());
                    }
                });
                let started = Instant::now();
                loop {
                    if stopped.try_recv().is_ok() {
                        let _ = child.kill();
                        let _ = child.wait();
                        let _ = reader.join();
                        return;
                    }
                    while let Ok(cmd) = commands.try_recv() {
                        if cmd.contains("\"select\"") || cmd.contains("\"configure\"") {
                            initial = cmd.clone();
                        }
                        let _ = writeln!(input, "{cmd}");
                    }
                    if child.try_wait().ok().flatten().is_some()
                        || heartbeat.lock().unwrap().elapsed()
                            > if started.elapsed() < Duration::from_secs(30) {
                                Duration::from_secs(30)
                            } else {
                                Duration::from_secs(8)
                            }
                    {
                        break;
                    }
                    thread::sleep(Duration::from_millis(50));
                }
                log::warn!("Worker {mode} reconnecting");
                let _ = child.kill();
                let _ = child.wait();
                let _ = reader.join();
                if started.elapsed() > Duration::from_secs(30) {
                    retry = Duration::from_millis(500);
                }
                if stopped.recv_timeout(retry).is_ok() {
                    return;
                }
                retry = (retry * 2).min(Duration::from_secs(15));
            }
        });
        Self {
            value,
            sender,
            stop,
            join: Some(join),
        }
    }
    pub fn send(&self, command: &impl Serialize) {
        if let Ok(s) = serde_json::to_string(command) {
            let _ = self.sender.send(s);
        }
    }
    pub fn snapshot(&self) -> (T, Instant) {
        self.value.lock().unwrap().clone()
    }
}
impl<T: Clone + Default + Send + 'static> Drop for Worker<T> {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}
pub fn media_link(source: String) -> Worker<Media> {
    Worker::new(
        "--media-worker",
        serde_json::to_string(&MediaCommand::Select { source }).unwrap(),
    )
}
pub fn metrics_link(audio: bool) -> Worker<Telemetry> {
    Worker::new(
        "--metrics-worker",
        json!({"action":"configure","audio":audio}).to_string(),
    )
}

fn close_installed(dir: &Path) -> Result<()> {
    crate::installation::close_installed(dir)
}
