use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Feed {
    pub version: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
    pub notes: String,
}
#[derive(Default, Clone)]
pub struct UpdateState {
    pub feed: Option<Feed>,
    pub status: String,
    pub installer: Option<PathBuf>,
    pub busy: bool,
    pub progress: u32,
    pub phase: String,
}
pub struct Updates {
    pub state: Arc<Mutex<UpdateState>>,
    directory: PathBuf,
    cancelled: Arc<AtomicBool>,
}
impl Updates {
    pub fn new(directory: PathBuf) -> Self {
        Self {
            state: Arc::new(Mutex::new(UpdateState::default())),
            directory,
            cancelled: Arc::new(AtomicBool::new(false)),
        }
    }
    pub fn check(&self) {
        if self.state.lock().unwrap().busy {
            return;
        }
        {
            let mut s = self.state.lock().unwrap();
            s.busy = true;
            s.phase = "checking".into();
        }
        let state = self.state.clone();
        thread::spawn(move || {
            let result = (|| -> Result<Option<Feed>> {
                let client = reqwest::blocking::Client::builder()
                    .timeout(Duration::from_secs(15))
                    .build()?;
                let feed: Feed = client
                    .get(format!(
                        "https://raw.githubusercontent.com/{}/main/update-feed.json",
                        crate::model::REPO
                    ))
                    .query(&[("check",chrono::Utc::now().timestamp_millis().to_string())])
                    .header(reqwest::header::CACHE_CONTROL,"no-cache")
                    .send()?
                    .error_for_status()?
                    .json()?;
                validate(&feed)?;
                if semver::Version::parse(&feed.version)?
                    > semver::Version::parse(crate::model::VERSION)?
                {
                    Ok(Some(feed))
                } else {
                    Ok(None)
                }
            })();
            let mut s = state.lock().unwrap();
            s.busy = false;
            match result {
                Ok(f) => {
                    if s.feed.as_ref().map(|v| v.version.as_str())
                        != f.as_ref().map(|v| v.version.as_str())
                    {
                        s.installer = None;
                        s.progress = 0;
                    }
                    s.feed = f;
                    s.phase = if s.feed.is_some() {
                        "available"
                    } else {
                        "current"
                    }
                    .into();
                    s.status = if s.feed.is_some() {
                        "새 업데이트가 있습니다.".into()
                    } else {
                        "최신 버전입니다.".into()
                    };
                }
                Err(e) => {
                    s.phase = "error".into();
                    s.status = "업데이트 정보를 확인하지 못했습니다.".into();
                    log::warn!("Update check: {e:#}");
                }
            }
        });
    }
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
    pub fn download(&self) {
        let mut state = self.state.lock().unwrap();
        if state.busy {
            return;
        }
        let Some(feed) = state.feed.clone() else {
            return;
        };
        state.busy = true;
        state.phase = "downloading".into();
        state.progress = 0;
        self.cancelled.store(false, Ordering::Relaxed);
        let cancelled = self.cancelled.clone();
        state.status = "업데이트를 내려받고 있습니다.".into();
        drop(state);
        let out = self.state.clone();
        let dir = self.directory.join("updates");
        thread::spawn(move || {
            let result = (|| -> Result<PathBuf> {
                validate(&feed)?;
                fs::create_dir_all(&dir)?;
                let path = dir.join(format!("HanroroWidget-{}.exe", feed.version));
                let tmp = path.with_extension("part");
                let client = reqwest::blocking::Client::builder()
                    .timeout(Duration::from_secs(300))
                    .redirect(reqwest::redirect::Policy::limited(5))
                    .build()?;
                let mut response = client.get(&feed.url).send()?.error_for_status()?;
                let mut file = fs::File::create(&tmp)?;
                let mut hasher = Sha256::new();
                let mut size = 0u64;
                use std::io::Read;
                let mut buf = [0; 65536];
                loop {
                    if cancelled.load(Ordering::Relaxed) {
                        bail!("다운로드 취소");
                    }
                    let n = response.read(&mut buf)?;
                    if n == 0 {
                        break;
                    }
                    size += n as u64;
                    if size > feed.size {
                        bail!("다운로드 크기 불일치")
                    }
                    hasher.update(&buf[..n]);
                    file.write_all(&buf[..n])?;
                    out.lock().unwrap().progress =
                        ((size.saturating_mul(100) / feed.size).min(100)) as u32;
                }
                file.sync_all()?;
                if size != feed.size
                    || format!("{:x}", hasher.finalize()) != feed.sha256.to_lowercase()
                {
                    let _ = fs::remove_file(&tmp);
                    bail!("업데이트 파일 검증 실패")
                }
                fs::rename(tmp, &path)?;
                Ok(path)
            })();
            let mut s = out.lock().unwrap();
            s.busy = false;
            match result {
                Ok(p) => {
                    s.installer = Some(p);
                    s.phase = "ready".into();
                    s.progress = 100;
                    s.status = "설치 준비가 끝났습니다.".into();
                }
                Err(e) => {
                    log::warn!("Update download: {e:#}");
                    s.phase = if cancelled.load(Ordering::Relaxed) {
                        "available"
                    } else {
                        "error"
                    }
                    .into();
                    s.status = if cancelled.load(Ordering::Relaxed) {
                        "다운로드를 취소했습니다."
                    } else {
                        "업데이트 파일을 받지 못했습니다."
                    }
                    .into();
                }
            }
        });
    }
}
fn validate(feed: &Feed) -> Result<()> {
    let v = semver::Version::parse(&feed.version)?;
    let expected = format!(
        "https://github.com/{}/releases/download/v{}/HanroroWidget_Setup_x64.exe",
        crate::model::REPO,
        v
    );
    if feed.url != expected
        || feed.sha256.len() != 64
        || !feed.sha256.bytes().all(|b| b.is_ascii_hexdigit())
        || feed.size == 0
        || feed.size > 1024 * 1024 * 1024
    {
        bail!("잘못된 업데이트 정보")
    }
    Ok(())
}
pub fn install(path: &Path) -> Result<()> {
    use std::os::windows::process::CommandExt;
    std::process::Command::new(path)
        .args(["/S", "/AUTOUPDATE"])
        .creation_flags(super::NO_WINDOW)
        .spawn()?;
    Ok(())
}
