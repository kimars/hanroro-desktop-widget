#![cfg_attr(windows, windows_subsystem = "windows")]
fn main() {
    #[cfg(windows)]
    if let Err(error) = hanroro_widget::platform::run() {
        log::error!("{error:#}");
        if std::env::args().any(|a| {
            a.ends_with("-worker")
                || matches!(
                    a.as_str(),
                    "--web-widget"
                        | "--web-probe"
                        | "--media-probe"
                        | "--self-test"
                        | "--smoke-run"
                )
        }) {
            eprintln!("{error:#}");
        } else {
            hanroro_widget::platform::report_error(&format!("{error:#}"));
        }
        std::process::exit(1);
    }
    #[cfg(not(windows))]
    eprintln!("한로로 위젯은 Windows 10/11에서 실행합니다.");
}
