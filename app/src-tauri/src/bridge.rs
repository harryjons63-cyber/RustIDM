use std::time::Duration;

use media_reels::QualityPreset;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use crate::{enqueue_file_task, enqueue_reel_task, AppState};

pub const BRIDGE_ADDR: &str = "127.0.0.1:47621";

#[derive(Debug, Deserialize)]
pub struct EnqueueRequest {
    pub url: String,
    pub kind: Option<String>,
    pub filename: Option<String>,
    pub quality: Option<QualityPreset>,
}

#[derive(Debug, Deserialize)]
pub struct ProbeRequest {
    pub url: String,
}

#[derive(Debug, Deserialize)]
pub struct PrepareRequest {
    pub url: String,
    pub kind: Option<String>,
    pub quality: Option<QualityPreset>,
    pub title: Option<String>,
    pub thumbnail: Option<String>,
    pub format_label: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PrepareDownloadEvent {
    pub url: String,
    pub kind: String,
    pub quality: QualityPreset,
    pub title: Option<String>,
    pub thumbnail: Option<String>,
    pub format_label: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExternalEnqueueEvent {
    pub download_id: String,
    pub url: String,
    pub kind: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ParsedHttpRequest {
    pub method: String,
    pub path: String,
    pub origin: Option<String>,
    pub content_length: usize,
    pub header_end: usize,
}

/// Returns true if `url` points to a known Reels / Shorts / social video host.
pub fn is_reel_or_media_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return false;
    }

    const MEDIA_PATTERNS: &[&str] = &[
        "instagram.com/reel",
        "instagram.com/reels",
        "instagram.com/p/",
        "tiktok.com/",
        "vm.tiktok.com/",
        "youtube.com/shorts",
        "youtube.com/watch",
        "youtu.be/",
        "facebook.com/reel",
        "fb.watch/",
        "x.com/",
        "twitter.com/",
    ];

    MEDIA_PATTERNS.iter().any(|p| lower.contains(p))
}

/// Parses HTTP/1.1 request headers up to `\r\n\r\n`, returning header metadata and body start offset.
pub fn parse_http_request(raw: &[u8]) -> Option<ParsedHttpRequest> {
    let header_end = raw.windows(4).position(|w| w == b"\r\n\r\n")? + 4;
    let header_str = std::str::from_utf8(&raw[..header_end]).ok()?;
    let mut lines = header_str.lines();
    let request_line = lines.next()?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next()?.to_ascii_uppercase();
    let raw_target = parts.next()?;
    let path = raw_target.split('?').next().unwrap_or(raw_target).to_string();

    let mut origin: Option<String> = None;
    let mut content_length: usize = 0;

    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim();
            let val = v.trim();
            if key.eq_ignore_ascii_case("Origin") {
                origin = Some(val.to_string());
            } else if key.eq_ignore_ascii_case("Content-Length") {
                if let Ok(len) = val.parse::<usize>() {
                    content_length = len;
                }
            }
        }
    }

    Some(ParsedHttpRequest {
        method,
        path,
        origin,
        content_length,
        header_end,
    })
}

/// Starts the local loopback HTTP bridge on `127.0.0.1:47621` for browser extension integration.
pub async fn start_bridge_server(app: AppHandle) {
    let listener = match TcpListener::bind(BRIDGE_ADDR).await {
        Ok(l) => l,
        Err(err) => {
            eprintln!("RustIDM bridge could not bind to {BRIDGE_ADDR}: {err}");
            return;
        }
    };

    loop {
        if let Ok((stream, _)) = listener.accept().await {
            let app_clone = app.clone();
            tokio::spawn(async move {
                let _ = handle_client(stream, app_clone).await;
            });
        }
    }
}

