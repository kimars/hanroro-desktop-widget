use super::local_url;
use crate::{
    model::Settings,
    protocol::{Media, MediaCommand, Telemetry},
};
use chrono::{Local, NaiveDate};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant},
};
#[derive(Clone, Debug)]
pub enum Effect {
    Toast(String),
    Section(i32),
    Desktop(bool),
    Input(bool),
    Regions(Value),
    Alarm(PathBuf, f64),
    StopAlarm,
    Launch(String),
    ShowDesktop,
    Quit,
    PlayerControl(String, f64),
    ChooseFiles(String, Value),
    Changed,
    MemoChanged,
    MemoInput,
    LayoutChanged,
    DecorationChanged,
    PhotoChanged,
}
pub struct Controller {
    pub store: Settings,
    pub assets: PathBuf,
    pub media: Media,
    pub telemetry: Telemetry,
    pub edit: bool,
    pub paused: bool,
    pub input: bool,
    pub desktop: bool,
    pub ringing: bool,
    pub selected_track: Value,
    pub player_url: String,
    pub player_state: Value,
    pub pending_attachments: Vec<String>,
    pub notice: Value,
    pub dismissed: Vec<String>,
    pub effects: Vec<Effect>,
    pub dirty: Option<Instant>,
    pub started: Instant,
    pub photo_tick: Instant,
    pub slide_tick: Instant,
    pub slide_index: usize,
    pub ring_until: Option<Instant>,
    pub rx: Option<mpsc::Receiver<String>>,
    #[cfg(windows)]
    pub media_link: crate::platform::Worker<Media>,
    #[cfg(windows)]
    pub metrics_link: crate::platform::Worker<Telemetry>,
    #[cfg(windows)]
    pub updates: crate::platform::updates::Updates,
    pub last_update: Instant,
    pub notice_tick: Instant,
}
fn merge(base: &mut Value, incoming: Value) {
    if let (Some(b), Some(i)) = (base.as_object_mut(), incoming.as_object()) {
        for (k, v) in i {
            if v.is_object() && b.get(k).is_some_and(Value::is_object) {
                merge(b.get_mut(k).unwrap(), v.clone())
            } else {
                b.insert(k.clone(), v.clone());
            }
        }
    }
}
fn rebase(v: &mut Value, assets: &Path) {
    match v {
        Value::String(s) => {
            if s.starts_with("http") || Path::new(s).exists() {
                return;
            }
            let p = s.replace('\\', "/");
            if let Some((_, suffix)) = p.split_once("/assets/") {
                let new = assets.join(suffix);
                if new.is_file() {
                    *s = new.to_string_lossy().into();
                }
            }
        }
        Value::Array(a) => {
            for v in a {
                rebase(v, assets)
            }
        }
        Value::Object(o) => {
            for v in o.values_mut() {
                rebase(v, assets)
            }
        }
        _ => {}
    }
}
pub fn now() -> f64 {
    chrono::Utc::now().timestamp_millis() as f64 / 1000.
}
pub fn clock_label(n: f64) -> String {
    let n = n.max(0.) as u64;
    format!("{:02}:{:02}", n / 60, n % 60)
}
pub(super) fn retire_removed_items(data: &mut Value) {
    if data["petPhoto"] == "tee" || data["petPhoto"] == "auto" && data["petPhotos"].as_array().is_none_or(Vec::is_empty) {
        data["petPhoto"] = json!("coat");
    }
    if let Some(rows) = data["decorations"].as_array_mut() {
        rows.retain(|row| row["kind"] == "photo");
    }
}

