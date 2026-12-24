use serde_json::{Value, json};
use std::collections::BTreeMap;
pub fn collect() -> Value {
    let mut rows = BTreeMap::<String, Value>::new();
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let result=std::process::Command::new("powershell.exe").args(["-NoProfile","-NonInteractive","-Command","[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new(); Get-StartApps | Select-Object Name,AppID | ConvertTo-Json -Compress"]).creation_flags(crate::platform::NO_WINDOW).output();
        if let Ok(result) = result {
            if result.status.success() {
                if let Ok(value) = serde_json::from_str::<Value>(
                    String::from_utf8_lossy(&result.stdout).trim_start_matches('\u{feff}'),
                ) {
                    let values = if let Some(a) = value.as_array() {
                        a.clone()
                    } else {
                        vec![value]
                    };
                    for v in values {
                        if let (Some(name), Some(id)) = (v["Name"].as_str(), v["AppID"].as_str()) {
                            if !name.trim().is_empty()
                                && !id.is_empty()
                                && id.len() < 2048
                                && !id.contains(['\n', '\r', '\0'])
                            {
                                rows.insert(
                                    name.to_lowercase(),
                                    json!({"name":name,"target":format!("app:{id}"),"path":""}),
                                );
                            }
                        }
                    }
                }
            }
        }
    }
    for var in ["APPDATA", "PROGRAMDATA"] {
        if let Some(base) = std::env::var_os(var) {
            let root = std::path::PathBuf::from(base).join("Microsoft/Windows/Start Menu/Programs");
            visit(&root, &mut rows, 0);
        }
    }
    json!(rows.into_values().collect::<Vec<_>>())
}
fn visit(path: &std::path::Path, rows: &mut BTreeMap<String, Value>, depth: usize) {
    if depth > 15 || rows.len() >= 5000 {
        return;
    }
    if let Ok(entries) = std::fs::read_dir(path) {
        for e in entries.flatten() {
            let p = e.path();
            let Ok(kind) = e.file_type() else {
                continue;
            };
            if kind.is_dir() {
                visit(&p, rows, depth + 1);
            } else if kind.is_file() && p.extension().is_some_and(|s| s.eq_ignore_ascii_case("lnk"))
            {
                let name = p.file_stem().unwrap_or_default().to_string_lossy();
                let row = rows
                    .entry(name.to_lowercase())
                    .or_insert_with(|| json!({"name":name,"target":p,"path":p}));
                row["path"] = json!(p);
            }
        }
    }
}
