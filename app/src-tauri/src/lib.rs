use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use chrono::Utc;
use core_engine::{probe_url, DownloadConfig, DownloadEngine};
use media_reels::{MediaDownloadRequest, MediaDownloader, MediaInfo, QualityPreset};
use serde::Serialize;
use storage::{DownloadCategory, DownloadRecord, DownloadStatus, SegmentState, Storage};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager, State};
use tokio::sync::Mutex;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

mod bridge;
mod browser_setup;
mod filee;

pub struct AppState {
    pub storage: Arc<Storage>,
    pub engine: Arc<DownloadEngine>,
    pub media: Arc<MediaDownloader>,
    pub active_tokens: Arc<Mutex<HashMap<String, CancellationToken>>>,
    pub pending_prepare: Arc<Mutex<Option<bridge::PrepareDownloadEvent>>>,
    pub default_download_dir: PathBuf,
}

#[derive(Debug, Serialize)]
pub struct ProbeInfoDto {
    pub total_bytes: Option<u64>,
    pub supports_range: bool,
    pub filename: String,
    pub final_url: String,
}

#[derive(Debug, Serialize)]
pub struct AppStatus {
    pub default_download_dir: String,
    pub ytdlp_version: Option<String>,
    pub ffmpeg_version: Option<String>,
    pub filee_version: Option<String>,
    pub autostart_enabled: bool,
}

#[tauri::command]
async fn get_app_status(state: State<'_, AppState>) -> Result<AppStatus, String> {
    let (ytdlp_version, ffmpeg_version) = match state.media.check_tools().await {
        Ok((y, f)) => (Some(y), Some(f)),
        Err(_) => (None, None),
    };
    let filee_version = filee::check_filee_version().await;
    Ok(AppStatus {
        default_download_dir: state.default_download_dir.to_string_lossy().to_string(),
        ytdlp_version,
        ffmpeg_version,
        filee_version,
        autostart_enabled: check_autostart_enabled(),
    })
}

#[tauri::command]
async fn get_filee_formats(ext: String) -> Result<Vec<String>, String> {
    filee::get_filee_formats(&ext).await
}

#[tauri::command]
async fn convert_file(
    input_path: String,
    target_format: String,
    quality: Option<u8>,
) -> Result<String, String> {
    filee::convert_with_filee(&input_path, &target_format, quality).await
}

#[tauri::command]
async fn pick_local_file() -> Result<Option<String>, String> {
    #[cfg(target_os = "windows")]
    {
        tokio::task::spawn_blocking(|| {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            let script = concat!(
                "Add-Type -AssemblyName System.Windows.Forms; ",
                "$d = New-Object System.Windows.Forms.OpenFileDialog; ",
                "$d.Title = 'Select a file to convert via Filee'; ",
                "if ($d.ShowDialog() -eq 'OK') { ",
                "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; ",
                "Write-Output $d.FileName ",
                "}"
            );
            let out = std::process::Command::new("powershell")
                .args(["-NoProfile", "-STA", "-Command", script])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .map_err(|e| e.to_string())?;
            if !out.status.success() {
                return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
            }
            let chosen = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if chosen.is_empty() {
                Ok(None)
            } else {
                Ok(Some(chosen))
            }
        })
        .await
        .map_err(|e| e.to_string())?
    }
    #[cfg(not(target_os = "windows"))]
    {
        Ok(None)
    }
}

#[tauri::command]
async fn get_browser_integration_status(
    app: tauri::AppHandle,
) -> Result<browser_setup::BrowserIntegrationStatus, String> {
    Ok(browser_setup::get_status(&app))
}

#[tauri::command]
async fn open_browser_extension_setup(
    app: tauri::AppHandle,
    browser_id: String,
) -> Result<(), String> {
    browser_setup::open_browser_setup(&app, &browser_id)
}

