use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Serialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone, Serialize)]
pub struct BrowserInfo {
    pub id: String,
    pub name: String,
    pub exe_path: String,
    pub extensions_url: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct BrowserIntegrationStatus {
    pub is_registered: bool,
    pub registered_extension_id: Option<String>,
    pub detected_extension_id: Option<String>,
    pub extension_dir: Option<String>,
    pub host_exe_path: Option<String>,
    pub manifest_path: Option<String>,
    pub browsers: Vec<BrowserInfo>,
}

pub fn is_valid_extension_id(id: &str) -> bool {
    let trimmed = id.trim();
    trimmed.len() == 32 && trimmed.bytes().all(|b| (b'a'..=b'p').contains(&b))
}

pub fn extract_rustidm_extension_id_from_prefs(json_str: &str) -> Option<String> {
    let root: Value = serde_json::from_str(json_str).ok()?;
    let settings = root.get("extensions")?.get("settings")?.as_object()?;

    for (ext_id, entry) in settings {
        if !is_valid_extension_id(ext_id) {
            continue;
        }
        let manifest_name = entry
            .get("manifest")
            .and_then(|m| m.get("name"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if manifest_name.to_ascii_lowercase().contains("rustidm") {
            return Some(ext_id.clone());
        }
        let ext_path = entry
            .get("path")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let norm_path = ext_path.replace('\\', "/");
        if norm_path.ends_with("/extension") && norm_path.contains("rust") {
            return Some(ext_id.clone());
        }
    }

    None
}

fn find_exe_in_env_roots(rel_path: &str) -> Option<PathBuf> {
    for var in ["PROGRAMFILES", "PROGRAMFILES(X86)", "LOCALAPPDATA"] {
        if let Ok(root) = std::env::var(var) {
            let candidate = PathBuf::from(root).join(rel_path);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

pub fn detect_browsers() -> Vec<BrowserInfo> {
    #[cfg(target_os = "windows")]
    {
        let specs = [
            (
                "chrome",
                "Google Chrome",
                r"Google\Chrome\Application\chrome.exe",
                "chrome://extensions",
            ),
            (
                "edge",
                "Microsoft Edge",
                r"Microsoft\Edge\Application\msedge.exe",
                "edge://extensions",
            ),
            (
                "brave",
                "Brave Browser",
                r"BraveSoftware\Brave-Browser\Application\brave.exe",
                "brave://extensions",
            ),
        ];

        let mut out = Vec::new();
        for (id, name, rel, url) in specs {
            if let Some(path) = find_exe_in_env_roots(rel) {
                out.push(BrowserInfo {
                    id: id.to_string(),
                    name: name.to_string(),
                    exe_path: path.to_string_lossy().to_string(),
                    extensions_url: url.to_string(),
                });
            }
        }
        out
    }
    #[cfg(not(target_os = "windows"))]
    {
        Vec::new()
    }
}

pub fn resolve_extension_dir(app: &AppHandle) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(res_dir) = app.path().resource_dir() {
        candidates.push(res_dir.join("extension"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            candidates.push(parent.join("extension"));
            let mut cur = Some(parent);
            for _ in 0..6 {
                if let Some(dir) = cur {
                    candidates.push(dir.join("extension"));
                    cur = dir.parent();
                } else {
                    break;
                }
            }
        }
    }

    candidates
        .into_iter()
        .find(|p| p.join("manifest.json").is_file())
}

pub fn resolve_host_exe(app: &AppHandle) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            candidates.push(parent.join("rust-idm-host.exe"));
            let mut cur = Some(parent);
            for _ in 0..6 {
                if let Some(dir) = cur {
                    candidates.push(dir.join("rust-idm-host.exe"));
                    candidates.push(dir.join("release").join("rust-idm-host.exe"));
                    cur = dir.parent();
                } else {
                    break;
                }
            }
        }
    }
    if let Ok(res_dir) = app.path().resource_dir() {
        candidates.push(res_dir.join("rust-idm-host.exe"));
    }

    candidates.into_iter().find(|p| p.is_file())
}

pub fn detect_loaded_extension_id() -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        let local_app_data = std::env::var("LOCALAPPDATA").ok()?;
        let base = PathBuf::from(local_app_data);
        let user_data_dirs = [
            base.join("Google").join("Chrome").join("User Data"),
            base.join("Microsoft").join("Edge").join("User Data"),
            base.join("BraveSoftware")
                .join("Brave-Browser")
                .join("User Data"),
        ];

        for ud in user_data_dirs {
            if !ud.is_dir() {
                continue;
            }
            let default_prefs = ud.join("Default").join("Preferences");
            if let Ok(content) = std::fs::read_to_string(&default_prefs) {
                if let Some(id) = extract_rustidm_extension_id_from_prefs(&content) {
                    return Some(id);
                }
            }
            if let Ok(entries) = std::fs::read_dir(&ud) {
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name.starts_with("Profile ") {
                        let prefs = entry.path().join("Preferences");
                        if let Ok(content) = std::fs::read_to_string(&prefs) {
                            if let Some(id) = extract_rustidm_extension_id_from_prefs(&content) {
                                return Some(id);
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

#[cfg(target_os = "windows")]
fn query_registry_default_value(key_path: &str) -> Option<String> {
    let mut cmd = Command::new("reg");
    cmd.args(["query", key_path, "/ve"])
        .creation_flags(CREATE_NO_WINDOW);
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    for line in stdout.lines() {
        if let Some(idx) = line.find("REG_SZ") {
            let val = line[idx + "REG_SZ".len()..].trim();
            if !val.is_empty() {
                return Some(val.to_string());
            }
        }
    }
    None
}

fn parse_origin_extension_id(origin: &str) -> Option<String> {
    let rest = origin.strip_prefix("chrome-extension://")?;
    let id = rest.trim_end_matches('/');
    if is_valid_extension_id(id) {
        Some(id.to_string())
    } else {
        None
    }
}

pub fn get_status(app: &AppHandle) -> BrowserIntegrationStatus {
    let browsers = detect_browsers();
    let extension_dir = resolve_extension_dir(app).map(|p| p.to_string_lossy().to_string());
    let host_exe_path = resolve_host_exe(app).map(|p| p.to_string_lossy().to_string());
    let detected_extension_id = detect_loaded_extension_id();

    let mut is_registered = false;
    let mut registered_extension_id = None;
    let mut manifest_path_out = None;

    #[cfg(target_os = "windows")]
    {
        let reg_keys = [
            r"HKCU\Software\Google\Chrome\NativeMessagingHosts\com.rustidm.host",
            r"HKCU\Software\Microsoft\Edge\NativeMessagingHosts\com.rustidm.host",
            r"HKCU\Software\BraveSoftware\Brave-Browser\NativeMessagingHosts\com.rustidm.host",
        ];

        for key in reg_keys {
            if let Some(manifest_str) = query_registry_default_value(key) {
                let mpath = PathBuf::from(&manifest_str);
                if mpath.is_file() {
                    if let Ok(raw) = std::fs::read_to_string(&mpath) {
                        if let Ok(val) = serde_json::from_str::<Value>(&raw) {
                            let target_ok = val
                                .get("path")
                                .and_then(|v| v.as_str())
                                .map(|p| Path::new(p).is_file())
                                .unwrap_or(false);
                            let origin_id = val
                                .get("allowed_origins")
                                .and_then(|v| v.as_array())
                                .and_then(|arr| arr.first())
                                .and_then(|v| v.as_str())
                                .and_then(parse_origin_extension_id);

                            if target_ok && origin_id.is_some() {
                                is_registered = true;
                                registered_extension_id = origin_id;
                                manifest_path_out = Some(manifest_str);
                                break;
                            }
                        }
                    }
                }
            }
        }
    }

    BrowserIntegrationStatus {
        is_registered,
        registered_extension_id,
        detected_extension_id,
        extension_dir,
        host_exe_path,
        manifest_path: manifest_path_out,
        browsers,
    }
}

pub fn open_browser_setup(app: &AppHandle, browser_id: &str) -> Result<(), String> {
    let browsers = detect_browsers();
    let chosen = browsers
        .iter()
        .find(|b| b.id == browser_id)
        .or_else(|| browsers.first())
        .ok_or_else(|| "No supported Chromium browser detected (Chrome / Edge / Brave)".to_string())?;

    let ext_dir = resolve_extension_dir(app)
        .ok_or_else(|| "Bundled extension directory was not found".to_string())?;

    #[cfg(target_os = "windows")]
    {
        Command::new(&chosen.exe_path)
            .arg(&chosen.extensions_url)
            .spawn()
            .map_err(|e| format!("Failed to launch {}: {e}", chosen.name))?;

        Command::new("explorer")
            .arg(&ext_dir)
            .spawn()
            .map_err(|e| format!("Failed to open extension folder: {e}"))?;
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = (chosen, ext_dir);
    }

    Ok(())
}

pub fn register_extension(
    app: &AppHandle,
    extension_id: &str,
) -> Result<BrowserIntegrationStatus, String> {
    let trimmed = extension_id.trim().to_ascii_lowercase();
    let resolved_id = if trimmed.is_empty() {
        detect_loaded_extension_id().ok_or_else(|| {
            "Could not auto-detect the RustIDM Extension ID. Please load the extension folder in Developer Mode first or paste its 32-character ID.".to_string()
        })?
    } else {
        trimmed
    };

    if !is_valid_extension_id(&resolved_id) {
        return Err("Invalid Extension ID (must be 32 lowercase letters a-p)".to_string());
    }

    let host_exe = resolve_host_exe(app)
        .ok_or_else(|| "rust-idm-host.exe was not found beside the application".to_string())?;

    let app_data = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Cannot resolve app_data_dir: {e}"))?;
    std::fs::create_dir_all(&app_data)
        .map_err(|e| format!("Failed to create app_data_dir: {e}"))?;

    let manifest_path = app_data.join("com.rustidm.host.json");
    let manifest_json = json!({
        "name": "com.rustidm.host",
        "description": "RustIDM Native Messaging Auto-Launcher",
        "path": host_exe.to_string_lossy().to_string(),
        "type": "stdio",
        "allowed_origins": [format!("chrome-extension://{resolved_id}/")]
    });
    let pretty = serde_json::to_string_pretty(&manifest_json).map_err(|e| e.to_string())?;
    std::fs::write(&manifest_path, pretty)
        .map_err(|e| format!("Failed to write Native Messaging manifest: {e}"))?;

    #[cfg(target_os = "windows")]
    {
        let manifest_str = manifest_path.to_string_lossy().to_string();
        let reg_keys = [
            r"HKCU\Software\Google\Chrome\NativeMessagingHosts\com.rustidm.host",
            r"HKCU\Software\Microsoft\Edge\NativeMessagingHosts\com.rustidm.host",
            r"HKCU\Software\BraveSoftware\Brave-Browser\NativeMessagingHosts\com.rustidm.host",
        ];

        for key in reg_keys {
            let mut cmd = Command::new("reg");
            cmd.args(["add", key, "/ve", "/t", "REG_SZ", "/d", &manifest_str, "/f"])
                .creation_flags(CREATE_NO_WINDOW);
            let out = cmd.output().map_err(|e| e.to_string())?;
            if !out.status.success() {
                let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                return Err(format!("Failed to write registry key {key}: {err}"));
            }
        }
    }

    Ok(get_status(app))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_valid_extension_id() {
        assert!(is_valid_extension_id("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"));
        assert!(is_valid_extension_id("abcdefghijklmnopponmlkjihgfedcba"));
        assert!(!is_valid_extension_id("too-short"));
        assert!(!is_valid_extension_id("zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz"));
    }

    #[test]
    fn test_extract_extension_id_from_prefs() {
        let sample = r#"{
            "extensions": {
                "settings": {
                    "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb": {
                        "path": "C:\\Users\\Test\\other-ext",
                        "manifest": { "name": "Other Extension" }
                    },
                    "abcdefghijklmnopabcdefghijklmnop": {
                        "path": "C:\\Program Files\\RustIDM\\extension",
                        "manifest": { "name": "RustIDM — Browser & Reels Capture" }
                    }
                }
            }
        }"#;
        let found = extract_rustidm_extension_id_from_prefs(sample);
        assert_eq!(
            found.as_deref(),
            Some("abcdefghijklmnopabcdefghijklmnop")
        );
    }
}
