use anyhow::Result;
use std::{
    path::Path,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, AtomicIsize, Ordering},
    },
};
use windows::Win32::System::Diagnostics::Debug::MessageBeep;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::{
    Win32::{
        Foundation::*,
        System::{Com::*, Registry::*},
        UI::{
            Shell::{DWPOS_FILL, DWPOS_FIT, DesktopWallpaper, IDesktopWallpaper, ShellExecuteW},
            WindowsAndMessaging::*,
        },
    },
    core::{BOOL, HSTRING, PCWSTR, w},
};
static REGIONS: OnceLock<Mutex<Vec<[i32; 4]>>> = OnceLock::new();
static PREVIOUS: AtomicIsize = AtomicIsize::new(0);
static ALLOW_Z: AtomicBool = AtomicBool::new(false);
static INPUT: AtomicBool = AtomicBool::new(false);
unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if msg == WM_NCHITTEST {
            let x = (l.0 as i16) as i32;
            let y = ((l.0 >> 16) as i16) as i32;
            let regions = REGIONS.get_or_init(Default::default).lock().unwrap();
            if !regions
                .iter()
                .any(|r| x >= r[0] && y >= r[1] && x < r[2] && y < r[3])
            {
                return LRESULT(HTTRANSPARENT as isize);
            }
        }
        if msg == WM_MOUSEACTIVATE && !INPUT.load(Ordering::Relaxed) {
            return LRESULT(MA_NOACTIVATE as isize);
        }
        if msg == WM_WINDOWPOSCHANGING && l.0 != 0 && !ALLOW_Z.load(Ordering::Relaxed) {
            let p = &mut *(l.0 as *mut WINDOWPOS);
            p.flags |= SWP_NOZORDER;
        }
        let previous = PREVIOUS.load(Ordering::Relaxed);
        if previous != 0 {
            CallWindowProcW(
                Some(std::mem::transmute::<
                    isize,
                    unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
                >(previous)),
                hwnd,
                msg,
                w,
                l,
            )
        } else {
            DefWindowProcW(hwnd, msg, w, l)
        }
    }
}
pub fn attach(title: &str) -> Option<HWND> {
    attach_surface(title, true)
}
pub fn attach_qt(title: &str) -> Option<HWND> {
    attach_surface(title, false)
}
fn attach_surface(title: &str, direct_composition: bool) -> Option<HWND> {
    unsafe {
        let hwnd = FindWindowW(None, &HSTRING::from(title)).ok()?;
        let progman = FindWindowW(w!("Progman"), None).ok()?;
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(
            hwnd,
            GWL_EXSTYLE,
            (ex | WS_EX_TOOLWINDOW.0 as isize
                | WS_EX_NOACTIVATE.0 as isize
                | if direct_composition {
                    WS_EX_NOREDIRECTIONBITMAP.0 as isize
                } else {
                    0
                })
                & !(WS_EX_APPWINDOW.0 as isize),
        );
        log::info!("DirectComposition desktop surface attached hwnd={hwnd:?}");
        SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, progman.0 as isize);
        let prev = SetWindowLongPtrW(hwnd, GWLP_WNDPROC, procedure as *const () as isize);
        PREVIOUS.store(prev, Ordering::Relaxed);
        Some(hwnd)
    }
}
pub fn detach(hwnd: HWND) {
    unsafe {
        let prev = PREVIOUS.swap(0, Ordering::Relaxed);
        if prev != 0 {
            SetWindowLongPtrW(hwnd, GWLP_WNDPROC, prev);
        }
        SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, 0);
    }
}
pub fn hit_regions(regions: Vec<[i32; 4]>) {
    *REGIONS.get_or_init(Default::default).lock().unwrap() = regions;
}
pub fn text_input(hwnd: HWND, enabled: bool) {
    if INPUT.swap(enabled, Ordering::Relaxed) != enabled {
        unsafe {
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(
                hwnd,
                GWL_EXSTYLE,
                if enabled {
                    ex & !(WS_EX_NOACTIVATE.0 as isize)
                } else {
                    ex | WS_EX_NOACTIVATE.0 as isize
                },
            );
            if enabled {
                let _ = SetForegroundWindow(hwnd);
                let _ = SetFocus(Some(hwnd));
            }
        }
    }
}
pub fn sync(hwnd: HWND) {
    sync_surface(hwnd, true)
}
pub fn sync_qt(hwnd: HWND) {
    sync_surface(hwnd, false)
}
fn sync_surface(hwnd: HWND, direct_composition: bool) {
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        if direct_composition && ex & WS_EX_NOREDIRECTIONBITMAP.0 as isize == 0 {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | WS_EX_NOREDIRECTIONBITMAP.0 as isize);
        }
        if let Ok(progman) = FindWindowW(w!("Progman"), None) {
            let root = progman;
            if let Ok(previous) = GetWindow(root, GW_HWNDPREV) {
                if previous != hwnd {
                    ALLOW_Z.store(true, Ordering::Relaxed);
                    let _ = SetWindowPos(
                        hwnd,
                        Some(previous),
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                    ALLOW_Z.store(false, Ordering::Relaxed);
                }
            }
        }
    }
}
fn icon_view() -> Option<HWND> {
    unsafe {
        let p = FindWindowW(w!("Progman"), None).ok()?;
        let def = FindWindowExW(Some(p), None, w!("SHELLDLL_DefView"), None).ok()?;
        FindWindowExW(Some(def), None, w!("SysListView32"), None).ok()
    }
}
pub fn icons(hidden: bool) {
    if let Some(h) = icon_view() {
        unsafe {
            let _ = ShowWindow(h, if hidden { SW_HIDE } else { SW_SHOWNOACTIVATE });
        }
    }
}
pub fn open(target: &str) {
    let app = target
        .strip_prefix("app:")
        .filter(|s| !s.is_empty() && s.len() < 2048 && !s.contains(['\r', '\n', '\0']))
        .map(|s| format!("shell:AppsFolder\\{s}"));
    let value = match target {
        "special:recycle" => "shell:RecycleBinFolder",
        "special:downloads" => "shell:Downloads",
        "special:documents" => "shell:Personal",
        _ => app.as_deref().unwrap_or(target),
    };
    if value.starts_with("action:") {
        return;
    }
    unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(value),
            None,
            None,
            SW_SHOWNORMAL,
        );
    }
}
pub fn autostart(enabled: bool) -> Result<()> {
    unsafe {
        let mut key = HKEY::default();
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        )
        .ok()?;
        let result = if enabled {
            let text = format!("\"{}\"", std::env::current_exe()?.display());
            let wide: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
            let bytes = std::slice::from_raw_parts(wide.as_ptr().cast::<u8>(), wide.len() * 2);
            RegSetValueExW(key, w!("HanroroDesktop"), None, REG_SZ, Some(bytes)).ok()
        } else {
            let _ = RegDeleteValueW(key, w!("HanroroDesktop"));
            Ok(())
        };
        let _ = RegCloseKey(key);
        result?;
    }
    Ok(())
}
pub fn wallpaper(path: &Path, directory: &Path, fit: bool, screen_name: &str) -> Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let result = (|| -> Result<()> {
            let desktop: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
            let count = desktop.GetMonitorDevicePathCount()?;
            anyhow::ensure!(count > 0, "모니터를 찾지 못했습니다.");
            let screens = monitors();
            let requested = screens
                .iter()
                .find(|m| m.name == screen_name)
                .or_else(|| screens.iter().find(|m| m.rect[0] == 0 && m.rect[1] == 0))
                .or_else(|| screens.first());
            let center = requested
                .map(|m| ((m.rect[0] + m.rect[2]) / 2, (m.rect[1] + m.rect[3]) / 2))
                .unwrap_or((0, 0));
            let mut nearest = (i64::MAX, 0);
            for index in 0..count {
                let id = desktop.GetMonitorDevicePathAt(index)?;
                let rect = desktop.GetMonitorRECT(PCWSTR(id.0))?;
                let distance = (((rect.left + rect.right) / 2 - center.0) as i64).abs()
                    + (((rect.top + rect.bottom) / 2 - center.1) as i64).abs();
                CoTaskMemFree(Some(id.0.cast()));
                if distance < nearest.0 {
                    nearest = (distance, index);
                }
            }
            let monitor = desktop.GetMonitorDevicePathAt(nearest.1)?;
            let backup = directory.join("previous-wallpaper-rust.json");
            let mut records:serde_json::Value=std::fs::read(&backup).ok().or_else(||std::fs::read(directory.join("previous-wallpaper.json")).ok()).and_then(|b|serde_json::from_slice(&b).ok()).unwrap_or_else(||serde_json::json!({"wallpapers":{},"position":desktop.GetPosition().map(|p|p.0).unwrap_or(4)}));
            if !records["wallpapers"].is_object() {
                records = serde_json::json!({"wallpapers":{},"position":4});
            }
            let key = monitor.to_string()?;
            if records["wallpapers"].get(&key).is_none() {
                let previous = desktop.GetWallpaper(PCWSTR(monitor.0))?;
                records["wallpapers"][&key] = serde_json::json!(previous.to_string()?);
                CoTaskMemFree(Some(previous.0.cast()));
            }
            std::fs::write(&backup, serde_json::to_vec(&records)?)?;
            desktop.SetPosition(if fit { DWPOS_FIT } else { DWPOS_FILL })?;
            desktop.SetWallpaper(
                PCWSTR(monitor.0),
                &HSTRING::from(path.to_string_lossy().as_ref()),
            )?;
            CoTaskMemFree(Some(monitor.0.cast()));
            Ok(())
        })();
        CoUninitialize();
        result
    }
}
pub fn restore(directory: &Path) -> Result<()> {
    let path = directory.join("previous-wallpaper-rust.json");
    if !path.exists() {
        return Ok(());
    }
    let value: serde_json::Value = serde_json::from_slice(&std::fs::read(&path)?)?;
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let result = (|| -> Result<()> {
            let d: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
            if let Some(rows) = value["wallpapers"].as_object() {
                for (monitor, image) in rows {
                    if let Some(image) = image.as_str() {
                        d.SetWallpaper(&HSTRING::from(monitor), &HSTRING::from(image))?;
                    }
                }
            } else if let (Some(m), Some(p)) = (value["monitor"].as_str(), value["path"].as_str()) {
                d.SetWallpaper(&HSTRING::from(m), &HSTRING::from(p))?;
            }
            if let Some(p) = value["position"].as_i64() {
                d.SetPosition(windows::Win32::UI::Shell::DESKTOP_WALLPAPER_POSITION(
                    p as i32,
                ))?;
            }
            Ok(())
        })();
        CoUninitialize();
        result?;
    }
    Ok(())
}
pub fn media_wake(source: &str) {
    unsafe extern "system" fn callback(hwnd: HWND, param: LPARAM) -> BOOL {
        unsafe {
            let needle = &*(param.0 as *const String);
            let mut text = [0u16; 512];
            GetWindowTextW(hwnd, &mut text);
            let title = String::from_utf16_lossy(&text).to_lowercase();
            if title.contains(needle.as_str()) {
                let _ = PostMessageW(
                    Some(hwnd),
                    WM_APPCOMMAND,
                    WPARAM(0),
                    LPARAM((46isize) << 16),
                );
            }
            BOOL(1)
        }
    }
    let needle = crate::protocol::provider(source).to_lowercase();
    unsafe {
        let _ = EnumWindows(Some(callback), LPARAM(&needle as *const String as isize));
    }
}
pub fn alarm(file: &str, volume: f64) {
    let file = file.to_string();
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        if file.is_empty() {
            unsafe {
                let _ = MessageBeep(windows::Win32::UI::WindowsAndMessaging::MB_OK);
            }
        } else {
            let play = (|| -> windows::core::Result<()> {
                let p = windows::Media::Playback::MediaPlayer::new()?;
                let url = url::Url::from_file_path(&file).map_err(|_| {
                    windows::core::Error::from_hresult(windows::core::HRESULT(-2147024809))
                })?;
                let uri = windows::Foundation::Uri::CreateUri(&HSTRING::from(url.as_str()))?;
                let source = windows::Media::Core::MediaSource::CreateFromUri(&uri)?;
                p.SetSource(&source)?;
                p.SetVolume(volume.clamp(0., 1.))?;
                p.Play()?;
                std::thread::sleep(std::time::Duration::from_secs(20));
                p.Close()?;
                Ok(())
            })();
            if let Err(e) = play {
                log::warn!("Alarm: {e}");
            }
        }
        unsafe {
            CoUninitialize();
        }
    });
}

