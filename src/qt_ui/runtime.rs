use super::*;
use controller::{Controller, Effect};
#[derive(Default)]
pub struct Runtime {
    pub pet: super::pet::Pet,
    background_attached: bool,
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
                                let x = (r["x"].as_f64().unwrap_or(0.)
                                    + screen["x"].as_f64().unwrap_or(0.))
                                    * dpr;
                                let y = (r["y"].as_f64().unwrap_or(0.)
                                    + screen["y"].as_f64().unwrap_or(0.))
                                    * dpr;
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
                crate::platform::desktop::open(&target);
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
            let source = c.active_wallpaper();
            if source.is_empty() {
                return;
            }
            let options = json!({"source":source,"directory":c.store.directory,"fit":c.store.string("wallpaperFit")=="fit","dim":c.store.number("dim"),"width":info["width"],"height":info["height"],"screenName":info["screen"]});
            let key = options.to_string();
            if key == self.wallpaper_key || self.wallpaper.is_some() {
                return;
            }
            use std::os::windows::process::CommandExt;
            match std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--wallpaper-worker", &key])
                .creation_flags(crate::platform::NO_WINDOW)
                .spawn()
            {
                Ok(child) => {
                    self.wallpaper = Some(child);
                    self.wallpaper_key = key;
                }
                Err(e) => c
                    .effects
                    .push(Effect::Toast(format!("배경 적용 실패: {e}"))),
            }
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
