use crate::{
    model::{Album, Catalog, Settings, Track, VERSION, widget_specs},
    platform::{self, Worker, desktop, updates::Updates, web},
    protocol::{Media, MediaCommand, Telemetry},
};
use anyhow::Result;
use chrono::{Datelike, Local, NaiveDate};
use eframe::egui::{Color32 as C, *};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Child, Command},
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};
const TITLE: &str = "한로로 바탕화면 위젯";
fn uri(path: &str) -> String {
    if path.starts_with("https://") || path.starts_with("http://") {
        path.into()
    } else {
        format!("file://{}", path.replace('\\', "/"))
    }
}
fn color(text: &str, fallback: C) -> C {
    let s = text.trim_start_matches('#');
    if s.len() == 6 {
        if let Ok(v) = u32::from_str_radix(s, 16) {
            return C::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
        }
    }
    fallback
}
fn stamp() -> f64 {
    chrono::Utc::now().timestamp_millis() as f64 / 1000.
}
fn clock_time(s: f64) -> String {
    let n = s.max(0.) as u64;
    format!("{}:{:02}", n / 60, n % 60)
}
pub fn run(dir: PathBuf, rx: mpsc::Receiver<String>, smoke: bool) -> Result<()> {
    let state = Settings::load(dir)?;
    let icon = image::load_from_memory(include_bytes!("../assets/icon.ico"))?.into_rgba8();
    let (width, height) = icon.dimensions();
    let viewport = ViewportBuilder::default()
        .with_title(TITLE)
        .with_decorations(false)
        .with_transparent(true)
        .with_inner_size([1600., 900.])
        .with_maximized(true)
        .with_position([0., 0.])
        .with_icon(IconData {
            rgba: icon.into_raw(),
            width,
            height,
        })
        .with_taskbar(false);
    let mut gpu = eframe::egui_wgpu::WgpuSetupCreateNew::default();
    gpu.instance_descriptor.backends = wgpu::Backends::DX12;
    gpu.instance_descriptor
        .backend_options
        .dx12
        .presentation_system = wgpu_types::Dx12SwapchainKind::DxgiFromVisual;
    gpu.power_preference = wgpu::PowerPreference::LowPower;
    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Wgpu,
        vsync: true,
        wgpu_options: eframe::egui_wgpu::WgpuConfiguration {
            wgpu_setup: gpu.into(),
            ..Default::default()
        },
        ..Default::default()
    };
    eframe::run_native(
        TITLE,
        options,
        Box::new(move |cc| Ok(Box::new(WidgetApp::new(cc, state, rx, smoke)))),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))
}
struct WidgetApp {
    state: Settings,
    media: Worker<Media>,
    metrics: Worker<Telemetry>,
    catalog: Catalog,
    updates: Updates,
    rx: mpsc::Receiver<String>,
    settings_open: bool,
    settings_tab: usize,
    editing: bool,
    dirty: Option<Instant>,
    notice: String,
    notice_at: Instant,
    started: Instant,
    smoke: bool,
    smoke_layout: Vec<Value>,
    hwnd: Option<windows::Win32::Foundation::HWND>,
    native_tick: Instant,
    save_tick: Instant,
    initial_update: bool,
    dismissed_update: String,
    calendar: (i32, u32),
    filter: String,
    album_filter: String,
    library: Option<web::Widget>,
    library_title: String,

