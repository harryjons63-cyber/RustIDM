use std::cmp::Reverse;
use std::path::PathBuf;

use serde::Deserialize;

use crate::error::MediaError;
use crate::types::{MediaFormat, MediaInfo};

#[derive(Debug, Deserialize)]
struct RawYtDlpInfo {
    id: Option<String>,
    title: Option<String>,
    uploader: Option<String>,
    channel: Option<String>,
    duration: Option<f64>,
    thumbnail: Option<String>,
    webpage_url: Option<String>,
    extractor: Option<String>,
    #[serde(default)]
    formats: Vec<RawYtDlpFormat>,
}

#[derive(Debug, Deserialize)]
struct RawYtDlpFormat {
    format_id: Option<String>,
    ext: Option<String>,
    resolution: Option<String>,
    height: Option<u32>,
    width: Option<u32>,
    fps: Option<f32>,
    filesize: Option<u64>,
    filesize_approx: Option<u64>,
    vcodec: Option<String>,
    acodec: Option<String>,
    format_note: Option<String>,
}

/// Parses `yt-dlp --dump-single-json` output into a normalized `MediaInfo`.
pub fn parse_ytdlp_json(raw_json: &str, fallback_url: &str) -> Result<MediaInfo, MediaError> {
    let raw: RawYtDlpInfo = serde_json::from_str(raw_json)?;

    let mut formats: Vec<MediaFormat> = raw
        .formats
        .into_iter()
        .filter_map(|f| {
            let format_id = f.format_id?;
            let ext = f.ext.unwrap_or_else(|| "unknown".to_string());
            let has_video = f
                .vcodec
                .as_deref()
                .map(|v| !v.eq_ignore_ascii_case("none") && !v.is_empty())
                .unwrap_or(false);
            let has_audio = f
                .acodec
                .as_deref()
                .map(|a| !a.eq_ignore_ascii_case("none") && !a.is_empty())
                .unwrap_or(false);

            Some(MediaFormat {
                format_id,
                ext,
                resolution: f.resolution,
                height: f.height,
                width: f.width,
                fps: f.fps,
                filesize: f.filesize.or(f.filesize_approx),
                vcodec: f.vcodec,
                acodec: f.acodec,
                has_video,
                has_audio,
                format_note: f.format_note,
            })
        })
        .collect();

    formats.sort_by_key(|f| (Reverse(f.height.unwrap_or(0)), Reverse(f.filesize.unwrap_or(0))));

    Ok(MediaInfo {
        id: raw.id,
        title: raw
            .title
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| "Untitled Media".to_string()),
        uploader: raw.uploader.or(raw.channel),
        duration_secs: raw.duration,
        thumbnail: raw.thumbnail,
        webpage_url: raw
            .webpage_url
            .filter(|u| !u.trim().is_empty())
            .unwrap_or_else(|| fallback_url.to_string()),
        extractor: raw.extractor,
        formats,
    })
}

/// Structured event parsed from a single `yt-dlp` stdout line.
#[derive(Debug, Clone, PartialEq)]
pub enum ParsedLine {
    DownloadProgress {
        downloaded_bytes: u64,
        total_bytes: Option<u64>,
        speed_bps: Option<u64>,
        eta_secs: Option<u64>,
        percent: f32,
    },
    PostProcess {
        status: String,
    },
    FinalPath(PathBuf),
}

/// Parses a structured template line emitted by `yt-dlp`.
pub fn parse_output_line(line: &str) -> Option<ParsedLine> {
    let trimmed = line.trim();

    if let Some(rest) = trimmed.strip_prefix("RUSTIDM_PROG|") {
        let parts: Vec<&str> = rest.split('|').collect();
        if parts.len() < 6 {
            return None;
        }
        let downloaded_bytes = parse_opt_u64(parts[0]).unwrap_or(0);
        let total_bytes = parse_opt_u64(parts[1]).or_else(|| parse_opt_u64(parts[2]));
        let speed_bps = parse_opt_u64(parts[3]);
        let eta_secs = parse_opt_u64(parts[4]);
        let percent = parse_percent(parts[5]).unwrap_or_else(|| match total_bytes {
            Some(total) if total > 0 => ((downloaded_bytes as f64 / total as f64) * 100.0) as f32,
            _ => 0.0,
        });

        return Some(ParsedLine::DownloadProgress {
            downloaded_bytes,
            total_bytes,
            speed_bps,
            eta_secs,
            percent,
        });
    }

    if let Some(status) = trimmed.strip_prefix("RUSTIDM_POST|") {
        return Some(ParsedLine::PostProcess {
            status: status.trim().to_string(),
        });
    }

    if let Some(path_str) = trimmed.strip_prefix("RUSTIDM_FINAL_PATH|") {
        let cleaned = path_str.trim();
        if !cleaned.is_empty() {
            return Some(ParsedLine::FinalPath(PathBuf::from(cleaned)));
        }
    }

    None
}

