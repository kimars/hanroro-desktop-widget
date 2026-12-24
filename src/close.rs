#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)]
mod installation;
fn main() {
    #[cfg(windows)]
    {
        let dir = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default())
            .join("Mars/HanroroDesktop");
        if let Err(e) = installation::close_installed(&dir) {
            eprintln!("{e:#}");
            std::process::exit(1);
        }
    }
}