async fn handle_client(mut stream: TcpStream, app: AppHandle) -> std::io::Result<()> {
    let mut buf = Vec::with_capacity(4096);
    let mut tmp = [0u8; 2048];

    let parsed = loop {
        let read_res = tokio::time::timeout(Duration::from_secs(5), stream.read(&mut tmp)).await;
        let n = match read_res {
            Ok(Ok(n)) if n > 0 => n,
            _ => return Ok(()),
        };
        buf.extend_from_slice(&tmp[..n]);
        if let Some(req) = parse_http_request(&buf) {
            break req;
        }
        if buf.len() > 32 * 1024 {
            write_json_response(&mut stream, 400, "Bad Request", None, r#"{"ok":false,"error":"header too large"}"#).await?;
            return Ok(());
        }
    };

    if parsed.content_length > 256 * 1024 {
        write_json_response(&mut stream, 413, "Payload Too Large", parsed.origin.as_deref(), r#"{"ok":false,"error":"payload too large"}"#).await?;
        return Ok(());
    }

    let total_needed = parsed.header_end + parsed.content_length;
    while buf.len() < total_needed {
        let read_res = tokio::time::timeout(Duration::from_secs(5), stream.read(&mut tmp)).await;
        let n = match read_res {
            Ok(Ok(n)) if n > 0 => n,
            _ => break,
        };
        buf.extend_from_slice(&tmp[..n]);
    }

    let origin = parsed.origin.as_deref();

    if parsed.method == "OPTIONS" {
        write_cors_preflight(&mut stream, origin).await?;
        return Ok(());
    }

    if parsed.method == "GET" && parsed.path == "/health" {
        write_json_response(
            &mut stream,
            200,
            "OK",
            origin,
            r#"{"ok":true,"app":"RustIDM","version":"0.1.0"}"#,
        )
        .await?;
        return Ok(());
    }

    if parsed.method == "POST" && parsed.path == "/probe" {
        let end = total_needed.min(buf.len());
        let body_bytes = &buf[parsed.header_end..end];
        let req: ProbeRequest = match serde_json::from_slice(body_bytes) {
            Ok(r) => r,
            Err(err) => {
                let msg = serde_json::json!({ "ok": false, "error": format!("invalid json: {err}") }).to_string();
                write_json_response(&mut stream, 400, "Bad Request", origin, &msg).await?;
                return Ok(());
            }
        };

        let url = req.url.trim().to_string();
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            write_json_response(
                &mut stream,
                400,
                "Bad Request",
                origin,
                r#"{"ok":false,"error":"only http/https URLs are supported"}"#,
            )
            .await?;
            return Ok(());
        }

        let state = app.state::<AppState>();
        match state.media.probe(&url).await {
            Ok(info) => {
                let resp = serde_json::json!({ "ok": true, "info": info }).to_string();
                write_json_response(&mut stream, 200, "OK", origin, &resp).await?;
            }
            Err(err) => {
                let resp = serde_json::json!({ "ok": false, "error": err.to_string() }).to_string();
                write_json_response(&mut stream, 500, "Internal Server Error", origin, &resp).await?;
            }
        }
        return Ok(());
    }

    if parsed.method == "POST" && parsed.path == "/prepare" {
        let end = total_needed.min(buf.len());
        let body_bytes = &buf[parsed.header_end..end];
        let req: PrepareRequest = match serde_json::from_slice(body_bytes) {
            Ok(r) => r,
            Err(err) => {
                let msg = serde_json::json!({ "ok": false, "error": format!("invalid json: {err}") }).to_string();
                write_json_response(&mut stream, 400, "Bad Request", origin, &msg).await?;
                return Ok(());
            }
        };

        let url = req.url.trim().to_string();
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            write_json_response(
                &mut stream,
                400,
                "Bad Request",
                origin,
                r#"{"ok":false,"error":"only http/https URLs are supported"}"#,
            )
            .await?;
            return Ok(());
        }

        let kind = match req.kind.as_deref().map(|k| k.trim().to_ascii_lowercase()).as_deref() {
            Some("file") => "file".to_string(),
            Some("reel") | Some("media") => "reel".to_string(),
            _ => if is_reel_or_media_url(&url) { "reel".to_string() } else { "reel".to_string() },
        };

        let event = PrepareDownloadEvent {
            url,
            kind,
            quality: req.quality.unwrap_or(QualityPreset::BestMp4),
            title: req.title,
            thumbnail: req.thumbnail,
            format_label: req.format_label,
        };

        {
            let state = app.state::<AppState>();
            let mut pending = state.pending_prepare.lock().await;
            *pending = Some(event.clone());
        }

        if let Some(w) = app.get_webview_window("main") {
            let _ = w.unminimize();
            let _ = w.center();
            let _ = w.set_always_on_top(true);
            let _ = w.show();
            let _ = w.set_focus();
            let w_clone = w.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(400)).await;
                let _ = w_clone.set_always_on_top(false);
            });
        }

        let _ = app.emit("prepare-download", event);

        write_json_response(
            &mut stream,
            200,
            "OK",
            origin,
            r#"{"ok":true,"opened":true}"#,
        )
        .await?;
        return Ok(());
    }

    if parsed.method == "POST" && parsed.path == "/enqueue" {
        let end = total_needed.min(buf.len());
        let body_bytes = &buf[parsed.header_end..end];
        let req: EnqueueRequest = match serde_json::from_slice(body_bytes) {
            Ok(r) => r,
            Err(err) => {
                let msg = serde_json::json!({ "ok": false, "error": format!("invalid json: {err}") }).to_string();
                write_json_response(&mut stream, 400, "Bad Request", origin, &msg).await?;
                return Ok(());
            }
        };

        let url = req.url.trim().to_string();
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            write_json_response(
                &mut stream,
                400,
                "Bad Request",
                origin,
                r#"{"ok":false,"error":"only http/https URLs are supported"}"#,
            )
            .await?;
            return Ok(());
        }

        let is_reel = match req.kind.as_deref().map(|k| k.trim().to_ascii_lowercase()).as_deref() {
            Some("reel") | Some("media") => true,
            Some("file") => false,
            _ => is_reel_or_media_url(&url),
        };

        let state = app.state::<AppState>();
        let result = if is_reel {
            enqueue_reel_task(
                &state,
                None,
                url.clone(),
                None,
                req.quality.unwrap_or(QualityPreset::BestMp4),
            )
            .await
            .map(|id| (id, "reel"))
        } else {
            enqueue_file_task(&state, None, url.clone(), None, req.filename, 8, None)
                .await
                .map(|id| (id, "file"))
        };

        match result {
            Ok((download_id, kind_label)) => {
                let _ = app.emit(
                    "external-enqueue",
                    ExternalEnqueueEvent {
                        download_id: download_id.clone(),
                        url,
                        kind: kind_label.to_string(),
                    },
                );
                let resp = serde_json::json!({
                    "ok": true,
                    "download_id": download_id,
                    "kind": kind_label
                })
                .to_string();
                write_json_response(&mut stream, 200, "OK", origin, &resp).await?;
            }
            Err(err) => {
                let resp = serde_json::json!({
                    "ok": false,
                    "error": err
                })
                .to_string();
                write_json_response(&mut stream, 500, "Internal Server Error", origin, &resp).await?;
            }
        }
        return Ok(());
    }

    write_json_response(
        &mut stream,
        404,
        "Not Found",
        origin,
        r#"{"ok":false,"error":"not found"}"#,
    )
    .await?;
    Ok(())
}