fn parse_opt_u64(raw: &str) -> Option<u64> {
    let s = raw.trim();
    if s.is_empty() || s.eq_ignore_ascii_case("na") || s.eq_ignore_ascii_case("none") {
        return None;
    }
    if let Ok(v) = s.parse::<u64>() {
        return Some(v);
    }
    s.parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v >= 0.0)
        .map(|v| v.round() as u64)
}

fn parse_percent(raw: &str) -> Option<f32> {
    let cleaned = raw.trim().trim_end_matches('%').trim();
    if cleaned.is_empty()
        || cleaned.eq_ignore_ascii_case("na")
        || cleaned.eq_ignore_ascii_case("none")
    {
        return None;
    }
    cleaned
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite())
        .map(|v| v.clamp(0.0, 100.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::QualityPreset;

    #[test]
    fn test_parse_ytdlp_json_and_sort_formats() {
        let json = r#"{
            "id": "abc123",
            "title": "Sample Reel",
            "channel": "Creator",
            "duration": 18.5,
            "thumbnail": "https://img.example/thumb.jpg",
            "webpage_url": "https://example.com/reel/abc123",
            "extractor": "Instagram",
            "formats": [
                {
                    "format_id": "low",
                    "ext": "mp4",
                    "height": 480,
                    "filesize_approx": 1500000,
                    "vcodec": "avc1",
                    "acodec": "mp4a"
                },
                {
                    "format_id": "hd",
                    "ext": "mp4",
                    "height": 1080,
                    "filesize": 4500000,
                    "vcodec": "avc1",
                    "acodec": "none"
                },
                {
                    "format_id": "audio",
                    "ext": "m4a",
                    "filesize": 400000,
                    "vcodec": "none",
                    "acodec": "mp4a"
                }
            ]
        }"#;

        let info = parse_ytdlp_json(json, "https://fallback.example").unwrap();
        assert_eq!(info.id.as_deref(), Some("abc123"));
        assert_eq!(info.title, "Sample Reel");
        assert_eq!(info.uploader.as_deref(), Some("Creator"));
        assert_eq!(info.formats.len(), 3);

        // Sorted descending by height then filesize
        assert_eq!(info.formats[0].format_id, "hd");
        assert!(info.formats[0].has_video);
        assert!(!info.formats[0].has_audio);

        assert_eq!(info.formats[1].format_id, "low");
        assert_eq!(info.formats[1].filesize, Some(1500000));
        assert!(info.formats[1].has_video && info.formats[1].has_audio);

        assert_eq!(info.formats[2].format_id, "audio");
        assert!(!info.formats[2].has_video);
        assert!(info.formats[2].has_audio);
    }

    #[test]
    fn test_parse_output_lines() {
        let prog = parse_output_line("RUSTIDM_PROG|524288|NA|1048576|131072.4|4| 50.0%").unwrap();
        assert_eq!(
            prog,
            ParsedLine::DownloadProgress {
                downloaded_bytes: 524288,
                total_bytes: Some(1048576),
                speed_bps: Some(131072),
                eta_secs: Some(4),
                percent: 50.0,
            }
        );

        let post = parse_output_line("RUSTIDM_POST|started").unwrap();
        assert_eq!(
            post,
            ParsedLine::PostProcess {
                status: "started".to_string()
            }
        );

        let final_path = parse_output_line("RUSTIDM_FINAL_PATH|C:\\Videos\\reel.mp4").unwrap();
        assert_eq!(
            final_path,
            ParsedLine::FinalPath(PathBuf::from("C:\\Videos\\reel.mp4"))
        );
    }

    #[test]
    fn test_quality_preset_args() {
        let mp3 = QualityPreset::AudioMp3.to_ytdlp_args();
        assert!(mp3.contains(&"-x".to_string()));
        assert!(mp3.contains(&"mp3".to_string()));

        let best = QualityPreset::BestMp4.to_ytdlp_args();
        assert!(best.contains(&"--merge-output-format".to_string()));
        assert!(best.contains(&"mp4".to_string()));
    }
}
