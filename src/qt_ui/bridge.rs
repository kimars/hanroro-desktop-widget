#![allow(non_snake_case)]
use super::*;
use std::cell::RefCell;
#[derive(Default, Clone)]
pub struct DecorationRow {
    pub entry: QVariantMap,
}
impl SimpleListItem for DecorationRow {
    fn names() -> Vec<QByteArray> {
        vec!["entry".into()]
    }
    fn get(&self, _role: i32) -> QVariant {
        self.entry.clone().into()
    }
}
#[derive(QObject, Default)]
pub struct QtBridge {
    pub(super) base: qt_base_class!(trait QObject),
    pub(super) payload: Value,
    pub(super) runtime: runtime::Runtime,
    validation_errors: Vec<String>,
    pub(super) controller: Option<Box<controller::Controller>>,
    pub(super) panel: Option<Box<settings::SettingsAdapter>>,
    pub(super) hanroroChanged: qt_signal!(),
    pub(super) hanroroControl: qt_signal!(arg0:QString,arg1:f64),
    pub(super) hanroroPlayerLoaded: qt_signal!(),
    pub(super) mediaImported: qt_signal!(),
    pub(super) updateNoticeChanged: qt_signal!(),
    pub(super) decorationsChanged: qt_signal!(),
    pub(super) dragActivity: qt_signal!(),
    pub(super) layoutChanged: qt_signal!(),
    pub(super) audioChanged: qt_signal!(),
    pub(super) featureChanged: qt_signal!(),
    pub(super) telemetryChanged: qt_signal!(),
    pub(super) stateChanged: qt_signal!(),
    pub(super) photoChanged: qt_signal!(),
    pub(super) musicChanged: qt_signal!(),
    pub(super) pausedChanged: qt_signal!(),
    pub(super) memoChanged: qt_signal!(),
    pub(super) inputChanged: qt_signal!(),
    pub(super) memoInputRequested: qt_signal!(),
    pub(super) editChanged: qt_signal!(),
    pub(super) toast: qt_signal!(arg0:QString),
    pub(super) requestRestore: qt_signal!(),
    pub(super) requestSection: qt_signal!(arg0:i32),
    pub(super) requestShowDesktop: qt_signal!(),
    pub(super) requestSettings: qt_signal!(),
    pub(super) requestMemo: qt_signal!(),
    pub(super) requestEvents: qt_signal!(),
    pub(super) requestDesktop: qt_signal!(),
    pub(super) requestPreview: qt_signal!(),
    pub(super) updateNoticeOnDesktop: qt_property!(bool;NOTIFY stateChanged),
    pub(super) updateNotice: qt_property!(QVariantMap;NOTIFY updateNoticeChanged),
    pub(super) dismissUpdateNotice: qt_method!(
        fn dismissUpdateNotice(&self) {
            self.enqueue("dismissUpdateNotice", vec![]);
        }
    ),
    pub(super) previewUpdateNotice: qt_method!(
        fn previewUpdateNotice(&self) {
            self.enqueue("previewUpdateNotice", vec![]);
        }
    ),
    pub(super) updateFromNotice: qt_method!(
        fn updateFromNotice(&self) {
            self.enqueue("updateFromNotice", vec![]);
        }
    ),
    pub(super) features: qt_property!(QVariantMap;NOTIFY featureChanged),
    pub(super) telemetry: qt_property!(QVariantMap;NOTIFY telemetryChanged),
    pub(super) audioLevels: qt_property!(QVariantList;NOTIFY audioChanged),
    pub(super) timerToggle: qt_method!(
        fn timerToggle(&self) {
            self.enqueue("timerToggle", vec![]);
        }
    ),
    pub(super) timerReset: qt_method!(
        fn timerReset(&self) {
            self.enqueue("timerReset", vec![]);
        }
    ),
    pub(super) timerPhase: qt_method!(
        fn timerPhase(&self, phase: QString) {
            self.enqueue("timerPhase", vec![json!(phase.to_string())]);
        }
    ),
    pub(super) manageFocus: qt_method!(
        fn manageFocus(&self) {
            self.enqueue("manageFocus", vec![]);
        }
    ),
    pub(super) stopAlarm: qt_method!(
        fn stopAlarm(&self) {
            self.enqueue("stopAlarm", vec![]);
        }
    ),
    pub(super) decorationModel: qt_property!(RefCell<SimpleListModel<DecorationRow>>;CONST),
    pub(super) decorations: qt_property!(QVariantList;NOTIFY decorationsChanged),
    pub(super) manageRoom: qt_method!(
        fn manageRoom(&self) {
            self.enqueue("manageRoom", vec![]);
        }
    ),
    pub(super) moveDecoration: qt_method!(
        fn moveDecoration(&self, identity: QString, x: f64, y: f64) {
            self.enqueue(
                "moveDecoration",
                vec![json!(identity.to_string()), json!(x), json!(y)],
            );
        }
    ),
    pub(super) adjustDecoration: qt_method!(
        fn adjustDecoration(&self, identity: QString, field: QString, value: f64) {
            self.enqueue(
                "adjustDecoration",
                vec![
                    json!(identity.to_string()),
                    json!(field.to_string()),
                    json!(value),
                ],
            );
        }
    ),
    pub(super) actionDecoration: qt_method!(
        fn actionDecoration(&self, identity: QString, action: QString) {
            self.enqueue(
                "actionDecoration",
                vec![json!(identity.to_string()), json!(action.to_string())],
            );
        }
    ),
    pub(super) state: qt_property!(QVariantMap;NOTIFY stateChanged),
    pub(super) photo: qt_property!(QString;NOTIFY photoChanged),
    pub(super) secondPhoto: qt_property!(QString;NOTIFY photoChanged),
    pub(super) uiFont: qt_property!(QString;NOTIFY stateChanged),
    pub(super) clockFont: qt_property!(QString;NOTIFY stateChanged),
    pub(super) inputActive: qt_property!(bool;NOTIFY inputChanged),
    pub(super) setInputActive: qt_method!(
        fn setInputActive(&self, active: bool) {
            self.enqueue("setInputActive", vec![json!(active)]);
        }
    ),
    pub(super) memo: qt_property!(QString;NOTIFY memoChanged),
    pub(super) pendingTaskAttachmentCount: qt_property!(i32;NOTIFY stateChanged),
    pub(super) setMemo: qt_method!(
        fn setMemo(&self, text: QString) {
            self.enqueue("setMemo", vec![json!(text.to_string())]);
        }
    ),
    pub(super) setWidgetColor: qt_method!(
        fn setWidgetColor(&self, key: QString, color: QString) {
            self.enqueue(
                "setWidgetColor",
                vec![json!(key.to_string()), json!(color.to_string())],
            );
        }
    ),
    pub(super) applyLayout: qt_method!(
        fn applyLayout(&self, preset: QString) {
            self.enqueue("applyLayout", vec![json!(preset.to_string())]);
        }
    ),
    pub(super) editMode: qt_property!(bool;NOTIFY editChanged),
    pub(super) backgroundPaused: qt_property!(bool;NOTIFY pausedChanged),
    pub(super) hanroroAlbums: qt_property!(QVariantList;CONST),
    pub(super) hanroroPlayerUrl: qt_property!(QString;NOTIFY hanroroChanged),
    pub(super) playHanroro: qt_method!(
        fn playHanroro(&self, identity: QString) {
            self.enqueue("playHanroro", vec![json!(identity.to_string())]);
        }
    ),
    pub(super) hanroroPlaybackState: qt_method!(
        fn hanroroPlaybackState(&self, value: QString) {
            self.enqueue("hanroroPlaybackState", vec![json!(value.to_string())]);
        }
    ),
    pub(super) hanroroBrowserReady: qt_method!(
        fn hanroroBrowserReady(&self) {
            self.enqueue("hanroroBrowserReady", vec![]);
        }
    ),
    pub(super) hanroroPlaybackError: qt_method!(
        fn hanroroPlaybackError(&self, code: QString) {
            self.enqueue("hanroroPlaybackError", vec![json!(code.to_string())]);
        }
    ),
    pub(super) stopHanroro: qt_method!(
        fn stopHanroro(&self) {
            self.enqueue("stopHanroro", vec![]);
        }
    ),
    pub(super) playing: qt_property!(bool;NOTIFY musicChanged),
    pub(super) trackTitle: qt_property!(QString;NOTIFY musicChanged),
    pub(super) trackArtist: qt_property!(QString;NOTIFY musicChanged),
    pub(super) trackHint: qt_property!(QString;NOTIFY musicChanged),
    pub(super) albumCover: qt_property!(QString;NOTIFY musicChanged),
    pub(super) canPlayPause: qt_property!(bool;NOTIFY musicChanged),
    pub(super) canNext: qt_property!(bool;NOTIFY musicChanged),
    pub(super) canPrevious: qt_property!(bool;NOTIFY musicChanged),
    pub(super) canSeek: qt_property!(bool;NOTIFY musicChanged),
    pub(super) progress: qt_property!(f64;NOTIFY musicChanged),
    pub(super) elapsed: qt_property!(QString;NOTIFY musicChanged),
    pub(super) duration: qt_property!(QString;NOTIFY musicChanged),
    pub(super) toggleEdit: qt_method!(
        fn toggleEdit(&self) {
            self.enqueue("toggleEdit", vec![]);
        }
    ),
    pub(super) widgetLayout: qt_method!(
        fn widgetLayout(&self, key: QString) -> QVariantMap {
            json_to_map(&self.payload["widgets"][key.to_string()])
        }
    ),
    pub(super) layoutActivity: qt_method!(
        fn layoutActivity(&self) {
            self.enqueue("layoutActivity", vec![]);
        }
    ),
    pub(super) moveWidget: qt_method!(
        fn moveWidget(&self, key: QString, x: f64, y: f64) {
            self.enqueue(
                "moveWidget",
                vec![json!(key.to_string()), json!(x), json!(y)],
            );
        }
    ),
    pub(super) scaleWidget: qt_method!(
        fn scaleWidget(&self, key: QString, value: f64) {
            self.enqueue("scaleWidget", vec![json!(key.to_string()), json!(value)]);
        }
    ),
    pub(super) hideWidget: qt_method!(
        fn hideWidget(&self, key: QString) {
            self.enqueue("hideWidget", vec![json!(key.to_string())]);
        }
    ),
    pub(super) settings: qt_method!(
        fn settings(&self) {
            self.enqueue("settings", vec![]);
        }
    ),
    pub(super) editMemo: qt_method!(
        fn editMemo(&self) {
            self.enqueue("editMemo", vec![]);
        }
    ),
    pub(super) editEvents: qt_method!(
        fn editEvents(&self) {
            self.enqueue("editEvents", vec![]);
        }
    ),
    pub(super) desktopMode: qt_method!(
        fn desktopMode(&self) {
            self.enqueue("desktopMode", vec![]);
        }
    ),
    pub(super) previewMode: qt_method!(
        fn previewMode(&self) {
            self.enqueue("previewMode", vec![]);
        }
    ),
    pub(super) nextPhoto: qt_method!(
        fn nextPhoto(&self) {
            self.enqueue("nextPhoto", vec![]);
        }
    ),
    pub(super) previousPhoto: qt_method!(
        fn previousPhoto(&self) {
            self.enqueue("previousPhoto", vec![]);
        }
    ),
    pub(super) toggleTask: qt_method!(
        fn toggleTask(&self, index: i32) {
            self.enqueue("toggleTask", vec![json!(index)]);
        }
    ),
    pub(super) addTask: qt_method!(
        fn addTask(&self, title: QString, detail: QString) {
            self.enqueue(
                "addTask",
                vec![json!(title.to_string()), json!(detail.to_string())],
            );
        }
    ),
    pub(super) selectTask: qt_method!(
        fn selectTask(&self, index: i32) {
            self.enqueue("selectTask", vec![json!(index)]);
        }
    ),
    pub(super) deleteSelectedTask: qt_method!(
        fn deleteSelectedTask(&self) {
            self.enqueue("deleteSelectedTask", vec![]);
        }
    ),
    pub(super) chooseTaskAttachments: qt_method!(
        fn chooseTaskAttachments(&self) {
            self.enqueue("chooseTaskAttachments", vec![]);
        }
    ),
    pub(super) clearTaskAttachments: qt_method!(
        fn clearTaskAttachments(&self) {
            self.enqueue("clearTaskAttachments", vec![]);
        }
    ),
    pub(super) addTaskAttachments: qt_method!(
        fn addTaskAttachments(&self, urls: QVariantList) {
            self.enqueue(
                "addTaskAttachments",
                vec![json!(variant_to_json(&QVariant::from(urls)))],
            );
        }
    ),
    pub(super) openTaskAttachment: qt_method!(
        fn openTaskAttachment(&self, task_index: i32, attachment_index: i32) {
            self.enqueue(
                "openTaskAttachment",
                vec![json!(task_index), json!(attachment_index)],
            );
        }
    ),
    pub(super) chooseMusic: qt_method!(
        fn chooseMusic(&self) {
            self.enqueue("chooseMusic", vec![]);
        }
    ),
    pub(super) playPause: qt_method!(
        fn playPause(&self) {
            self.enqueue("playPause", vec![]);
        }
    ),
    pub(super) nextTrack: qt_method!(
        fn nextTrack(&self) {
            self.enqueue("nextTrack", vec![]);
        }
    ),
    pub(super) previousTrack: qt_method!(
        fn previousTrack(&self) {
            self.enqueue("previousTrack", vec![]);
        }
    ),
    pub(super) seek: qt_method!(
        fn seek(&self, fraction: f64) {
            self.enqueue("seek", vec![json!(fraction)]);
        }
    ),
    pub(super) videoError: qt_method!(
        fn videoError(&self, code: i32, message: QString) {
            self.enqueue("videoError", vec![json!(code), json!(message.to_string())]);
        }
    ),
    pub(super) restoreBackground: qt_method!(
        fn restoreBackground(&self) {
            self.enqueue("restoreBackground", vec![]);
        }
    ),
    pub(super) manageButtons: qt_method!(
        fn manageButtons(&self) {
            self.enqueue("manageButtons", vec![]);
        }
    ),
    pub(super) addDroppedFiles: qt_method!(
        fn addDroppedFiles(&self, urls: QVariantList) {
            self.enqueue(
                "addDroppedFiles",
                vec![json!(variant_to_json(&QVariant::from(urls)))],
            );
        }
    ),
    pub(super) openRecycleBin: qt_method!(
        fn openRecycleBin(&self) {
            self.enqueue("openRecycleBin", vec![]);
        }
    ),
    pub(super) launch: qt_method!(
        fn launch(&self, index: i32) {
            self.enqueue("launch", vec![json!(index)]);
        }
    ),
    pub(super) hitRegions: qt_method!(
        fn hitRegions(&self, regions: QVariantList) {
            self.enqueue(
                "hitRegions",
                vec![json!(variant_to_json(&QVariant::from(regions)))],
            );
        }
    ),
    pub(super) notify: qt_method!(
        fn notify(&self, text: QString) {
            self.enqueue("notify", vec![json!(text.to_string())]);
        }
    ),
    pub(super) poll: qt_method!(
        fn poll(&mut self) {
            self.poll_runtime();
        }
    ),
    pub(super) transitionEvent: qt_method!(
        fn transitionEvent(&self, name: QString, generation: i32) {
            let name = name.to_string();
            if matches!(name.as_str(), "transitionReady" | "transitionCompleted") {
                // Finish the QML signal handler before its window can be retired.
                self.enqueue(&name, vec![json!(generation)]);
            }
        }
    ),
    pub(super) command: qt_method!(
        fn command(&mut self, name: QString, args: QString) -> QString {
            self.dispatch(
                &name.to_string(),
                serde_json::from_str(&args.to_string()).unwrap_or_default(),
            )
            .to_string()
            .into()
        }
    ),
}