fn allowed_cors_origin(origin: Option<&str>) -> &str {
    match origin {
        Some(o)
            if o.starts_with("chrome-extension://")
                || o.starts_with("edge-extension://")
                || o.starts_with("http://127.0.0.1")
                || o.starts_with("http://localhost") =>
        {
            o
        }
        _ => "*",
    }
}

async fn write_cors_preflight(stream: &mut TcpStream, origin: Option<&str>) -> std::io::Result<()> {
    let allow_origin = allowed_cors_origin(origin);
    let resp = format!(
        "HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: {allow_origin}\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(resp.as_bytes()).await?;
    stream.flush().await
}

async fn write_json_response(
    stream: &mut TcpStream,
    code: u16,
    reason: &str,
    origin: Option<&str>,
    body: &str,
) -> std::io::Result<()> {
    let allow_origin = allowed_cors_origin(origin);
    let resp = format!(
        "HTTP/1.1 {code} {reason}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: {allow_origin}\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(resp.as_bytes()).await?;
    stream.flush().await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_reel_or_media_url() {
        assert!(is_reel_or_media_url("https://www.instagram.com/reel/C9xyz123/"));
        assert!(is_reel_or_media_url("https://www.tiktok.com/@user/video/123456"));
        assert!(is_reel_or_media_url("https://youtube.com/shorts/abcDEF"));
        assert!(is_reel_or_media_url("https://youtu.be/dQw4w9WgXcQ"));
        assert!(is_reel_or_media_url("https://x.com/user/status/12345"));

        assert!(!is_reel_or_media_url("https://example.com/archive.zip"));
        assert!(!is_reel_or_media_url("ftp://example.com/file.bin"));
    }

    #[test]
    fn test_parse_http_request_health_and_enqueue() {
        let raw_get = b"GET /health HTTP/1.1\r\nHost: 127.0.0.1:47621\r\nOrigin: chrome-extension://abcdef\r\n\r\n";
        let parsed = parse_http_request(raw_get).unwrap();
        assert_eq!(parsed.method, "GET");
        assert_eq!(parsed.path, "/health");
        assert_eq!(parsed.origin.as_deref(), Some("chrome-extension://abcdef"));
        assert_eq!(parsed.content_length, 0);

        let body = r#"{"url":"https://instagram.com/reel/123","kind":"reel"}"#;
        let raw_post = format!(
            "POST /enqueue HTTP/1.1\r\nHost: 127.0.0.1:47621\r\nContent-Length: {}\r\n\r\n{}",
            body.len(),
            body
        );
        let parsed_post = parse_http_request(raw_post.as_bytes()).unwrap();
        assert_eq!(parsed_post.method, "POST");
        assert_eq!(parsed_post.path, "/enqueue");
        assert_eq!(parsed_post.content_length, body.len());
        assert_eq!(
            &raw_post.as_bytes()[parsed_post.header_end..],
            body.as_bytes()
        );
    }
}
