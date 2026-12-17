use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::Utc;
use futures_util::StreamExt;
use reqwest::header::{IF_RANGE, RANGE};
use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use storage::{DownloadCategory, DownloadRecord, DownloadStatus, SegmentState, Storage};
use tokio::fs::{self, OpenOptions};
use tokio::io::{AsyncSeekExt, AsyncWriteExt, SeekFrom};
use tokio::sync::{broadcast, Mutex};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::error::EngineError;
use crate::limiter::SpeedLimiter;
use crate::probe::{probe_url, ProbeResult};

const MIN_MULTI_SEGMENT_SIZE: u64 = 256 * 1024;
const PROGRESS_INTERVAL_MS: u64 = 150;

/// Configuration for a download execution.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadConfig {
    pub connections: u32,
    pub max_retries: u32,
    pub speed_limit_bps: Option<u64>,
}

impl Default for DownloadConfig {
    fn default() -> Self {
        Self {
            connections: 8,
            max_retries: 3,
            speed_limit_bps: None,
        }
    }
}

/// Real-time progress snapshot for a single segment.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SegmentProgress {
    pub id: u32,
    pub start_byte: u64,
    pub end_byte: u64,
    pub downloaded_bytes: u64,
    pub completed: bool,
}

impl From<&SegmentState> for SegmentProgress {
    fn from(s: &SegmentState) -> Self {
        Self {
            id: s.id,
            start_byte: s.start_byte,
            end_byte: s.end_byte,
            downloaded_bytes: s.downloaded_bytes,
            completed: s.completed,
        }
    }
}

/// Real-time progress event broadcast by `DownloadEngine`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProgressEvent {
    pub download_id: String,
    pub total_bytes: Option<u64>,
    pub downloaded_bytes: u64,
    pub speed_bps: u64,
    pub segments: Vec<SegmentProgress>,
    pub status: DownloadStatus,
}

/// Splits `total_bytes` into contiguous non-overlapping inclusive byte-range segments.
pub fn plan_segments(total_bytes: u64, connections: u32) -> Vec<SegmentState> {
    if total_bytes == 0 {
        return Vec::new();
    }

    let count = if total_bytes < MIN_MULTI_SEGMENT_SIZE {
        1
    } else {
        connections.clamp(1, 16) as u64
    };

    let base_size = total_bytes / count;
    let remainder = total_bytes % count;
    let mut segments = Vec::with_capacity(count as usize);
    let mut offset = 0u64;

    for i in 0..count {
        let len = base_size + if i < remainder { 1 } else { 0 };
        let start = offset;
        let end = offset + len - 1;
        segments.push(SegmentState {
            id: i as u32,
            start_byte: start,
            end_byte: end,
            downloaded_bytes: 0,
            completed: false,
        });
        offset = end + 1;
    }

    segments
}

/// Multi-segment HTTP/HTTPS download engine backed by SQLite persistence.
pub struct DownloadEngine {
    client: Client,
    storage: Arc<Storage>,
    tx: broadcast::Sender<ProgressEvent>,
}

impl DownloadEngine {
    /// Creates a new `DownloadEngine` with a shared `Storage` handle.
    pub fn new(storage: Arc<Storage>) -> Result<Self, EngineError> {
        let client = Client::builder()
            .connect_timeout(Duration::from_secs(20))
            .user_agent("RustIDM/0.1")
            .build()?;
        Ok(Self::with_client(storage, client))
    }

    /// Creates a new `DownloadEngine` using a caller-supplied `reqwest::Client`.
    pub fn with_client(storage: Arc<Storage>, client: Client) -> Self {
        let (tx, _) = broadcast::channel(256);
        Self {
            client,
            storage,
            tx,
        }
    }

    /// Subscribes to live `ProgressEvent` broadcasts across all downloads.
    pub fn subscribe(&self) -> broadcast::Receiver<ProgressEvent> {
        self.tx.subscribe()
    }