#[tauri::command]
async fn register_browser_extension(
    app: tauri::AppHandle,
    extension_id: String,
) -> Result<browser_setup::BrowserIntegrationStatus, String> {
    browser_setup::register_extension(&app, &extension_id)
}

#[tauri::command]
async fn set_autostart_enabled(enabled: bool) -> Result<bool, String> {
    apply_autostart(enabled)?;
    Ok(check_autostart_enabled())
}

fn check_autostart_enabled() -> bool {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("reg")
            .args([
                "query",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                "/v",
                "RustIDM",
            ])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

fn apply_autostart(enabled: bool) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        if enabled {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let cmd_val = format!("\"{}\" --minimized", exe.display());
            let out = std::process::Command::new("reg")
                .args([
                    "add",
                    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                    "/v",
                    "RustIDM",
                    "/t",
                    "REG_SZ",
                    "/d",
                    &cmd_val,
                    "/f",
                ])
                .output()
                .map_err(|e| e.to_string())?;
            if !out.status.success() {
                return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
            }
        } else {
            let _ = std::process::Command::new("reg")
                .args([
                    "delete",
                    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                    "/v",
                    "RustIDM",
                    "/f",
                ])
                .output();
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = enabled;
    }
    Ok(())
}

#[tauri::command]
async fn list_downloads(state: State<'_, AppState>) -> Result<Vec<DownloadRecord>, String> {
    state.storage.list_downloads().map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_download_segments(
    state: State<'_, AppState>,
    download_id: String,
) -> Result<Vec<SegmentState>, String> {
    state
        .storage
        .get_segments(&download_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn probe_file_url(url: String) -> Result<ProbeInfoDto, String> {
    let client = reqwest::Client::builder()
        .user_agent("RustIDM/0.1")
        .build()
        .map_err(|e| e.to_string())?;
    let res = probe_url(&client, &url).await.map_err(|e| e.to_string())?;
    Ok(ProbeInfoDto {
        total_bytes: res.total_bytes,
        supports_range: res.supports_range,
        filename: res.filename,
        final_url: res.final_url,
    })
}

#[tauri::command]
async fn start_file_download(
    state: State<'_, AppState>,
    download_id: Option<String>,
    url: String,
    save_dir: Option<String>,
    filename: Option<String>,
    connections: u32,
    speed_limit_bps: Option<u64>,
) -> Result<String, String> {
    enqueue_file_task(
        &state,
        download_id,
        url,
        save_dir,
        filename,
        connections,
        speed_limit_bps,
    )
    .await
}

pub(crate) async fn enqueue_file_task(
    state: &AppState,
    download_id: Option<String>,
    url: String,
    save_dir: Option<String>,
    filename: Option<String>,
    connections: u32,
    speed_limit_bps: Option<u64>,
) -> Result<String, String> {
    let id = download_id.unwrap_or_else(|| Uuid::new_v4().to_string());
    let client = reqwest::Client::builder()
        .user_agent("RustIDM/0.1")
        .build()
        .map_err(|e| e.to_string())?;

    let resolved_name = match filename.filter(|s| !s.trim().is_empty()) {
        Some(n) => n,
        None => probe_url(&client, &url)
            .await
            .map(|p| p.filename)
            .unwrap_or_else(|_| "download.bin".to_string()),
    };

    let category = DownloadCategory::from_filename(&resolved_name);
    let dir = save_dir
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| state.default_download_dir.join(category.subfolder_name()));

    let save_path = dir.join(&resolved_name);
    let now = Utc::now();

    if state
        .storage
        .get_download(&id)
        .map_err(|e| e.to_string())?
        .is_none()
    {
        let placeholder = DownloadRecord {
            id: id.clone(),
            url: url.clone(),
            filename: resolved_name.clone(),
            save_path: save_path.to_string_lossy().to_string(),
            category: DownloadCategory::from_filename(&resolved_name),
            total_bytes: None,
            downloaded_bytes: 0,
            status: DownloadStatus::Queued,
            etag: None,
            last_modified: None,
            supports_range: false,
            error_message: None,
            created_at: now,
            updated_at: now,
        };
        state
            .storage
            .upsert_download(&placeholder)
            .map_err(|e| e.to_string())?;
    }

    let token = CancellationToken::new();
    {
        let mut tokens = state.active_tokens.lock().await;
        tokens.insert(id.clone(), token.clone());
    }

    let engine = Arc::clone(&state.engine);
    let active_tokens = Arc::clone(&state.active_tokens);
    let id_clone = id.clone();
    let config = DownloadConfig {
        connections: connections.clamp(1, 16),
        max_retries: 3,
        speed_limit_bps,
    };

    tokio::spawn(async move {
        let _ = engine
            .download(Some(id_clone.clone()), &url, &save_path, config, token)
            .await;
        let mut tokens = active_tokens.lock().await;
        tokens.remove(&id_clone);
    });

    Ok(id)
}

#[tauri::command]
async fn probe_reel_url(state: State<'_, AppState>, url: String) -> Result<MediaInfo, String> {
    state.media.probe(&url).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn start_reel_download(
    state: State<'_, AppState>,
    download_id: Option<String>,
    url: String,
    output_dir: Option<String>,
    quality: QualityPreset,
) -> Result<String, String> {
    enqueue_reel_task(&state, download_id, url, output_dir, quality).await
}

pub(crate) async fn enqueue_reel_task(
    state: &AppState,
    download_id: Option<String>,
    url: String,
    output_dir: Option<String>,
    quality: QualityPreset,
) -> Result<String, String> {
    let id = download_id.unwrap_or_else(|| Uuid::new_v4().to_string());
    let category = match quality {
        QualityPreset::AudioMp3 | QualityPreset::AudioM4a => DownloadCategory::Audio,
        _ => DownloadCategory::Reel,
    };
    let dir = output_dir
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| state.default_download_dir.join(category.subfolder_name()));

    let now = Utc::now();
    if state
        .storage
        .get_download(&id)
        .map_err(|e| e.to_string())?
        .is_none()
    {
        let placeholder = DownloadRecord {
            id: id.clone(),
            url: url.clone(),
            filename: format!("reel-{id}"),
            save_path: dir.to_string_lossy().to_string(),
            category,
            total_bytes: None,
            downloaded_bytes: 0,
            status: DownloadStatus::Queued,
            etag: None,
            last_modified: None,
            supports_range: false,
            error_message: None,
            created_at: now,
            updated_at: now,
        };
        state
            .storage
            .upsert_download(&placeholder)
            .map_err(|e| e.to_string())?;
    }

    let token = CancellationToken::new();
    {
        let mut tokens = state.active_tokens.lock().await;
        tokens.insert(id.clone(), token.clone());
    }

    let media = Arc::clone(&state.media);
    let active_tokens = Arc::clone(&state.active_tokens);
    let id_clone = id.clone();
    let req = MediaDownloadRequest {
        download_id: Some(id.clone()),
        url,
        output_dir: dir,
        quality,
        filename_template: None,
        category,
    };

    tokio::spawn(async move {
        let _ = media.download(req, token).await;
        let mut tokens = active_tokens.lock().await;
        tokens.remove(&id_clone);
    });

    Ok(id)
}

#[tauri::command]
async fn pause_download(state: State<'_, AppState>, download_id: String) -> Result<(), String> {
    let token = {
        let tokens = state.active_tokens.lock().await;
        tokens.get(&download_id).cloned()
    };
    if let Some(t) = token {
        t.cancel();
    }
    Ok(())
}

#[tauri::command]
async fn delete_download(
    state: State<'_, AppState>,
    download_id: String,
    delete_file: bool,
) -> Result<(), String> {
    {
        let tokens = state.active_tokens.lock().await;
        if let Some(t) = tokens.get(&download_id) {
            t.cancel();
        }
    }

    if delete_file {
        if let Ok(Some(rec)) = state.storage.get_download(&download_id) {
            let p = PathBuf::from(&rec.save_path);
            if p.is_file() {
                let _ = std::fs::remove_file(&p);
            }
        }
    }

    state
        .storage
        .delete_download(&download_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn open_download_folder(path: String) -> Result<(), String> {
    let target = PathBuf::from(&path);

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        if target.is_file() {
            std::process::Command::new("explorer")
                .raw_arg(format!("/select,\"{}\"", target.display()))
                .spawn()
                .map_err(|e| e.to_string())?;
        } else {
            let dir = if target.is_dir() {
                target
            } else {
                target
                    .parent()
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from("."))
            };
            std::process::Command::new("explorer")
                .arg(dir)
                .spawn()
                .map_err(|e| e.to_string())?;
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        let dir = if target.is_dir() {
            target
        } else {
            target
                .parent()
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."))
        };
        let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
    }

    Ok(())
}

#[tauri::command]
async fn open_downloaded_file(path: String) -> Result<(), String> {
    let target = PathBuf::from(&path);
    if !target.exists() {
        return Err(format!("File not found: {}", target.display()));
    }

    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(&target)
            .spawn()
            .map_err(|e| e.to_string())?;
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = std::process::Command::new("xdg-open").arg(&target).spawn();
    }

    Ok(())
}

#[tauri::command]
async fn take_pending_prepare(
    state: State<'_, AppState>,
) -> Result<Option<bridge::PrepareDownloadEvent>, String> {
    let mut guard = state.pending_prepare.lock().await;
    Ok(guard.take())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let app_data = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| PathBuf::from("./data"));
            let db_path = app_data.join("rust_idm.db");

            let default_download_dir = app
                .path()
                .download_dir()
                .unwrap_or_else(|_| PathBuf::from("./Downloads"));

            let storage = Arc::new(Storage::open(&db_path)?);
            let engine = Arc::new(DownloadEngine::new(Arc::clone(&storage))?);
            let media = Arc::new(MediaDownloader::new(Arc::clone(&storage)));

            let mut file_rx = engine.subscribe();
            let handle_file = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                while let Ok(ev) = file_rx.recv().await {
                    let _ = handle_file.emit("download-progress", ev);
                }
            });

            let mut media_rx = media.subscribe();
            let handle_media = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                while let Ok(ev) = media_rx.recv().await {
                    let _ = handle_media.emit("media-progress", ev);
                }
            });

            app.manage(AppState {
                storage,
                engine,
                media,
                active_tokens: Arc::new(Mutex::new(HashMap::new())),
                pending_prepare: Arc::new(Mutex::new(None)),
                default_download_dir,
            });

            let handle_bridge = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                bridge::start_bridge_server(handle_bridge).await;
            });

            let show_item = MenuItem::with_id(app, "show", "فتح RustIDM", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "إغلاق البرنامج نهائياً", true, None::<&str>)?;
            let tray_menu = Menu::with_items(app, &[&show_item, &quit_item])?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&tray_menu)
                .tooltip("RustIDM — مدير التحميل والريلز")
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.unminimize();
                            let _ = w.set_focus();
                        }
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.unminimize();
                            let _ = w.set_focus();
                        }
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            tray_builder.build(app)?;

            if std::env::args().any(|a| a == "--minimized") {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.hide();
                }
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_app_status,
            set_autostart_enabled,
            get_filee_formats,
            convert_file,
            pick_local_file,
            get_browser_integration_status,
            open_browser_extension_setup,
            register_browser_extension,
            list_downloads,
            get_download_segments,
            probe_file_url,
            start_file_download,
            probe_reel_url,
            start_reel_download,
            pause_download,
            delete_download,
            open_download_folder,
            open_downloaded_file,
            take_pending_prepare,
        ])
        .run(tauri::generate_context!())
        .expect("error while running RustIDM Tauri application");
}
