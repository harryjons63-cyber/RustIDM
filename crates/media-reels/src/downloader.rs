use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;

use chrono::Utc;
use storage::{DownloadRecord, DownloadStatus, Storage};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::broadcast;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::error::MediaError;
use crate::parser::{parse_output_line, parse_ytdlp_json, ParsedLine};
use crate::types::{MediaDownloadRequest, MediaInfo, MediaProgressEvent, MediaStage};

const DEFAULT_TEMPLATE: &str = "%(title).120B [%(id)s].%(ext)s";

/// Configuration for external media CLI tools (`yt-dlp` and `ffmpeg`).
#[derive(Debug, Clone)]
pub struct MediaToolConfig {
    pub ytdlp_path: PathBuf,
    pub ffmpeg_path: Option<PathBuf>,
}

impl Default for MediaToolConfig {
    fn default() -> Self {
        Self {
            ytdlp_path: PathBuf::from("yt-dlp"),
            ffmpeg_path: None,
        }
    }
}

/// Async wrapper around `yt-dlp` and `ffmpeg` for probing and downloading Reels/videos.
pub struct MediaDownloader {
    config: MediaToolConfig,
    storage: Arc<Storage>,
    tx: broadcast::Sender<MediaProgressEvent>,
}

impl MediaDownloader {
    /// Creates a `MediaDownloader` using `yt-dlp` and `ffmpeg` from `PATH`.
    pub fn new(storage: Arc<Storage>) -> Self {
        Self::with_config(storage, MediaToolConfig::default())
    }

    /// Creates a `MediaDownloader` with custom binary paths.
    pub fn with_config(storage: Arc<Storage>, config: MediaToolConfig) -> Self {
        let (tx, _) = broadcast::channel(256);
        Self {
            config,
            storage,
            tx,
        }
    }

    /// Subscribes to live `MediaProgressEvent` updates.
    pub fn subscribe(&self) -> broadcast::Receiver<MediaProgressEvent> {
        self.tx.subscribe()
    }

    /// Returns a reference to the underlying `Storage`.
    pub fn storage(&self) -> &Arc<Storage> {
        &self.storage
    }

    /// Checks that `yt-dlp` and `ffmpeg` are runnable and returns `(ytdlp_version, ffmpeg_version)`.
    pub async fn check_tools(&self) -> Result<(String, String), MediaError> {
        let ytdlp_ver = run_version_check(&self.config.ytdlp_path, "--version").await?;
        let ffmpeg_bin = self
            .config
            .ffmpeg_path
            .clone()
            .unwrap_or_else(|| PathBuf::from("ffmpeg"));
        let ffmpeg_ver = run_version_check(&ffmpeg_bin, "-version").await?;
        Ok((ytdlp_ver, ffmpeg_ver))
    }

