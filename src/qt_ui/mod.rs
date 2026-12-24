use cpp::cpp;
use qmetaobject::*;
use serde_json::{Value, json};
mod apps;
mod bridge;
mod clock;
mod controller;
mod native;
mod pet;
mod runtime;
mod settings;
pub use bridge::QtBridge;
cpp! {{
 #include <QtCore/QJsonDocument>
 #include <QtCore/QJsonArray>
 #include <QtGui/QFontDatabase>
 #include <QtCore/QDir>
 #include <QtQuick/QQuickWindow>
 #include <QtCore/QTimer>
}}
pub fn local_url(path: &std::path::Path) -> String {
    let path = QString::from(path.to_string_lossy().as_ref());
    cpp!(unsafe [path as "QString"] -> QString as "QString" {return QUrl::fromLocalFile(path).toString();}).to_string()
}
pub fn path_from_url(url: &str) -> String {
    let url = QString::from(url);
    cpp!(unsafe [url as "QString"] -> QString as "QString" {QUrl u(url);return u.isLocalFile()?u.toLocalFile():url;}).to_string()
}
pub fn json_to_variant(v: &Value) -> QVariant {
    let text = QString::from(json!([v]).to_string());
    cpp!(unsafe [text as "QString"] -> QVariant as "QVariant" { return QJsonDocument::fromJson(text.toUtf8()).array().at(0).toVariant(); })
}
pub fn json_to_map(v: &Value) -> QVariantMap {
    let var = json_to_variant(v);
    cpp!(unsafe [var as "QVariant"] -> QVariantMap as "QVariantMap" { return var.toMap(); })
}
pub fn json_to_list(v: &Value) -> QVariantList {
    let var = json_to_variant(v);
    cpp!(unsafe [var as "QVariant"] -> QVariantList as "QVariantList" { return var.toList(); })
}
pub fn variant_to_json(var: &QVariant) -> Value {
    let text = cpp!(unsafe [var as "const QVariant*"] -> QString as "QString" { return QString::fromUtf8(QJsonDocument::fromVariant(QVariantList{*var}).toJson(QJsonDocument::Compact)); });
    serde_json::from_str::<Value>(&text.to_string())
        .ok()
        .and_then(|mut a| a.as_array_mut().map(|a| a.remove(0)))
        .unwrap_or(Value::Null)
}
pub fn configure_environment() {
    cpp!(unsafe [] {
    #ifdef Q_OS_WIN
     if(qEnvironmentVariableIsEmpty("QT_QPA_PLATFORM"))qputenv("QT_QPA_PLATFORM","windows:fontengine=gdi");
    #endif
     if(qEnvironmentVariableIsEmpty("QT_QUICK_CONTROLS_STYLE"))qputenv("QT_QUICK_CONTROLS_STYLE","Basic");
     if(qgetenv("HANRORO_SOFTWARE")=="1")qputenv("QT_QUICK_BACKEND","software");
     });
}
pub fn run_preview() {
    configure_environment();
    #[cfg(windows)]
    if std::env::args().any(|s| {
        matches!(
            s.as_str(),
            "--media-worker" | "--metrics-worker" | "--wallpaper-worker"
        )
    }) {
        if let Err(e) = crate::platform::run() {
            eprintln!("{e:#}");
            std::process::exit(1);
        }
        return;
    }
    let exe_root = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let root = if exe_root.join("qml/OriginalWindow.qml").is_file() {
        exe_root
    } else {
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    };
    let directory = std::env::args()
        .skip_while(|s| s != "--data-dir")
        .nth(1)
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("hanroro-original-preview"));
    if let Err(error) = run_ui(directory, root.join("assets"), None, false, false) {
        eprintln!("{error:#}");
        std::process::exit(1);
    }
}
pub fn run_production(
    directory: std::path::PathBuf,
    rx: std::sync::mpsc::Receiver<String>,
    smoke: bool,
) -> anyhow::Result<()> {
    let assets = std::env::current_exe()?.parent().unwrap().join("assets");
    run_ui(directory, assets, Some(rx), true, smoke)
}
fn run_ui(
    directory: std::path::PathBuf,
    assets: std::path::PathBuf,
    rx: Option<std::sync::mpsc::Receiver<String>>,
    production: bool,
    smoke: bool,
) -> anyhow::Result<()> {
    cpp!(unsafe [] {QQuickWindow::setDefaultAlphaBuffer(true);});
    std::fs::create_dir_all(&directory)?;
    let mut engine = QmlEngine::new();
    clock::register();
    let version = QString::from(crate::model::VERSION);
    cpp!(unsafe [version as "QString"] {QCoreApplication::setApplicationVersion(version);QCoreApplication::setApplicationName("HanroroDesktop");});
    native::runtime_op(&json!({"op":"logging","directory":directory}));
    let root = assets.parent().unwrap().to_path_buf();
    let marker = directory.join("font-loading.json");
    if !marker.exists() && std::env::var("HANRORO_SKIP_CUSTOM_FONTS").as_deref() != Ok("1") {
        for name in [
            "NanumSquareRoundR.ttf",
            "NanumSquareRoundB.ttf",
            "Jua-Regular.ttf",
        ] {
            let path = assets.join("fonts").join(name);
            if !path.is_file() {
                continue;
            }
            std::fs::write(&marker, name)?;
            let font = QString::from(path.to_string_lossy().as_ref());
            cpp!(unsafe [font as "QString"] {QFontDatabase::addApplicationFont(font);});
            std::fs::remove_file(&marker)?;
        }
    }
    let bridge = QObjectBox::new(QtBridge::new(directory, assets.clone())?);
    {
        let pin = bridge.pinned();
        let mut b = pin.borrow_mut();
        b.controller.as_mut().unwrap().rx = rx;
        native::settings_op(b.get_cpp_object(), &json!({"op":"isOpen"}));
    }
    engine.set_object_property("bridge".into(), bridge.pinned());
    {
        let pin = bridge.pinned();
        let b = pin.borrow();
        native::settings_op(b.get_cpp_object(), &json!({"op":"isOpen"}));
    }
    engine.set_property(
        "uiFont".into(),
        QVariant::from(QString::from("NanumSquareRound")),
    );
    engine.set_property("handFont".into(), QVariant::from(QString::from("Jua")));
    engine.set_property("serifFont".into(), QVariant::from(QString::from("Georgia")));
    engine.load_file(
        root.join("qml/OriginalWindow.qml")
            .to_string_lossy()
            .as_ref()
            .into(),
    );
    anyhow::ensure!(
        native::runtime_op(&json!({"op":"rootInfo"})).is_object(),
        "위젯 화면을 불러오지 못했습니다."
    );
    if production {
        native::runtime_op(
            &json!({"op":"tray","assets":assets,"enabled":!smoke,"version":crate::model::VERSION}),
        );
        let pin = bridge.pinned();
        let mut b = pin.borrow_mut();
        b.dispatch("desktopMode", vec![]);
    }
    if let Some(path) = std::env::args()
        .skip_while(|x| x != "--render-settings")
        .nth(1)
    {
        let section = std::env::args()
            .skip_while(|x| x != "--section")
            .nth(1)
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        let pin = bridge.pinned();
        let mut b = pin.borrow_mut();
        settings::show(&mut b, section);
        native::settings_op(
            b.get_cpp_object(),
            &json!({"op":"resize","width":1220,"height":840}),
        );
        native::settings_op(b.get_cpp_object(), &json!({"op":"capture","path":path}));
    }
    if let Some(path) = std::env::args().skip_while(|x| x != "--render").nth(1) {
        let render = QString::from(path);
        cpp!(unsafe [render as "QString"] {QTimer::singleShot(2500,[render](){for(auto*w:QGuiApplication::allWindows())if(w->objectName()=="originalRoot")if(auto*q=qobject_cast<QQuickWindow*>(w)){q->grabWindow().save(render);break;}QCoreApplication::quit();});});
    }
    if std::env::args().any(|s| s == "--exercise") {
        let pin = bridge.pinned();
        let mut b = pin.borrow_mut();
        b.dispatch("uiValidation", vec![json!(0)]);
    }
    engine.exec();
    native::runtime_op(&json!({"op":"cleanup"}));
    drop(bridge);
    drop(engine);
    Ok(())
}

fn lists_equal(a: &QVariantList, b: &QVariantList) -> bool {
    cpp!(unsafe [a as "QVariantList const*",b as "QVariantList const*"] -> bool as "bool" {return *a==*b;})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qt_map_allocation_and_replacement_share_the_same_abi() {
        let old = json!({"visible":false,"version":"2.1.0","progress":0.25});
        let new = json!({"visible":true,"version":"2.1.0","progress":0.5});
        let mut map = json_to_map(&old);
        assert_eq!(variant_to_json(&QVariant::from(map.clone())), old);
        map = json_to_map(&new);
        assert_eq!(variant_to_json(&QVariant::from(map)), new);
    }
}
