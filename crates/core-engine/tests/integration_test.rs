use std::sync::Arc;
use std::time::Duration;

use core_engine::{DownloadConfig, DownloadEngine, DownloadStatus, Storage};
use sha2::{Digest, Sha256};
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_util::sync::CancellationToken;

fn deterministic_payload(size: usize) -> Vec<u8> {
    (0..size)
        .map(|i| ((i.wrapping_mul(31) ^ (i >> 5)) & 0xFF) as u8)
        .collect()
}

fn sha256_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    format!("{:x}", hasher.finalize())
}

struct TestServer {
    addr: String,
    shutdown: CancellationToken,
}

impl Drop for TestServer {
    fn drop(&mut self) {
        self.shutdown.cancel();
    }
}

async fn start_test_server(
    payload: Arc<Vec<u8>>,
    support_range: bool,
    chunk_delay: Option<Duration>,
) -> TestServer {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = format!("http://{}", listener.local_addr().unwrap());
    let shutdown = CancellationToken::new();
    let server_shutdown = shutdown.clone();

    tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = server_shutdown.cancelled() => break,
                accepted = listener.accept() => {
                    if let Ok((stream, _)) = accepted {
                        let data = Arc::clone(&payload);
                        tokio::spawn(async move {
                            let _ = handle_connection(stream, data, support_range, chunk_delay).await;
                        });
                    }
                }
            }
        }
    });

    TestServer { addr, shutdown }
}

async fn handle_connection(
    mut stream: TcpStream,
    payload: Arc<Vec<u8>>,
    support_range: bool,
    chunk_delay: Option<Duration>,
) -> std::io::Result<()> {
    let mut buf = Vec::with_capacity(2048);
    let mut tmp = [0u8; 1024];
    loop {
        let n = stream.read(&mut tmp).await?;
        if n == 0 {
            return Ok(());
        }
        buf.extend_from_slice(&tmp[..n]);
        if buf.windows(4).any(|w| w == b"\r\n\r\n") {
            break;
        }
        if buf.len() > 32 * 1024 {
            return Ok(());
        }
    }

    let req_text = String::from_utf8_lossy(&buf);
    let mut lines = req_text.lines();
    let request_line = lines.next().unwrap_or("");
    let method = request_line.split_whitespace().next().unwrap_or("GET");

    let mut range_header: Option<String> = None;
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("Range") {
                range_header = Some(v.trim().to_string());
            }
        }
    }

    let total_len = payload.len();
    let accept_ranges_line = if support_range {
        "Accept-Ranges: bytes\r\n"
    } else {
        "Accept-Ranges: none\r\n"
    };

    if method.eq_ignore_ascii_case("HEAD") {
        let headers = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {total_len}\r\n{accept_ranges_line}ETag: \"test-etag-1\"\r\nContent-Disposition: attachment; filename=\"sample.bin\"\r\nConnection: close\r\n\r\n"
        );
        stream.write_all(headers.as_bytes()).await?;
        stream.flush().await?;
        return Ok(());
    }

    if support_range {
        if let Some(range_val) = range_header {
            if let Some((start, end)) = parse_byte_range(&range_val, total_len) {
                let slice = &payload[start..=end];
                let slice_len = slice.len();
                let headers = format!(
                    "HTTP/1.1 206 Partial Content\r\nContent-Length: {slice_len}\r\nContent-Range: bytes {start}-{end}/{total_len}\r\nAccept-Ranges: bytes\r\nETag: \"test-etag-1\"\r\nConnection: close\r\n\r\n"
                );
                stream.write_all(headers.as_bytes()).await?;
                write_chunked_with_delay(&mut stream, slice, chunk_delay).await?;
                stream.flush().await?;
                return Ok(());
            }
        }
    }

    let headers = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {total_len}\r\n{accept_ranges_line}ETag: \"test-etag-1\"\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(headers.as_bytes()).await?;
    write_chunked_with_delay(&mut stream, &payload, chunk_delay).await?;
    stream.flush().await?;
    Ok(())
}

async fn write_chunked_with_delay(
    stream: &mut TcpStream,
    data: &[u8],
    delay: Option<Duration>,
) -> std::io::Result<()> {
    if let Some(d) = delay {
        for chunk in data.chunks(16 * 1024) {
            stream.write_all(chunk).await?;
            stream.flush().await?;
            tokio::time::sleep(d).await;
        }
        Ok(())
    } else {
        stream.write_all(data).await
    }
}

fn parse_byte_range(header: &str, total_len: usize) -> Option<(usize, usize)> {
    let spec = header.strip_prefix("bytes=")?;
    let (s_str, e_str) = spec.split_once('-')?;
    let start: usize = s_str.trim().parse().ok()?;
    let end: usize = if e_str.trim().is_empty() {
        total_len.checked_sub(1)?
    } else {
        e_str.trim().parse::<usize>().ok()?.min(total_len.checked_sub(1)?)
    };
    if start <= end && end < total_len {
        Some((start, end))
    } else {
        None
    }
}

