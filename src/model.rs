use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const REPO: &str = "kimars/hanroro-desktop-widget";
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Placement {
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub visible: bool,
    pub color: String,
}
impl Default for Placement {
    fn default() -> Self {
        Self {
            x: 64.,
            y: 54.,
            scale: 1.,
            visible: true,
            color: String::new(),
        }
    }
}
pub fn widget_specs() -> Vec<(&'static str, &'static str, [f32; 2], [f32; 2])> {
    vec![
        ("clock", "시계", [64., 54.], [600., 220.]),
        ("player", "음악", [64., 296.], [348., 432.]),
        ("memo", "메모", [436., 296.], [360., 260.]),
        ("hanroro", "한로로 음반", [820., 54.], [340., 440.]),
        ("calendar", "달력", [820., 510.], [280., 220.]),
        ("system", "시스템", [1180., 54.], [340., 190.]),
        ("focus", "집중 타이머", [1180., 270.], [340., 250.]),
        ("visualizer", "오디오", [64., 746.], [340., 112.]),
        ("photos", "사진", [1330., 500.], [210., 280.]),
        ("dock", "실행 버튼", [436., 736.], [652., 120.]),
    ]
}
#[derive(Clone, Debug)]
pub struct Settings {
    pub data: Value,
    pub directory: PathBuf,
}
impl Settings {
    pub fn defaults(directory: PathBuf) -> Self {
        let mut widgets = BTreeMap::new();
        for (key, _, pos, _) in widget_specs() {
            widgets.insert(
                key,
                Placement {
                    x: pos[0],
                    y: pos[1],
                    visible: key != "photos",
                    ..Default::default()
                },
            );
        }
        let mut result = Self {
            directory,
            data: json!({"version":5,"runtime":"rust","theme":"apricot","widgets":widgets,"memo":"","photos":[],"wallpaperSlides":[],"wallpaperRotation":false,"backgroundMode":"image","background":"","imageBackground":"","videoBackground":"","wallpaperFit":"fill","wallpaperQuality":"4k","dim":0,"motion":true,"fps":30,"photoTransition":true,"photoTransitionMs":800,"photoInterval":30,"clockSeconds":false,"clockTimeVisible":true,"clockLoro":true,"clockHourCycle":"12","clockPeriod":"english","clockPeriodPosition":"before","clockHourPadding":false,"clockFormat":"ampm","clockTemplate":"{period} {hour}:{minute}:{second}","clockOutline":false,"clockOutlineWidth":1,"clockOutlineColor":"#ffffff","mediaSource":"","audioReactive":true,"widgetOpacity":0.9,"widgetColor":"","accentColor":"#edb8b4","petEnabled":true,"petWalking":true,"petPhoto":"coat","petPhotos":[],"petSize":240,"petSpeed":55,"petPosition":{"x":0.7},"hideDesktopIcons":true,"updatesAutoCheck":true,"updatesAutoInstall":true,"autoInstallDefaultApplied":true,"links":[{"title":"팬 페이지","target":"https://hanroro.mars0216.com"},{"title":"인스타그램","target":"https://www.instagram.com/hanr0r0/"},{"title":"유튜브","target":"https://www.youtube.com/@hanroro"},{"title":"다운로드","target":"special:downloads"},{"title":"휴지통","target":"special:recycle"}],"events":[],"tasks":[],"decorations":[],"focusTimer":{"minutes":25,"remaining":1500,"deadline":0,"finished":false,"phase":"focus","alarmMode":"bell","alarmFile":"","alarmVolume":0.65}}),
        };
        if cfg!(feature = "original-ui") {
            result.data =
                serde_json::from_str(include_str!("../ui/original-defaults.json")).unwrap();
            result.data["runtime"] = json!("rust");
            result.data["version"] = json!(5);
            result.data["originalUiRestored"] = json!(true);
        }
        result
    }
    pub fn load(directory: PathBuf) -> Result<Self> {
        fs::create_dir_all(&directory)?;
        let path = directory.join("settings.json");
        let mut s = Self::defaults(directory);
        let mut migrated_updates=false;
        if path.exists() {
            let bytes = fs::read(&path)?;
            match serde_json::from_slice::<Value>(&bytes) {
                Ok(mut v) if v.is_object() => {
                    migrated_updates=v["autoInstallDefaultApplied"]!=true;
                    adopt_auto_install_default(&mut v);
                    if v["runtime"] != "rust"
                        && !s.directory.join("settings.before-rust.json").exists()
                    {
                        fs::copy(&path, s.directory.join("settings.before-rust.json"))?;
                    }
                    merge(&mut s.data, v);
                }
                _ => {
                    fs::copy(&path, s.directory.join("settings.damaged.json"))?;
                    bail!("설정 파일을 읽지 못했습니다. settings.damaged.json으로 보관했습니다.")
                }
            }
        }
        let root = std::env::current_exe()?.parent().unwrap().join("assets");
        rebase_bundled(&mut s.data, &root);
        s.normalize();
        if migrated_updates {s.save()?;}
        Ok(s)
    }
    pub fn normalize(&mut self) {
        for key in [
            "macDock",
            "dockAutoHide",
            "hideTaskbar",
            "winKeySearch",
            "concerts",
            "selectedConcert",
        ] {
            self.data.as_object_mut().unwrap().remove(key);
        }
        self.data["version"] = json!(5);
        self.data["runtime"] = json!("rust");
        for (key, _, pos, size) in widget_specs() {
            let v = &self.data["widgets"][key];
            let mut p: Placement = serde_json::from_value(v.clone()).unwrap_or(Placement {
                x: pos[0],
                y: pos[1],
                ..Default::default()
            });
            // Move only the untouched legacy default that overlaps the launch buttons.
            if !cfg!(feature = "original-ui")
                && key == "calendar"
                && p.x == 820.
                && p.y == 532.
                && p.scale == 1.
                && self.data["widgets"]["dock"]["x"] == 436.
                && self.data["widgets"]["dock"]["y"] == 736.
            {
                p.y = 510.;
            }
            if !p.scale.is_finite() {
                p.scale = 1.;
            }
            p.scale = p.scale.clamp(
                if cfg!(feature = "original-ui") {
                    0.45
                } else {
                    0.35
                },
                if cfg!(feature = "original-ui") {
                    1.8
                } else {
                    2.
                },
            );
            let size = if cfg!(feature = "original-ui") {
                match key {
                    "calendar" => [280., 194.],
                    "dock" => [652., 164.],
                    _ => size,
                }
            } else {
                size
            };
            p.x = finite(p.x, pos[0]).clamp(0., (1600. - size[0] * p.scale).max(0.));
            p.y = finite(p.y, pos[1]).clamp(0., (900. - size[1] * p.scale).max(0.));
            self.data["widgets"][key] = serde_json::to_value(p).unwrap();
        }
        for (key, lo, hi) in [
            ("fps", 15., 60.),
            ("petSize", 120., 400.),
            ("petSpeed", 20., 160.),
            ("widgetOpacity", 0.35, 1.),
            ("dim", 0., 0.85),
            ("photoTransitionMs", 150., 2000.),
        ] {
            let n = self.number(key).clamp(lo, hi);
            self.data[key] = json!(n);
        }
        if self.string("backgroundMode") == "room" {
            self.set("backgroundMode", json!("image"));
        }
    }
    pub fn save(&self) -> Result<()> {
        fs::create_dir_all(&self.directory)?;
        let tmp = self.directory.join("settings.rust.tmp");
        let mut f = fs::File::create(&tmp)?;
        f.write_all(&serde_json::to_vec_pretty(&self.data)?)?;
        f.sync_all()?;
        fs::rename(tmp, self.directory.join("settings.json"))?;
        Ok(())
    }
    pub fn string(&self, key: &str) -> String {
        self.data[key].as_str().unwrap_or("").into()
    }
    pub fn flag(&self, key: &str) -> bool {
        self.data[key].as_bool().unwrap_or(false)
    }
    pub fn number(&self, key: &str) -> f64 {
        self.data[key]
            .as_f64()
            .filter(|n| n.is_finite())
            .unwrap_or(0.)
    }
    pub fn set(&mut self, key: &str, value: Value) {
        self.data[key] = value;
    }
    pub fn array(&self, key: &str) -> Vec<Value> {
        self.data[key].as_array().cloned().unwrap_or_default()
    }
    pub fn placement(&self, key: &str) -> Placement {
        serde_json::from_value(self.data["widgets"][key].clone()).unwrap_or_default()
    }
    pub fn clock(&self, now: chrono::DateTime<chrono::Local>) -> String {
        use chrono::Timelike;
        let hour = now.hour();
        let min = now.minute();
        if self.flag("clockLoro") && hour % 12 == 11 && min == 11 {
            return "로로시".into();
        }
        let h = if self.string("clockHourCycle") == "24" {
            hour
        } else {
            let h = hour % 12;
            if h == 0 { 12 } else { h }
        };
        let period = match self.string("clockPeriod").as_str() {
            "korean" => {
                if hour < 12 {
                    "오전"
                } else {
                    "오후"
                }
            }
            "none" => "",
            _ => {
                if hour < 12 {
                    "AM"
                } else {
                    "PM"
                }
            }
        };
        let hs = if self.flag("clockHourPadding") {
            format!("{h:02}")
        } else {
            h.to_string()
        };
        let mut time = format!("{hs}:{min:02}");
        if self.flag("clockSeconds") {
            time += &format!(":{:02}", now.second());
        }
        if self.string("clockFormat") == "korean" {
            let mut text = format!("{h}시 {min:02}분");
            if self.flag("clockSeconds") {
                text += &format!(" {:02}초", now.second());
            }
            return if period.is_empty() {
                text
            } else {
                format!("{period} {text}")
            };
        }
        if self.string("clockFormat") == "custom" {
            return self
                .string("clockTemplate")
                .replace("{period}", period)
                .replace("{hour}", &hs)
                .replace("{minute}", &format!("{min:02}"))
                .replace("{second}", &format!("{:02}", now.second()));
        }
        if period.is_empty() {
            time
        } else if self.string("clockPeriodPosition") == "after" {
            format!("{time} {period}")
        } else {
            format!("{period} {time}")
        }
    }
    pub fn timer_remaining(&self, now: f64) -> u64 {
        let t = &self.data["focusTimer"];
        let end = t["deadline"].as_f64().unwrap_or(0.);
        if end > 0. {
            (end - now).ceil().max(0.) as u64
        } else {
            t["remaining"].as_u64().unwrap_or(1500)
        }
    }
    pub fn timer_toggle(&mut self, now: f64) {
        let r = self.timer_remaining(now);
        let t = &mut self.data["focusTimer"];
        if t["deadline"].as_f64().unwrap_or(0.) > 0. {
            t["remaining"] = json!(r);
            t["deadline"] = json!(0);
        } else {
            let r = if r == 0 {
                t["minutes"].as_u64().unwrap_or(25) * 60
            } else {
                r
            };
            t["deadline"] = json!(now + r as f64);
            t["finished"] = json!(false);
        }
    }
    pub fn finish_timer(&mut self, now: f64) -> bool {
        let t = &self.data["focusTimer"];
        if t["deadline"].as_f64().unwrap_or(0.) > 0. && self.timer_remaining(now) == 0 {
            self.data["focusTimer"]["deadline"] = json!(0);
            self.data["focusTimer"]["remaining"] = json!(0);
            self.data["focusTimer"]["finished"] = json!(true);
            return true;
        }
        false
    }
    pub fn export(&self, path: &Path) -> Result<()> {
        let mut data = self.data.clone();
        let mut z = zip::ZipWriter::new(fs::File::create(path)?);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        let mut assets = BTreeMap::<PathBuf, String>::new();
        pack_paths(&mut data, &mut assets);
        for (path, name) in &assets {
            z.start_file(name, options)?;
            std::io::copy(&mut fs::File::open(path)?, &mut z)?;
        }
        z.start_file("scene.json", options)?;
        z.write_all(&serde_json::to_vec_pretty(&data)?)?;
        z.finish()?;
        Ok(())
    }
    pub fn import(&mut self, path: &Path) -> Result<()> {
        let mut z = zip::ZipArchive::new(fs::File::open(path)?)?;
        if z.len() > 1000 {
            bail!("파일이 너무 많습니다.")
        }
        let raw = {
            let mut f = z.by_name("scene.json")?;
            if f.size() > 2 * 1024 * 1024 {
                bail!("설정이 너무 큽니다.")
            }
            let mut b = String::new();
            f.read_to_string(&mut b)?;
            serde_json::from_str::<Value>(&b)?
        };
        if !raw.is_object() {
            bail!("올바른 테마 설정이 아닙니다.");
        }
        let dest = self.directory.join("imported");
        fs::create_dir_all(&dest)?;
        let mut total = 0;
        for i in 0..z.len() {
            let mut f = z.by_index(i)?;
            total += f.size();
            if total > 512 * 1024 * 1024 {
                bail!("테마 용량 제한을 초과했습니다.")
            }
            if !f.name().starts_with("assets/") {
                continue;
            }
            let rel = f.enclosed_name().context("잘못된 파일 경로")?;
            let p = dest.join(rel);
            if f.is_dir() {
                fs::create_dir_all(p)?;
            } else {
                if let Some(parent) = p.parent() {
                    fs::create_dir_all(parent)?;
                }
                let mut out = fs::File::create(p)?;
                std::io::copy(&mut f, &mut out)?;
            }
        }
        let mut raw = raw;
        unpack_paths(&mut raw, &dest);
        let mut next = Self::defaults(self.directory.clone());
        merge(&mut next.data, raw);
        next.normalize();
        next.save()?;
        *self = next;
        Ok(())
    }
}
fn rebase_bundled(value: &mut Value, root: &Path) {
    match value {
        Value::String(s) => {
            let normalized = s.replace('\\', "/");
            if let Some((_, suffix)) = normalized.split_once("/_internal/assets/") {
                *s = root.join(suffix).to_string_lossy().into();
            }
        }
        Value::Array(rows) => {
            for v in rows {
                rebase_bundled(v, root)
            }
        }
        Value::Object(rows) => {
            for v in rows.values_mut() {
                rebase_bundled(v, root)
            }
        }
        _ => {}
    }
}
fn finite(x: f32, fallback: f32) -> f32 {
    if x.is_finite() { x } else { fallback }
}
fn merge(a: &mut Value, b: Value) {
    if let (Some(x), Some(y)) = (a.as_object_mut(), b.as_object()) {
        for (k, v) in y {
            if let Some(old) = x.get_mut(k) {
                if old.is_object() && v.is_object() {
                    merge(old, v.clone());
                } else {
                    *old = v.clone();
                }
            } else {
                x.insert(k.clone(), v.clone());
            }
        }
    }
}
fn pack_paths(v: &mut Value, assets: &mut BTreeMap<PathBuf, String>) {
    match v {
        Value::String(s) => {
            let p = PathBuf::from(s.as_str());
            if p.is_absolute() && p.is_file() {
                let n = assets.len();
                let name = assets.entry(p.clone()).or_insert_with(|| {
                    format!(
                        "assets/{n}-{}",
                        p.file_name().unwrap_or_default().to_string_lossy()
                    )
                });
                *s = name.clone();
            }
        }
        Value::Array(a) => {
            for v in a {
                pack_paths(v, assets)
            }
        }
        Value::Object(o) => {
            for v in o.values_mut() {
                pack_paths(v, assets)
            }
        }
        _ => {}
    }
}
fn unpack_paths(v: &mut Value, root: &Path) {
    match v {
        Value::String(s) if s.starts_with("assets/") => {
            let p = Path::new(s);
            if p.components()
                .all(|c| matches!(c, std::path::Component::Normal(_)))
            {
                *s = root.join(p).to_string_lossy().into();
            }
        }
        Value::Array(a) => {
            for v in a {
                unpack_paths(v, root)
            }
        }
        Value::Object(o) => {
            for v in o.values_mut() {
                unpack_paths(v, root)
            }
        }
        _ => {}
    }
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Catalog {
    pub artist: String,
    pub albums: Vec<Album>,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Album {
    pub title: String,
    pub date: String,
    pub artist: String,
    pub cover: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub tracks: Vec<Track>,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Track {
    pub title: String,
    pub video: String,
    pub start: f64,
    pub end: Option<f64>,
    pub duration: String,
    pub cover: String,
}
pub fn valid_video(video: &str) -> bool {
    video.len() == 11
        && video
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}
#[cfg(test)]
mod tests {
    use super::*;
    fn dir() -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "hanroro-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&p).unwrap();
        p
    }
    #[test]
    fn legacy_settings_keep_data_and_backup() {
        let d = dir();
        fs::write(d.join("settings.json"),br#"{"version":4,"memo":"keep me","mediaSource":"AppleMusic.exe","widgets":{"clock":{"x":100,"y":200,"scale":1,"visible":true}},"macDock":true}"#).unwrap();
        let s = Settings::load(d.clone()).unwrap();
        assert_eq!(s.string("memo"), "keep me");
        assert_eq!(s.placement("clock").x, 100.);
        assert!(d.join("settings.before-rust.json").exists());
        assert!(s.data.get("macDock").is_none());
        s.save().unwrap();
        assert_eq!(
            Settings::load(d.clone()).unwrap().string("mediaSource"),
            "AppleMusic.exe"
        );
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn timer_completes_once_and_resumes() {
        let mut s = Settings::defaults(dir());
        s.timer_toggle(1000.);
        assert_eq!(s.timer_remaining(1012.), 1488);
        s.timer_toggle(1012.);
        s.timer_toggle(2000.);
        assert_eq!(s.timer_remaining(2001.), 1487);
        assert!(s.finish_timer(4000.));
        assert!(!s.finish_timer(4001.));
    }
    #[test]
    fn portable_scene_keeps_assets() {
        let d = dir();
        let mut s = Settings::defaults(d.clone());
        let p = d.join("photo.png");
        fs::write(&p, b"fixture").unwrap();
        s.data["photos"] = json!([p]);
        let z = d.join("scene.hanroom");
        s.export(&z).unwrap();
        let mut other = Settings::defaults(d.join("other"));
        other.import(&z).unwrap();
        assert_eq!(
            fs::read(other.data["photos"][0].as_str().unwrap()).unwrap(),
            b"fixture"
        );
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn bundled_paths_follow_rust_install() {
        let mut value =
            json!({"background":"C:\\app\\_internal\\assets\\photos\\photo1.jpg","memo":"keep"});
        rebase_bundled(&mut value, Path::new("native-assets"));
        assert!(
            value["background"]
                .as_str()
                .unwrap()
                .contains("native-assets")
        );
        assert_eq!(value["memo"], "keep");
    }
    #[test]
    fn catalog_video_validation() {
        assert!(valid_video("mBYtmOCOkiE"));
        assert!(!valid_video("\";alert(1)"));
    }
}

fn adopt_auto_install_default(data:&mut Value){if data["autoInstallDefaultApplied"]!=true {data["updatesAutoInstall"]=json!(true);data["updatesAutoCheck"]=json!(true);data["autoInstallDefaultApplied"]=json!(true);}}
#[cfg(test)]mod update_default_tests{use super::*;#[test]fn auto_install_default_is_applied_only_once(){let mut old=json!({"updatesAutoInstall":false,"memo":"keep","widgets":{"clock":{"x":45}}});adopt_auto_install_default(&mut old);assert_eq!(old["updatesAutoInstall"],true);assert_eq!(old["updatesAutoCheck"],true);assert_eq!(old["memo"],"keep");assert_eq!(old["widgets"]["clock"]["x"],45);old["updatesAutoInstall"]=json!(false);adopt_auto_install_default(&mut old);assert_eq!(old["updatesAutoInstall"],false);}}