    /// Probes a Reel/video URL via `yt-dlp --dump-single-json` without downloading media.
    pub async fn probe(&self, url: &str) -> Result<MediaInfo, MediaError> {
        let mut cmd = build_command(&self.config.ytdlp_path);
        cmd.args(["--dump-single-json", "--no-playlist", "--no-warnings", url])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let output = cmd.output().await.map_err(|e| map_spawn_err(e, &self.config.ytdlp_path))?;
        if !output.status.success() {
            return Err(MediaError::ProcessFailed {
                code: output.status.code(),
                stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
            });
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        parse_ytdlp_json(&stdout, url)
    }

    /// Downloads and post-processes a Reel/video using `yt-dlp` + `ffmpeg`, streaming progress
    /// and persisting status to `Storage`.
    pub async fn download(
        &self,
        req: MediaDownloadRequest,
        cancel_token: CancellationToken,
    ) -> Result<DownloadRecord, MediaError> {
        tokio::fs::create_dir_all(&req.output_dir).await?;

        let id = req
            .download_id
            .clone()
            .unwrap_or_else(|| Uuid::new_v4().to_string());
        let now = Utc::now();

        let template = req
            .filename_template
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(DEFAULT_TEMPLATE);
        let output_pattern = req.output_dir.join(template);

        let mut record = DownloadRecord {
            id: id.clone(),
            url: req.url.clone(),
            filename: format!("media-{id}"),
            save_path: req.output_dir.to_string_lossy().to_string(),
            category: req.category,
            total_bytes: None,
            downloaded_bytes: 0,
            status: DownloadStatus::Downloading,
            etag: None,
            last_modified: None,
            supports_range: false,
            error_message: None,
            created_at: now,
            updated_at: now,
        };
        self.storage.upsert_download(&record)?;
        self.emit_event(&id, 0.0, 0, None, None, None, MediaStage::Probing, None);

        let started_at = std::time::SystemTime::now();
        let mut cmd = build_command(&self.config.ytdlp_path);
        cmd.args([
            "--newline",
            "--no-playlist",
            "--no-warnings",
            "--progress",
            "--progress-template",
            "download:RUSTIDM_PROG|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(progress.eta)s|%(progress._percent_str)s",
            "--progress-template",
            "postprocess:RUSTIDM_POST|%(progress.status)s",
            "--print",
            "after_move:RUSTIDM_FINAL_PATH|%(filepath)s",
            "-o",
        ])
        .arg(output_pattern.to_string_lossy().as_ref());

        if let Some(ffmpeg_loc) = &self.config.ffmpeg_path {
            cmd.arg("--ffmpeg-location")
                .arg(ffmpeg_loc.to_string_lossy().as_ref());
        }

        for arg in req.quality.to_ytdlp_args() {
            cmd.arg(arg);
        }
        cmd.arg(&req.url);

        cmd.stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        let mut child = cmd
            .spawn()
            .map_err(|e| map_spawn_err(e, &self.config.ytdlp_path))?;

        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| MediaError::Io(std::io::Error::other("missing stdout pipe")))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| MediaError::Io(std::io::Error::other("missing stderr pipe")))?;

        let stderr_handle = tokio::spawn(async move {
            let mut reader = BufReader::new(stderr).lines();
            let mut lines = Vec::new();
            while let Ok(Some(line)) = reader.next_line().await {
                lines.push(line);
            }
            lines.join("\n")
        });

        let mut stdout_lines = BufReader::new(stdout).lines();
        let mut final_path: Option<PathBuf> = None;
        let mut last_percent = 0.0f32;
        let mut last_downloaded = 0u64;
        let mut last_total: Option<u64> = None;

        loop {
            let next_line = tokio::select! {
                _ = cancel_token.cancelled() => {
                    let _ = child.kill().await;
                    let _ = child.wait().await;
                    stderr_handle.abort();

                    record.downloaded_bytes = last_downloaded;
                    record.total_bytes = last_total;
                    record.status = DownloadStatus::Paused;
                    record.updated_at = Utc::now();
                    self.storage.upsert_download(&record)?;
                    self.emit_event(
                        &id,
                        last_percent,
                        last_downloaded,
                        last_total,
                        None,
                        None,
                        MediaStage::Paused,
                        None,
                    );
                    return Ok(record);
                }
                res = stdout_lines.next_line() => res,
            };

            match next_line {
                Ok(Some(line)) => {
                    if let Some(parsed) = parse_output_line(&line) {
                        match parsed {
                            ParsedLine::DownloadProgress {
                                downloaded_bytes,
                                total_bytes,
                                speed_bps,
                                eta_secs,
                                percent,
                            } => {
                                last_downloaded = downloaded_bytes;
                                last_total = total_bytes;
                                last_percent = percent;
                                record.downloaded_bytes = downloaded_bytes;
                                record.total_bytes = total_bytes;
                                let _ = self.storage.update_status(
                                    &id,
                                    DownloadStatus::Downloading,
                                    downloaded_bytes,
                                    None,
                                );
                                self.emit_event(
                                    &id,
                                    percent,
                                    downloaded_bytes,
                                    total_bytes,
                                    speed_bps,
                                    eta_secs,
                                    MediaStage::Downloading,
                                    None,
                                );
                            }
                            ParsedLine::PostProcess { status } => {
                                self.emit_event(
                                    &id,
                                    100.0,
                                    last_downloaded,
                                    last_total,
                                    None,
                                    None,
                                    MediaStage::PostProcessing,
                                    Some(status),
                                );
                            }
                            ParsedLine::FinalPath(path) => {
                                final_path = Some(path);
                            }
                        }
                    }
                }
                Ok(None) => break,
                Err(err) => {
                    let _ = child.kill().await;
                    stderr_handle.abort();
                    record.status = DownloadStatus::Failed;
                    record.error_message = Some(err.to_string());
                    record.updated_at = Utc::now();
                    let _ = self.storage.upsert_download(&record);
                    self.emit_event(
                        &id,
                        last_percent,
                        last_downloaded,
                        last_total,
                        None,
                        None,
                        MediaStage::Failed,
                        Some(err.to_string()),
                    );
                    return Err(MediaError::Io(err));
                }
            }
        }