fn build_test_engine(storage: Arc<Storage>) -> DownloadEngine {
    let client = reqwest::Client::builder()
        .no_proxy()
        .build()
        .unwrap();
    DownloadEngine::with_client(storage, client)
}

#[tokio::test]
async fn test_multi_segment_download_integrity() {
    let payload = Arc::new(deterministic_payload(2 * 1024 * 1024));
    let expected_hash = sha256_hex(&payload);
    let server = start_test_server(Arc::clone(&payload), true, None).await;

    let tmp_dir = TempDir::new().unwrap();
    let save_path = tmp_dir.path().join("multi.bin");
    let storage = Arc::new(Storage::open_in_memory().unwrap());
    let engine = build_test_engine(Arc::clone(&storage));

    let url = format!("{}/sample.bin", server.addr);
    let config = DownloadConfig {
        connections: 8,
        max_retries: 2,
        speed_limit_bps: None,
    };
    let cancel = CancellationToken::new();

    let record = engine
        .download(None, &url, &save_path, config, cancel)
        .await
        .unwrap();

    assert_eq!(record.status, DownloadStatus::Completed);
    assert_eq!(record.total_bytes, Some(payload.len() as u64));
    assert_eq!(record.downloaded_bytes, payload.len() as u64);

    let file_bytes = std::fs::read(&save_path).unwrap();
    assert_eq!(sha256_hex(&file_bytes), expected_hash);
}

#[tokio::test]
async fn test_pause_and_resume_integrity() {
    let payload = Arc::new(deterministic_payload(2 * 1024 * 1024));
    let expected_hash = sha256_hex(&payload);
    let server = start_test_server(
        Arc::clone(&payload),
        true,
        Some(Duration::from_millis(8)),
    )
    .await;

    let tmp_dir = TempDir::new().unwrap();
    let save_path = tmp_dir.path().join("resumable.bin");
    let storage = Arc::new(Storage::open_in_memory().unwrap());
    let engine = Arc::new(build_test_engine(Arc::clone(&storage)));

    let url = format!("{}/resumable.bin", server.addr);
    let download_id = "resume-test-1".to_string();
    let config = DownloadConfig {
        connections: 4,
        max_retries: 2,
        speed_limit_bps: None,
    };

    let cancel_first = CancellationToken::new();
    let mut rx = engine.subscribe();

    let engine_clone = Arc::clone(&engine);
    let id_clone = download_id.clone();
    let url_clone = url.clone();
    let path_clone = save_path.clone();
    let config_clone = config.clone();
    let token_clone = cancel_first.clone();

    let first_handle = tokio::spawn(async move {
        engine_clone
            .download(Some(id_clone), &url_clone, &path_clone, config_clone, token_clone)
            .await
    });

    // Wait until some progress has been reported, then cancel to pause.
    let timeout = tokio::time::sleep(Duration::from_secs(10));
    tokio::pin!(timeout);
    loop {
        tokio::select! {
            _ = &mut timeout => panic!("timed out waiting for partial progress before pause"),
            ev = rx.recv() => {
                if let Ok(progress) = ev {
                    if progress.download_id == download_id && progress.downloaded_bytes > 0 {
                        cancel_first.cancel();
                        break;
                    }
                }
            }
        }
    }

    let paused_record = first_handle.await.unwrap().unwrap();
    assert_eq!(paused_record.status, DownloadStatus::Paused);
    assert!(paused_record.downloaded_bytes > 0);
    assert!(paused_record.downloaded_bytes < payload.len() as u64);

    let saved_segments = storage.get_segments(&download_id).unwrap();
    assert!(!saved_segments.is_empty());

    // Resume the same download_id
    let resumed_record = engine
        .download(
            Some(download_id),
            &url,
            &save_path,
            config,
            CancellationToken::new(),
        )
        .await
        .unwrap();

    assert_eq!(resumed_record.status, DownloadStatus::Completed);
    assert_eq!(resumed_record.downloaded_bytes, payload.len() as u64);

    let file_bytes = std::fs::read(&save_path).unwrap();
    assert_eq!(sha256_hex(&file_bytes), expected_hash);
}

#[tokio::test]
async fn test_non_range_fallback() {
    let payload = Arc::new(deterministic_payload(512 * 1024));
    let expected_hash = sha256_hex(&payload);
    let server = start_test_server(Arc::clone(&payload), false, None).await;

    let tmp_dir = TempDir::new().unwrap();
    let save_path = tmp_dir.path().join("single.bin");
    let storage = Arc::new(Storage::open_in_memory().unwrap());
    let engine = build_test_engine(Arc::clone(&storage));

    let url = format!("{}/single.bin", server.addr);
    let record = engine
        .download(
            None,
            &url,
            &save_path,
            DownloadConfig::default(),
            CancellationToken::new(),
        )
        .await
        .unwrap();

    assert_eq!(record.status, DownloadStatus::Completed);
    assert!(!record.supports_range);
    assert_eq!(record.downloaded_bytes, payload.len() as u64);

    let file_bytes = std::fs::read(&save_path).unwrap();
    assert_eq!(sha256_hex(&file_bytes), expected_hash);
}
