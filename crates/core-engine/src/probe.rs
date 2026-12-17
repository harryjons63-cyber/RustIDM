use reqwest::header::{
    HeaderMap, ACCEPT_RANGES, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_RANGE, ETAG,
    LAST_MODIFIED, RANGE,
};
use reqwest::{Client, StatusCode};

use crate::error::EngineError;

/// Metadata discovered from probing a remote download URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbeResult {
    pub total_bytes: Option<u64>,
    pub supports_range: bool,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub filename: String,
    pub final_url: String,
}

/// Probes `url` using `HEAD` and, if needed, a 1-byte `Range` `GET` fallback to determine
/// total size, range support, validators (`ETag` / `Last-Modified`), and suggested filename.
pub async fn probe_url(client: &Client, url: &str) -> Result<ProbeResult, EngineError> {
    let head_resp = client.head(url).send().await;

    if let Ok(resp) = head_resp {
        let status = resp.status();
        let final_url = resp.url().to_string();
        if status.is_success() {
            let headers = resp.headers();
            let total_bytes = parse_content_length(headers);
            let supports_range = header_accepts_bytes(headers);
            let etag = header_string(headers, ETAG);
            let last_modified = header_string(headers, LAST_MODIFIED);
            let filename = extract_filename(headers, &final_url);

            if total_bytes.is_some() {
                return Ok(ProbeResult {
                    total_bytes,
                    supports_range,
                    etag,
                    last_modified,
                    filename,
                    final_url,
                });
            }
        } else if status != StatusCode::METHOD_NOT_ALLOWED && status != StatusCode::NOT_IMPLEMENTED {
            return Err(EngineError::HttpStatus {
                status: status.as_u16(),
                url: url.to_string(),
            });
        }
    }

    // Fallback: GET with Range: bytes=0-0
    let resp = client.get(url).header(RANGE, "bytes=0-0").send().await?;
    let status = resp.status();
    let final_url = resp.url().to_string();

    if !status.is_success() && status != StatusCode::PARTIAL_CONTENT {
        return Err(EngineError::HttpStatus {
            status: status.as_u16(),
            url: url.to_string(),
        });
    }

    let headers = resp.headers();
    let etag = header_string(headers, ETAG);
    let last_modified = header_string(headers, LAST_MODIFIED);
    let filename = extract_filename(headers, &final_url);

    let (total_bytes, supports_range) = if status == StatusCode::PARTIAL_CONTENT {
        let total = parse_content_range_total(headers).or_else(|| parse_content_length(headers));
        (total, total.is_some())
    } else {
        (parse_content_length(headers), header_accepts_bytes(headers))
    };

    Ok(ProbeResult {
        total_bytes,
        supports_range,
        etag,
        last_modified,
        filename,
        final_url,
    })
}

fn header_string(headers: &HeaderMap, key: reqwest::header::HeaderName) -> Option<String> {
    headers
        .get(key)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn header_accepts_bytes(headers: &HeaderMap) -> bool {
    headers
        .get(ACCEPT_RANGES)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_ascii_lowercase().contains("bytes"))
        .unwrap_or(false)
}

fn parse_content_length(headers: &HeaderMap) -> Option<u64> {
    headers
        .get(CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<u64>().ok())
}

fn parse_content_range_total(headers: &HeaderMap) -> Option<u64> {
    let raw = headers.get(CONTENT_RANGE)?.to_str().ok()?;
    // Format: "bytes 0-0/12345" or "bytes 0-0/*"
    let slash_part = raw.split('/').nth(1)?.trim();
    if slash_part == "*" {
        None
    } else {
        slash_part.parse::<u64>().ok()
    }
}

fn extract_filename(headers: &HeaderMap, final_url: &str) -> String {
    if let Some(cd) = headers.get(CONTENT_DISPOSITION).and_then(|v| v.to_str().ok()) {
        if let Some(name) = parse_content_disposition_filename(cd) {
            return sanitize_filename(&name);
        }
    }

    if let Ok(parsed) = reqwest::Url::parse(final_url) {
        if let Some(last) = parsed.path_segments().and_then(|mut s| s.next_back()) {
            let trimmed = last.trim();
            if !trimmed.is_empty() {
                return sanitize_filename(trimmed);
            }
        }
    }

    "download.bin".to_string()
}

fn parse_content_disposition_filename(header: &str) -> Option<String> {
    for part in header.split(';') {
        let part = part.trim();
        let lower = part.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("filename*=") {
            let original_rest = &part[part.len() - rest.len()..];
            let value = original_rest.split("''").nth(1).unwrap_or(original_rest);
            let cleaned = value.trim_matches('"').trim();
            if !cleaned.is_empty() {
                return Some(cleaned.to_string());
            }
        } else if let Some(rest) = lower.strip_prefix("filename=") {
            let original_rest = &part[part.len() - rest.len()..];
            let cleaned = original_rest.trim_matches('"').trim();
            if !cleaned.is_empty() {
                return Some(cleaned.to_string());
            }
        }
    }
    None
}

fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "download.bin".to_string()
    } else {
        trimmed.to_string()
    }
}