        let status = child.wait().await?;
        let stderr_text = stderr_handle.await.unwrap_or_default();

        if !status.success() {
            let err = MediaError::ProcessFailed {
                code: status.code(),
                stderr: stderr_text.clone(),
            };
            record.status = DownloadStatus::Failed;
            record.error_message = Some(err.to_string());
            record.updated_at = Utc::now();
            self.storage.upsert_download(&record)?;
            self.emit_event(
                &id,
                last_percent,
                last_downloaded,
                last_total,
                None,
                None,
                MediaStage::Failed,
                Some(stderr_text),
            );
            return Err(err);
        }

        let resolved_final = match final_path {
            Some(ref p) if p.is_file() => Some(p.clone()),
            _ => find_newest_file_since(&req.output_dir, started_at),
        };

        if let Some(path) = resolved_final {
            record.save_path = path.to_string_lossy().to_string();
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                record.filename = name.to_string();
            }
            if let Ok(meta) = tokio::fs::metadata(&path).await {
                let len = meta.len();
                record.total_bytes = Some(len);
                record.downloaded_bytes = len;
                last_total = Some(len);
                last_downloaded = len;
            }
        }

        record.status = DownloadStatus::Completed;
        record.error_message = None;
        record.updated_at = Utc::now();
        self.storage.upsert_download(&record)?;
        self.emit_event(
            &id,
            100.0,
            last_downloaded,
            last_total,
            None,
            None,
            MediaStage::Completed,
            None,
        );

        Ok(record)
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_event(
        &self,
        download_id: &str,
        percent: f32,
        downloaded_bytes: u64,
        total_bytes: Option<u64>,
        speed_bps: Option<u64>,
        eta_secs: Option<u64>,
        stage: MediaStage,
        status_text: Option<String>,
    ) {
        let _ = self.tx.send(MediaProgressEvent {
            download_id: download_id.to_string(),
            percent,
            downloaded_bytes,
            total_bytes,
            speed_bps,
            eta_secs,
            stage,
            status_text,
        });
    }
}

fn build_command(bin: &Path) -> Command {
    let mut cmd = Command::new(bin);
    cmd.env("PYTHONIOENCODING", "utf-8").env("PYTHONUTF8", "1");
    #[cfg(target_os = "windows")]
    {
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

fn find_newest_file_since(dir: &Path, since: std::time::SystemTime) -> Option<PathBuf> {
    let cutoff = since
        .checked_sub(std::time::Duration::from_secs(2))
        .unwrap_or(since);
    let entries = std::fs::read_dir(dir).ok()?;
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if matches!(ext.as_str(), "part" | "ytdl" | "tmp") {
            continue;
        }
        if let Ok(meta) = entry.metadata() {
            if let Ok(mtime) = meta.modified() {
                if mtime >= cutoff && best.as_ref().is_none_or(|(b, _)| mtime > *b) {
                    best = Some((mtime, path));
                }
            }
        }
    }

    best.map(|(_, p)| p)
}

async fn run_version_check(bin: &Path, flag: &str) -> Result<String, MediaError> {
    let mut cmd = build_command(bin);
    cmd.arg(flag).stdout(Stdio::piped()).stderr(Stdio::piped());
    let output = cmd.output().await.map_err(|e| map_spawn_err(e, bin))?;
    if !output.status.success() {
        return Err(MediaError::ProcessFailed {
            code: output.status.code(),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        });
    }
    let first_line = String::from_utf8_lossy(&output.stdout)
        .lines()
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    Ok(first_line)
}

fn map_spawn_err(err: std::io::Error, bin: &Path) -> MediaError {
    if err.kind() == std::io::ErrorKind::NotFound {
        MediaError::BinaryNotFound(bin.to_string_lossy().to_string())
    } else {
        MediaError::Io(err)
    }
}