impl Controller {
    pub fn new(directory: PathBuf, assets: PathBuf) -> anyhow::Result<Self> {
        fs::create_dir_all(&directory)?;
        let file = directory.join("settings.json");
        let defaults: Value =
            serde_json::from_str(include_str!("../../ui/original-defaults.json"))?;
        let mut data = defaults.clone();
        let raw = if file.exists() {
            serde_json::from_slice::<Value>(&fs::read(&file)?)?
        } else {
            json!({})
        };
        if !raw.is_object() {
            anyhow::bail!("설정 파일을 읽지 못했습니다.")
        }
        if file.exists()
            && raw["runtime"] != "rust"
            && !directory.join("settings.before-rust.json").exists()
        {
            fs::copy(&file, directory.join("settings.before-rust.json"))?;
        }
        merge(&mut data, raw.clone());
        if raw["runtime"] == "rust" && raw["originalUiRestored"] != true {
            let backup = directory.join("settings.before-ui-restore.json");
            if !backup.exists() {
                fs::write(&backup, serde_json::to_vec_pretty(&raw)?)?;
            }
            if let Ok(before) = fs::read(directory.join("settings.before-rust.json"))
                .and_then(|b| serde_json::from_slice::<Value>(&b).map_err(std::io::Error::other))
            {
                for key in ["widgets", "layoutPreset", "layoutRevision"] {
                    if before.get(key).is_some() {
                        data[key] = before[key].clone();
                    }
                }
            } else if raw.get("widgets").is_none() {
                data["widgets"] = defaults["widgets"].clone();
            } else {
                for (key, _, position, _) in crate::model::widget_specs() {
                    let row = &raw["widgets"][key];
                    if row["x"].as_f64() == Some(position[0] as f64)
                        && row["y"].as_f64() == Some(position[1] as f64)
                        && row["scale"].as_f64().unwrap_or(1.) == 1.
                    {
                        for field in ["x", "y", "scale"] {
                            data["widgets"][key][field] = defaults["widgets"][key][field].clone();
                        }
                    }
                }
            }
        }
        if !file.exists() {
            data["photos"] = json!(
                [
                    "photo1.jpg",
                    "photo2.jpg",
                    "photo3.jpg",
                    "photo4.jpg",
                    "photo6.jpg"
                ]
                .map(|n| assets
                    .join("photos")
                    .join(n)
                    .to_string_lossy()
                    .into_owned())
            );
        }
        rebase(&mut data, &assets);
        retire_removed_items(&mut data);
        data["runtime"] = json!("rust");
        data["originalUiRestored"] = json!(true);
        data["version"] = json!(5);
        let store = Settings {
            data,
            directory: directory.clone(),
        };
        #[cfg(windows)]
        let media_link = crate::platform::media_link(store.string("mediaSource"));
        #[cfg(windows)]
        let metrics_link = crate::platform::metrics_link(store.flag("audioReactive"));
        let t = Instant::now();
        Ok(Self {
            store,
            assets,
            media: Media::default(),
            telemetry: Telemetry::default(),
            edit: false,
            paused: false,
            input: false,
            desktop: false,
            ringing: false,
            selected_track: Value::Null,
            player_url: String::new(),
            player_state: json!({"playing":false,"position":0,"duration":0}),
            pending_attachments: vec![],
            notice: json!({"visible":false,"version":"","phase":"available","progress":0,"seconds":0,"waiting":false,"demo":false}),
            dismissed: vec![],
            effects: vec![],
            dirty: None,
            started: t,
            photo_tick: t,
            slide_tick: t,
            slide_index: 0,
            ring_until: None,
            rx: None,
            #[cfg(windows)]
            media_link,
            #[cfg(windows)]
            metrics_link,
            #[cfg(windows)]
            updates: crate::platform::updates::Updates::new(directory),
            last_update: t - Duration::from_secs(6 * 3600 + 1),
            notice_tick: t,
        })
    }
    pub fn mark(&mut self) {
        self.dirty = Some(Instant::now());
        self.effects.push(Effect::Changed);
    }
    pub fn set_option(&mut self, key: &str, value: Value) {
        if ["macDock", "dockAutoHide", "hideTaskbar", "winKeySearch"].contains(&key) {
            return;
        }
        if key == "memo" {
            self.action("setMemo", vec![value]);
            return;
        }
        self.store.data[key] = value;
        if key == "screen" && self.desktop {
            self.effects.push(Effect::Desktop(true));
        }
        if key == "updatesAutoInstall"
            && self.notice["visible"] == true
            && self.notice["demo"] != true
        {
            self.notice["seconds"] = json!(if self.store.flag(key) { 15 } else { 0 });
            self.notice["waiting"] = json!(false);
            self.notice_tick = Instant::now();
        }
        if key == "updatesAutoInstall" && self.store.flag(key) {
            self.store.data["updatesAutoCheck"] = json!(true);
        }
        if [
            "wallpaperRotation",
            "wallpaperSlides",
            "backgroundMode",
            "imageBackground",
            "wallpaperFit",
            "dim",
            "screen",
            "wallpaperQuality",
        ]
        .contains(&key)
        {
            self.slide_tick = Instant::now() - Duration::from_secs(86401);
        }
        self.mark();
    }
    pub fn reset_timer(&mut self) {
        let m = self.store.data["focusTimer"]["minutes"]
            .as_u64()
            .unwrap_or(25);
        self.store.data["focusTimer"]["remaining"] = json!(m * 60);
        self.store.data["focusTimer"]["deadline"] = json!(0);
        self.store.data["focusTimer"]["finished"] = json!(false);
        self.stop_alarm();
        self.mark();
    }
    pub fn stop_alarm(&mut self) {
        self.ringing = false;
        self.ring_until = None;
        self.effects.push(Effect::StopAlarm);
    }
    pub fn play_alarm(&mut self) {
        let s = &self.store.data["focusTimer"];
        let p = if s["alarmMode"] == "file" {
            PathBuf::from(s["alarmFile"].as_str().unwrap_or(""))
        } else {
            self.assets.join("alarm/default.wav")
        };
        let p = if p.is_file() {
            p
        } else {
            self.assets.join("alarm/default.wav")
        };
        self.ringing = true;
        self.ring_until = Some(Instant::now() + Duration::from_secs(120));
        self.effects
            .push(Effect::Alarm(p, s["alarmVolume"].as_f64().unwrap_or(0.65)));
    }
    pub fn active_wallpaper(&self) -> String {
        let slides = self.store.array("wallpaperSlides");
        if self.store.flag("wallpaperRotation") && !slides.is_empty() {
            slides[self.slide_index % slides.len()]["path"]
                .as_str()
                .unwrap_or("")
                .into()
        } else {
            let p = self.store.string("imageBackground");
            if Path::new(&p).is_file() {
                p
            } else {
                self.assets
                    .join("photos/photo1.jpg")
                    .to_string_lossy()
                    .into()
            }
        }
    }
    pub fn photo(&self, offset: usize) -> String {
        let rows = self.store.array("photos");
        if rows.is_empty() {
            return String::new();
        }
        let i = self.store.number("photoIndex").max(0.) as usize;
        rows[(i + offset) % rows.len()]
            .as_str()
            .map(|p| local_url(Path::new(p)))
            .unwrap_or_default()
    }
    pub fn snapshot(&self) -> Value {
        let mut d = self.store.data.clone();
        d["assetUrl"] = json!(local_url(&self.assets) + "/");
        d["wallpaperUrl"] = json!(local_url(Path::new(&self.active_wallpaper())));
        let video = self.store.string("videoBackground");
        d["backgroundUrl"] = if d["backgroundMode"] == "video" {
            json!(local_url(&if video.is_empty() {
                self.assets.join("loop.mp4")
            } else {
                PathBuf::from(&video)
            }))
        } else {
            d["wallpaperUrl"].clone()
        };
        d["appearance"] = self.appearance();
        d["widgetSizes"] = json!({"hanroro":[340,440],"clock":[600,220],"photos":[210,280],"player":[348,432],"memo":[360,260],"calendar":[280,194],"dock":[652,164],"visualizer":[340,112],"system":[340,190],"focus":[340,250]});
        let today = Local::now().date_naive();
        let mut events = vec![];
        for row in self.store.array("events") {
            if let Some(day) = row["date"]
                .as_str()
                .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
            {
                let n = (day - today).num_days();
                events.push(json!({"title":row["title"],"date":day.format("%m.%d").to_string(),"day":if n==0{"D-DAY".into()}else if n>0{format!("D−{n}")}else{format!("D+{}",-n)},"sort":n.abs(),"future":n>=0}));
            }
        }
        events.sort_by_key(|e| {
            (
                !e["future"].as_bool().unwrap_or(false),
                e["sort"].as_i64().unwrap_or(0),
            )
        });
        events.truncate(3);
        d["eventsView"] = json!(events);
        if let Some(links) = d["links"].as_array_mut() {
            for row in links {
                if let Some(p) = row["icon"].as_str().filter(|p| !p.is_empty()) {
                    row["icon"] = json!(local_url(Path::new(p)));
                }
            }
        }
        d
    }
    pub(super) fn appearance(&self) -> Value {
        let mut out = json!({});
        let night = self.store.string("theme") == "night";
        for (key, row) in self.store.data["widgets"].as_object().unwrap() {
            let base = row["color"]
                .as_str()
                .filter(|s| !s.is_empty())
                .or_else(|| {
                    self.store.data["widgetColor"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                })
                .unwrap_or(if night {
                    "#24313d"
                } else {
                    match key.as_str() {
                        "memo" => "#fff3df",
                        "calendar" => "#fff7ee",
                        "dock" => "#edf5ff",
                        "focus" => "#f7ecec",
                        "player" => "#fff8ed",
                        _ => "#fff9f0",
                    }
                });
            let rgb = u32::from_str_radix(base.trim_start_matches('#'), 16).unwrap_or(0xfff9f0);
            let r = (rgb >> 16) & 255;
            let g = (rgb >> 8) & 255;
            let b = rgb & 255;
            let light = (r as f64 * 0.2126 + g as f64 * 0.7152 + b as f64 * 0.0722) / 255. > 0.56;
            out[key] = json!({"surface":format!("#{:02x}{:06x}",(self.store.number("widgetOpacity").clamp(0.35,1.)*255.).round() as u8,rgb&0xffffff),"solid":base,"ink":if light{"#233441"}else{"#f3f7fb"},"muted":if light{"#657b8c"}else{"#bacbd8"},"accent":self.store.data["accentColor"],"dark":!light});
        }
        out
    }
    pub fn features(&self) -> Value {
        let t = &self.store.data["focusTimer"];
        let r = self.store.timer_remaining(now());
        let total = t["minutes"].as_f64().unwrap_or(25.) * 60.;
        json!({"remaining":r,"label":clock_label(r as f64),"running":t["deadline"].as_f64().unwrap_or(0.)>0.,"finished":t["finished"],"phase":t["phase"],"minutes":t["minutes"],"progress":(1.-r as f64/total.max(1.)).clamp(0.,1.),"ringing":self.ringing})
    }
    pub fn music(&self) -> Value {
        let internal = !self.player_url.is_empty();
        let m = &self.media;
        let p = if internal {
            self.player_state["position"].as_f64().unwrap_or(0.) / 1000.
        } else {
            m.position
        };
        let d = if internal {
            self.player_state["duration"].as_f64().unwrap_or(0.) / 1000.
        } else {
            m.duration
        };
        json!({"playing":if internal{self.player_state["playing"].as_bool().unwrap_or(false)}else{m.playing},"title":if internal{self.selected_track["playbackTitle"].as_str().or(self.selected_track["title"].as_str()).unwrap_or("한로로")}else if !m.title.is_empty(){&m.title}else if m.source.is_empty(){"재생 앱 연결"}else{"제목 정보 없음"},"artist":if internal{"한로로"}else if !m.artist.is_empty(){&m.artist}else{&m.source_name},"hint":if m.source_name.is_empty(){"연결 안 됨"}else{&m.source_name},"cover":if internal{self.selected_track["cover"].as_str().unwrap_or("").to_string()}else if !m.cover.is_empty(){local_url(Path::new(&m.cover))}else{String::new()},"canPlayPause":internal||m.can_play,"canPrevious":internal||m.can_previous,"canNext":internal||m.can_next,"canSeek":if internal{d>0.}else{m.can_seek},"progress":if d>0.{(p/d).clamp(0.,1.)}else{0.},"elapsed":if d>0.{clock_label(p)}else{"—".into()},"duration":if d>0.{clock_label(d)}else{"—".into()}})
    }
    pub fn media_command(&self, c: MediaCommand) {
        #[cfg(windows)]
        self.media_link.send(&c);
        #[cfg(not(windows))]
        let _ = c;
    }
    pub fn ingest(&self, path: &str) -> anyhow::Result<String> {
        use sha2::{Digest, Sha256};
        use std::io::Read;
        let p = Path::new(path);
        anyhow::ensure!(p.is_file(), "파일을 찾을 수 없습니다.");
        let mut f = fs::File::open(p)?;
        anyhow::ensure!(
            f.metadata()?.len() < 512 * 1024 * 1024,
            "파일 용량이 너무 큽니다."
        );
        let mut hash = Sha256::new();
        let mut buffer = [0; 65536];
        loop {
            let n = f.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            hash.update(&buffer[..n]);
        }
        let name = format!("{:x}", hash.finalize());
        let dir = self.store.directory.join("media");
        fs::create_dir_all(&dir)?;
        let dest = dir.join(format!(
            "{}-{}",
            &name[..16],
            p.file_name().unwrap().to_string_lossy()
        ));
        if !dest.exists() {
            fs::copy(p, &dest)?;
        }
        Ok(dest.to_string_lossy().into())
    }
    pub fn poll(&mut self) {
        #[cfg(windows)]
        {
            self.media = self.media_link.snapshot().0;
            self.telemetry = self.metrics_link.snapshot().0;
        }
        if self.store.flag("slideshow")
            && self.store.array("photos").len() > 1
            && self.photo_tick.elapsed()
                >= Duration::from_secs_f64(self.store.number("photoInterval").max(3.))
        {
            self.photo_tick = Instant::now();
            self.action("nextPhoto", vec![]);
        }
        let slides = self.store.array("wallpaperSlides");
        if self.store.flag("wallpaperRotation") && slides.len() > 1 {
            let seconds = slides[self.slide_index % slides.len()]["seconds"]
                .as_f64()
                .unwrap_or(30.)
                .clamp(1., 86400.);
            if self.slide_tick.elapsed() >= Duration::from_secs_f64(seconds) {
                self.slide_index = (self.slide_index + 1) % slides.len();
                self.slide_tick = Instant::now();
                self.effects.push(Effect::Changed);
            }
        }
        #[cfg(windows)]
        self.poll_updates();
        if let Some(rx) = &self.rx {
            for command in rx.try_iter() {
                match command.as_str() {
                    "quit" => self.effects.push(Effect::Quit),
                    "settings" => self.effects.push(Effect::Section(0)),
                    _ => {}
                }
            }
        }
        if self.store.finish_timer(now()) {
            self.mark();
            self.play_alarm();
            self.effects.push(Effect::Toast(
                if self.store.data["focusTimer"]["phase"] == "break" {
                    "휴식 시간이 끝났어요."
                } else {
                    "집중 타이머가 끝났어요."
                }
                .into(),
            ));
        }
        if self.ring_until.is_some_and(|t| t <= Instant::now()) {
            self.stop_alarm();
        }
        if self
            .dirty
            .is_some_and(|t| t.elapsed() > Duration::from_millis(250))
        {
            if let Err(e) = self.store.save() {
                self.effects
                    .push(Effect::Toast(format!("설정 저장 실패: {e}")));
            }
            self.dirty = None;
        }
    }
    #[cfg(windows)]
    fn poll_updates(&mut self) {
        let (failed,busy)={let state=self.updates.state.lock().unwrap();(state.phase=="error",state.busy)};
        if automatic_check_due(self.store.flag("updatesAutoCheck"),self.started.elapsed(),self.last_update.elapsed(),failed,busy) {
            self.last_update = Instant::now();
            self.updates.check();
        }
        let state = self.updates.state.lock().unwrap().clone();
        if let Some(feed) = &state.feed {
            if matches!(state.phase.as_str(),"available"|"downloading"|"ready") && self.notice["demo"] != true
                && self.notice["version"] != feed.version
                && !self.dismissed.contains(&feed.version)
            {
                self.notice = json!({"visible":true,"version":feed.version,"phase":"available","progress":0,"seconds":if self.store.flag("updatesAutoInstall"){15}else{0},"waiting":false,"demo":false});
                self.notice_tick = Instant::now();
            }
        }
        if state.phase=="current" && self.notice["demo"]!=true {self.notice["visible"]=json!(false);}
        if self.notice["visible"] == true && self.notice["demo"] != true {
            self.notice["progress"] = json!(state.progress);
            if state.phase == "downloading" || state.phase == "ready" || state.phase == "error" {
                self.notice["phase"] = json!(state.phase);
            }
            if self.store.flag("updatesAutoInstall")
                && !state.busy
                && self.notice_tick.elapsed() >= Duration::from_secs(1)
            {
                self.notice_tick = Instant::now();
                let waiting = self.edit
                    || self.input
                    || super::native::runtime_op(&json!({"op":"modal"})) == true;
                self.notice["waiting"] = json!(waiting);
                if !waiting {
                    let seconds = self.notice["seconds"].as_u64().unwrap_or(0);
                    if seconds > 0 {
                        self.notice["seconds"] = json!(seconds - 1);
                    }
                    if seconds <= 1 && matches!(state.phase.as_str(), "available" | "ready") {
                        self.action("updatesApply", vec![]);
                    }
                }
            }
        }
    }
    pub fn action(&mut self, name: &str, a: Vec<Value>) -> Value {
        let s = |i: usize| a.get(i).and_then(Value::as_str).unwrap_or("").to_string();
        let n = |i: usize| a.get(i).and_then(Value::as_f64).unwrap_or(0.);
        let i = |idx: usize| n(idx).max(0.) as usize;
        match name {
            "widgetLayout" => return self.store.data["widgets"][s(0)].clone(),
            "setMemo" => {
                self.store.data["memo"] = json!(s(0).chars().take(20000).collect::<String>());
                self.dirty = Some(Instant::now());
                self.effects.push(Effect::MemoChanged);
            }
            "setOption" => {
                self.set_option(&s(0), a.get(1).cloned().unwrap_or(Value::Null));
            }
            "toggleEdit" => {
                self.edit = !self.edit;
                self.effects.push(Effect::Changed);
            }
            "setInputActive" => {
                self.input = a.first().and_then(Value::as_bool).unwrap_or(false);
                self.effects.push(Effect::Input(self.input));
            }
            "moveWidget" | "scaleWidget" | "setWidgetColor" | "hideWidget" => {
                let key = s(0);
                if self.store.data["widgets"].get(&key).is_some() {
                    match name {
                        "moveWidget" => {
                            let sizes = self.snapshot()["widgetSizes"][&key].clone();
                            let scale = self.store.data["widgets"][&key]["scale"]
                                .as_f64()
                                .unwrap_or(1.);
                            self.store.data["widgets"][&key]["x"] = json!(
                                (n(1).clamp(
                                    0.,
                                    (1600. - sizes[0].as_f64().unwrap_or(340.) * scale).max(0.)
                                ) * 100.)
                                    .round()
                                    / 100.
                            );
                            self.store.data["widgets"][&key]["y"] = json!(
                                (n(2).clamp(
                                    40.,
                                    (900. - sizes[1].as_f64().unwrap_or(260.) * scale).max(40.)
                                ) * 100.)
                                    .round()
                                    / 100.
                            );
                        }
                        "scaleWidget" => {
                            self.store.data["widgets"][&key]["scale"] = json!(n(1).clamp(0.45, 1.8))
                        }
                        "setWidgetColor" => self.store.data["widgets"][&key]["color"] = json!(s(1)),
                        _ => self.store.data["widgets"][&key]["visible"] = json!(false),
                    }
                    self.mark();
                    self.effects.push(Effect::LayoutChanged);
                }
            }
            "applyLayout" | "resetLayout" => {
                let defaults: Value =
                    serde_json::from_str(include_str!("../../ui/original-defaults.json")).unwrap();
                self.store.data["widgets"] = defaults["widgets"].clone();
                self.store.data["layoutPreset"] = json!(if name == "resetLayout" {
                    "left".into()
                } else {
                    s(0)
                });
                if s(0) == "right" {
                    let sizes = self.snapshot()["widgetSizes"].clone();
                    for (key, row) in self.store.data["widgets"].as_object_mut().unwrap() {
                        row["x"] = json!(
                            1600.
                                - sizes[key][0].as_f64().unwrap_or(340.)
                                    * row["scale"].as_f64().unwrap_or(1.)
                                - row["x"].as_f64().unwrap_or(0.)
                        );
                    }
                } else if s(0) == "bottom" {
                    for (key, x, y) in [
                        ("player", 64, 420),
                        ("memo", 436, 450),
                        ("calendar", 820, 480),
                        ("dock", 436, 724),
                    ] {
                        self.store.data["widgets"][key]["x"] = json!(x);
                        self.store.data["widgets"][key]["y"] = json!(y);
                    }
                }
                self.mark();
            }
            "settings" | "chooseMusic" | "manageButtons" | "manageRoom" | "manageFocus"
            | "editEvents" => self.effects.push(Effect::Section(match name {
                "chooseMusic" => 3,
                "manageButtons" => 4,
                "manageRoom" => 8,
                "manageFocus" => 7,
                "editEvents" => 5,
                _ => 0,
            })),
            "editMemo" => {
                self.store.data["widgets"]["memo"]["visible"] = json!(true);
                self.input = true;
                self.effects.push(Effect::Input(true));
                self.effects.push(Effect::MemoInput);
                self.mark();
            }
            "desktopMode" | "previewMode" => {
                self.effects.push(Effect::Desktop(name == "desktopMode"))
            }
            "nextPhoto" | "previousPhoto" => {
                let len = self.store.array("photos").len().max(1);
                let index = self.store.number("photoIndex") as usize;
                self.store.data["photoIndex"] =
                    json!((index + if name == "previousPhoto" { len - 1 } else { 1 }) % len);
                self.dirty = Some(Instant::now());
                self.effects.push(Effect::PhotoChanged);
            }
            "toggleTask" => {
                if let Some(row) = self.store.data["tasks"]
                    .as_array_mut()
                    .and_then(|rows| rows.get_mut(i(0)))
                {
                    row["done"] = json!(!row["done"].as_bool().unwrap_or(false));
                    self.mark();
                }
            }
            "addTask" => {
                let title = s(0).trim().chars().take(120).collect::<String>();
                if title.is_empty() {
                    self.effects
                        .push(Effect::Toast("할 일 제목을 입력하세요.".into()));
                } else {
                    let attachments = std::mem::take(&mut self.pending_attachments);
                    let rows = self.store.data["tasks"].as_array_mut().unwrap();
                    if rows.len() < 100 {
                        rows.push(json!({"title":title,"text":title,"detail":s(1),"done":false,"attachments":attachments}));
                        let selected = rows.len() - 1;
                        self.store.data["selectedTask"] = json!(selected);
                        self.mark();
                    }
                }
            }
            "selectTask" => {
                self.store.data["selectedTask"] = a[0].clone();
                self.mark();
            }
            "deleteSelectedTask" => {
                let idx = self.store.data["selectedTask"].as_i64().unwrap_or(-1);
                let rows = self.store.data["tasks"].as_array_mut().unwrap();
                if idx >= 0 && (idx as usize) < rows.len() {
                    rows.remove(idx as usize);
                    self.store.data["selectedTask"] = json!(-1);
                    self.mark();
                }
            }
            "clearTaskAttachments" => {
                self.pending_attachments.clear();
                self.mark();
            }
            "chooseTaskAttachments" => self.effects.push(Effect::ChooseFiles(
                "addTaskAttachments".into(),
                json!({"multiple":true}),
            )),
            "addTaskAttachments" | "addTaskFiles" => {
                for p in a
                    .first()
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                {
                    let p = super::path_from_url(p);
                    match self.ingest(&p) {
                        Ok(p) => {
                            if !self.pending_attachments.contains(&p) {
                                self.pending_attachments.push(p)
                            }
                        }
                        Err(e) => self.effects.push(Effect::Toast(e.to_string())),
                    }
                }
                self.mark();
            }
            "openTaskAttachment" => {
                if let Some(p) = self.store.data["tasks"][i(0)]["attachments"][i(1)].as_str() {
                    self.effects.push(Effect::Launch(p.into()));
                }
            }
            "timerToggle" => {
                if self.ringing {
                    self.stop_alarm()
                } else {
                    self.store.timer_toggle(now());
                    self.mark();
                }
            }
            "timerReset" => self.reset_timer(),
            "timerPhase" => {
                self.store.data["focusTimer"]["phase"] = json!(s(0));
                self.store.data["focusTimer"]["minutes"] =
                    json!(if s(0) == "break" { 5 } else { 25 });
                self.reset_timer();
            }
            "setDuration" => {
                self.store.data["focusTimer"]["minutes"] = json!(i(0).clamp(1, 180));
                self.reset_timer();
            }
            "playAlarm" => self.play_alarm(),
            "stopAlarm" => self.stop_alarm(),
            "playPause" | "nextTrack" | "previousTrack" | "seek" => {
                if !self.player_url.is_empty() {
                    match name {
                        "playPause" => self
                            .effects
                            .push(Effect::PlayerControl("toggle".into(), 0.)),
                        "seek" => self
                            .effects
                            .push(Effect::PlayerControl("seek".into(), n(0).clamp(0., 1.))),
                        _ => {
                            let catalog: Value = serde_json::from_str(include_str!(
                                "../../assets/hanroro/catalog.json"
                            ))
                            .unwrap();
                            let tracks: Vec<_> = catalog["albums"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .flat_map(|a| a["tracks"].as_array().unwrap())
                                .filter(|t| {
                                    t["id"].as_str().is_some_and(|id| {
                                        self.store.data["hanroroFiles"][id]
                                            .as_str()
                                            .is_some_and(|p| std::path::Path::new(p).is_file())
                                    })
                                })
                                .collect();
                            if let Some(at) = tracks
                                .iter()
                                .position(|t| t["id"] == self.selected_track["id"])
                            {
                                let at =
                                    (at + if name == "previousTrack" {
                                        tracks.len() - 1
                                    } else {
                                        1
                                    }) % tracks.len();
                                self.action("playHanroro", vec![tracks[at]["id"].clone()]);
                            }
                        }
                    }
                } else {
                    self.media_command(match name {
                        "playPause" => MediaCommand::Toggle,
                        "nextTrack" => MediaCommand::Next,
                        "previousTrack" => MediaCommand::Previous,
                        _ => MediaCommand::Seek {
                            fraction: n(0).clamp(0., 1.),
                        },
                    });
                }
            }
            "selectMediaSource" => {
                self.player_url.clear();
                self.store.data["mediaSource"] = json!(s(0));
                self.media_command(MediaCommand::Select { source: s(0) });
                self.mark();
            }
            "playHanroro" => {
                let catalog: Value =
                    serde_json::from_str(include_str!("../../assets/hanroro/catalog.json"))
                        .unwrap();
                if let Some(track) = catalog["albums"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .flat_map(|a| a["tracks"].as_array().unwrap())
                    .find(|t| t["id"] == s(0))
                {
                    let path = self.store.data["hanroroFiles"][s(0)]
                        .as_str()
                        .unwrap_or("")
                        .to_owned();
                    if !std::path::Path::new(&path).is_file() {
                        self.effects.push(Effect::ChooseFiles("bindHanroro".into(),json!({"context":s(0),"title":"곡에 사용할 내 음원 파일 선택","filter":"미디어 (*.mp3 *.wav *.flac *.m4a *.ogg *.mp4 *.webm)"})));
                        return Value::Null;
                    }
                    if self.media.playing {
                        self.media_command(MediaCommand::Pause);
                    }
                    self.selected_track = track.clone();
                    self.player_state = json!({"playing":false,"position":0,"duration":0});
                    self.player_url = local_url(std::path::Path::new(&path));
                }
            }
            "hanroroPlaybackState" => {
                if !self.player_url.is_empty() {
                    if let Ok(v) = serde_json::from_str::<Value>(&s(0)) {
                        if let (Some(p), Some(d)) = (v["position"].as_f64(), v["duration"].as_f64())
                        {
                            if p.is_finite() && d.is_finite() {
                                self.player_state = json!({"playing":v["playing"]==true,"position":p.max(0.),"duration":d.max(0.)});
                            }
                        }
                    }
                }
            }
            "stopHanroro" => {
                self.player_url.clear();
                self.selected_track = Value::Null;
            }
            "hanroroPlaybackError" => self.effects.push(Effect::Toast(
                "미디어 파일을 재생하지 못했습니다. 파일과 형식을 확인해 주세요.".into(),
            )),
            "moveDecoration" | "adjustDecoration" | "actionDecoration" => {
                let rows = self.store.data["decorations"].as_array_mut().unwrap();
                if let Some(at) = rows.iter().position(|r| r["id"] == s(0)) {
                    let row = &mut rows[at];
                    let locked = row["locked"].as_bool().unwrap_or(false);
                    match name {
                        "moveDecoration" if !locked => {
                            row["x"] = json!(n(1));
                            row["y"] = json!(n(2));
                        }
                        "adjustDecoration" if !locked => row[s(1)] = json!(n(2)),
                        "actionDecoration" => match s(1).as_str() {
                            "lock" => row["locked"] = json!(!locked),
                            "animate" => {
                                row["animate"] = json!(!row["animate"].as_bool().unwrap_or(true))
                            }
                            "flip" if !locked => {
                                row["flipped"] = json!(!row["flipped"].as_bool().unwrap_or(false))
                            }
                            "delete" if !locked => {
                                rows.remove(at);
                            }
                            _ => {}
                        },
                        _ => {}
                    }
                    self.mark();
                    self.effects.push(Effect::DecorationChanged);
                }
            }
            "addDroppedFiles" => {
                for url in a
                    .first()
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                {
                    let path = PathBuf::from(super::path_from_url(url));
                    if path.exists() && self.store.array("links").len() < 64 {
                        self.store.data["links"].as_array_mut().unwrap().push(json!({"title":path.file_stem().unwrap_or_default().to_string_lossy(),"target":path,"glyph":if path.is_dir(){"folder"}else{"app"},"icon":""}));
                    }
                }
                self.mark();
            }
            "openRecycleBin" => self.effects.push(Effect::Launch("special:recycle".into())),
            "launch" => {
                if let Some(target) = self.store.data["links"][i(0)]["target"].as_str() {
                    let target = target.to_string();
                    let action = match target.as_str() {
                        "action:recyclebin" => Some("openRecycleBin"),
                        "action:memo" => Some("editMemo"),
                        "action:events" => Some("editEvents"),
                        "action:settings" => Some("settings"),
                        "action:background" => {
                            self.effects.push(Effect::Section(1));
                            None
                        }
                        "action:shortcuts" => Some("manageButtons"),
                        "action:music" => Some("chooseMusic"),
                        "action:edit" => Some("toggleEdit"),
                        "action:nextphoto" => Some("nextPhoto"),
                        "action:desktop" => {
                            self.effects.push(Effect::ShowDesktop);
                            None
                        }
                        _ => {
                            self.effects.push(Effect::Launch(target.clone()));
                            None
                        }
                    };
                    if let Some(action) = action {
                        self.action(action, vec![]);
                    }
                }
            }
            "trayUpdates" => {
                self.effects.push(Effect::Section(9));
                self.action("updatesCheck", vec![]);
            }
            "updatesCheck" => {
                #[cfg(windows)]
                let busy=self.updates.state.lock().unwrap().busy;
                #[cfg(windows)]
                if !busy {rearm_update_notice(&mut self.notice,&mut self.dismissed);self.last_update=Instant::now();self.updates.check();}
            }
            "updatesCancel" => {
                #[cfg(windows)]
                self.updates.cancel();
            }
            "updatesApply" | "updateFromNotice" => {
                if self.notice["demo"] == true {
                    self.notice["visible"] = json!(false);
                    self.effects.push(Effect::Section(9));
                } else {
                    #[cfg(windows)]
                    {
                        if self.edit || self.input {
                            self.notice["waiting"] = json!(true);
                            return Value::Null;
                        }
                        let installer = self.updates.state.lock().unwrap().installer.clone();
                        if let Some(path) = installer {
                            match crate::platform::updates::install(&path) {
                                Ok(()) => self.effects.push(Effect::Quit),
                                Err(e) => self
                                    .effects
                                    .push(Effect::Toast(format!("업데이트 설치 실패: {e}"))),
                            }
                        } else {
                            self.updates.download();
                        }
                    }
                }
            }
            "restoreBackground" => {
                #[cfg(windows)]
                {
                    let directory = self.store.directory.clone();
                    std::thread::spawn(move || {
                        if let Err(e) = crate::platform::desktop::restore(&directory) {
                            log::warn!("Restore wallpaper: {e}");
                        }
                    });
                    self.effects.push(Effect::Desktop(false));
                }
            }
            "refresh" | "refresh_state" => self.effects.push(Effect::Changed),
            "dismissUpdateNotice" => {
                if let Some(v) = self.notice["version"].as_str() {
                    self.dismissed.push(v.into());
                }
                self.notice["visible"] = json!(false);
            }
            "previewUpdateNotice" => {
                self.notice = json!({"visible":true,"version":crate::model::VERSION,"phase":"available","progress":0,"seconds":0,"waiting":false,"demo":true})
            }
            "hitRegions" => self.effects.push(Effect::Regions(
                a.first().cloned().unwrap_or_else(|| json!([])),
            )),
            "notify" => self.effects.push(Effect::Toast(s(0))),
            "videoError" => self
                .effects
                .push(Effect::Toast(format!("영상 재생 실패: {}", s(1)))),
            "layoutActivity" | "hanroroBrowserReady" => {}
            "quit" => self.effects.push(Effect::Quit),
            _ => {
                log::debug!("Unhandled original UI command: {name}");
            }
        }
        Value::Null
    }
}
impl Drop for Controller {
    fn drop(&mut self) {
        let _ = self.store.save();
    }
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::*;
    #[test]
    fn restore_original_layout_once_without_losing_live_content() {
        let directory = std::env::temp_dir().join(format!(
            "hanroro-ui-migration-{}",
            chrono::Utc::now().timestamp_nanos_opt().unwrap()
        ));
        fs::create_dir_all(&directory).unwrap();
        let defaults: Value =
            serde_json::from_str(include_str!("../../ui/original-defaults.json")).unwrap();
        let mut legacy = defaults.clone();
        legacy["widgets"]["clock"]["x"] = json!(123);
        legacy["memo"] = json!("older memo");
        fs::write(
            directory.join("settings.before-rust.json"),
            legacy.to_string(),
        )
        .unwrap();
        let mut live = defaults;
        live["runtime"] = json!("rust");
        live["widgets"]["clock"]["x"] = json!(999);
        live["memo"] = json!("live memo");
        live["tasks"] = json!([{"title":"keep task","done":false}]);
        live["mediaSource"] = json!("AppleInc.AppleMusicWin_nzyj5cx40ttqa!App");
        fs::write(directory.join("settings.json"), live.to_string()).unwrap();
        let assets = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets");
        {
            let mut c = Controller::new(directory.clone(), assets.clone()).unwrap();
            assert_eq!(c.store.data["widgets"]["clock"]["x"], 123);
            assert_eq!(c.store.string("memo"), "live memo");
            assert_eq!(c.store.data["tasks"][0]["title"], "keep task");
            assert!(c.store.string("mediaSource").contains("AppleMusic"));
            assert!(directory.join("settings.before-ui-restore.json").exists());
            c.store.data["widgets"]["clock"]["x"] = json!(222);
        }
        {
            let c = Controller::new(directory.clone(), assets).unwrap();
            assert_eq!(c.store.data["widgets"]["clock"]["x"], 222);
            assert_eq!(c.store.string("memo"), "live memo");
        }
        fs::remove_dir_all(directory).unwrap();
    }
}

#[cfg(test)]
mod retired_feature_tests {
    use super::*;
    #[test]
    fn removes_furniture_and_builtin_tee_without_losing_user_photos() {
        let mut old = json!({"petPhoto":"tee","petPhotos":["my-cutout.png"],"memo":"keep","decorations":[{"id":"desk","kind":"desk"},{"id":"photo","kind":"photo","image":"my-photo.jpg"}]});
        retire_removed_items(&mut old);
        assert_eq!(old["petPhoto"], "coat");
        assert_eq!(old["petPhotos"], json!(["my-cutout.png"]));
        assert_eq!(old["decorations"], json!([{"id":"photo","kind":"photo","image":"my-photo.jpg"}]));
        assert_eq!(old["memo"], "keep");
        old["petPhoto"] = json!("custom:0");
        retire_removed_items(&mut old);
        assert_eq!(old["petPhoto"], "custom:0");
    }
}

fn automatic_check_due(enabled:bool,uptime:Duration,since_check:Duration,failed:bool,busy:bool)->bool{enabled&&!busy&&uptime>=Duration::from_secs(5)&&since_check>=Duration::from_secs(if failed{60}else{600})}
fn rearm_update_notice(notice:&mut Value,dismissed:&mut Vec<String>){dismissed.clear();if notice["demo"]!=true{notice["visible"]=json!(false);notice["version"]=json!("");}}
#[cfg(test)]mod update_notice_tests{use super::*;#[test]fn checks_startup_periodic_retry_and_busy(){let due=|on,up,since,err,busy|automatic_check_due(on,Duration::from_secs(up),Duration::from_secs(since),err,busy);assert!(!due(true,4,21601,false,false));assert!(due(true,5,21601,false,false));assert!(!due(true,60,599,false,false));assert!(due(true,600,600,false,false));assert!(due(true,60,60,true,false));assert!(!due(false,600,600,false,false));assert!(!due(true,600,600,false,true));}#[test]fn explicit_check_reopens_a_dismissed_version(){let mut notice=json!({"version":"9.0.0","visible":false,"demo":false});let mut dismissed=vec!["9.0.0".into()];rearm_update_notice(&mut notice,&mut dismissed);assert!(dismissed.is_empty());assert_eq!(notice["version"],"");assert_eq!(notice["visible"],false);}}
