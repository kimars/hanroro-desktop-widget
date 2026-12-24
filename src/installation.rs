use anyhow::Result;
use serde_json::json;
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    net::TcpStream,
    path::Path,
    time::Duration,
};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
fn ipc(dir: &Path, action: &str) -> bool {
    let Ok(b) = fs::read(dir.join("rust-instance.json")) else {
        return false;
    };
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(&b) else {
        return false;
    };
    let Some(port) = v["port"].as_u64() else {
        return false;
    };
    if let Ok(mut s) = TcpStream::connect_timeout(
        &format!("127.0.0.1:{port}").parse().unwrap(),
        Duration::from_millis(300),
    ) {
        return writeln!(s, "{}", json!({"token":v["token"],"action":action})).is_ok();
    }
    false
}
pub fn close_installed(dir: &Path) -> Result<()> {
    let value: serde_json::Value = fs::read(dir.join("rust-instance.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    if ipc(dir, "quit") {
        if let Some(pid) = value["pid"].as_u64() {
            unsafe {
                use windows::Win32::System::Threading::*;
                if let Ok(process) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid as u32) {
                    let wait = WaitForSingleObject(process, 12000);
                    let _ = CloseHandle(process);
                    anyhow::ensure!(
                        wait == windows::Win32::Foundation::WAIT_OBJECT_0,
                        "위젯을 종료한 뒤 다시 설치해주세요."
                    );
                }
            }
        }
        return Ok(());
    }
    // Previous installers used Qt's local pipe. Ask that exact profile to quit;
    // never terminate unrelated pythonw processes.
    use sha2::{Digest, Sha256};
    let hash = format!(
        "{:x}",
        Sha256::digest(dir.to_string_lossy().replace('/', "\\").as_bytes())
    );
    let name = format!(r"\\.\pipe\hanroro-{}", &hash[..16]);
    match fs::OpenOptions::new().read(true).write(true).open(&name) {
        Ok(mut pipe) => {
            use std::os::windows::io::AsRawHandle;
            let handle = HANDLE(pipe.as_raw_handle());
            let mut pid = 0;
            let _ = unsafe {
                windows::Win32::System::Pipes::GetNamedPipeServerProcessId(handle, &mut pid)
            };
            pipe.write_all(b"quit")?;
            drop(pipe);
            if pid != 0 {
                unsafe {
                    use windows::Win32::System::Threading::*;
                    if let Ok(process) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
                        let wait = WaitForSingleObject(process, 12000);
                        let _ = CloseHandle(process);
                        anyhow::ensure!(
                            wait == windows::Win32::Foundation::WAIT_OBJECT_0,
                            "이전 위젯을 종료한 뒤 다시 설치해주세요."
                        );
                    }
                }
            }
            Ok(())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}