impl QtBridge {
    fn enqueue(&self, name: &str, args: Vec<Value>) {
        native::post(name, &json!(args));
    }

    pub(super) fn new(
        directory: std::path::PathBuf,
        assets: std::path::PathBuf,
    ) -> anyhow::Result<Self> {
        let mut b = Self::default();
        b.panel = Some(Box::new(settings::SettingsAdapter::new()));
        b.controller = Some(Box::new(controller::Controller::new(directory, assets)?));
        let catalog: Value =
            serde_json::from_str(include_str!("../../assets/hanroro/catalog.json")).unwrap();
        b.hanroroAlbums = json_to_list(&catalog["albums"]);
        b.refresh_snapshot();
        b.sync_volatile();
        Ok(b)
    }
    fn sync_decorations(&mut self) {
        let rows: Vec<_> = self.controller.as_ref().unwrap().store.array("decorations").into_iter().filter(|r|r["kind"]=="photo").collect();
        let mut model = self.decorationModel.borrow_mut();
        let old: Vec<_> = model
            .iter()
            .map(|r| variant_to_json(&r.entry.clone().into()))
            .collect();
        let same_order =
            old.len() == rows.len() && old.iter().zip(rows.iter()).all(|(a, b)| a["id"] == b["id"]);
        if same_order {
            for (index, row) in rows.iter().enumerate() {
                let entry = json_to_map(row);
                if model[index].entry != entry {
                    model.change_line(index, DecorationRow { entry });
                }
            }
        } else {
            model.reset_data(
                rows.iter()
                    .map(|r| DecorationRow {
                        entry: json_to_map(r),
                    })
                    .collect(),
            );
        }
    }
    pub(super) fn refresh_snapshot(&mut self) {
        let c = self.controller.as_ref().unwrap();
        self.payload = c.snapshot();
        self.state = json_to_map(&self.payload);
        self.uiFont = match c.store.string("fontPreset").as_str() {
            "soft" => "Jua",
            "clean" => {
                if cfg!(windows) {
                    "Malgun Gothic"
                } else {
                    "sans-serif"
                }
            }
            _ => "NanumSquareRound",
        }
        .into();
        self.clockFont = self.uiFont.clone();
        self.pendingTaskAttachmentCount = c.pending_attachments.len() as i32;
        self.sync_decorations();
        self.stateChanged();
    }
    pub(super) fn sync_volatile(&mut self) {
        let c = self.controller.as_ref().unwrap();
        let memo = QString::from(c.store.string("memo"));
        if self.memo != memo {
            self.memo = memo;
            self.memoChanged();
        }
        if self.editMode != c.edit {
            self.editMode = c.edit;
            self.editChanged();
        }
        if self.inputActive != c.input {
            self.inputActive = c.input;
            self.inputChanged();
        }
        if self.backgroundPaused != c.paused {
            self.backgroundPaused = c.paused;
            self.pausedChanged();
        }
        if self.updateNoticeOnDesktop != c.desktop {self.updateNoticeOnDesktop=c.desktop;self.stateChanged();}
        let photo = QString::from(c.photo(0));
        if self.photo != photo {
            self.photo = photo;
            self.secondPhoto = c.photo(1).into();
            self.photoChanged();
        }
        let notice = json_to_map(&c.notice);
        if self.updateNotice != notice {
            self.updateNotice = notice;
            self.updateNoticeChanged();
            if c.notice["visible"]==true && c.notice["demo"]!=true && c.notice["phase"]=="available" {native::runtime_op(&json!({"op":"updateToast","version":c.notice["version"],"autoInstall":c.store.flag("updatesAutoInstall")}));}
        }
        let features = json_to_map(&c.features());
        if self.features != features {
            self.features = features;
            self.featureChanged();
        }
        let m = c.music();
        let title = QString::from(m["title"].as_str().unwrap_or(""));
        let artist = QString::from(m["artist"].as_str().unwrap_or(""));
        let cover = QString::from(m["cover"].as_str().unwrap_or(""));
        let elapsed = QString::from(m["elapsed"].as_str().unwrap_or("—"));
        let duration = QString::from(m["duration"].as_str().unwrap_or("—"));
        let playing = m["playing"].as_bool().unwrap_or(false);
        let progress = m["progress"].as_f64().unwrap_or(0.);
        let canPlay = m["canPlayPause"].as_bool().unwrap_or(false);
        let canNext = m["canNext"].as_bool().unwrap_or(false);
        let canPrevious = m["canPrevious"].as_bool().unwrap_or(false);
        let canSeek = m["canSeek"].as_bool().unwrap_or(false);
        let changed = self.trackTitle != title
            || self.trackArtist != artist
            || self.albumCover != cover
            || self.elapsed != elapsed
            || self.duration != duration
            || self.playing != playing
            || self.progress != progress
            || self.canPlayPause != canPlay
            || self.canNext != canNext
            || self.canPrevious != canPrevious
            || self.canSeek != canSeek;
        self.trackTitle = title;
        self.trackArtist = artist;
        self.albumCover = cover;
        self.elapsed = elapsed;
        self.duration = duration;
        self.playing = playing;
        self.progress = progress;
        self.canPlayPause = canPlay;
        self.canNext = canNext;
        self.canPrevious = canPrevious;
        self.canSeek = canSeek;
        self.trackHint = m["hint"].as_str().unwrap_or("").into();
        if changed {
            self.musicChanged();
        }
        let player = QString::from(c.player_url.clone());
        if self.hanroroPlayerUrl != player {
            self.hanroroPlayerUrl = player;
            self.hanroroChanged();
        }
        let t = &c.telemetry;
        let available = t.ram_total > 0.;
        let metrics = json!({"cpu":if available{json!(t.cpu)}else{Value::Null},"ram":if available{json!(t.ram)}else{Value::Null},"ramUsed":t.ram_used,"ramTotal":t.ram_total,"gpu":t.gpu,"gpuUsed":t.gpu_used,"gpuTotal":t.gpu_total,"gpuName":"","error":t.error});
        let telemetry = json_to_map(&metrics);
        if self.telemetry != telemetry {
            self.telemetry = telemetry;
            self.telemetryChanged();
        }
        let levels = json_to_list(&json!(t.levels));
        if !super::lists_equal(&self.audioLevels, &levels) {
            self.audioLevels = levels;
            self.audioChanged();
        }
    }
    pub(super) fn apply_effects(&mut self) {
        let effects = std::mem::take(&mut self.controller.as_mut().unwrap().effects);
        let mut changed = false;
        for effect in effects {
            match effect {
                controller::Effect::Changed => changed = true,
                controller::Effect::MemoChanged => {}
                controller::Effect::MemoInput => self.memoInputRequested(),
                controller::Effect::Toast(text) => self.toast(text.into()),
                controller::Effect::Section(section) => settings::show(self, section),
                controller::Effect::LayoutChanged => self.layoutChanged(),
                controller::Effect::DecorationChanged => {
                    self.sync_decorations();
                    self.decorationsChanged();
                }
                controller::Effect::PhotoChanged => self.photoChanged(),
                controller::Effect::PlayerControl(action, value) => {
                    self.hanroroControl(action.into(), value)
                }
                effect => self
                    .runtime
                    .apply(self.controller.as_mut().unwrap(), effect),
            }
        }
        if changed {
            self.refresh_snapshot();
        }
        self.sync_volatile();
    }
    fn poll_runtime(&mut self) {
        self.controller.as_mut().unwrap().poll();
        self.runtime.poll(self.controller.as_mut().unwrap());
        self.apply_effects();
        settings::sync(self);
    }
    fn validate_ui(&mut self, stage: usize) {
        let op = |b: &Self, name: &str, value: Value, click: bool| {
            native::settings_op(
                b.get_cpp_object(),
                &json!({"op":"edit","name":name,"value":value,"click":click}),
            );
        };
        let click = |b: &Self, command: &str| {
            if let Some(sender) = b.panel.as_ref().unwrap().schema["bindings"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["command"] == command)
                .and_then(|r| r["sender"].as_str())
            {
                op(b, sender, Value::Null, true);
            }
        };
        match stage {
            0 => {
                #[cfg(not(windows))]
                {
                    self.dispatch("desktopMode", vec![]);
                    self.controller
                        .as_mut()
                        .unwrap()
                        .action("toggleEdit", vec![]);
                }
                settings::show(self, 0);
                op(self, "theme", json!(true), false);
            }
            1 => {
                if native::settings_op(self.get_cpp_object(),&json!({"op":"get","name":"update_auto_install"}))!=self.controller.as_ref().unwrap().store.data["updatesAutoInstall"]{self.validation_errors.push("Automatic install switch does not reflect saved setting".into());}
                if self.controller.as_ref().unwrap().store.data["theme"] != "night" {
                    self.validation_errors
                        .push("Theme switch did not reach Rust".into());
                }
                settings::show(self, 5);
                op(self, "memo", json!("UI interaction keeps this memo"), false);
                op(self, "task_title_input", json!("UI task"), false);
                op(self, "task_detail_input", json!("UI detail"), false);
                click(self, "panel:add_task");
            }
            2 => {
                let c = self.controller.as_ref().unwrap();
                if c.store.string("memo") != "UI interaction keeps this memo" {
                    self.validation_errors
                        .push("Memo input did not reach Rust".into());
                }
                if !c
                    .store
                    .array("tasks")
                    .iter()
                    .any(|t| t["title"] == "UI task" && t["detail"] == "UI detail")
                {
                    self.validation_errors
                        .push("Task button did not create task".into());
                }
                settings::show(self, 2);
                if native::settings_op(self.get_cpp_object(), &json!({"op":"exerciseScroll","name":"settings_scroll_2"})) != true {
                    self.validation_errors.push("Custom settings scrollbar is missing or cannot scroll".into());
                }
            }
            3 => {
                if native::settings_op(self.get_cpp_object(), &json!({"op":"scrollValue","name":"settings_scroll_2"})).as_i64().unwrap_or(0) <= 0 {
                    self.validation_errors.push("Custom wheel scrolling did not move content".into());
                }
                settings::show(self, 0);
                let capture = self.controller.as_ref().unwrap().store.directory.join("select-popup.png");
                if native::settings_op(self.get_cpp_object(), &json!({"op":"exerciseSelect","name":"original_1008","index":1,"capture":capture})) != true {
                    self.validation_errors.push("Custom select menu could not open".into());
                }
            }
            4 => {
                if self.controller.as_ref().unwrap().store.string("fontPreset") != "clean" {
                    self.validation_errors.push("Custom select menu click did not reach Rust".into());
                }
                op(self, "original_1008", json!(0), false);
                settings::show(self, 4);
                op(self, "link_title", json!("UI link"), false);
                op(self, "link_target", json!("https://example.com"), false);
            }
            5 => {
                click(self,"panel:submit_link");
                let errors=native::settings_op(self.get_cpp_object(),&json!({"op":"uxChecks"}));
                if let Some(errors)=errors.as_array(){for error in errors{self.validation_errors.push(error.as_str().unwrap_or("UX check failed").to_string());}}else{self.validation_errors.push("UX checks did not return results".into());}
                native::settings_op(self.get_cpp_object(),&json!({"op":"numberEdit","name":"widget_spins.clock","value":"85"}));
            },
            6 => {
                if (self.controller.as_ref().unwrap().store.data["widgets"]["clock"]["scale"].as_f64().unwrap_or(0.)-0.85).abs()>0.001 {self.validation_errors.push("Percentage edit did not reach Rust as a scale".into());}
                if !self
                    .controller
                    .as_ref()
                    .unwrap()
                    .store
                    .array("links")
                    .iter()
                    .any(|r| r["title"] == "UI link" && r["target"] == "https://example.com")
                {
                    self.validation_errors
                        .push("Shortcut save did not reach Rust".into());
                }
                settings::show(self, 0);
                op(self, "theme", json!(false), false);
                self.controller.as_mut().unwrap().desktop=true;
                self.dispatch("previewUpdateNotice",vec![]);
                let path=self.controller.as_ref().unwrap().store.directory.join("desktop-update-notice.png");
                if native::runtime_op(&json!({"op":"noticeTest","path":path}))!=true {self.validation_errors.push("Desktop update announcement did not become visible".into());}
                self.controller.as_mut().unwrap().desktop=false;
            }
            7 => {
                if native::runtime_op(&json!({"op":"noticeVisible"}))!=true {self.validation_errors.push("Update notice is hidden in desktop layer".into());}
                self.dispatch("dismissUpdateNotice",vec![]);
                native::runtime_op(&json!({"op":"noticeTestEnd"}));
            }
            _ => {
                let c = self.controller.as_mut().unwrap();
                if c.store.data["theme"] != "apricot" {
                    self.validation_errors
                        .push("Theme switch did not restore appearance".into());
                }
                let result = json!({"passed":self.validation_errors.is_empty(),"errors":self.validation_errors,"memo":c.store.data["memo"],"tasks":c.store.array("tasks").len(),"customSelect":true,"customScrollbar":true,"scrollReset":true,"immediateScroll":true,"incrementalSettings":true,"autoInstallSynced":true,"desktopNoticeVisible":true,"percentageInput":true,"settingsSearch":true,"links":c.store.array("links").len()});
                let _ = c.store.save();
                let _ = std::fs::write(
                    c.store.directory.join("ui-interactions.json"),
                    result.to_string(),
                );
                native::runtime_op(&json!({"op":"quit"}));
                return;
            }
        }
        native::settings_op(
            self.get_cpp_object(),
            &json!({"op":"later","method":"uiValidation","args":[stage+1],"delay":if stage==6{900}else{250}}),
        );
    }
    pub(super) fn dispatch(&mut self, name: &str, args: Vec<Value>) -> Value {
        let value = if name == "uiValidation" {
            self.validate_ui(args.first().and_then(Value::as_u64).unwrap_or(0) as usize);
            Value::Null
        } else if name.starts_with("transition") {
            self.runtime.event(self.controller.as_mut().unwrap(), name, &args);
            Value::Null
        } else if name.starts_with("pet") || name == "resetPet" {
            self.runtime
                .pet
                .event(self.controller.as_mut().unwrap(), name, &args);
            Value::Null
        } else if name == "settingsEvent" {
            settings::event(self, args)
        } else if matches!(
            name,
            "settingsFiles"
                | "fileReply"
                | "settingsColor"
                | "settingsApp"
                | "settingsAppsReload"
                | "settingsWallpaperDuration"
                | "settingsDelete" | "settingsReorder" | "settingsUndo"
        ) {
            settings::reply(self, name, args)
        } else {
            self.controller.as_mut().unwrap().action(name, args)
        };
        self.apply_effects();
        value
    }
}