    video: Option<web::Widget>,
    wallpaper: Option<Child>,
    wallpaper_current: String,
    wallpaper_started: Instant,
    wallpaper_rendered: String,
    fade: Option<(String, String, Instant)>,
    font_preset: String,
    last_cover: String,
    wallpaper_next: Instant,
    wallpaper_index: usize,
    pet_x: f32,
    pet_y: f32,
    pet_direction: f32,
    last_frame: Instant,
    pet_look: usize,
    pet_look_tick: Instant,
    preview: bool,
    tray: Option<tray_icon::TrayIcon>,
    tray_settings: Option<tray_icon::menu::MenuId>,
    tray_quit: Option<tray_icon::menu::MenuId>,
    quit: bool,
    link_title: String,
    link_target: String,
    event_title: String,
    event_date: String,
    task_title: String,
}
impl WidgetApp {
    fn new(
        cc: &eframe::CreationContext<'_>,
        state: Settings,
        rx: mpsc::Receiver<String>,
        smoke: bool,
    ) -> Self {
        egui_extras::install_image_loaders(&cc.egui_ctx);
        let mut fonts = FontDefinitions::default();
        let bytes =
            fs::read(platform::assets().join("fonts/NanumSquareRoundR.ttf")).unwrap_or_default();
        if !bytes.is_empty() {
            fonts
                .font_data
                .insert("nanum".into(), Arc::new(FontData::from_owned(bytes)));
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .insert(0, "nanum".into());
        }
        cc.egui_ctx.set_fonts(fonts);
        let mut style = (*cc.egui_ctx.style()).clone();
        style.animation_time = 0.14;
        style.spacing.item_spacing = vec2(10., 9.);
        style.spacing.button_padding = vec2(14., 9.);
        style.visuals.widgets.inactive.corner_radius = CornerRadius::same(10);
        style.visuals.widgets.hovered.corner_radius = CornerRadius::same(10);
        style.visuals.widgets.active.corner_radius = CornerRadius::same(10);
        cc.egui_ctx.set_style(style);
        let media = platform::media_link(state.string("mediaSource"));
        let metrics = platform::metrics_link(state.flag("audioReactive"));
        let updates = Updates::new(state.directory.clone());
        let catalog = serde_json::from_str(include_str!("../assets/hanroro/catalog.json"))
            .unwrap_or_default();
        let now = Local::now();
        let pet_x = state.data["petPosition"]["x"].as_f64().unwrap_or(0.7) as f32 * 1500.;
        let nowi = Instant::now();
        let mut this = Self {
            state,
            media,
            metrics,
            catalog,
            updates,
            rx,
            settings_open: false,
            settings_tab: 0,
            editing: false,
            dirty: None,
            notice: String::new(),
            notice_at: nowi,
            started: nowi,
            smoke,
            smoke_layout: Vec::new(),
            hwnd: None,
            native_tick: nowi - Duration::from_secs(5),
            save_tick: nowi,
            initial_update: false,
            dismissed_update: String::new(),
            calendar: (now.year(), now.month()),
            filter: String::new(),
            album_filter: "전체".into(),
            library: None,
            library_title: String::new(),

            video: None,
            wallpaper: None,
            wallpaper_current: String::new(),
            wallpaper_started: nowi,
            wallpaper_rendered: String::new(),
            fade: None,
            font_preset: String::new(),
            last_cover: String::new(),
            wallpaper_next: nowi,
            wallpaper_index: 0,
            pet_x,
            pet_y: 0.,
            pet_direction: 1.,
            last_frame: nowi,
            pet_look: 0,
            pet_look_tick: nowi,
            preview: false,
            tray: None,
            tray_settings: None,
            tray_quit: None,
            quit: false,
            link_title: String::new(),
            link_target: String::new(),
            event_title: String::new(),
            event_date: now.format("%Y-%m-%d").to_string(),
            task_title: String::new(),
        };
        this.make_tray();
        this
    }
    fn make_tray(&mut self) {
        use tray_icon::{
            TrayIconBuilder,
            menu::{Menu, MenuItem},
        };
        let menu = Menu::new();
        let settings = MenuItem::new("설정", true, None);
        let quit = MenuItem::new("종료", true, None);
        let _ = menu.append(&settings);
        let _ = menu.append(&quit);
        self.tray_settings = Some(settings.id().clone());
        self.tray_quit = Some(quit.id().clone());
        if let Ok(i) = image::load_from_memory(include_bytes!("../assets/icon.ico")) {
            let i = i.into_rgba8();
            let (w, h) = i.dimensions();
            if let Ok(icon) = tray_icon::Icon::from_rgba(i.into_raw(), w, h) {
                self.tray = TrayIconBuilder::new()
                    .with_menu(Box::new(menu))
                    .with_icon(icon)
                    .with_tooltip(format!("한로로 위젯 {VERSION}"))
                    .build()
                    .ok();
            }
        }
    }
    fn changed(&mut self) {
        self.dirty = Some(Instant::now());
    }
    fn toast(&mut self, s: impl Into<String>) {
        self.notice = s.into();
        self.notice_at = Instant::now();
    }
    fn flag(&mut self, ui: &mut Ui, key: &str, title: &str) {
        let mut v = self.state.flag(key);
        if ui.checkbox(&mut v, title).changed() {
            self.state.set(key, json!(v));
            self.changed();
        }
    }
    fn number(
        &mut self,
        ui: &mut Ui,
        key: &str,
        title: &str,
        range: std::ops::RangeInclusive<f64>,
    ) {
        let mut n = self.state.number(key);
        if ui.add(Slider::new(&mut n, range).text(title)).changed() {
            self.state.set(key, json!(n));
            self.changed();
        }
    }
    fn choice(&mut self, ui: &mut Ui, key: &str, title: &str, options: &[(&str, &str)]) {
        let mut value = self.state.string(key);
        let old = value.clone();
        ComboBox::from_id_salt(key)
            .selected_text(
                options
                    .iter()
                    .find(|(v, _)| *v == value)
                    .map(|(_, t)| *t)
                    .unwrap_or(title),
            )
            .show_ui(ui, |ui| {
                for (v, label) in options {
                    ui.selectable_value(&mut value, (*v).into(), *label);
                }
            });
        if value != old {
            self.state.set(key, json!(value));
            self.changed();
        }
    }
    fn picker(&mut self, ui: &mut Ui, key: &str, label: &str) {
        let mut c = color(&self.state.string(key), C::from_rgb(237, 184, 180));
        ui.horizontal(|ui| {
            if ui.color_edit_button_srgba(&mut c).changed() {
                self.state.set(
                    key,
                    json!(format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())),
                );
                self.changed();
            }
            ui.label(label);
        });
    }
    fn select_background(&mut self, video: bool) {
        let dialog = rfd::FileDialog::new().add_filter(
            if video { "영상" } else { "사진" },
            if video {
                &["mp4", "webm", "mov"][..]
            } else {
                &["png", "jpg", "jpeg", "webp"][..]
            },
        );
        if let Some(p) = dialog.pick_file() {
            let value = p.to_string_lossy().to_string();
            self.state.set(
                if video {
                    "videoBackground"
                } else {
                    "imageBackground"
                },
                json!(value),
            );
            self.state.set("background", json!(value));
            self.state.set(
                "backgroundMode",
                json!(if video { "video" } else { "image" }),
            );
            self.wallpaper_next = Instant::now();
            self.changed();
        }
    }
    fn settings(&mut self, ctx: &Context) {
        ctx.show_viewport_immediate(
            ViewportId(Id::new("settings-viewport")),
            ViewportBuilder::default()
                .with_title("한로로 위젯 설정")
                .with_inner_size([860., 650.])
                .with_min_inner_size([700., 450.])
                .with_active(true),
            |ctx, _| {
                if ctx.input(|i| i.viewport().close_requested()) {
                    self.settings_open = false;
                    return;
                }
                CentralPanel::default().show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(145.);
                            for (i, title) in [
                                "위젯 · 배치",
                                "음악 연동",
                                "배경",
                                "시계",
                                "캐릭터",
                                "가구",
                                "메모 · 일정",
                                "집중 타이머",
                                "화면 · 실행 버튼",
                                "업데이트",
                            ]
                            .iter()
                            .enumerate()
                            {
                                if ui
                                    .selectable_label(self.settings_tab == i, *title)
                                    .clicked()
                                {
                                    self.settings_tab = i;
                                }
                            }
                            ui.add_space(20.);
                            ui.weak(format!("{VERSION} · Rust"));
                        });
                        ui.separator();
                        ScrollArea::vertical()
                            .id_salt("settings-body")
                            .max_height(640.)
                            .show(ui, |ui| {
                                ui.set_min_width(500.);
                                self.settings_body(ui);
                            });
                    });
                });
            },
        );
    }
    fn settings_body(&mut self, ui: &mut Ui) {
        match self.settings_tab {
            0 => {
                ui.heading("위젯 · 배치");
                self.flag(ui, "motion", "애니메이션");
                self.number(ui, "fps", "초당 프레임", 15. ..=60.);
                ui.checkbox(&mut self.editing, "배치 편집");
                self.flag(ui, "hideDesktopIcons", "바탕화면 아이콘 숨기기");
                for (key, title, _, _) in widget_specs() {
                    let mut p = self.state.placement(key);
                    let old = (p.visible, p.scale);
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut p.visible, title);
                        ui.add(Slider::new(&mut p.scale, 0.35..=2.).text("크기"));
                        if ui.small_button("위치 초기화").clicked() {
                            if let Some((_, _, pos, _)) =
                                widget_specs().into_iter().find(|r| r.0 == key)
                            {
                                p.x = pos[0];
                                p.y = pos[1];
                            }
                        }
                    });
                    if old != (p.visible, p.scale)
                        || p.x != self.state.placement(key).x
                        || p.y != self.state.placement(key).y
                    {
                        self.state.data["widgets"][key] = serde_json::to_value(p).unwrap();
                        self.changed();
                    }
                }
                ui.horizontal(|ui| {
                    if ui.button("테마 내보내기").clicked() {
                        if let Some(p) = rfd::FileDialog::new()
                            .set_file_name("한로로.hanroom")
                            .save_file()
                        {
                            match self.state.export(&p) {
                                Ok(_) => self.toast("테마를 저장했어요."),
                                Err(e) => self.toast(e.to_string()),
                            }
                        }
                    }
                    if ui.button("테마 가져오기").clicked() {
                        if let Some(p) = rfd::FileDialog::new()
                            .add_filter("한로로 테마", &["hanroom"])
                            .pick_file()
                        {
                            match self.state.import(&p) {
                                Ok(_) => {
                                    self.wallpaper_next = Instant::now();
                                    self.toast("테마를 불러왔어요.");
                                }
                                Err(e) => self.toast(e.to_string()),
                            }
                        }
                    }
                });
            }
            1 => {
                ui.heading("음악 연동");
                ui.label("Apple Music · Spotify · SoundCloud");
                let (m, _) = self.media.snapshot();
                let current = self.state.string("mediaSource");
                if ui
                    .selectable_label(current.is_empty(), "자동 선택")
                    .clicked()
                {
                    self.select_source(String::new());
                }
                for s in &m.sessions {
                    if ui
                        .selectable_label(
                            current == s.source,
                            format!("{}{}", s.name, if s.playing { " · 재생 중" } else { "" }),
                        )
                        .clicked()
                    {
                        self.select_source(s.source.clone());
                    }
                }
                if m.sessions.is_empty() {
                    ui.weak("음악 앱에서 한 곡을 재생하면 목록에 표시됩니다.");
                }
                self.flag(ui, "audioReactive", "오디오 비주얼라이저");
                if ui.button("다시 연결").clicked() {
                    self.media.send(&MediaCommand::Select { source: current });
                }
                ui.add_space(10.);
                ui.weak("Apple Music Windows 앱에서 제공하는 재생 세션을 사용합니다.");
            }
            2 => {
                ui.heading("배경");
                ui.horizontal(|ui| {
                    if ui.button("사진 선택").clicked() {
                        self.select_background(false);
                    }
                    if ui.button("영상 선택").clicked() {
                        self.select_background(true);
                    }
                    if ui.button("이전 배경 복원").clicked() {
                        if let Err(e) = desktop::restore(&self.state.directory) {
                            self.toast(e.to_string());
                        }
                        self.preview = true;
                        self.video = None;
                    }
                });
                self.choice(
                    ui,
                    "wallpaperFit",
                    "사진 맞춤",
                    &[("fill", "화면 채우기"), ("fit", "사진 전체")],
                );
                self.choice(
                    ui,
                    "wallpaperQuality",
                    "해상도",
                    &[("4k", "4K"), ("native", "모니터 해상도")],
                );
                self.number(ui, "dim", "어둡기", 0. ..=0.85);
                self.flag(ui, "wallpaperRotation", "사진 순환");
                self.flag(ui, "photoTransition", "사진 전환 애니메이션");
                self.number(ui, "photoTransitionMs", "전환 시간 (ms)", 150. ..=2000.);
                if ui.button("순환 사진 추가").clicked() {
                    if let Some(paths) = rfd::FileDialog::new()
                        .add_filter("사진", &["jpg", "jpeg", "png", "webp"])
                        .pick_files()
                    {
                        let mut rows = self.state.array("wallpaperSlides");
                        for p in paths {
                            rows.push(json!({"path":p.to_string_lossy(),"seconds":30}));
                        }
                        self.state.set("wallpaperSlides", json!(rows));
                        self.changed();
                        self.wallpaper_next = Instant::now();
                    }
                }
                let mut rows = self.state.array("wallpaperSlides");
                let mut remove = None;
                for (i, r) in rows.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(
                            Path::new(r["path"].as_str().unwrap_or(""))
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy(),
                        );
                        let mut sec = r["seconds"].as_f64().unwrap_or(30.);
                        if ui
                            .add(DragValue::new(&mut sec).range(1. ..=86400.).suffix(" 초"))
                            .changed()
                        {
                            r["seconds"] = json!(sec);
                            self.changed();
                        }
                        if ui.small_button("삭제").clicked() {
                            remove = Some(i);
                        }
                    });
                }
                if let Some(i) = remove {
                    rows.remove(i);
                    self.changed();
                }
                self.state.set("wallpaperSlides", json!(rows));
                if ui.button("지금 적용").clicked() {
                    self.preview = false;
                    self.wallpaper_next = Instant::now();
                }
                ui.weak(self.state.string("background"));
            }
            3 => {
                ui.heading("시계");
                self.flag(ui, "clockTimeVisible", "시간 표시");
                self.flag(ui, "clockSeconds", "초 표시");
                self.flag(ui, "clockLoro", "11시 11분에 로로시");
                self.choice(
                    ui,
                    "clockHourCycle",
                    "시간",
                    &[("12", "12시간"), ("24", "24시간")],
                );
                self.choice(
                    ui,
                    "clockPeriod",
                    "오전 · 오후",
                    &[
                        ("english", "AM / PM"),
                        ("korean", "오전 / 오후"),
                        ("none", "표시 안 함"),
                    ],
                );
                self.choice(
                    ui,
                    "clockPeriodPosition",
                    "위치",
                    &[("before", "시간 앞"), ("after", "시간 뒤")],
                );
                self.flag(ui, "clockHourPadding", "시각 앞에 0 표시");
                self.flag(ui, "clockOutline", "시계 테두리");
                self.number(ui, "clockOutlineWidth", "테두리 두께", 0.5..=12.);
                self.picker(ui, "clockOutlineColor", "테두리 색");
                self.choice(
                    ui,
                    "clockFormat",
                    "서식",
                    &[
                        ("ampm", "기본"),
                        ("korean", "한글 시간"),
                        ("custom", "직접 입력"),
                    ],
                );
                if self.state.string("clockFormat") == "custom" {
                    let mut s = self.state.string("clockTemplate");
                    if ui.text_edit_singleline(&mut s).changed() {
                        self.state.set("clockTemplate", json!(s));
                        self.changed();
                    }
                    ui.weak("{hour} {minute} {second} {period}");
                }
            }
            4 => {
                ui.heading("캐릭터");
                self.flag(ui, "petEnabled", "캐릭터 표시");
                self.flag(ui, "petWalking", "화면 걷기");
                self.number(ui, "petSize", "크기", 120. ..=400.);
                self.number(ui, "petSpeed", "걷는 속도", 20. ..=160.);
                self.choice(
                    ui,
                    "petPhoto",
                    "모습",
                    &[
                        ("coat", "코트"),
                        ("tee", "다른 모습"),
                        ("auto", "자동 변경"),
                    ],
                );
                if ui.button("모습 사진 추가").clicked() {
                    if let Some(paths) = rfd::FileDialog::new()
                        .add_filter("인물 사진", &["png", "webp"])
                        .pick_files()
                    {
                        let mut p = self.state.array("petPhotos");
                        for path in paths {
                            p.push(json!(path.to_string_lossy()));
                        }
                        self.state.set("petPhotos", json!(p));
                        self.changed();
                    }
                }
            }
            5 => {
                ui.heading("가구");
                let catalog: Value =
                    serde_json::from_str(include_str!("../assets/furniture/catalog.json")).unwrap();
                let mut items = self.state.array("decorations");
                ComboBox::from_id_salt("furniture-add").selected_text("가구 추가").show_ui(ui,|ui|{for (kind,spec) in catalog.as_object().unwrap(){if ui.button(spec["title"].as_str().unwrap_or(kind)).clicked(){items.push(json!({"id":format!("{}-{}",kind,chrono::Utc::now().timestamp_micros()),"kind":kind,"x":500,"y":500,"width":spec["width"],"height":spec["height"],"scale":1,"rotation":0,"flipped":false,"locked":false,"animate":true}));self.changed();ui.close();}}});
                let mut remove = None;
                for (i, item) in items.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(
                            catalog[item["kind"].as_str().unwrap_or("")]["title"]
                                .as_str()
                                .unwrap_or("가구"),
                        );
                        let mut scale = item["scale"].as_f64().unwrap_or(1.);
                        if ui
                            .add(Slider::new(&mut scale, 0.25..=2.).text("크기"))
                            .changed()
                        {
                            item["scale"] = json!(scale);
                            self.changed();
                        }
                        if ui.small_button("삭제").clicked() {
                            remove = Some(i);
                        }
                    });
                }
                if let Some(i) = remove {
                    items.remove(i);
                    self.changed();
                }
                self.state.set("decorations", json!(items));
                ui.checkbox(&mut self.editing, "가구 위치 편집");
            }
            6 => {
                ui.heading("메모 · 일정");
                let mut tasks = self.state.array("tasks");
                ui.horizontal(|ui|{ui.text_edit_singleline(&mut self.task_title);if ui.button("할 일 추가").clicked()&&!self.task_title.trim().is_empty(){tasks.push(json!({"title":std::mem::take(&mut self.task_title),"done":false,"detail":"","attachments":[]}));self.changed();}});
                let mut remove = None;
                for (i, t) in tasks.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        let mut done = t["done"].as_bool().unwrap_or(false);
                        if ui
                            .checkbox(&mut done, t["title"].as_str().unwrap_or("할 일"))
                            .changed()
                        {
                            t["done"] = json!(done);
                            self.changed();
                        }
                        if ui.small_button("삭제").clicked() {
                            remove = Some(i);
                        }
                    });
                    let mut detail = t["detail"].as_str().unwrap_or("").to_string();
                    if ui.text_edit_multiline(&mut detail).changed() {
                        t["detail"] = json!(detail);
                        self.changed();
                    }
                }
                if let Some(i) = remove {
                    tasks.remove(i);
                    self.changed();
                }
                self.state.set("tasks", json!(tasks));
                ui.separator();
                ui.horizontal(|ui|{ui.text_edit_singleline(&mut self.event_title);ui.add(TextEdit::singleline(&mut self.event_date).desired_width(100.));if ui.button("일정 추가").clicked()&&NaiveDate::parse_from_str(&self.event_date,"%Y-%m-%d").is_ok(){let mut events=self.state.array("events");events.push(json!({"title":std::mem::take(&mut self.event_title),"date":self.event_date}));self.state.set("events",json!(events));self.changed();}});
                let mut events = self.state.array("events");
                let mut remove = None;
                for (i, e) in events.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(format!(
                            "{}  {}",
                            e["date"].as_str().unwrap_or(""),
                            e["title"].as_str().unwrap_or("")
                        ));
                        if ui.small_button("삭제").clicked() {
                            remove = Some(i);
                        }
                    });
                }
                if let Some(i) = remove {
                    events.remove(i);
                    self.state.set("events", json!(events));
                    self.changed();
                }
            }
            7 => {
                ui.heading("집중 타이머");
                let mut minutes = self.state.data["focusTimer"]["minutes"]
                    .as_u64()
                    .unwrap_or(25);
                if ui
                    .add(Slider::new(&mut minutes, 1..=180).text("분"))
                    .changed()
                {
                    self.state.data["focusTimer"]["minutes"] = json!(minutes);
                    self.reset_timer();
                }
                let mut volume = self.state.data["focusTimer"]["alarmVolume"]
                    .as_f64()
                    .unwrap_or(0.65);
                if ui
                    .add(Slider::new(&mut volume, 0. ..=1.).text("알람 음량"))
                    .changed()
                {
                    self.state.data["focusTimer"]["alarmVolume"] = json!(volume);
                    self.changed();
                }
                if ui.button("알람 파일 선택 (MP4 / 음악)").clicked() {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("알람", &["mp4", "mp3", "wav", "m4a"])
                        .pick_file()
                    {
                        self.state.data["focusTimer"]["alarmMode"] = json!("file");
                        self.state.data["focusTimer"]["alarmFile"] = json!(p.to_string_lossy());
                        self.changed();
                    }
                }
                if ui.button("기본 알림음").clicked() {
                    self.state.data["focusTimer"]["alarmMode"] = json!("bell");
                    self.changed();
                }
                if ui.button("알람 미리 듣기").clicked() {
                    self.alarm();
                }
            }
            8 => {
                ui.heading("화면 · 실행 버튼");
                let monitors = desktop::monitors();
                let mut choices = vec![("", "기본 모니터")];
                choices.extend(monitors.iter().map(|m| (m.name.as_str(), m.name.as_str())));
                self.choice(ui, "screen", "모니터", &choices);
                self.number(ui, "photoInterval", "사진 위젯 순환 (초)", 5. ..=3600.);
                self.choice(
                    ui,
                    "fontPreset",
                    "글꼴",
                    &[("round", "나눔스퀘어라운드"), ("soft", "주아")],
                );
                self.choice(
                    ui,
                    "theme",
                    "화면",
                    &[
                        ("apricot", "살구빛"),
                        ("ocean", "하늘빛"),
                        ("night", "다크 모드"),
                    ],
                );
                self.picker(ui, "widgetColor", "위젯 색");
                self.picker(ui, "accentColor", "강조 색");
                self.number(ui, "widgetOpacity", "불투명도", 0.35..=1.);
                ui.horizontal(|ui|{ui.text_edit_singleline(&mut self.link_title);ui.text_edit_singleline(&mut self.link_target);if ui.button("추가").clicked()&&!self.link_target.trim().is_empty(){let mut links=self.state.array("links");links.push(json!({"title":std::mem::take(&mut self.link_title),"target":std::mem::take(&mut self.link_target)}));self.state.set("links",json!(links));self.changed();}});
                if ui.button("앱 파일 선택").clicked() {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("실행 파일", &["exe", "lnk"])
                        .pick_file()
                    {
                        self.link_target = p.to_string_lossy().into();
                        if self.link_title.is_empty() {
                            self.link_title =
                                p.file_stem().unwrap_or_default().to_string_lossy().into();
                        }
                    }
                }
                let mut links = self.state.array("links");
                let mut remove = None;
                for (i, l) in links.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(l["title"].as_str().unwrap_or("앱"));
                        if ui.small_button("삭제").clicked() {
                            remove = Some(i);
                        }
                    });
                }
                if let Some(i) = remove {
                    links.remove(i);
                    self.state.set("links", json!(links));
                    self.changed();
                }
                ui.horizontal(|ui| {
                    if ui.button("Windows 시작 시 실행").clicked() {
                        match desktop::autostart(true) {
                            Ok(_) => self.toast("자동 실행을 켰어요."),
                            Err(e) => self.toast(e.to_string()),
                        }
                    }
                    if ui.button("자동 실행 끄기").clicked() {
                        let _ = desktop::autostart(false);
                    }
                });
                if ui.button("사진 위젯에 사진 추가").clicked() {
                    if let Some(paths) = rfd::FileDialog::new()
                        .add_filter("사진", &["png", "jpg", "jpeg", "webp"])
                        .pick_files()
                    {
                        let mut photos = self.state.array("photos");
                        for p in paths {
                            photos.push(json!(p.to_string_lossy()));
                        }
                        self.state.set("photos", json!(photos));
                        self.changed();
                    }
                }
            }
            _ => {
                ui.heading("업데이트");
                ui.label(format!("한로로 위젯 {VERSION}"));
                self.flag(ui, "updatesAutoCheck", "새 버전 자동 확인");
                self.flag(ui, "updatesAutoInstall", "자동 다운로드");
                if ui.button("업데이트 확인").clicked() {
                    self.updates.check();
                }
                let s = self.updates.state.lock().unwrap().clone();
                ui.label(s.status);
                if let Some(feed) = s.feed {
                    ui.label(format!("새 버전 {}", feed.version));
                    ui.label(feed.notes);
                    if s.installer.is_none() {
                        if ui.add_enabled(!s.busy, Button::new("다운로드")).clicked() {
                            self.updates.download();
                        }
                    } else if ui.button("설치하고 다시 실행").clicked() {
                        if let Some(p) = s.installer {
                            match platform::updates::install(&p) {
                                Ok(_) => self.quit = true,
                                Err(e) => self.toast(e.to_string()),
                            }
                        }
                    }
                }
                if ui.button("오류 기록 폴더 열기").clicked() {
                    desktop::open(&self.state.directory.to_string_lossy());
                }
            }
        }
    }
    fn select_source(&mut self, source: String) {
        self.library = None;
        self.library_title.clear();
        self.state.set("mediaSource", json!(source));
        self.media.send(&MediaCommand::Select { source });
        self.changed();
    }
    fn reset_timer(&mut self) {
        let m = self.state.data["focusTimer"]["minutes"]
            .as_u64()
            .unwrap_or(25);
        self.state.data["focusTimer"]["remaining"] = json!(m * 60);
        self.state.data["focusTimer"]["deadline"] = json!(0);
        self.state.data["focusTimer"]["finished"] = json!(false);
        self.changed();
    }
    fn alarm(&self) {
        let t = &self.state.data["focusTimer"];
        desktop::alarm(
            if t["alarmMode"] == "file" {
                t["alarmFile"].as_str().unwrap_or("")
            } else {
                ""
            },
            t["alarmVolume"].as_f64().unwrap_or(0.65),
        );
    }
    fn start_track(&mut self, track: &Track, album: &Album, ctx: &Context) {
        if !crate::model::valid_video(&track.video) {
            self.toast("공식 재생 영상이 연결되지 않은 곡입니다.");
            return;
        }
        if self.library.is_none() && self.media.snapshot().0.playing {
            self.media.send(&MediaCommand::Pause);
        }
        let screen = ctx.input(|i| i.content_rect());
        let p = self.state.placement("player");
        let scale = (screen.width() / 1600.).min(screen.height() / 900.);
        let result = web::Widget::start(
            json!({"video":track.video,"start":track.start,"end":track.end,"x":(p.x+18.*p.scale)*scale,"y":(p.y+50.*p.scale)*scale,"width":312.*p.scale*scale,"height":185.*p.scale*scale,"ppp":ctx.pixels_per_point()}),
        );
        match result {
            Ok(w) => {
                self.library = Some(w);
                self.library_title = format!("{} · {}", track.title, album.artist);
            }
            Err(e) => self.toast(format!("재생 창을 열지 못했습니다. {e}")),
        }
    }
    fn card(&mut self, key: &str, ui: &mut Ui, ctx: &Context) {
        let (media, at) = self.media.snapshot();
        match key {
            "clock" => {
                ui.weak(Local::now().format("%Y년 %m월 %d일 · %A").to_string());
                if self.state.flag("clockTimeVisible") {
                    let text = self.state.clock(Local::now());
                    let font = FontId::proportional(58.);
                    let (rect, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 95.), Sense::hover());
                    if self.state.flag("clockOutline") {
                        let thick = self.state.number("clockOutlineWidth") as f32;
                        let c = color(&self.state.string("clockOutlineColor"), C::WHITE);
                        for a in 0..12 {
                            let angle = std::f32::consts::TAU * a as f32 / 12.;
                            ui.painter().text(
                                rect.center() + vec2(angle.cos() * thick, angle.sin() * thick),
                                Align2::CENTER_CENTER,
                                &text,
                                font.clone(),
                                c,
                            );
                        }
                    }
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        text,
                        font,
                        ui.visuals().text_color(),
                    );
                }
            }
            "memo" => {
                let mut text = self.state.string("memo");
                if ui
                    .add_sized(
                        [ui.available_width(), 180.],
                        TextEdit::multiline(&mut text)
                            .frame(false)
                            .desired_width(f32::INFINITY),
                    )
                    .changed()
                {
                    self.state.set("memo", json!(text));
                    self.changed();
                }
            }
            "player" => {
                if !media.cover.is_empty() && self.library.is_none() {
                    let path = media.cover.split('?').next().unwrap_or("");
                    ui.add(
                        Image::new(uri(path))
                            .fit_to_exact_size(vec2(ui.available_width(), 185.))
                            .corner_radius(12),
                    );
                } else {
                    if self.library.is_some() {
                        ui.allocate_space(vec2(ui.available_width(), 185.));
                    } else {
                        ui.add_space(32.);
                        ui.label(RichText::new("한로로").size(32.));
                        ui.add_space(32.);
                    }
                }
                if self.library.is_some() {
                    if ui.small_button("내부 재생 닫기").clicked() {
                        self.library = None;
                        self.library_title.clear();
                    }
                    ui.label(RichText::new(&self.library_title).strong().size(19.));
                    ui.weak("한로로 위젯 안에서 재생");
                } else {
                    ui.label(
                        RichText::new(if media.title.is_empty() {
                            "재생 중인 음악이 없어요"
                        } else {
                            &media.title
                        })
                        .strong()
                        .size(19.),
                    );
                    ui.label(&media.artist);
                    ui.weak(&media.source_name);
                }
                if !media.error.is_empty() {
                    ui.weak(&media.error);
                }
                if at.elapsed() > Duration::from_secs(8) {
                    ui.weak("재생 앱에 다시 연결하고 있습니다.");
                }
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            self.library.is_none() && media.can_previous,
                            Button::new("이전"),
                        )
                        .clicked()
                    {
                        self.media.send(&MediaCommand::Previous);
                    }
                    let active = if self.library.is_some() {
                        self.library.as_ref().unwrap().snapshot().playing
                    } else {
                        media.playing
                    };
                    if ui
                        .add_enabled(
                            self.library.is_some() || media.can_play,
                            Button::new(if active { "일시 정지" } else { "재생" }),
                        )
                        .clicked()
                    {
                        if let Some(w) = &mut self.library {
                            w.send(json!({"action":"toggle"}));
                        } else {
                            self.media.send(&MediaCommand::Toggle);
                        }
                    }
                    if ui
                        .add_enabled(
                            self.library.is_none() && media.can_next,
                            Button::new("다음"),
                        )
                        .clicked()
                    {
                        self.media.send(&MediaCommand::Next);
                    }
                });
                if media.duration > 0. && self.library.is_none() {
                    let mut pos = media.position;
                    let r = ui.add(Slider::new(&mut pos, 0. ..=media.duration).show_value(false));
                    if r.drag_stopped() || r.clicked() {
                        self.media.send(&MediaCommand::Seek {
                            fraction: pos / media.duration,
                        });
                    }
                    ui.weak(format!(
                        "{} / {}",
                        clock_time(media.position),
                        clock_time(media.duration)
                    ));
                }
                if let Some(w) = &mut self.library {
                    let playback = w.snapshot();
                    if playback.duration > 0. {
                        let mut pos = playback.position.clamp(0., playback.duration);
                        let response = ui
                            .add(Slider::new(&mut pos, 0. ..=playback.duration).show_value(false));
                        if response.drag_stopped() || response.clicked() {
                            w.send(json!({"action":"seek","value":pos/playback.duration}));
                        }
                        ui.weak(format!(
                            "{} / {}",
                            clock_time(playback.position),
                            clock_time(playback.duration)
                        ));
                    }
                    if !playback.error.is_empty() {
                        ui.weak(playback.error);
                    }
                }
                if ui.small_button("재생 앱 선택").clicked() {
                    self.settings_open = true;
                    self.settings_tab = 1;
                }
            }
            "hanroro" => {
                ui.horizontal(|ui| {
                    for text in ["전체", "싱글", "EP"] {
                        ui.selectable_value(&mut self.album_filter, text.to_string(), text);
                    }
                });
                ui.add(TextEdit::singleline(&mut self.filter).hint_text("곡 · 음반 검색"));
                let albums = self.catalog.albums.clone();
                ScrollArea::vertical()
                    .id_salt("albums")
                    .max_height(325.)
                    .show(ui, |ui| {
                        for album in &albums {
                            if self.album_filter != "전체" && album.kind != self.album_filter {
                                continue;
                            }
                            if !self.filter.is_empty()
                                && !album.title.contains(&self.filter)
                                && !album.tracks.iter().any(|t| t.title.contains(&self.filter))
                            {
                                continue;
                            }
                            let id = ui.make_persistent_id(("album", &album.title, &album.date));
                            eframe::egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false)
                                .show_header(ui, |ui| {
                                    ui.add(Label::new(format!("{} · {}", album.title, album.kind)).truncate());
                                })
                                .body(|ui| {
                                ui.weak(format!("{} · {}", album.artist, album.date));
                                for t in &album.tracks {
                                    ui.horizontal(|ui| {
                                        ui.label(&t.title);
                                        ui.weak(&t.duration);
                                        if ui
                                            .add_enabled(!t.video.is_empty(), Button::new("재생"))
                                            .clicked()
                                        {
                                            self.start_track(t, album, ctx);
                                        }
                                    });
                                }
                            });
                        }
                    });
            }
            "calendar" => {
                ui.style_mut().wrap_mode = Some(TextWrapMode::Extend);
                ui.spacing_mut().item_spacing = vec2(4., 3.);
                ui.horizontal(|ui| {
                    if ui.small_button("〈").clicked() {
                        if self.calendar.1 == 1 {
                            self.calendar = (self.calendar.0 - 1, 12);
                        } else {
                            self.calendar.1 -= 1;
                        }
                    }
                    ui.label(format!("{}년 {}월", self.calendar.0, self.calendar.1));
                    if ui.small_button("〉").clicked() {
                        if self.calendar.1 == 12 {
                            self.calendar = (self.calendar.0 + 1, 1);
                        } else {
                            self.calendar.1 += 1;
                        }
                    }
                });
                let (year, month) = self.calendar;
                let first = NaiveDate::from_ymd_opt(year, month, 1).unwrap();
                let offset = first.weekday().num_days_from_sunday();
                Grid::new("calendar-grid")
                    .num_columns(7)
                    .min_col_width(26.)
                    .min_row_height(14.)
                    .spacing([6., 3.])
                    .show(ui, |ui| {
                        for d in ["일", "월", "화", "수", "목", "금", "토"] {
                            ui.weak(d);
                        }
                        ui.end_row();
                        for cell in 0..42 {
                            let day = cell as i32 - offset as i32 + 1;
                            if day > 0 {
                                if let Some(date) = NaiveDate::from_ymd_opt(year, month, day as u32)
                                {
                                    let today = date == Local::now().date_naive();
                                    let text = date.day().to_string();
                                    ui.label(if today {
                                        RichText::new(text)
                                            .color(color(
                                                &self.state.string("accentColor"),
                                                C::LIGHT_RED,
                                            ))
                                            .strong()
                                    } else {
                                        RichText::new(text)
                                    });
                                } else {
                                    ui.label("");
                                }
                            } else {
                                ui.label("");
                            }
                            if cell % 7 == 6 {
                                ui.end_row();
                            }
                        }
                    });
                let today = Local::now().format("%Y-%m-%d").to_string();
                for e in self.state.array("events") {
                    if e["date"].as_str().unwrap_or("") >= today.as_str() {
                        ui.weak(format!(
                            "{} {}",
                            e["date"].as_str().unwrap_or(""),
                            e["title"].as_str().unwrap_or("")
                        ));
                    }
                }
            }
            "system" => {
                let (t, at) = self.metrics.snapshot();
                if at.elapsed() > Duration::from_secs(4) || t.ram_total == 0. {
                    ui.weak("시스템 정보 연결 중");
                } else {
                    ui.label(format!("CPU       {:0.0}%", t.cpu));
                    ui.add(ProgressBar::new(t.cpu / 100.).desired_height(4.));
                    ui.label(format!(
                        "RAM      {:0.1} / {:0.1} GB · {:0.0}%",
                        t.ram_used, t.ram_total, t.ram
                    ));
                    ui.add(ProgressBar::new(t.ram / 100.).desired_height(4.));
                    ui.label(match t.gpu {
                        Some(g) => format!(
                            "GPU       {g:0.0}% · {:0.1} / {:0.1} GB",
                            t.gpu_used.unwrap_or(0.),
                            t.gpu_total.unwrap_or(0.)
                        ),
                        None => "GPU       —".into(),
                    });
                    ui.add(ProgressBar::new(t.gpu.unwrap_or(0.) / 100.).desired_height(4.));
                }
            }
            "visualizer" => {
                let (t, _) = self.metrics.snapshot();
                let (rect, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 65.), Sense::hover());
                let width = rect.width() / 32.;
                let accent = color(&self.state.string("accentColor"), C::LIGHT_RED);
                for (i, b) in t.levels.iter().take(32).enumerate() {
                    let h = (b * rect.height()).max(2.);
                    let p = pos2(rect.left() + i as f32 * width, rect.bottom() - h);
                    ui.painter().rect_filled(
                        Rect::from_min_size(p, vec2((width - 3.).max(1.), h)),
                        3.,
                        accent,
                    );
                }
            }
            "focus" => {
                let r = self.state.timer_remaining(stamp());
                ui.label(RichText::new(format!("{:02}:{:02}", r / 60, r % 60)).size(46.));
                ui.horizontal(|ui| {
                    if ui
                        .button(
                            if self.state.data["focusTimer"]["deadline"]
                                .as_f64()
                                .unwrap_or(0.)
                                > 0.
                            {
                                "일시 정지"
                            } else {
                                "시작"
                            },
                        )
                        .clicked()
                    {
                        self.state.timer_toggle(stamp());
                        self.changed();
                    }
                    if ui.button("초기화").clicked() {
                        self.reset_timer();
                    }
                });
                if self.state.data["focusTimer"]["finished"] == true {
                    ui.weak("집중 시간이 끝났어요.");
                }
            }
            "photos" => {
                let photos = self.state.array("photos");
                if !photos.is_empty() {
                    let index = (self.started.elapsed().as_secs_f64()
                        / self.state.number("photoInterval").clamp(5., 3600.))
                        as usize
                        % photos.len();
                    if let Some(path) = photos[index].as_str() {
                        ui.add(
                            Image::new(uri(path))
                                .fit_to_exact_size(vec2(ui.available_width(), 220.))
                                .corner_radius(10),
                        );
                    }
                } else if ui.button("사진 추가").clicked() {
                    self.settings_open = true;
                    self.settings_tab = 8;
                }
            }
            "dock" => {
                ui.horizontal_wrapped(|ui| {
                    for link in self.state.array("links") {
                        let title = link["title"].as_str().unwrap_or("앱");
                        if ui.button(title).clicked() {
                            let target = link["target"].as_str().unwrap_or("");
                            match target {
                                "action:memo" | "action:events" => {
                                    self.settings_open = true;
                                    self.settings_tab = 6;
                                }
                                "action:background" => {
                                    self.settings_open = true;
                                    self.settings_tab = 2;
                                }
                                "action:music" => {
                                    self.settings_open = true;
                                    self.settings_tab = 1;
                                }
                                "action:shortcuts" => {
                                    self.settings_open = true;
                                    self.settings_tab = 8;
                                }
                                _ => desktop::open(target),
                            }
                        }
                    }
                    if ui.button("설정").clicked() {
                        self.settings_open = true;
                    }
                    if ui.button("배치").clicked() {
                        self.editing = !self.editing;
                    }
                });
            }
            _ => {}
        }
    }
    fn wallpaper_tick(&mut self, ctx: &Context) {
        if let Some(child) = &mut self.wallpaper {
            if let Ok(Some(status)) = child.try_wait() {
                if status.success() {
                    if let Ok(bytes) = fs::read(self.state.directory.join("wallpaper-result.json"))
                    {
                        if let Ok(v) = serde_json::from_slice::<Value>(&bytes) {
                            let next = v["path"].as_str().unwrap_or("").to_string();
                            if !self.wallpaper_rendered.is_empty()
                                && next != self.wallpaper_rendered
                                && self.state.flag("photoTransition")
                                && self.state.flag("motion")
                            {
                                self.fade = Some((
                                    self.wallpaper_rendered.clone(),
                                    next.clone(),
                                    Instant::now(),
                                ));
                            }
                            log::info!("Desktop wallpaper applied: {next}");
                            self.wallpaper_rendered = next;
                        }
                    }
                } else {
                    self.toast("배경을 적용하지 못했습니다. 오류 기록을 확인해주세요.");
                    self.wallpaper_current.clear();
                }
                self.wallpaper = None;
            } else if self.wallpaper_started.elapsed() > Duration::from_secs(12) {
                let _ = child.kill();
                let _ = child.wait();
                self.wallpaper = None;
                self.wallpaper_current.clear();
                self.toast("배경 설정 응답 시간이 초과됐어요.");
            }
        }
        if self.preview || self.wallpaper_next > Instant::now() || self.wallpaper.is_some() {
            return;
        }
        let screen = ctx.input(|i| i.content_rect());
        if self.state.string("backgroundMode") == "video" {
            if self.video.is_none() {
                let p = self.state.string("videoBackground");
                if Path::new(&p).is_file() {
                    match web::Widget::start(
                        json!({"kind":"wallpaper","path":p,"x":0,"y":0,"width":screen.width(),"height":screen.height()}),
                    ) {
                        Ok(w) => self.video = Some(w),
                        Err(e) => self.toast(e.to_string()),
                    }
                }
            }
            self.wallpaper_next = Instant::now() + Duration::from_secs(30);
            return;
        }
        self.video = None;
        let slides = self.state.array("wallpaperSlides");
        let (source, seconds) = if self.state.flag("wallpaperRotation") && !slides.is_empty() {
            let row = &slides[self.wallpaper_index % slides.len()];
            self.wallpaper_index += 1;
            (
                row["path"].as_str().unwrap_or("").to_string(),
                row["seconds"].as_f64().unwrap_or(30.).max(1.),
            )
        } else {
            let mut p = self.state.string("imageBackground");
            if p.is_empty() {
                p = self.state.string("background");
            }
            if p.is_empty() {
                p = platform::assets()
                    .join("photos/photo1.jpg")
                    .to_string_lossy()
                    .into();
            }
            (p, 3600.)
        };
        self.wallpaper_next = Instant::now() + Duration::from_secs_f64(seconds);
        if !Path::new(&source).is_file() {
            return;
        }

        use std::os::windows::process::CommandExt;
        let job = json!({"screenName":self.state.string("screen"),"source":source,"directory":self.state.directory,"fit":self.state.string("wallpaperFit")=="fit","dim":self.state.number("dim"),"width":if self.state.string("wallpaperQuality")=="4k"{3840.}else{screen.width() as f64},"height":if self.state.string("wallpaperQuality")=="4k"{3840.*screen.height() as f64/screen.width() as f64}else{screen.height() as f64}});
        if self.wallpaper_current == job.to_string() {
            return;
        }
        self.wallpaper_current = job.to_string();
        self.wallpaper_started = Instant::now();
        self.wallpaper = Command::new(std::env::current_exe().unwrap())
            .args(["--wallpaper-worker", &job.to_string()])
            .creation_flags(platform::NO_WINDOW)
            .spawn()
            .ok();
    }
    fn pet(&mut self, ctx: &Context, scale: f32, regions: &mut Vec<Rect>) {
        if !self.state.flag("petEnabled") {
            return;
        }
        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().min(0.1);
        let size = self.state.number("petSize") as f32;
        let bound = (1600. - size * 0.65).max(1.);
        if self.state.flag("petWalking") && self.state.flag("motion") && !self.editing {
            self.pet_x += self.pet_direction * dt * self.state.number("petSpeed") as f32;
            if self.pet_x > bound {
                self.pet_x = bound;
                self.pet_direction = -1.;
            }
            if self.pet_x < 0. {
                self.pet_x = 0.;
                self.pet_direction = 1.;
            }
        }
        if self.pet_look_tick.elapsed() > Duration::from_secs(30) {
            self.pet_look += 1;
            self.pet_look_tick = now;
        }
        let custom = self.state.array("petPhotos");
        let look = self.state.string("petPhoto");
        let p = if !custom.is_empty()
            && (look.starts_with("custom:") || look == "auto" && self.pet_look % 3 == 2)
        {
            custom[self.pet_look % custom.len()]
                .as_str()
                .unwrap_or("")
                .to_string()
        } else {
            platform::assets()
                .join(
                    if look == "tee" || look == "auto" && self.pet_look % 2 == 1 {
                        "pet/seated.png"
                    } else {
                        "pet/standing.png"
                    },
                )
                .to_string_lossy()
                .into()
        };
        let y = if self.pet_y > 0. {
            self.pet_y
        } else {
            900. - size - 14.
        };
        let area = Area::new(Id::new("pet"))
            .fixed_pos(pos2(self.pet_x * scale, y * scale))
            .order(Order::Middle)
            .show(ctx, |ui| {
                let response = ui.add(
                    Image::new(uri(&p))
                        .fit_to_exact_size(vec2(size * 0.7 * scale, size * scale))
                        .sense(Sense::drag()),
                );
                if response.dragged() {
                    self.pet_x = (self.pet_x + response.drag_delta().x / scale).clamp(0., bound);
                    self.pet_y = (y + response.drag_delta().y / scale).clamp(0., 900. - size);
                    self.state.data["petPosition"] = json!({"x":self.pet_x/1500.});
                    self.changed();
                }
            });
        regions.push(area.response.rect);
    }
}
impl eframe::App for WidgetApp {
    fn clear_color(&self, _: &Visuals) -> [f32; 4] {
        [0., 0., 0., 0.]
    }
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        while let Ok(cmd) = self.rx.try_recv() {
            match cmd.as_str() {
                "quit" => self.quit = true,
                "settings" => self.settings_open = true,
                _ => {}
            }
        }
        while let Ok(event) = tray_icon::menu::MenuEvent::receiver().try_recv() {
            if Some(&event.id) == self.tray_settings.as_ref() {
                self.settings_open = true;
            }
            if Some(&event.id) == self.tray_quit.as_ref() {
                self.quit = true;
            }
        }
        while let Ok(event) = tray_icon::TrayIconEvent::receiver().try_recv() {
            if matches!(event, tray_icon::TrayIconEvent::DoubleClick { .. }) {
                self.settings_open = true;
            }
        }
        if ctx.input(|i| i.viewport().close_requested()) {
            self.quit = true;
        }
        if self.smoke && self.started.elapsed() > Duration::from_secs(12) {
            let (m, _) = self.metrics.snapshot();
            let photo_loaded = matches!(
                ctx.try_load_texture(
                    &uri(platform::assets()
                        .join("pet/standing.png")
                        .to_string_lossy()
                        .as_ref()),
                    TextureOptions::LINEAR,
                    load::SizeHint::Height(240)
                ),
                Ok(load::TexturePoll::Ready { .. })
            );
            let status = json!({"version":VERSION,"runtime":"Rust","rendered":true,"cpu":m.cpu,"ramTotal":m.ram_total,"catalogAlbums":self.catalog.albums.len(),"layout":self.smoke_layout,"petImageLoaded":photo_loaded});
            let _ = fs::write(
                self.state.directory.join("smoke-result.json"),
                status.to_string(),
            );
            self.quit = true;
        }
        if self.quit {
            let _ = self.state.save();
            desktop::icons(false);
            if let Some(h) = self.hwnd.take() {
                desktop::detach(h);
            }
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        let font = self.state.string("fontPreset");
        if font != self.font_preset {
            let mut fonts = FontDefinitions::default();
            let path = platform::assets().join(if font == "soft" {
                "fonts/Jua-Regular.ttf"
            } else {
                "fonts/NanumSquareRoundR.ttf"
            });
            if let Ok(bytes) = fs::read(path) {
                fonts
                    .font_data
                    .insert("hanroro".into(), Arc::new(FontData::from_owned(bytes)));
                fonts
                    .families
                    .entry(FontFamily::Proportional)
                    .or_default()
                    .insert(0, "hanroro".into());
                ctx.set_fonts(fonts);
            }
            self.font_preset = font;
        }
        let night = self.state.string("theme") == "night";
        ctx.set_visuals(if night {
            Visuals::dark()
        } else {
            Visuals::light()
        });
        let accent = color(
            &self.state.string("accentColor"),
            C::from_rgb(237, 184, 180),
        );
        ctx.style_mut(|s| {
            s.visuals.selection.bg_fill = accent;
            s.visuals.widgets.active.bg_fill = accent;
        });
        let screen = ctx.input(|i| i.content_rect());
        let scale = (screen.width() / 1600.).min(screen.height() / 900.);
        if self.hwnd.is_none() {
            self.hwnd = desktop::attach(TITLE);
        }
        if self.native_tick.elapsed() > Duration::from_millis(750) {
            if let Some(h) = self.hwnd {
                desktop::sync(h);
                desktop::move_to_screen(h, &self.state.string("screen"));
                desktop::ensure_composition(h);
                if self.smoke {
                    let v = desktop::transparency_status(h);
                    log::info!("Native composition readiness: {v}");
                    if v["verified"] == true {
                        let tmp = self.state.directory.join("native-ready.tmp");
                        if fs::write(&tmp, v.to_string()).is_ok() {
                            let _ = fs::rename(tmp, self.state.directory.join("native-ready.json"));
                        }
                    }
                }
            }
            desktop::icons(self.state.flag("hideDesktopIcons"));
            if let Some(w) = &mut self.library {
                let p = self.state.placement("player");
                w.send(json!({"action":"bounds","x":(p.x+18.*p.scale)*scale,"y":(p.y+50.*p.scale)*scale,"width":312.*p.scale*scale,"height":185.*p.scale*scale,"ppp":ctx.pixels_per_point(),"visible":p.visible}));
            }
            self.native_tick = Instant::now();
        }
        if self.save_tick.elapsed() > Duration::from_secs(30) {
            if self.state.flag("updatesAutoCheck") {
                self.updates.check();
            }
            self.save_tick = Instant::now();
        }
        if !self.initial_update && self.started.elapsed() > Duration::from_millis(1500) {
            self.initial_update = true;
            if self.state.flag("updatesAutoCheck") {
                self.updates.check();
            }
        }
        if self.state.finish_timer(stamp()) {
            self.alarm();
            self.changed();
        }
        if let Some(w) = &mut self.library {
            if !w.alive() {
                self.library = None;
                self.library_title.clear();
            }
        }
        self.wallpaper_tick(ctx);
        if let Some((old, next, started)) = &self.fade {
            let duration = (self.state.number("photoTransitionMs") / 1000.).max(0.15) as f32;
            let progress = (started.elapsed().as_secs_f32() / duration).clamp(0., 1.);
            if progress >= 1. {
                ctx.forget_image(&uri(old));
                self.fade = None;
            } else {
                Area::new(Id::new("photo-fade"))
                    .fixed_pos([0., 0.])
                    .order(Order::Background)
                    .interactable(false)
                    .show(ctx, |ui| {
                        let rect = Rect::from_min_size(Pos2::ZERO, screen.size());
                        Image::new(uri(old))
                            .fit_to_exact_size(screen.size())
                            .maintain_aspect_ratio(false)
                            .paint_at(ui, rect);
                        Image::new(uri(next))
                            .fit_to_exact_size(screen.size())
                            .maintain_aspect_ratio(false)
                            .tint(C::from_white_alpha((progress * 255.) as u8))
                            .paint_at(ui, rect);
                    });
            }
        }
        let cover = self.media.snapshot().0.cover;
        if cover != self.last_cover {
            if !self.last_cover.is_empty() {
                ctx.forget_image(&uri(&self.last_cover));
            }
            self.last_cover = cover;
        }
        let mut regions = vec![];
        let opacity = self.state.number("widgetOpacity");
        let base = color(
            &self.state.string("widgetColor"),
            if night {
                C::from_rgb(34, 43, 53)
            } else {
                C::from_rgb(255, 245, 238)
            },
        )
        .gamma_multiply(opacity as f32);
        self.smoke_layout.clear();
        for (key, title, _, size) in widget_specs() {
            let mut p = self.state.placement(key);
            if !p.visible {
                continue;
            }
            let id = Id::new(key);
            let transform = emath::TSTransform::from_scaling(scale * p.scale);
            ctx.set_transform_layer(LayerId::new(Order::Middle, id), transform);
            let area = Area::new(id)
                // Area clipping and dragging must use the same logical coordinates as its layer.
                .constrain_to(transform.inverse() * screen)
                .current_pos(pos2(p.x / p.scale, p.y / p.scale))
                .movable(self.editing)
                .order(Order::Middle)
                .show(ctx, |ui| {
                    let bg = color(&p.color, base);
                    Frame::new()
                        .fill(bg)
                        .corner_radius(20)
                        .inner_margin(18)
                        .stroke(Stroke::new(
                            1_f32,
                            if night {
                                C::from_white_alpha(28)
                            } else {
                                C::from_black_alpha(18)
                            },
                        ))
                        .show(ui, |ui| {
                            ui.set_min_size(vec2(
                                (size[0] - 36.).max(150.),
                                (size[1] - 36.).max(40.),
                            ));
                            ui.set_max_width((size[0] - 36.).max(150.));
                            ui.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
                            if key != "clock" && key != "visualizer" && key != "dock" {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(title).size(13.).strong());
                                    if self.editing && ui.small_button("숨기기").clicked() {
                                        p.visible = false;
                                        self.changed();
                                    }
                                });
                                ui.add_space(8.);
                            }
                            self.card(key, ui, ctx);
                        });
                });
            let pos = area.response.rect.min;
            let rendered = transform * area.response.rect;
            if self.smoke {
                self.smoke_layout.push(json!({"key":key,"left":rendered.left(),"top":rendered.top(),"right":rendered.right(),"bottom":rendered.bottom()}));
            }
            regions.push(rendered);
            if self.editing && (p.x - pos.x * p.scale).abs() + (p.y - pos.y * p.scale).abs() > 0.5 {
                p.x = (pos.x * p.scale).max(0.);
                p.y = (pos.y * p.scale).max(0.);
                self.changed();
            }
            self.state.data["widgets"][key] = serde_json::to_value(p).unwrap();
        }
        // Decorative objects share the same renderer; they do not create native windows.
        let mut decorations = self.state.array("decorations");
        for (index, item) in decorations.iter_mut().enumerate() {
            let kind = item["kind"].as_str().unwrap_or("chair");
            let path = if let Some(p) = item["image"].as_str().filter(|s| !s.is_empty()) {
                PathBuf::from(p)
            } else {
                platform::assets().join(format!("furniture/{kind}.svg"))
            };
            let x = item["x"].as_f64().unwrap_or(500.) as f32;
            let y = item["y"].as_f64().unwrap_or(500.) as f32;
            let size = item["scale"].as_f64().unwrap_or(1.) as f32 * scale;
            let w = item["width"].as_f64().unwrap_or(200.) as f32 * size;
            let h = item["height"].as_f64().unwrap_or(200.) as f32 * size;
            let area = Area::new(Id::new(("decor", index)))
                .current_pos([x * scale, y * scale])
                .movable(self.editing && !item["locked"].as_bool().unwrap_or(false))
                .order(Order::Background)
                .show(ctx, |ui| {
                    let mut angle = item["rotation"].as_f64().unwrap_or(0.) as f32
                        * std::f32::consts::PI
                        / 180.;
                    if self.state.flag("motion")
                        && item["animate"].as_bool().unwrap_or(true)
                        && (kind.contains("pendant")
                            || kind.contains("hanging")
                            || kind.contains("light"))
                    {
                        angle += (self.started.elapsed().as_secs_f32() * 1.4).sin() * 0.025;
                    }
                    let uv = if item["flipped"].as_bool().unwrap_or(false) {
                        Rect::from_min_max(pos2(1., 0.), pos2(0., 1.))
                    } else {
                        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.))
                    };
                    ui.add(
                        Image::new(uri(&path.to_string_lossy()))
                            .fit_to_exact_size(vec2(w, h))
                            .uv(uv)
                            .rotate(angle, vec2(0.5, 0.5)),
                    );
                });
            if self.editing {
                regions.push(area.response.rect);
                item["x"] = json!(area.response.rect.min.x / scale);
                item["y"] = json!(area.response.rect.min.y / scale);
            }
        }
        self.state.set("decorations", json!(decorations));
        self.pet(ctx, scale, &mut regions);
        if self.settings_open {
            self.settings(ctx);
        }
        if !self.notice.is_empty() && self.notice_at.elapsed() < Duration::from_secs(7) {
            let a = Area::new(Id::new("toast"))
                .fixed_pos([24., screen.bottom() - 80.])
                .order(Order::Foreground)
                .show(ctx, |ui| {
                    Frame::popup(ui.style()).show(ui, |ui| {
                        ui.label(&self.notice);
                    });
                });
            regions.push(a.response.rect);
        }
        let update = self.updates.state.lock().unwrap().clone();
        if let Some(feed) = &update.feed {
            if self.dismissed_update != feed.version {
                let version = feed.version.clone();
                let origin =
                    ctx.input(|i| i.viewport().outer_rect.map(|r| r.min).unwrap_or_default());
                ctx.show_viewport_immediate(
                    ViewportId(Id::new("update-viewport")),
                    ViewportBuilder::default()
                        .with_title("한로로 위젯 업데이트")
                        .with_inner_size([340., 145.])
                        .with_position([origin.x + 24., origin.y + screen.bottom() - 175.])
                        .with_decorations(false)
                        .with_always_on_top()
                        .with_taskbar(false)
                        .with_active(false),
                    |ctx, _| {
                        CentralPanel::default().show(ctx, |ui| {
                            ui.label(
                                RichText::new(format!("한로로 위젯 {version} 업데이트")).strong(),
                            );
                            ui.label(&update.status);
                            ui.horizontal(|ui| {
                                if ui.button("업데이트 보기").clicked() {
                                    self.settings_tab = 9;
                                    self.settings_open = true;
                                }
                                if ui.button("나중에").clicked() {
                                    self.dismissed_update = version.clone();
                                }
                            });
                        });
                    },
                );
            }
            if self.state.flag("updatesAutoInstall") && update.installer.is_none() && !update.busy {
                self.updates.download();
            }
        }
        let ppp = ctx.pixels_per_point();
        let origin = ctx.input(|i| i.viewport().outer_rect.map(|r| r.min).unwrap_or_default());
        desktop::hit_regions(
            regions
                .into_iter()
                .map(|r| {
                    [
                        ((r.left() + origin.x) * ppp) as i32,
                        ((r.top() + origin.y) * ppp) as i32,
                        ((r.right() + origin.x) * ppp) as i32,
                        ((r.bottom() + origin.y) * ppp) as i32,
                    ]
                })
                .collect(),
        );
        if let Some(h) = self.hwnd {
            desktop::text_input(h, ctx.wants_keyboard_input());
        }
        if self
            .dirty
            .is_some_and(|t| t.elapsed() > Duration::from_millis(500))
        {
            if let Err(e) = self.state.save() {
                log::error!("Save settings: {e}");
            }
            self.metrics
                .send(&json!({"action":"configure","audio":self.state.flag("audioReactive")}));
            self.dirty = None;
        }
        self.last_frame = Instant::now();
        ctx.request_repaint_after(Duration::from_secs_f64(
            1. / self.state.number("fps").clamp(15., 60.),
        ));
    }
    fn on_exit(&mut self) {
        let _ = self.state.save();
        desktop::icons(false);
        if let Some(h) = self.hwnd.take() {
            desktop::detach(h);
        }
        if let Some(c) = &mut self.wallpaper {
            let _ = c.kill();
            let _ = c.wait();
        }
        log::info!("Shutdown finished");
    }
}
