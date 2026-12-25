use super::*;
use std::time::{Duration, Instant};
#[derive(Clone)]
pub struct SettingsAdapter {
    pub schema: Value,
    pub link_row: i32,
    pub link_mode: i32,
    pub link_glyph: String,
    pub link_icon: String,
    pub event_attachment: String,
    pub last_sync: Instant,
    pub applied_ops: std::collections::HashMap<String,Value>,
    pub removed: Option<(String, usize, Value)>,
    pub apps_result: std::sync::Arc<std::sync::Mutex<Option<Value>>>,
}
impl SettingsAdapter {
    pub fn new() -> Self {
        Self {
            schema: serde_json::from_str(include_str!("../../ui/settings-bindings.json")).unwrap(),
            link_row: -1,
            link_mode: 0,
            link_glyph: "home".into(),
            link_icon: String::new(),
            event_attachment: String::new(),
            last_sync: Instant::now() - Duration::from_secs(5),
            removed: None,
            applied_ops: Default::default(),
            apps_result: Default::default(),
        }
    }
    fn load_apps(&self) {
        let result = self.apps_result.clone();
        std::thread::spawn(move || {
            *result.lock().unwrap() = Some(super::apps::collect());
        });
    }
    fn op(&self, b: &QtBridge, op: Value) -> Value {
        native::settings_op(b.get_cpp_object(), &op)
    }
    fn get(&self, b: &QtBridge, name: &str) -> Value {
        self.op(b, json!({"op":"get","name":name}))
    }
    fn text(&self, b: &QtBridge, name: &str) -> String {
        self.get(b, name).as_str().unwrap_or("").into()
    }
    fn row(&self, b: &QtBridge, name: &str) -> usize {
        self.get(b, name)
            .as_i64()
            .filter(|x| *x >= 0)
            .unwrap_or(i64::MAX) as usize
    }
    fn set(&self, b: &QtBridge, name: &str, value: Value) {
        self.op(b, json!({"op":"set","name":name,"value":value}));
    }
    fn core(&self, b: &mut QtBridge, name: &str, args: Vec<Value>) -> Value {
        b.controller.as_mut().unwrap().action(name, args)
    }
    fn files(&mut self, b: &mut QtBridge, kind: &str, paths: &[Value]) -> anyhow::Result<()> {
        let paths: Vec<String> = paths
            .iter()
            .filter_map(Value::as_str)
            .map(super::path_from_url)
            .collect();
        if paths.is_empty() {
            return Ok(());
        }
        if matches!(kind, "browse_link" | "browse_folder" | "set_link_paths") {
            let path = std::path::Path::new(&paths[0]);
            self.set(b, "link_target", json!(paths[0]));
            self.set(
                b,
                "link_title",
                json!(
                    if kind == "browse_folder" {
                        path.file_name()
                    } else {
                        path.file_stem()
                    }
                    .unwrap_or_default()
                    .to_string_lossy()
                ),
            );
            self.link_glyph = if kind == "browse_folder" {
                "folder"
            } else {
                "app"
            }
            .into();
            return Ok(());
        }
        if kind == "export_scene" {
            let mut path = std::path::PathBuf::from(&paths[0]);
            if path.extension().is_none() {
                path.set_extension("hanroom");
            }
            b.controller.as_ref().unwrap().store.export(&path)?;
            b.controller
                .as_mut()
                .unwrap()
                .effects
                .push(controller::Effect::Toast("테마를 저장했습니다.".into()));
            return Ok(());
        }
        if kind == "import_scene" {
            self.op(b,json!({"op":"confirm","title":"테마 가져오기","text":"현재 배치와 설정을 가져온 테마로 바꾸시겠습니까?","kind":"import_confirmed","paths":paths}));
            return Ok(());
        }
        if kind == "import_confirmed" {
            let c = b.controller.as_mut().unwrap();
            c.store.import(std::path::Path::new(&paths[0]))?;
            controller::retire_removed_items(&mut c.store.data);
            c.mark();
            c.effects.push(controller::Effect::DecorationChanged);
            c.effects.push(controller::Effect::PhotoChanged);
            return Ok(());
        }
        if kind == "attach_task_files" || kind == "addTaskAttachments" {
            self.core(b, "addTaskAttachments", vec![json!(paths)]);
            return Ok(());
        }
        for path in paths {
            let dimensions = if matches!(kind, "import_looks" | "add_room_photos" | "importPhoto") {
                let v = self.op(b, json!({"op":"imageSize","path":path}));
                let w = v[0].as_i64().unwrap_or(0);
                let h = v[1].as_i64().unwrap_or(0);
                anyhow::ensure!(
                    w > 0 && h > 0 && w.saturating_mul(h) <= 24_000_000,
                    "읽을 수 없거나 너무 큰 사진입니다."
                );
                Some((w as f64, h as f64))
            } else {
                None
            };
            let saved = b.controller.as_ref().unwrap().ingest(&path)?;
            if kind == "browse_icon" {
                self.link_icon = saved;
                self.set(b, "icon_name", json!("사용자 이미지"));
                continue;
            }
            let c = b.controller.as_mut().unwrap();
            match kind {
                "attach_event_files" => self.event_attachment = saved,
                "set_alarm_file" => {
                    c.store.data["focusTimer"]["alarmFile"] = json!(saved);
                    c.store.data["focusTimer"]["alarmMode"] = json!("file");
                }
                "importVideo" => {
                    c.store.data["videoBackground"] = json!(saved);
                    c.store.data["backgroundMode"] = json!("video");
                }
                "importPhoto" => {
                    let rows = c.store.data["wallpaperSlides"].as_array_mut().unwrap();
                    if rows.len() < 200 && !rows.iter().any(|r| r["path"] == saved) {
                        rows.push(json!({"path":saved,"seconds":30}));
                    }
                    let rotate = rows.len() > 1;
                    c.store.data["imageBackground"] = json!(saved);
                    c.store.data["backgroundMode"] = json!("image");
                    c.store.data["wallpaperRotation"] = json!(rotate);
                }
                "import_looks" => {
                    let rows = c.store.data["petPhotos"].as_array_mut().unwrap();
                    if rows.len() < 20 && !rows.contains(&json!(saved)) {
                        rows.push(json!(saved));
                    }
                    let index = rows.len().saturating_sub(1);
                    c.store.data["petPhoto"] = json!(format!("custom:{index}"));
                }
                "add_room_photos" => {
                    let rows = c.store.data["decorations"].as_array_mut().unwrap();
                    if rows.len() < 80 {
                        let (w, h) = dimensions.unwrap();
                        let ratio = w / h;
                        let width = (210. * ratio).clamp(84., 370.);
                        let height = if width == 370. { 370. / ratio } else { 210. };
                        rows.push(json!({"id":format!("photo-{}-{}",chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default(),rows.len()),"kind":"photo","image":saved,"width":width+24.,"height":height+42.,"x":550,"y":350,"scale":1.,"rotation":0.,"z":3,"locked":false,"flipped":false,"animate":true}));
                        c.effects.push(controller::Effect::DecorationChanged);
                    }
                }
                _ => anyhow::bail!("지원하지 않는 파일 동작: {kind}"),
            }
            c.mark();
        }
        Ok(())
    }
    fn reply(&mut self, b: &mut QtBridge, name: &str, args: Vec<Value>) {
        if name == "settingsReorder" {
            let key=match args.first().and_then(Value::as_str) {Some("original_930")=>"wallpaperSlides",Some("original_422")=>"links",_=>return};
            let c=b.controller.as_mut().unwrap();
            if let Some(order)=args.get(1).and_then(Value::as_array) {
                if let Some(rows)=reordered(&c.store.array(key),order) {c.store.data[key]=json!(rows);c.mark();if key=="links" {self.link_row=args.get(2).and_then(Value::as_i64).unwrap_or(-1) as i32;}}
            }
            return;
        }
        if name == "settingsDelete" {
            let list=args.first().and_then(Value::as_str).unwrap_or("");
            let (target,command)=match list {"original_930"=>("wallpaper_list","remove_wallpaper"),"original_422"=>("link_list","delete_link"),_=>return};
            self.set(b,target,args.get(1).cloned().unwrap_or(json!(-1)));
            self.panel_action(b,command,vec![],&Value::Null);return;
        }
        if name == "settingsUndo" {
            if let Some((key,index,item))=self.removed.take() {let c=b.controller.as_mut().unwrap();let rows=c.store.data[&key].as_array_mut().unwrap();rows.insert(index.min(rows.len()),item);c.mark();}
            return;
        }
        if name == "settingsWallpaperDuration" {
            if let (Some(index), Some(seconds)) = (
                args.first().and_then(Value::as_u64),
                args.get(1).and_then(Value::as_f64),
            ) {
                let c = b.controller.as_mut().unwrap();
                if let Some(row) = c.store.data["wallpaperSlides"]
                    .as_array_mut()
                    .and_then(|a| a.get_mut(index as usize))
                {
                    row["seconds"] = json!(seconds.clamp(1., 86400.).round());
                    c.mark();
                }
            }
            return;
        }
        if name == "settingsAppsReload" {
            self.load_apps();
            return;
        }
        if name == "settingsApp" {
            if let Some(row) = args.first() {
                self.panel_action(b, "switch_link_mode", vec![json!(0)], &Value::Null);
                self.set(b, "link_title", row["name"].clone());
                self.set(
                    b,
                    "link_target",
                    row["path"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .map(|s| json!(s))
                        .unwrap_or_else(|| row["target"].clone()),
                );
                self.link_glyph = "app".into();
                self.link_icon.clear();
            }
            return;
        }
        let kind = args.first().and_then(Value::as_str).unwrap_or("");
        if kind == "bindHanroro" {
            if let (Some(path), Some(id)) = (
                args.get(1).and_then(|a| a[0].as_str()),
                args.get(2).and_then(Value::as_str),
            ) {
                match b.controller.as_ref().unwrap().ingest(path) {
                    Ok(saved) => {
                        let c = b.controller.as_mut().unwrap();
                        if !c.store.data["hanroroFiles"].is_object() {
                            c.store.data["hanroroFiles"] = json!({});
                        }
                        c.store.data["hanroroFiles"][id] = json!(saved);
                        c.mark();
                        c.action("playHanroro", vec![json!(id)]);
                    }
                    Err(e) => b
                        .controller
                        .as_mut()
                        .unwrap()
                        .effects
                        .push(controller::Effect::Toast(e.to_string())),
                }
            }
            return;
        }
        if name == "settingsColor" {
            let color = args.get(2).and_then(Value::as_str).unwrap_or("");
            if color.len() != 7
                || !color.starts_with('#')
                || !color[1..].bytes().all(|c| c.is_ascii_hexdigit())
            {
                return;
            }
            let c = b.controller.as_mut().unwrap();
            if kind == "widget_color" {
                if let Some(key) = args.get(1).and_then(Value::as_str) {
                    if c.store.data["widgets"].get(key).is_some() {
                        c.store.data["widgets"][key]["color"] = json!(color);
                        c.mark();
                    }
                }
            } else {
                let key = match kind {
                    "global_color" => "widgetColor",
                    "accent_color" => "accentColor",
                    "choose_clock_outline" => "clockOutlineColor",
                    _ => return,
                };
                c.set_option(key, json!(color));
            }
            return;
        }
        let kind = if name == "settingsFiles" {
            self.schema["files"][kind]["command"]
                .as_str()
                .unwrap_or("")
                .to_owned()
        } else {
            kind.to_owned()
        };
        if let Err(error) = self.files(
            b,
            &kind,
            args.get(1)
                .and_then(Value::as_array)
                .map(Vec::as_slice)
                .unwrap_or(&[]),
        ) {
            b.controller
                .as_mut()
                .unwrap()
                .effects
                .push(controller::Effect::Toast(error.to_string()));
        }
    }
    fn argument(spec: &Value, value: &Value) -> Value {
        if spec == "$value" {
            return value.clone();
        }
        if let Some(map) = spec.get("map").and_then(Value::as_array) {
            return map
                .get(value.as_u64().unwrap_or(0) as usize)
                .cloned()
                .unwrap_or(Value::Null);
        }
        if let Some(map) = spec.get("bool").and_then(Value::as_array) {
            return map[usize::from(value.as_bool().unwrap_or(false))].clone();
        }
        if let Some(scale) = spec.get("scale").and_then(Value::as_f64) {
            let n = value.as_f64().unwrap_or(0.) * scale;
            return json!(if spec["round"] == true { n.round() } else { n });
        }
        spec.clone()
    }
    fn inverse(spec: &Value, value: &Value) -> Value {
        if let Some(map) = spec.get("map").and_then(Value::as_array) {
            return json!(map.iter().position(|v| v == value).unwrap_or(0));
        }
        if let Some(map) = spec.get("bool").and_then(Value::as_array) {
            return json!(value == &map[1]);
        }
        if let Some(scale) = spec.get("scale").and_then(Value::as_f64) {
            return json!(value.as_f64().unwrap_or(0.) / scale);
        }
        value.clone()
    }
    pub fn sync(&mut self, b: &QtBridge, force: bool) {
        if !force && self.last_sync.elapsed() < Duration::from_millis(250) {
            return;
        }
        if !force && self.op(b, json!({"op":"isOpen"})) != true {
            return;
        }
        self.last_sync = Instant::now();
        if let Some(items) = self.apps_result.lock().unwrap().take() {
            self.op(b, json!({"op":"appRows","items":items}));
        }
        let c = b.controller.as_ref().unwrap();
        let d = &c.store.data;
        let mut ops = vec![];
        for binding in self.schema["bindings"].as_array().unwrap() {
            let name = binding["sender"].as_str().unwrap_or("");
            let command = binding["command"].as_str().unwrap_or("");
            let args = binding["args"].as_array().unwrap();
            let value = match command {
                "option" => Some(Self::inverse(&args[1], &d[args[0].as_str().unwrap_or("")])),
                "panel:set_auto_install" => Some(d["updatesAutoInstall"].clone()),
                "panel:visibility" => {
                    Some(d["widgets"][args[0].as_str().unwrap_or("")]["visible"].clone())
                }
                "core:scaleWidget" => {
                    Some(d["widgets"][args[0].as_str().unwrap_or("")]["scale"].clone())
                }
                "panel:switch_link_mode" => {
                    Some(json!(args[0].as_i64() == Some(self.link_mode as i64)))
                }
                "panel:glyph" => Some(json!(
                    args[0].as_str() == Some(self.link_glyph.as_str()) && self.link_icon.is_empty()
                )),
                "panel:change_clock_cycle" => {
                    Some(json!(if d["clockHourCycle"] == "24" { 1 } else { 0 }))
                }
                "panel:alarm_option" => Some(Self::inverse(
                    &args[1],
                    &d["focusTimer"][args[0].as_str().unwrap_or("")],
                )),
                "core:setDuration" => Some(d["focusTimer"]["minutes"].clone()),
                _ => None,
            };
            if let Some(value) = value {
                ops.push(json!({"op":"set","name":name,"value":value}));
            }
            if command == "panel:autostart" {
                ops.push(json!({"op":"enabled","name":name,"value":cfg!(windows)}));
                ops.push(json!({"op":"set","name":name,"value":self.op(b,json!({"op":"autostartEnabled"}))}));
            }
        }
        let feature = c.features();
        let music = c.music();
        for (name, value) in [
            ("memo", d["memo"].clone()),
            (
                "focus_status",
                json!(format!(
                    "{}{}",
                    feature["label"].as_str().unwrap_or(""),
                    if feature["running"] == true {
                        "  ·  진행 중"
                    } else {
                        ""
                    }
                )),
            ),
            ("now_title", json!(clean_metadata(music["title"].as_str().unwrap_or("")))),
            ("now_artist", json!(clean_metadata(music["artist"].as_str().unwrap_or("")))),
            (
                "media_status",
                json!(if !c.media.error.is_empty() {
                    c.media.error.clone()
                } else if c.media.source.is_empty() {
                    "음악 앱에서 먼저 재생하세요.".into()
                } else {
                    format!("연결됨 · {}",c.media.source_name)
                }),
            ),
            (
                "toggle_music",
                json!(if music["playing"] == true {
                    "일시정지"
                } else {
                    "재생"
                }),
            ),
            (
                "alarm_file_name",
                json!(if d["focusTimer"]["alarmFile"].as_str().is_some_and(|p|!p.is_empty()){ "선택한 알람 파일" }else{ "" }),
            ),
            (
                "link_count",
                json!(format!("{}개", d["links"].as_array().map_or(0, Vec::len))),
            ),
            ("clock_preview", json!(c.store.clock(chrono::Local::now()))),
        ] {
            ops.push(json!({"op":"set","name":name,"value":value}));
        }
        let custom = d["clockFormat"] == "custom";
        for (name, enabled) in [
            ("clock_template", custom),
            ("clock_seconds", !custom),
            ("clock_padding", !custom),
            ("clock_period_position", !custom),
            ("clock_outline_width", d["clockOutline"] == true),
            ("clock_outline_color", d["clockOutline"] == true),
            ("toggle_music", music["canPlayPause"] == true),
            ("previous_music", music["canPrevious"] == true),
            ("next_music", music["canNext"] == true),
        ] {
            ops.push(json!({"op":"enabled","name":name,"value":enabled}));
        }
        let tasks:Vec<_>=c.store.array("tasks").iter().map(|t|json!({"text":format!("{}{}",if t["done"]==true{"완료 · "}else{""},t["title"].as_str().or(t["text"].as_str()).unwrap_or("할 일"))})).collect();
        let events:Vec<_>=c.store.array("events").iter().map(|e|json!({"text":format!("{}  {}",e["date"].as_str().unwrap_or(""),e["title"].as_str().unwrap_or(""))})).collect();
        let slides:Vec<_>=c.store.array("wallpaperSlides").iter().enumerate().map(|(i,r)|json!({"path":r["path"],"seconds":r["seconds"],"text":format!("사진 {}",i+1),"tooltip":format!("사진 {}",i+1)})).collect();
        let links:Vec<_>=c.store.array("links").iter().map(|r|{let target=r["target"].as_str().unwrap_or("");let glyph=r["glyph"].as_str().filter(|x|!x.is_empty()).unwrap_or("app");let icon=r["icon"].as_str().filter(|x|!x.is_empty()).map(str::to_owned).unwrap_or_else(||c.assets.join("icons/dark").join(format!("{glyph}.svg")).to_string_lossy().into());json!({"text":r["title"],"data":if target.starts_with("http"){"웹사이트"}else if target.starts_with("app:"){"앱"}else if target.starts_with("action:")||target.starts_with("special:"){"기능"}else{"파일 · 폴더"},"icon":icon,"tooltip":target})}).collect();
        for (name, rows) in [
            ("tasks", tasks),
            ("events", events),
            ("wallpaper_list", slides),
            ("link_list", links),
        ] {
            ops.push(json!({"op":"list","name":name,"items":rows}));
        }
        let title = self.text(b, "link_title");
        let target = self.text(b, "link_target");
        ops.push(json!({"op":"visible","name":"undo_remove","value":self.removed.is_some()}));
        ops.push(json!({"op":"set","name":"link_feedback","value":if title.trim().is_empty(){"이름을 입력하세요."}else if target.trim().is_empty(){match self.link_mode {0=>"앱을 먼저 선택하세요.",1=>"웹사이트 주소를 입력하세요.",2=>"파일 또는 폴더를 선택하세요.",_=>"실행할 기능을 선택하세요."}}else if self.link_row<0{"새 바로가기를 추가할 준비가 됐습니다."}else{"선택한 바로가기를 편집 중입니다."}}));
        ops.push(json!({"op":"set","name":"link_save","value":if self.link_row<0{"추가"}else{"저장"}}));
        ops.push(json!({"op":"set","name":"ui_163","value":if self.link_row<0{"새 바로가기"}else{"바로가기 편집"}}));
        let appearance=c.appearance();
        for key in ["clock","player","hanroro","memo","calendar","dock","system","focus"] {
            let enabled=d["widgets"][key]["visible"]==true;
            for prefix in ["widget_spins","color_buttons"] {ops.push(json!({"op":"enabled","name":format!("{prefix}.{key}"),"value":enabled}));}
            let color=appearance[key]["solid"].as_str().unwrap_or("#FFFFFF");
            ops.push(json!({"op":"swatch","name":format!("color_buttons.{key}"),"value":color}));
        }
        for name in ["original_924","original_926","original_928"] {ops.push(json!({"op":"enabled","name":name,"value":self.row(b,"wallpaper_list")<c.store.array("wallpaperSlides").len()}));}
        for name in ["original_434","original_436","original_438"] {ops.push(json!({"op":"enabled","name":name,"value":self.row(b,"link_list")<c.store.array("links").len()}));}

        ops.push(json!({"op":"set","name":"link_preview_title","value":if title.trim().is_empty(){"새 버튼"}else{title.trim()}}));
        ops.push(json!({"op":"set","name":"link_preview_type","value":if target.starts_with("http"){"웹사이트"}else if target.starts_with("app:"){"앱"}else if target.starts_with("action:")||target.starts_with("special:"){"기능"}else if target.is_empty(){""}else{"파일 · 폴더"}}));
        let icon = if self.link_icon.is_empty() {
            c.assets
                .join("icons/dark")
                .join(format!("{}.svg", self.link_glyph))
                .to_string_lossy()
                .into_owned()
        } else {
            self.link_icon.clone()
        };
        ops.push(
            json!({"op":"image","name":"link_preview_icon","path":icon,"width":24,"height":24}),
        );
        ops.push(json!({"op":"enabled","name":"link_save","value":!title.trim().is_empty()&&!target.trim().is_empty()}));
        ops.push(json!({"op":"visible","name":"link_target","value":self.link_mode==1}));
        ops.push(json!({"op":"set","name":"icon_name","value":if self.link_icon.is_empty(){"기본 아이콘"}else{"사용자 이미지"}}));
        let screens = native::runtime_op(&json!({"op":"screens"}));
        let screen_rows: Vec<_> = screens
            .as_array()
            .into_iter()
            .flatten()
            .map(|r| json!({"text":r["name"],"data":r["name"]}))
            .collect();
        ops.push(json!({"op":"combo","name":"screen","items":screen_rows,"selected":d["screen"]}));
        #[cfg(windows)]
        {
            let u = c.updates.state.lock().unwrap().clone();
            for (name, value) in [
                (
                    "update_status",
                    json!(if u.status.is_empty() {
                        "새 버전을 확인할 수 있어요."
                    } else {
                        &u.status
                    }),
                ),
                (
                    "update_notes",
                    json!(u.feed.as_ref().map(|f| f.notes.as_str()).unwrap_or("")),
                ),
                ("update_progress", json!(u.progress)),
            ] {
                ops.push(json!({"op":"set","name":name,"value":value}));
            }
            for (name, value) in [
                ("update_check", !u.busy),
                (
                    "update_apply",
                    u.installer.is_some() || u.feed.is_some() && !u.busy,
                ),
                ("update_auto_check", !c.store.flag("updatesAutoInstall")),
            ] {
                ops.push(json!({"op":"enabled","name":name,"value":value}));
            }
            ops.push(json!({"op":"visible","name":"update_notes","value":u.feed.as_ref().is_some_and(|f|!f.notes.trim().is_empty())}));
            ops.push(json!({"op":"visible","name":"update_progress","value":u.phase=="downloading"||u.phase=="ready"}));
            ops.push(json!({"op":"visible","name":"update_cancel","value":u.phase=="downloading"}));
        }
        let rooms = c.store.array("decorations");
        let rows: Vec<_> = rooms.iter().map(|r|json!({"text":format!("사진{}",if r["locked"]==true{" · 고정"}else{""}),"data":r["id"]})).collect();
        ops.push(json!({"op":"list","name":"room_list","items":rows}));
        let mut sessions = vec![json!({"text":"자동 선택","data":""})];
        for s in &c.media.sessions {
            sessions.push(json!({"text":s.name,"data":s.source}));
        }
        let preferred = c.store.string("mediaSource");
        if !preferred.is_empty() && !c.media.sessions.iter().any(|s| s.source == preferred) {
            sessions.push(json!({"text":format!("{} · 연결 대기",crate::protocol::provider(&preferred)),"data":preferred}));
        }
        ops.push(json!({"op":"combo","name":"media_source","items":sessions,"selected":preferred}));
        let mut looks = vec![
            json!({"text":"코트","data":"coat"}),
        ];
        if !c.store.array("petPhotos").is_empty() { looks.push(json!({"text":"자동 전환","data":"auto"})); }
        for (i, _) in c.store.array("petPhotos").iter().enumerate() {
            looks.push(json!({"text":format!("내 사진 {}",i+1),"data":format!("custom:{i}")}));
        }
        ops.push(json!({"op":"visible","name":"pet_look","value":looks.len()>1}));
        ops.push(json!({"op":"visible","name":"pet_remove","value":c.store.string("petPhoto").starts_with("custom:")}));
        ops.push(json!({"op":"combo","name":"pet_look","items":looks,"selected":d["petPhoto"]}));
        let image_mode=d["backgroundMode"]!="video";
        for (name,value) in [("original_882",image_mode),("original_887",!image_mode),("photo_options",image_mode),("wallpaper_preview",image_mode)] {ops.push(json!({"op":"visible","name":name,"value":value}));}
        let look = c.store.string("petPhoto");
        let pet_path = look
            .strip_prefix("custom:")
            .and_then(|s| s.parse::<usize>().ok())
            .and_then(|i| {
                c.store
                    .array("petPhotos")
                    .get(i)
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            })
            .unwrap_or_else(|| {
                c.assets
                    .join("pet")
                    .join("standing.png")
                    .to_string_lossy()
                    .into_owned()
            });
        ops.push(
            json!({"op":"image","name":"pet_preview","path":pet_path,"width":130,"height":150}),
        );
        ops.push(json!({"op":"enabled","name":"pet_remove","value":c.store.string("petPhoto").starts_with("custom:")}));
        ops.push(json!({"op":"image","name":"wallpaper_preview","path":c.active_wallpaper()}));
        ops.push(
            json!({"op":"image","name":"now_cover","path":music["cover"],"width":140,"height":140}),
        );
        ops.push(json!({"op":"visible","name":"now_cover","value":music["cover"].as_str().is_some_and(|s|!s.is_empty())}));
        ops.push(json!({"op":"font","family":match c.store.string("fontPreset").as_str(){"soft"=>"Jua","clean"=>if cfg!(windows){"Malgun Gothic"}else{"sans-serif"},_=>"NanumSquareRound"}}));
        ops.push(json!({"op":"visible","name":"now_title","value":!clean_metadata(music["title"].as_str().unwrap_or("")).is_empty()}));
        ops.push(json!({"op":"visible","name":"now_artist","value":!clean_metadata(music["artist"].as_str().unwrap_or("")).is_empty()}));
        let dark = d["theme"] == "night";
        let css = format!(
            "{}{}",
            include_str!("../../ui/style.qss"),
            if dark {
                include_str!("../../ui/dark_overrides.qss")
            } else {
                ""
            }
        )
        .replace("@ASSETS@", &c.assets.to_string_lossy().replace('\\', "/"));
        ops.push(json!({"op":"style","dark":dark,"value":css}));
        let specs:Vec<_>=crate::model::widget_specs().iter().map(|(key,title,_,size)|json!({"key":key,"title":title,"width":size[0],"height":size[1]})).collect();
        ops.push(json!({"op":"desktopPreview","name":"desktop_preview","value":{"widgets":d["widgets"],"appearance":appearance,"specs":specs,"background":c.active_wallpaper(),"fit":d["wallpaperFit"],"dim":d["dim"],"opacity":d["widgetOpacity"],"clock":c.store.clock(chrono::Local::now())}}));
        ops.push(json!({"op":"mediaIcons","playing":music["playing"],"source":c.media.source_name,"dark":dark}));
        retain_changed_ops(&mut self.applied_ops,&mut ops);
        if !ops.is_empty(){self.op(b, json!({"op":"batch","items":ops}));}
    }
    pub fn event(&mut self, b: &mut QtBridge, args: Vec<Value>) -> Value {
        let sender = args.first().and_then(Value::as_str).unwrap_or("");
        let signal = args.get(1).and_then(Value::as_str).unwrap_or("");
        let value = args.get(2).cloned().unwrap_or(Value::Null);
        let extra = args.get(3).cloned().unwrap_or_else(|| json!({}));
        let bindings: Vec<_> = self.schema["bindings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["sender"] == sender && r["signal"] == signal)
            .cloned()
            .collect();
        for binding in bindings {
            let command = binding["command"].as_str().unwrap_or("");
            let arguments: Vec<Value> = binding["args"]
                .as_array()
                .unwrap()
                .iter()
                .map(|s| Self::argument(s, &value))
                .collect();
            if command == "option" {
                self.core(b, "setOption", arguments);
            } else if let Some(name) = command.strip_prefix("core:") {
                self.core(b, name, arguments);
            } else if let Some(name) = command.strip_prefix("panel:") {
                self.panel_action(b, name, arguments, &extra);
            }
        }
        Value::Null
    }
    fn panel_action(&mut self, b: &mut QtBridge, name: &str, args: Vec<Value>, extra: &Value) {
        let s = |i: usize| {
            args.get(i)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string()
        };
        let value = args.first().cloned().unwrap_or(Value::Null);
        match name {
            "nav" => {
                let routes = [0, 1, 2, 3, 4, 8, 9];
                if let Some(i) = value.as_u64().and_then(|i| routes.get(i as usize)) {
                    self.op(b, json!({"op":"section","value":i}));
                }
            }
            "open_page" => {
                self.op(b, json!({"op":"section","value":value}));
            }
            "visibility" => {
                let c = b.controller.as_mut().unwrap();
                c.store.data["widgets"][s(0)]["visible"] = args[1].clone();
                c.mark();
            }
            "reset_layout" => {
                self.core(b, "resetLayout", vec![]);
            }
            "change_clock_cycle" => {
                let active = value.as_i64().unwrap_or(0) != 0;
                self.core(
                    b,
                    "setOption",
                    vec![
                        json!("clockHourCycle"),
                        json!(if active { "24" } else { "12" }),
                    ],
                );
                if active {
                    self.core(b, "setOption", vec![json!("clockPeriod"), json!("none")]);
                }
            }
            "select_music_source" => {
                self.core(b, "selectMediaSource", vec![extra["data"].clone()]);
            }
            "change_look" => {
                self.core(
                    b,
                    "setOption",
                    vec![json!("petPhoto"), extra["data"].clone()],
                );
            }
            "change_screen" => {
                self.core(b, "setOption", vec![json!("screen"), extra["data"].clone()]);
            }
            "apply_desktop" => {
                self.core(b, "desktopMode", vec![]);
                self.op(b, json!({"op":"close"}));
            }
            "close" => {
                self.op(b, json!({"op":"close"}));
            }
            "edit_room" => {
                if !b.controller.as_ref().unwrap().edit {
                    self.core(b, "toggleEdit", vec![]);
                }
                self.op(b, json!({"op":"close"}));
            }
            "alarm_option" => {
                let c = b.controller.as_mut().unwrap();
                c.store.data["focusTimer"][s(0)] = args[1].clone();
                c.mark();
            }
            "add_task" => {
                let title = self.text(b, "task_title_input");
                let detail = self.text(b, "task_detail_input");
                self.core(b, "addTask", vec![json!(title), json!(detail)]);
                self.set(b, "task_title_input", json!(""));
            }
            "load_task_detail" => {
                let row = value.as_i64().unwrap_or(-1);
                let detail = if row >= 0 {
                    b.controller.as_ref().unwrap().store.data["tasks"][row as usize]["detail"]
                        .as_str()
                        .unwrap_or("")
                        .to_string()
                } else {
                    String::new()
                };
                self.set(b, "task_detail_input", json!(detail));
                self.core(b, "selectTask", vec![value]);
            }
            "save_task_detail" => {
                let row = self.row(b, "tasks");
                let c = b.controller.as_mut().unwrap();
                if let Some(task) = c.store.data["tasks"]
                    .as_array_mut()
                    .and_then(|r| r.get_mut(row))
                {
                    task["detail"] = value;
                    c.mark();
                }
            }
            "delete_task" => {
                let row = self.row(b, "tasks");
                self.core(b, "selectTask", vec![json!(row)]);
                self.core(b, "deleteSelectedTask", vec![]);
                self.set(b, "task_detail_input", json!(""));
            }
            "add_event" => {
                let title = self.text(b, "event_title");
                if !title.trim().is_empty() {
                    let date =
                        self.op(b, json!({"op":"get","name":"event_date","property":"date"}));
                    let c = b.controller.as_mut().unwrap();
                    c.store.data["events"].as_array_mut().unwrap().push(json!({"title":title.trim(),"date":date,"attachment":self.event_attachment}));
                    self.event_attachment.clear();
                    c.mark();
                    self.set(b, "event_title", json!(""));
                }
            }
            "delete_event" => {
                let row = self.row(b, "events");
                let c = b.controller.as_mut().unwrap();
                let rows = c.store.data["events"].as_array_mut().unwrap();
                if row < rows.len() {
                    rows.remove(row);
                    c.mark();
                }
            }
            "open_event_attachment" => {
                let row = self.row(b, "events");
                if let Some(p) =
                    b.controller.as_ref().unwrap().store.data["events"][row]["attachment"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned)
                {
                    b.controller
                        .as_mut()
                        .unwrap()
                        .effects
                        .push(controller::Effect::Launch(p));
                }
            }
            "move_wallpaper" => {
                let row = self.row(b, "wallpaper_list");
                let c = b.controller.as_mut().unwrap();
                let rows = c.store.data["wallpaperSlides"].as_array_mut().unwrap();
                let to = row as i64 + value.as_i64().unwrap_or(0);
                if row < rows.len() && to >= 0 && (to as usize) < rows.len() {
                    rows.swap(row, to as usize);
                    c.mark();
                    self.set(b, "wallpaper_list", json!(to));
                }
            }
            "remove_wallpaper" => {
                let row = self.row(b, "wallpaper_list");
                let c = b.controller.as_mut().unwrap();
                let rows = c.store.data["wallpaperSlides"].as_array_mut().unwrap();
                if row < rows.len() {
                    self.removed=Some(("wallpaperSlides".into(),row,rows.remove(row)));
                    c.mark();
                }
            }
            "filter_links" => {
                self.op(b, json!({"op":"filter","name":"link_list","value":value}));
            }
            "glyph" => {
                self.link_glyph = s(0);
                self.link_icon.clear();
            }
            "new_link" => {
                self.link_row = -1;
                self.set(b,"link_list",json!(-1));
                self.link_mode = 0;
                self.op(b, json!({"op":"set","name":"target_stack","value":0}));
                self.link_glyph = "home".into();
                self.link_icon.clear();
                self.set(b, "link_title", json!(""));
                self.set(b, "link_target", json!(""));
                self.set(b, "link_save", json!("추가"));
            }
            "select_link" => {
                let row = value.as_i64().unwrap_or(-1);
                self.link_row = row as i32;
                if row >= 0 {
                    let link =
                        b.controller.as_ref().unwrap().store.data["links"][row as usize].clone();
                    self.link_glyph = link["glyph"].as_str().unwrap_or("app").into();
                    self.link_icon = link["icon"].as_str().unwrap_or("").into();
                    self.set(b, "link_title", link["title"].clone());
                    self.set(b, "link_target", link["target"].clone());
                    self.set(b, "link_save", json!("저장"));
                    let target = link["target"].as_str().unwrap_or("");
                    let mode = if target.starts_with("http") {
                        1
                    } else if target.starts_with("action:") || target.starts_with("special:") {
                        3
                    } else if target.starts_with("app:")
                        || target.ends_with(".exe")
                        || target.ends_with(".lnk")
                    {
                        0
                    } else {
                        2
                    };
                    self.link_mode = mode;
                    self.op(b, json!({"op":"set","name":"target_stack","value":mode}));
                }
            }
            "submit_link" => {
                let title = self.text(b, "link_title");
                let target = self.text(b, "link_target");
                if !title.trim().is_empty() && !target.trim().is_empty() {
                    let c = b.controller.as_mut().unwrap();
                    let rows = c.store.data["links"].as_array_mut().unwrap();
                    let link = json!({"title":title.trim(),"target":target.trim(),"glyph":self.link_glyph,"icon":self.link_icon});
                    if self.link_row >= 0 && (self.link_row as usize) < rows.len() {
                        rows[self.link_row as usize] = link;
                    } else if rows.len() < 64 {
                        rows.push(link);
                        self.link_row = rows.len() as i32 - 1;
                    }
                    c.mark();
                    self.set(b, "link_feedback", json!("저장했습니다."));
                }
            }
            "delete_link" => {
                let row = self.row(b, "link_list");
                let c = b.controller.as_mut().unwrap();
                let rows = c.store.data["links"].as_array_mut().unwrap();
                if row < rows.len() {
                    self.removed=Some(("links".into(),row,rows.remove(row)));
                    c.mark();
                }
                self.panel_action(b, "new_link", vec![], extra);
            }
            "reorder_link" => {
                let row = self.row(b, "link_list");
                let c = b.controller.as_mut().unwrap();
                let rows = c.store.data["links"].as_array_mut().unwrap();
                let to = row as i64 + value.as_i64().unwrap_or(0);
                if row < rows.len() && to >= 0 && (to as usize) < rows.len() {
                    rows.swap(row, to as usize);
                    self.link_row = to as i32;
                    c.mark();
                    self.set(b, "link_list", json!(to));
                }
            }
            "switch_link_mode" => {
                let mode = value.as_i64().unwrap_or(0) as i32;
                if mode != self.link_mode {
                    self.set(b, "link_target", json!(""));
                    self.set(b, "action_combo", json!(0));
                }
                self.link_mode = mode;
                self.op(b, json!({"op":"set","name":"target_stack","value":value}));
            }
            "set_action" => {
                if let Some(target) = extra["data"].as_str().filter(|s| !s.is_empty()) {
                    self.set(b, "link_target", json!(target));
                    self.set(b, "link_title", extra["text"].clone());
                    if target == "action:recyclebin" {
                        self.link_glyph = "trash".into();
                    }
                }
            }
            "room_adjust" | "room_action" | "room_lock_changed" | "room_animation_changed" => {
                let row = self.row(b, "room_list");
                if let Some(id) =
                    b.controller.as_ref().unwrap().store.data["decorations"][row]["id"]
                        .as_str()
                        .map(str::to_string)
                {
                    match name {
                        "room_adjust" => {
                            self.core(
                                b,
                                "adjustDecoration",
                                vec![json!(id), args[0].clone(), args[1].clone()],
                            );
                        }
                        "room_action" => {
                            self.core(b, "actionDecoration", vec![json!(id), value]);
                        }
                        _ => {
                            self.core(
                                b,
                                "actionDecoration",
                                vec![
                                    json!(id),
                                    json!(if name == "room_lock_changed" {
                                        "lock"
                                    } else {
                                        "animate"
                                    }),
                                ],
                            );
                        }
                    }
                }
            }
            "select_room_item" => {
                let row = value.as_i64().unwrap_or(-1);
                let item = if row >= 0 {
                    b.controller.as_ref().unwrap().store.data["decorations"][row as usize].clone()
                } else {
                    Value::Null
                };
                for (field, name) in [
                    ("scale", "room_scale"),
                    ("rotation", "room_rotation"),
                    ("locked", "room_lock"),
                    ("animate", "room_animation"),
                ] {
                    self.set(b, name, item[field].clone());
                }
                self.op(
                    b,
                    json!({"op":"enabled","name":"room_controls","value":!item.is_null()}),
                );
            }
            "remove_look" => {
                let c = b.controller.as_mut().unwrap();
                let key = c.store.string("petPhoto");
                if let Some(i) = key
                    .strip_prefix("custom:")
                    .and_then(|n| n.parse::<usize>().ok())
                {
                    let rows = c.store.data["petPhotos"].as_array_mut().unwrap();
                    if i < rows.len() {
                        rows.remove(i);
                        c.store.data["petPhoto"] = json!("coat");
                        c.mark();
                    }
                }
            }
            "reset_colors" => {
                let c = b.controller.as_mut().unwrap();
                c.store.data["widgetColor"] = json!("");
                c.store.data["accentColor"] = json!("#edb8b4");
                for row in c.store.data["widgets"]
                    .as_object_mut()
                    .unwrap()
                    .values_mut()
                {
                    row["color"] = json!("");
                }
                c.mark();
            }
            "settings_folder" => {
                let p = b
                    .controller
                    .as_ref()
                    .unwrap()
                    .store
                    .directory
                    .to_string_lossy()
                    .into_owned();
                b.controller
                    .as_mut()
                    .unwrap()
                    .effects
                    .push(controller::Effect::Launch(p));
            }
            "browse_link" | "browse_folder" | "browse_icon" | "export_scene" | "import_scene" => {
                let filter = match name {
                    "browse_icon" => "아이콘 (*.png *.jpg *.jpeg *.webp *.svg *.ico)",
                    "export_scene" | "import_scene" => "한로로 테마 (*.hanroom)",
                    _ => "모든 파일 (*)",
                };
                self.op(b,json!({"op":"picker","kind":name,"folder":name=="browse_folder","save":name=="export_scene","filter":filter}));
            }
            "global_color" | "accent_color" | "choose_clock_outline" | "widget_color" => {
                let d = &b.controller.as_ref().unwrap().store.data;
                let key = s(0);
                let color = match name {
                    "global_color" => d["widgetColor"].as_str(),
                    "accent_color" => d["accentColor"].as_str(),
                    "choose_clock_outline" => d["clockOutlineColor"].as_str(),
                    _ => d["widgets"][&key]["color"].as_str(),
                }
                .filter(|s| !s.is_empty())
                .unwrap_or("#f2f7fb");
                self.op(b,json!({"op":"palette","kind":name,"context":key,"color":color,"title":"색상 선택"}));
            }
            "autostart" => {
                #[cfg(windows)]
                if let Err(e) =
                    crate::platform::desktop::autostart(value.as_bool().unwrap_or(false))
                {
                    b.controller
                        .as_mut()
                        .unwrap()
                        .effects
                        .push(controller::Effect::Toast(e.to_string()));
                }
            }
            "pick_app" => {
                self.op(b, json!({"op":"appPicker"}));
                self.load_apps();
            }
            "apply_update" => {
                self.core(b, "updatesApply", vec![]);
            }
            "reset_pet" => {
                b.runtime
                    .pet
                    .event(b.controller.as_mut().unwrap(), "resetPet", &[]);
            }
            "set_auto_install" => {
                self.core(b, "setOption", vec![json!("updatesAutoInstall"), value]);
            }
            "refresh_clock_preview"
            | "refresh_theme"
            | "refresh_pet"
            | "refresh_tasks"
            | "refresh_events"
            | "refresh_room"
            | "refresh_music"
            | "refresh_update"
            | "refresh_focus"
            | "imported_background"
            | "refresh_wallpaper_preview"
            | "update_link_preview" => {}
            _ => {
                ::log::debug!("Original settings action pending: {name}");
            }
        }
    }
}
pub fn show(b: &mut QtBridge, index: i32) {
    let Some(mut pane) = b.panel.take() else {
        return;
    };
    native::settings_op(
        b.get_cpp_object(),
        &json!({"op":"open","directory":b.controller.as_ref().unwrap().assets.parent().unwrap(),"section":index}),
    );
    pane.sync(b, true);
    b.panel = Some(pane);
}
pub fn event(b: &mut QtBridge, args: Vec<Value>) -> Value {
    let Some(mut pane) = b.panel.take() else {
        return Value::Null;
    };
    let v = pane.event(b, args);
    pane.sync(b, true);
    b.panel = Some(pane);
    v
}
pub fn sync(b: &mut QtBridge) {
    let Some(mut pane) = b.panel.take() else {
        return;
    };
    pane.sync(b, false);
    b.panel = Some(pane);
}

pub fn reply(b: &mut QtBridge, name: &str, args: Vec<Value>) -> Value {
    let Some(mut pane) = b.panel.take() else {
        return Value::Null;
    };
    pane.reply(b, name, args);
    pane.sync(b, true);
    b.panel = Some(pane);
    Value::Null
}

fn reordered(rows: &[Value], order: &[Value]) -> Option<Vec<Value>> {
    if rows.len()!=order.len(){return None;}
    let mut seen=vec![false;rows.len()];let mut output=Vec::with_capacity(rows.len());
    for value in order {let i=value.as_u64()? as usize;if i>=rows.len()||seen[i]{return None;}seen[i]=true;output.push(rows[i].clone());}Some(output)
}
fn clean_metadata(value:&str)->String {
    value.split(" — ").filter(|part| !matches!(part.trim().to_ascii_lowercase().as_str(),"n/a"|"unknown"|"null"|"none"|"")).collect::<Vec<_>>().join(" — ")
}
#[cfg(test)]mod ux_tests {
 use super::*;
 #[test]fn reorder_requires_a_complete_permutation(){let rows=vec![json!("a"),json!("b"),json!("c")];assert_eq!(reordered(&rows,&[json!(2),json!(0),json!(1)]),Some(vec![json!("c"),json!("a"),json!("b")]));for bad in [vec![json!(0)],vec![json!(0),json!(0),json!(1)],vec![json!(0),json!(1),json!(3)]]{assert!(reordered(&rows,&bad).is_none());}}
 #[test]fn missing_metadata_is_hidden(){assert_eq!(clean_metadata("솔루션스 — N/A"),"솔루션스");assert_eq!(clean_metadata("N/A"),"");assert_eq!(clean_metadata("HANRORO — Home"),"HANRORO — Home");}
}

fn retain_changed_ops(cache:&mut std::collections::HashMap<String,Value>,ops:&mut Vec<Value>){ops.retain(|op|{let key=format!("{}:{}:{}",op["op"].as_str().unwrap_or(""),op["name"].as_str().unwrap_or(""),op["property"].as_str().unwrap_or(""));if cache.get(&key)==Some(op){false}else{cache.insert(key,op.clone());true}});}
#[cfg(test)]mod incremental_tests {use super::*;#[test]fn unchanged_settings_do_not_reenter_qt(){let mut cache=Default::default();let mut first=vec![json!({"op":"style","dark":false,"value":"css"}),json!({"op":"set","name":"clock","value":"12:00"})];retain_changed_ops(&mut cache,&mut first);assert_eq!(first.len(),2);let mut unchanged=first.clone();retain_changed_ops(&mut cache,&mut unchanged);assert!(unchanged.is_empty());let mut changed=vec![first[0].clone(),json!({"op":"set","name":"clock","value":"12:01"})];retain_changed_ops(&mut cache,&mut changed);assert_eq!(changed.len(),1);assert_eq!(changed[0]["value"],"12:01");}}
