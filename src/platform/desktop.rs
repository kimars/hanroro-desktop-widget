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
    unsafe {
        let hwnd = FindWindowW(None, &HSTRING::from(title)).ok()?;
        let progman = FindWindowW(w!("Progman"), None).ok()?;
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(
            hwnd,
            GWL_EXSTYLE,
            (ex | WS_EX_TOOLWINDOW.0 as isize
                | WS_EX_NOACTIVATE.0 as isize
                | WS_EX_LAYERED.0 as isize)
                & !(WS_EX_APPWINDOW.0 as isize),
        );
        if let Err(e) = SetLayeredWindowAttributes(hwnd, COLORREF(0x00030201), 255, LWA_COLORKEY) {
            log::warn!(
                "Desktop transparency setup failed: {e}; hwnd={:?} ex={:x}",
                hwnd,
                GetWindowLongPtrW(hwnd, GWL_EXSTYLE)
            );
            return None;
        }
        log::info!("Desktop transparency applied hwnd={hwnd:?}");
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
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        if ex & WS_EX_LAYERED.0 as isize == 0 {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | WS_EX_LAYERED.0 as isize);
        }
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0x00030201), 255, LWA_COLORKEY);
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
    let value = match target {
        "special:recycle" => "shell:RecycleBinFolder",
        "special:downloads" => "shell:Downloads",
        "special:documents" => "shell:Personal",
        _ => target,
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
pub fn wallpaper(path: &Path, directory: &Path, fit: bool, screen_index: u32) -> Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let result = (|| -> Result<()> {
            let desktop: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
            let count = desktop.GetMonitorDevicePathCount()?;
            let index = screen_index.min(count.saturating_sub(1));
            let monitor = desktop.GetMonitorDevicePathAt(index)?;
            let backup = directory.join("previous-wallpaper-rust.json");
            if !backup.exists() {
                let prev = desktop.GetWallpaper(PCWSTR(monitor.0))?;
                let value = prev.to_string()?;
                CoTaskMemFree(Some(prev.0.cast()));
                std::fs::write(
                    &backup,
                    serde_json::to_vec(
                        &serde_json::json!({"monitor":monitor.to_string()?,"path":value}),
                    )?,
                )?;
            }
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
            d.SetWallpaper(
                &HSTRING::from(value["monitor"].as_str().unwrap_or("")),
                &HSTRING::from(value["path"].as_str().unwrap_or("")),
            )?;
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
        let mut key = COLORREF::default();
        let mut alpha = 0u8;
        let mut flags = LAYERED_WINDOW_ATTRIBUTES_FLAGS::default();
        let ok =
            GetLayeredWindowAttributes(hwnd, Some(&mut key), Some(&mut alpha), Some(&mut flags))
                .is_ok();
        serde_json::json!({"hwnd":hwnd.0 as usize,"colorKey":key.0,"alpha":alpha,"flags":flags.0,"verified":ok&&key.0==0x00030201&&flags.0&LWA_COLORKEY.0!=0})
    }
}