pub fn transparency_status(hwnd: HWND) -> serde_json::Value {
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        serde_json::json!({"hwnd":hwnd.0 as usize,"renderer":"DirectComposition","styles":ex,"verified":IsWindow(Some(hwnd)).as_bool()})
    }
}

#[derive(Clone, Debug)]
pub struct Monitor {
    pub name: String,
    pub rect: [i32; 4],
}
pub fn monitors() -> Vec<Monitor> {
    use windows::Win32::Graphics::Gdi::*;
    unsafe extern "system" fn collect(
        monitor: HMONITOR,
        _: HDC,
        _: *mut RECT,
        param: LPARAM,
    ) -> BOOL {
        unsafe {
            let rows = &mut *(param.0 as *mut Vec<Monitor>);
            let mut info = MONITORINFOEXW::default();
            info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
            if GetMonitorInfoW(monitor, &mut info.monitorInfo).as_bool() {
                let end = info
                    .szDevice
                    .iter()
                    .position(|c| *c == 0)
                    .unwrap_or(info.szDevice.len());
                let r = info.monitorInfo.rcMonitor;
                rows.push(Monitor {
                    name: String::from_utf16_lossy(&info.szDevice[..end]),
                    rect: [r.left, r.top, r.right, r.bottom],
                });
            }
            BOOL(1)
        }
    }
    let mut rows = vec![];
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(collect),
            LPARAM(&mut rows as *mut Vec<Monitor> as isize),
        );
    }
    rows
}
pub fn move_to_screen(hwnd: HWND, name: &str) {
    if let Some(m) = monitors().into_iter().find(|m| m.name == name) {
        unsafe {
            let mut r = RECT::default();
            if GetWindowRect(hwnd, &mut r).is_ok() && [r.left, r.top, r.right, r.bottom] == m.rect {
                return;
            }
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetWindowPos(
                hwnd,
                None,
                m.rect[0],
                m.rect[1],
                m.rect[2] - m.rect[0],
                m.rect[3] - m.rect[1],
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }
}

pub fn ensure_composition(hwnd: HWND) {
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        if direct_composition && ex & WS_EX_NOREDIRECTIONBITMAP.0 as isize == 0 {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | WS_EX_NOREDIRECTIONBITMAP.0 as isize);
        }
    }
}

pub fn show_desktop() {
    unsafe {
        if let Ok(tray) = FindWindowW(w!("Shell_TrayWnd"), None) {
            let _ = PostMessageW(Some(tray), WM_COMMAND, WPARAM(419), LPARAM(0));
        }
    }
}

pub fn attach_auxiliary(hwnd: HWND) {
    unsafe {
        if let Ok(progman) = FindWindowW(w!("Progman"), None) {
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(
                hwnd,
                GWL_EXSTYLE,
                (ex | WS_EX_TOOLWINDOW.0 as isize | WS_EX_NOACTIVATE.0 as isize)
                    & !(WS_EX_APPWINDOW.0 as isize),
            );
            SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, progman.0 as isize);
            if let Ok(previous) = GetWindow(progman, GW_HWNDPREV) {
                let _ = SetWindowPos(
                    hwnd,
                    Some(previous),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
    }
}