    /// Returns a reference to the underlying `Storage`.
    pub fn storage(&self) -> &Arc<Storage> {
        &self.storage
    }

    /// Executes or resumes a download, persisting progress to `Storage` and emitting progress events.
    pub async fn download(
        &self,
        download_id: Option<String>,
        url: &str,
        save_path: impl AsRef<Path>,
        config: DownloadConfig,
        cancel_token: CancellationToken,
    ) -> Result<DownloadRecord, EngineError> {
        let save_path = save_path.as_ref().to_path_buf();
        if let Some(parent) = save_path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).await?;
            }
        }

        let probe = probe_url(&self.client, url).await?;
        let id = download_id.unwrap_or_else(|| Uuid::new_v4().to_string());
        let existing = self.storage.get_download(&id)?;
        let now = Utc::now();

        let filename = save_path
            .file_name()
            .and_then(|n| n.to_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| probe.filename.clone());

        let category = existing
            .as_ref()
            .map(|r| r.category)
            .unwrap_or_else(|| DownloadCategory::from_filename(&filename));

        let created_at = existing.as_ref().map(|r| r.created_at).unwrap_or(now);

        if probe.supports_range && probe.total_bytes.is_some_and(|t| t > 0) {
            let total_bytes = probe.total_bytes.unwrap();
            let segments = self
                .prepare_segments(&id, &save_path, &probe, total_bytes, existing.as_ref(), &config)
                .await?;

            let initial_downloaded: u64 = segments.iter().map(|s| s.downloaded_bytes).sum();
            let mut record = DownloadRecord {
                id: id.clone(),
                url: url.to_string(),
                filename,
                save_path: save_path.to_string_lossy().to_string(),
                category,
                total_bytes: Some(total_bytes),
                downloaded_bytes: initial_downloaded,
                status: DownloadStatus::Downloading,
                etag: probe.etag.clone(),
                last_modified: probe.last_modified.clone(),
                supports_range: true,
                error_message: None,
                created_at,
                updated_at: now,
            };

            self.storage.upsert_download(&record)?;
            self.storage.save_segments(&id, &segments)?;

            return self
                .run_multi_segment(
                    &mut record,
                    &save_path,
                    segments,
                    &probe,
                    &config,
                    cancel_token,
                )
                .await;
        }

        // Fallback: single-stream download (no range support or unknown length)
        let mut record = DownloadRecord {
            id: id.clone(),
            url: url.to_string(),
            filename,
            save_path: save_path.to_string_lossy().to_string(),
            category,
            total_bytes: probe.total_bytes,
            downloaded_bytes: 0,
            status: DownloadStatus::Downloading,
            etag: probe.etag.clone(),
            last_modified: probe.last_modified.clone(),
            supports_range: false,
            error_message: None,
            created_at,
            updated_at: now,
        };
        self.storage.upsert_download(&record)?;
        self.storage.save_segments(&id, &[])?;

        self.run_single_stream(&mut record, &save_path, &config, cancel_token)
            .await
    }

    async fn prepare_segments(
        &self,
        id: &str,
        save_path: &Path,
        probe: &ProbeResult,
        total_bytes: u64,
        existing: Option<&DownloadRecord>,
        config: &DownloadConfig,
    ) -> Result<Vec<SegmentState>, EngineError> {
        let can_resume = match existing {
            Some(rec) if rec.supports_range && rec.total_bytes == Some(total_bytes) => {
                let etag_ok = match (&rec.etag, &probe.etag) {
                    (Some(a), Some(b)) => a == b,
                    (None, None) => true,
                    _ => false,
                };
                let lm_ok = match (&rec.last_modified, &probe.last_modified) {
                    (Some(a), Some(b)) => a == b,
                    _ => true,
                };
                let file_ok = fs::metadata(save_path)
                    .await
                    .map(|m| m.len() == total_bytes)
                    .unwrap_or(false);
                etag_ok && lm_ok && file_ok
            }
            _ => false,
        };

        if can_resume {
            let saved = self.storage.get_segments(id)?;
            if !saved.is_empty() {
                let sum_len: u64 = saved.iter().map(|s| s.len()).sum();
                if sum_len == total_bytes {
                    return Ok(saved);
                }
            }
        }

        // Fresh pre-allocation
        let file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(save_path)
            .await?;
        file.set_len(total_bytes).await?;
        file.sync_all().await?;
        drop(file);

        Ok(plan_segments(total_bytes, config.connections))
    }

    async fn run_multi_segment(
        &self,
        record: &mut DownloadRecord,
        save_path: &Path,
        segments: Vec<SegmentState>,
        probe: &ProbeResult,
        config: &DownloadConfig,
        cancel_token: CancellationToken,
    ) -> Result<DownloadRecord, EngineError> {
        let shared_segments = Arc::new(Mutex::new(segments));
        let limiter = Arc::new(SpeedLimiter::new(config.speed_limit_bps));
        let if_range = probe
            .etag
            .clone()
            .or_else(|| probe.last_modified.clone());

        let reporter_stop = CancellationToken::new();
        let reporter_handle = self.spawn_progress_reporter(
            record.id.clone(),
            record.total_bytes,
            Arc::clone(&shared_segments),
            reporter_stop.clone(),
        );

        let seg_count = {
            let guard = shared_segments.lock().await;
            guard.len()
        };

        let mut handles = Vec::with_capacity(seg_count);
        for idx in 0..seg_count {
            let seg = {
                let guard = shared_segments.lock().await;
                guard[idx].clone()
            };
            if seg.completed || seg.downloaded_bytes >= seg.len() {
                let mut guard = shared_segments.lock().await;
                guard[idx].completed = true;
                continue;
            }

            let client = self.client.clone();
            let url = probe.final_url.clone();
            let path = save_path.to_path_buf();
            let if_range_val = if_range.clone();
            let shared = Arc::clone(&shared_segments);
            let lim = Arc::clone(&limiter);
            let token = cancel_token.clone();
            let max_retries = config.max_retries;
            let total_segments = seg_count;

            handles.push(tokio::spawn(async move {
                download_segment_with_retries(
                    client,
                    url,
                    path,
                    idx,
                    total_segments,
                    if_range_val,
                    shared,
                    lim,
                    max_retries,
                    token,
                )
                .await
            }));
        }

        let mut first_error: Option<EngineError> = None;
        for handle in handles {
            match handle.await {
                Ok(Ok(())) => {}
                Ok(Err(EngineError::Cancelled)) => {}
                Ok(Err(err)) => {
                    if first_error.is_none() {
                        first_error = Some(err);
                    }
                }
                Err(join_err) => {
                    if first_error.is_none() {
                        first_error = Some(EngineError::TaskJoin(join_err.to_string()));
                    }
                }
            }
        }

        reporter_stop.cancel();
        let _ = reporter_handle.await;

        let final_segments = {
            let guard = shared_segments.lock().await;
            guard.clone()
        };
        let downloaded_bytes: u64 = final_segments.iter().map(|s| s.downloaded_bytes).sum();
        let all_done = final_segments.iter().all(|s| s.completed);

        self.storage.save_segments(&record.id, &final_segments)?;
        record.downloaded_bytes = downloaded_bytes;
        record.updated_at = Utc::now();

        if let Some(err) = first_error {
            record.status = DownloadStatus::Failed;
            record.error_message = Some(err.to_string());
            self.storage.upsert_download(record)?;
            self.emit_progress(record.id.clone(), record.total_bytes, downloaded_bytes, 0, &final_segments, DownloadStatus::Failed);
            return Err(err);
        }

        if cancel_token.is_cancelled() && !all_done {
            record.status = DownloadStatus::Paused;
            record.error_message = None;
            self.storage.upsert_download(record)?;
            self.emit_progress(record.id.clone(), record.total_bytes, downloaded_bytes, 0, &final_segments, DownloadStatus::Paused);
            return Ok(record.clone());
        }

        record.status = DownloadStatus::Completed;
        record.error_message = None;
        self.storage.upsert_download(record)?;
        self.emit_progress(record.id.clone(), record.total_bytes, downloaded_bytes, 0, &final_segments, DownloadStatus::Completed);
        Ok(record.clone())
    }

    async fn run_single_stream(
        &self,
        record: &mut DownloadRecord,
        save_path: &PathBuf,
        config: &DownloadConfig,
        cancel_token: CancellationToken,
    ) -> Result<DownloadRecord, EngineError> {
        let limiter = SpeedLimiter::new(config.speed_limit_bps);
        let mut file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(save_path)
            .await?;

        let resp = self.client.get(&record.url).send().await?;
        if !resp.status().is_success() {
            let status = resp.status().as_u16();
            let err = EngineError::HttpStatus {
                status,
                url: record.url.clone(),
            };
            record.status = DownloadStatus::Failed;
            record.error_message = Some(err.to_string());
            self.storage.upsert_download(record)?;
            return Err(err);
        }

        let mut stream = resp.bytes_stream();
        let mut downloaded = 0u64;
        let mut last_emit = Instant::now();
        let mut last_bytes = 0u64;

        loop {
            let next_chunk = tokio::select! {
                _ = cancel_token.cancelled() => {
                    file.flush().await?;
                    record.downloaded_bytes = downloaded;
                    record.status = DownloadStatus::Paused;
                    record.updated_at = Utc::now();
                    self.storage.upsert_download(record)?;
                    self.emit_progress(record.id.clone(), record.total_bytes, downloaded, 0, &[], DownloadStatus::Paused);
                    return Ok(record.clone());
                }
                item = stream.next() => item,
            };

            match next_chunk {
                Some(Ok(chunk)) => {
                    limiter.acquire(chunk.len() as u64).await;
                    file.write_all(&chunk).await?;
                    downloaded += chunk.len() as u64;

                    let elapsed = last_emit.elapsed();
                    if elapsed >= Duration::from_millis(PROGRESS_INTERVAL_MS) {
                        let delta = downloaded.saturating_sub(last_bytes);
                        let speed = ((delta as f64) / elapsed.as_secs_f64()).round() as u64;
                        last_emit = Instant::now();
                        last_bytes = downloaded;
                        self.storage.update_status(
                            &record.id,
                            DownloadStatus::Downloading,
                            downloaded,
                            None,
                        )?;
                        self.emit_progress(
                            record.id.clone(),
                            record.total_bytes,
                            downloaded,
                            speed,
                            &[],
                            DownloadStatus::Downloading,
                        );
                    }
                }
                Some(Err(err)) => {
                    let engine_err = EngineError::Network(err);
                    record.downloaded_bytes = downloaded;
                    record.status = DownloadStatus::Failed;
                    record.error_message = Some(engine_err.to_string());
                    record.updated_at = Utc::now();
                    self.storage.upsert_download(record)?;
                    self.emit_progress(record.id.clone(), record.total_bytes, downloaded, 0, &[], DownloadStatus::Failed);
                    return Err(engine_err);
                }
                None => break,
            }
        }

        file.flush().await?;
        file.sync_all().await?;

        record.downloaded_bytes = downloaded;
        if record.total_bytes.is_none() {
            record.total_bytes = Some(downloaded);
        }
        record.status = DownloadStatus::Completed;
        record.error_message = None;
        record.updated_at = Utc::now();
        self.storage.upsert_download(record)?;
        self.emit_progress(
            record.id.clone(),
            record.total_bytes,
            downloaded,
            0,
            &[],
            DownloadStatus::Completed,
        );
        Ok(record.clone())
    }

    fn spawn_progress_reporter(
        &self,
        download_id: String,
        total_bytes: Option<u64>,
        shared_segments: Arc<Mutex<Vec<SegmentState>>>,
        stop_token: CancellationToken,
    ) -> tokio::task::JoinHandle<()> {
        let storage = Arc::clone(&self.storage);
        let tx = self.tx.clone();

        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_millis(PROGRESS_INTERVAL_MS));
            let mut last_tick = Instant::now();
            let mut last_bytes: u64 = {
                let guard = shared_segments.lock().await;
                guard.iter().map(|s| s.downloaded_bytes).sum()
            };

            loop {
                tokio::select! {
                    _ = stop_token.cancelled() => break,
                    _ = interval.tick() => {
                        let snapshot = {
                            let guard = shared_segments.lock().await;
                            guard.clone()
                        };
                        let downloaded: u64 = snapshot.iter().map(|s| s.downloaded_bytes).sum();
                        let elapsed = last_tick.elapsed().as_secs_f64().max(0.001);
                        let delta = downloaded.saturating_sub(last_bytes);
                        let speed_bps = ((delta as f64) / elapsed).round() as u64;
                        last_tick = Instant::now();
                        last_bytes = downloaded;

                        let _ = storage.save_segments(&download_id, &snapshot);
                        let _ = storage.update_status(&download_id, DownloadStatus::Downloading, downloaded, None);

                        let _ = tx.send(ProgressEvent {
                            download_id: download_id.clone(),
                            total_bytes,
                            downloaded_bytes: downloaded,
                            speed_bps,
                            segments: snapshot.iter().map(SegmentProgress::from).collect(),
                            status: DownloadStatus::Downloading,
                        });
                    }
                }
            }
        })
    }

    fn emit_progress(
        &self,
        download_id: String,
        total_bytes: Option<u64>,
        downloaded_bytes: u64,
        speed_bps: u64,
        segments: &[SegmentState],
        status: DownloadStatus,
    ) {
        let _ = self.tx.send(ProgressEvent {
            download_id,
            total_bytes,
            downloaded_bytes,
            speed_bps,
            segments: segments.iter().map(SegmentProgress::from).collect(),
            status,
        });
    }
}

