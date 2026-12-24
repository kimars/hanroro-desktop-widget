use super::*;
use controller::{Controller, Effect};
#[derive(Default)]
pub struct Runtime {
    pub pet: super::pet::Pet,
    background_attached: bool,
    #[cfg(windows)]
    ready_written: bool,
    #[cfg(windows)]
    smoke_edit_stage: u8,
    #[cfg(windows)]
    previous_wallpaper: String,
    #[cfg(windows)]
    pending_wallpaper: Option<Value>,
    #[cfg(windows)]
    transition_deadline: Option<std::time::Instant>,
    #[cfg(windows)]
    transition_generation: i32,
    #[cfg(windows)]
    transitions_completed: u32,
    #[cfg(windows)]
    hwnd: Option<windows::Win32::Foundation::HWND>,
    #[cfg(windows)]
    wallpaper: Option<std::process::Child>,
    #[cfg(windows)]
    wallpaper_key: String,
    #[cfg(windows)]
    last_sync: Option<std::time::Instant>,
}
impl Runtime {
    pub fn apply(&mut self, c: &mut Controller, effect: Effect) {
        match effect {
            Effect::Quit => {
                native::runtime_op(&json!({"op":"quit"}));
            }
            Effect::Desktop(enabled) => {
                #[cfg(windows)]
                if let Some(hwnd) = self.hwnd.take() {
                    crate::platform::desktop::detach(hwnd);
                    crate::platform::desktop::icons(false);
                }
                let handle = native::runtime_op(
                    &json!({"op":"desktop","enabled":enabled,"screen":c.store.data["screen"]}),
                );
                #[cfg(windows)]
                {
                    self.pending_wallpaper = None;
                    self.transition_deadline = None;
                    self.transition_generation = self.transition_generation.wrapping_add(1).max(1);
                }
                native::runtime_op(&json!({"op":"transitionClose"}));
                c.desktop = enabled;
                self.background_attached = false;
                #[cfg(windows)]
                {
                    if enabled {
                        self.hwnd =
                            crate::platform::desktop::attach_qt("한로로 바탕화면 위젯 · 미리보기");
                        if self.hwnd.is_none() {
                            c.desktop = false;
                            c.effects.push(Effect::Toast(
                                "바탕화면 연결 실패. 다시 적용해 주세요.".into(),
                            ));
                            native::runtime_op(&json!({"op":"desktop","enabled":false}));
                        }
                    }
                    self.wallpaper_key.clear();
                }
                #[cfg(not(windows))]
                let _ = handle;
                c.effects.push(Effect::Changed);
            }
            Effect::Regions(regions) => {
                native::runtime_op(&json!({"op":"regions","regions":regions}));
                #[cfg(windows)]
                {
                    let info = native::runtime_op(&json!({"op":"rootInfo"}));
                    let screens = native::runtime_op(&json!({"op":"screens"}));
                    let screen = screens
                        .as_array()
                        .and_then(|a| a.iter().find(|s| s["name"] == info["screen"]))
                        .cloned()
                        .unwrap_or(Value::Null);
                    let dpr = screen["dpr"].as_f64().unwrap_or(1.);
                    crate::platform::desktop::hit_regions(
                        regions
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter(|r| r["paintOnly"] != true)
                            .map(|r| {
                                let x = r["x"].as_f64().unwrap_or(0.) * dpr
                                    + info["physicalX"].as_f64().unwrap_or(0.);
                                let y = r["y"].as_f64().unwrap_or(0.) * dpr
                                    + info["physicalY"].as_f64().unwrap_or(0.);
                                [
                                    x.round() as i32,
                                    y.round() as i32,
                                    (x + r["w"].as_f64().unwrap_or(0.) * dpr).round() as i32,
                                    (y + r["h"].as_f64().unwrap_or(0.) * dpr).round() as i32,
                                ]
                            })
                            .collect(),
                    );
                }
            }
            Effect::Input(enabled) => {
                #[cfg(windows)]
                if let Some(hwnd) = self.hwnd {
                    crate::platform::desktop::text_input(hwnd, enabled);
                }
                native::runtime_op(&json!({"op":"input","enabled":enabled}));
            }
            Effect::Alarm(path, volume) => {
                native::runtime_op(&json!({"op":"alarm","path":path,"volume":volume}));
            }
            Effect::StopAlarm => {
                native::runtime_op(&json!({"op":"stopAlarm"}));
            }
            Effect::Launch(target) => {
                #[cfg(windows)]
                {
                    let app = target.starts_with("app:")
                        || target.to_lowercase().ends_with(".exe")
                        || target.to_lowercase().ends_with(".lnk");
                    let status = if app {
                        native::runtime_op(&json!({"op":"appWindow","target":target}))
                            .as_str()
                            .unwrap_or("")
                            .to_owned()
                    } else {
                        String::new()
                    };
                    if status.is_empty() {
                        crate::platform::desktop::open(&target);
                    } else {
                        c.effects.push(Effect::Toast(
                            if status == "minimized" {
                                "앱을 최소화했습니다."
                            } else {
                                "열려 있는 앱으로 이동했습니다."
                            }
                            .into(),
                        ));
                    }
                }
                #[cfg(not(windows))]
                native::runtime_op(&json!({"op":"launch","target":target}));
            }
            Effect::ChooseFiles(kind, mut options) => {
                options["op"] = json!("picker");
                options["kind"] = json!(kind);
                native::settings_op(std::ptr::null_mut(), &options);
            }
            Effect::ShowDesktop => {
                #[cfg(windows)]
                crate::platform::desktop::show_desktop();
            }
            _ => {}
        }
    }
    pub fn event(&mut self, c: &mut Controller, name: &str, args: &[Value]) {
        #[cfg(windows)]
        if args.first().and_then(Value::as_i64) != Some(self.transition_generation as i64) {
            return;
        }
        #[cfg(windows)]
        match name {
            "transitionReady" => {
                if native::runtime_op(&json!({"op":"transitionShow"})) != true {
                    self.transition_deadline = Some(std::time::Instant::now());
                }
            }
            "transitionPresented" => {
                self.transition_deadline = None;
                if let Some(options) = self.pending_wallpaper.take() {
                    self.start_wallpaper(c, options);
                }
            }
            "transitionCompleted" => {
                native::runtime_op(&json!({"op":"transitionClose"}));
                self.transition_deadline = None;
                self.transitions_completed += 1;
                ::log::info!("Photo transition completed generation={}", self.transition_generation);
            }
            _ => {}
        }
        #[cfg(not(windows))]
        let _ = (c, name, args);
    }
    #[cfg(windows)]
    fn start_wallpaper(&mut self, c: &mut Controller, options: Value) {
        use std::os::windows::process::CommandExt;
        match std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--wallpaper-worker", &options.to_string()])
            .creation_flags(crate::platform::NO_WINDOW)
            .spawn()
        {
            Ok(child) => self.wallpaper = Some(child),
            Err(e) => {
                native::runtime_op(&json!({"op":"transitionClose"}));
                c.effects
                    .push(Effect::Toast(format!("배경 적용 실패: {e}")));
            }
        }
    }
    pub fn poll(&mut self, c: &mut Controller) {
        self.pet.poll(c);
        #[cfg(windows)]
        {
            if self
                .last_sync
                .is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(500))
            {
                return;
            }
            self.last_sync = Some(std::time::Instant::now());
            if let Some(child) = self.wallpaper.as_mut() {
                if let Ok(Some(status)) = child.try_wait() {
                    if !status.success() {
                        c.effects.push(Effect::Toast(
                            "배경 적용 실패. 설정에서 다시 적용해 주세요.".into(),
                        ));
                    }
                    self.wallpaper = None;
                    if status.success() {
                        if let Ok(bytes) =
                            std::fs::read(c.store.directory.join("wallpaper-result.json"))
                        {
                            if let Ok(result) = serde_json::from_slice::<Value>(&bytes) {
                                if let Some(path) = result["path"].as_str() {
                                    self.previous_wallpaper = path.into();
                                    native::runtime_op(
                                        &json!({"op":"transitionFinish","next":super::local_url(std::path::Path::new(path))}),
                                    );
                                    self.transition_deadline = Some(
                                        std::time::Instant::now()
                                            + std::time::Duration::from_secs(4),
                                    );
                                }
                            }
                        }
                    } else {
                        native::runtime_op(&json!({"op":"transitionClose"}));
                    }
                }
            }
            if self
                .transition_deadline
                .is_some_and(|t| std::time::Instant::now() >= t)
            {
                self.transition_deadline = None;
                native::runtime_op(&json!({"op":"transitionClose"}));
                if let Some(options) = self.pending_wallpaper.take() {
                    self.start_wallpaper(c, options);
                }
            }
            if !c.desktop {
                return;
            }
            if let Some(hwnd) = self.hwnd {
                crate::platform::desktop::sync_qt(hwnd);
            }
            crate::platform::desktop::icons(c.store.flag("hideDesktopIcons"));
            if c.store.string("backgroundMode") == "video" {
                if !self.background_attached {
                    self.background_attached =
                        native::runtime_op(&json!({"op":"attachBackground"})) == true;
                    if !self.background_attached {
                        c.effects.push(Effect::Toast(
                            "영상 배경 연결 실패. 사진 배경을 유지합니다.".into(),
                        ));
                        c.set_option("backgroundMode", json!("image"));
                    }
                }
                return;
            }
            self.background_attached = false;
            let info = native::runtime_op(&json!({"op":"rootInfo"}));
            if !self.ready_written && c.started.elapsed() > std::time::Duration::from_secs(1) {
                let _=std::fs::write(c.store.directory.join("native-ready.json"),json!({"verified":self.hwnd.is_some(),"hwnd":info["hwnd"].as_str().and_then(|s|s.parse::<u64>().ok()).unwrap_or(0),"runtime":"Rust","ui":"original Qt/QML"}).to_string());
                self.ready_written = true;
            }
            if std::env::args().any(|s| s == "--smoke-run")
                && c.started.elapsed() > std::time::Duration::from_secs(12)
            {
                let catalog: Value =
                    serde_json::from_str(include_str!("../../assets/hanroro/catalog.json"))
                        .unwrap();
                let result = json!({"runtime":"Rust","ui":"Qt/QML","catalogAlbums":catalog["albums"].as_array().map_or(0,Vec::len),"ramTotal":c.telemetry.ram_total,"memo":c.store.data["memo"],"originalUiRestored":c.store.data["originalUiRestored"],"widgets":c.store.data["widgets"],"transitionsCompleted":self.transitions_completed});
                let _ = std::fs::write(
                    c.store.directory.join("smoke-result.json"),
                    result.to_string(),
                );
                c.effects.push(Effect::Quit);
            }
            if std::env::args().any(|s| s == "--smoke-run") {
                if self.smoke_edit_stage == 0
                    && c.started.elapsed() > std::time::Duration::from_secs(2)
                {
                    c.action("toggleEdit", vec![]);
                    self.smoke_edit_stage = 1;
                } else if self.smoke_edit_stage == 1
                    && c.started.elapsed() > std::time::Duration::from_secs(3)
                {
                    c.action("toggleEdit", vec![]);
                    self.smoke_edit_stage = 2;
                }
            }
            let source = c.active_wallpaper();
            if source.is_empty() {
                return;
            }
            let options = json!({"source":source,"directory":c.store.directory,"fit":c.store.string("wallpaperFit")=="fit","dim":c.store.number("dim"),"width":info["width"],"height":info["height"],"screenName":info["screen"]});
            let key = options.to_string();
            if key == self.wallpaper_key
                || self.wallpaper.is_some()
                || self.pending_wallpaper.is_some()
            {
                return;
            }
            self.wallpaper_key = key;
            if c.store.flag("photoTransition")
                && c.store.flag("motion")
                && std::path::Path::new(&self.previous_wallpaper).is_file()
            {
                self.transition_generation = self.transition_generation.wrapping_add(1).max(1);
                let created = native::runtime_op(
                    &json!({"op":"transitionCreate","generation":self.transition_generation,"directory":c.assets.parent().unwrap(),"previous":super::local_url(std::path::Path::new(&self.previous_wallpaper)),"duration":c.store.number("photoTransitionMs").clamp(150.,2000.)}),
                ) == true;
                if created {
                    self.pending_wallpaper = Some(options);
                    self.transition_deadline =
                        Some(std::time::Instant::now() + std::time::Duration::from_millis(2500));
                    return;
                }
            }
            self.start_wallpaper(c, options);
        }
        #[cfg(not(windows))]
        let _ = c;
    }
}
impl Drop for Runtime {
    fn drop(&mut self) {
        #[cfg(windows)]
        {
            if let Some(child) = self.wallpaper.as_mut() {
                let _ = child.kill();
                let _ = child.wait();
            }
            if let Some(hwnd) = self.hwnd.take() {
                crate::platform::desktop::detach(hwnd);
            }
            crate::platform::desktop::icons(false);
        }
    }
}