#[allow(clippy::too_many_arguments)]
async fn download_segment_with_retries(
    client: Client,
    url: String,
    save_path: PathBuf,
    seg_idx: usize,
    total_segments: usize,
    if_range: Option<String>,
    shared_segments: Arc<Mutex<Vec<SegmentState>>>,
    limiter: Arc<SpeedLimiter>,
    max_retries: u32,
    cancel_token: CancellationToken,
) -> Result<(), EngineError> {
    let mut attempt = 0u32;

    loop {
        if cancel_token.is_cancelled() {
            return Err(EngineError::Cancelled);
        }

        match download_segment_once(
            &client,
            &url,
            &save_path,
            seg_idx,
            total_segments,
            if_range.as_deref(),
            &shared_segments,
            &limiter,
            &cancel_token,
        )
        .await
        {
            Ok(()) => return Ok(()),
            Err(EngineError::Cancelled) => return Err(EngineError::Cancelled),
            Err(err) if err.is_retryable() && attempt < max_retries => {
                let backoff_ms = 200u64.saturating_mul(1u64 << attempt.min(6));
                attempt += 1;
                tokio::select! {
                    _ = cancel_token.cancelled() => return Err(EngineError::Cancelled),
                    _ = tokio::time::sleep(Duration::from_millis(backoff_ms)) => {}
                }
            }
            Err(err) => return Err(err),
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn download_segment_once(
    client: &Client,
    url: &str,
    save_path: &Path,
    seg_idx: usize,
    total_segments: usize,
    if_range: Option<&str>,
    shared_segments: &Arc<Mutex<Vec<SegmentState>>>,
    limiter: &SpeedLimiter,
    cancel_token: &CancellationToken,
) -> Result<(), EngineError> {
    let (start_byte, end_byte, already_downloaded) = {
        let guard = shared_segments.lock().await;
        let seg = &guard[seg_idx];
        if seg.completed || seg.downloaded_bytes >= seg.len() {
            return Ok(());
        }
        (seg.start_byte, seg.end_byte, seg.downloaded_bytes)
    };

    let current_start = start_byte + already_downloaded;
    let range_header = format!("bytes={current_start}-{end_byte}");

    let mut req = client.get(url).header(RANGE, range_header);
    if let Some(validator) = if_range {
        req = req.header(IF_RANGE, validator);
    }

    let resp = tokio::select! {
        _ = cancel_token.cancelled() => return Err(EngineError::Cancelled),
        res = req.send() => res?,
    };

    let status = resp.status();
    let allowed = status == StatusCode::PARTIAL_CONTENT
        || (status == StatusCode::OK && total_segments == 1 && current_start == 0);
    if !allowed {
        if status == StatusCode::OK {
            return Err(EngineError::InvalidRange(format!(
                "expected 206 Partial Content for {current_start}-{end_byte}, got 200 OK"
            )));
        }
        return Err(EngineError::HttpStatus {
            status: status.as_u16(),
            url: url.to_string(),
        });
    }

    let mut file = OpenOptions::new().write(true).open(save_path).await?;
    file.seek(SeekFrom::Start(current_start)).await?;

    let seg_total_len = end_byte - start_byte + 1;
    let mut written_in_seg = already_downloaded;
    let mut stream = resp.bytes_stream();

    loop {
        if cancel_token.is_cancelled() {
            file.flush().await?;
            return Err(EngineError::Cancelled);
        }

        let next_item = tokio::select! {
            _ = cancel_token.cancelled() => {
                file.flush().await?;
                return Err(EngineError::Cancelled);
            }
            item = stream.next() => item,
        };

        match next_item {
            Some(Ok(chunk)) => {
                let remaining = seg_total_len.saturating_sub(written_in_seg) as usize;
                if remaining == 0 {
                    break;
                }
                let to_write = chunk.len().min(remaining);
                limiter.acquire(to_write as u64).await;
                file.write_all(&chunk[..to_write]).await?;
                written_in_seg += to_write as u64;

                let mut guard = shared_segments.lock().await;
                guard[seg_idx].downloaded_bytes = written_in_seg;
                if written_in_seg >= seg_total_len {
                    guard[seg_idx].completed = true;
                }
            }
            Some(Err(err)) => {
                file.flush().await?;
                return Err(EngineError::Network(err));
            }
            None => break,
        }
    }

    file.flush().await?;

    let mut guard = shared_segments.lock().await;
    if guard[seg_idx].downloaded_bytes >= seg_total_len {
        guard[seg_idx].completed = true;
        Ok(())
    } else {
        Err(EngineError::Io(std::io::Error::new(
            std::io::ErrorKind::UnexpectedEof,
            format!(
                "segment {} ended early ({}/{})",
                seg_idx, guard[seg_idx].downloaded_bytes, seg_total_len
            ),
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_plan_segments_splits_contiguously() {
        let segs = plan_segments(1_000_003, 8);
        assert_eq!(segs.len(), 8);
        assert_eq!(segs.first().unwrap().start_byte, 0);
        assert_eq!(segs.last().unwrap().end_byte, 1_000_002);

        let mut expected_start = 0;
        for seg in &segs {
            assert_eq!(seg.start_byte, expected_start);
            expected_start = seg.end_byte + 1;
        }
        assert_eq!(expected_start, 1_000_003);
    }

    #[test]
    fn test_plan_segments_small_file_single_segment() {
        let segs = plan_segments(64 * 1024, 8);
        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].start_byte, 0);
        assert_eq!(segs[0].end_byte, 64 * 1024 - 1);
    }
}
