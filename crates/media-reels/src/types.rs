use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use storage::DownloadCategory;

/// Single downloadable stream/format extracted from `yt-dlp` metadata.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaFormat {
    pub format_id: String,
    pub ext: String,
    pub resolution: Option<String>,
    pub height: Option<u32>,
    pub width: Option<u32>,
    pub fps: Option<f32>,
    pub filesize: Option<u64>,
    pub vcodec: Option<String>,
    pub acodec: Option<String>,
    pub has_video: bool,
    pub has_audio: bool,
    pub format_note: Option<String>,
}

/// Probed metadata for a Reel, Short, or video URL.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaInfo {
    pub id: Option<String>,
    pub title: String,
    pub uploader: Option<String>,
    pub duration_secs: Option<f64>,
    pub thumbnail: Option<String>,
    pub webpage_url: String,
    pub extractor: Option<String>,
    pub formats: Vec<MediaFormat>,
}

/// Quality/output preset for Reels and media downloads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QualityPreset {
    BestMp4,
    Height1080,
    Height720,
    Height480,
    AudioMp3,
    AudioM4a,
    CustomFormat(String),
}

impl QualityPreset {
    /// Converts the preset into `yt-dlp` CLI arguments.
    pub fn to_ytdlp_args(&self) -> Vec<String> {
        match self {
            Self::BestMp4 => vec![
                "-f".to_string(),
                "bv*[ext=mp4]+ba[ext=m4a]/b[ext=mp4]/bv*+ba/b".to_string(),
                "--merge-output-format".to_string(),
                "mp4".to_string(),
            ],
            Self::Height1080 => vec![
                "-f".to_string(),
                "bv*[height<=1080]+ba/b[height<=1080]/best".to_string(),
                "--merge-output-format".to_string(),
                "mp4".to_string(),
            ],
            Self::Height720 => vec![
                "-f".to_string(),
                "bv*[height<=720]+ba/b[height<=720]/best".to_string(),
                "--merge-output-format".to_string(),
                "mp4".to_string(),
            ],
            Self::Height480 => vec![
                "-f".to_string(),
                "bv*[height<=480]+ba/b[height<=480]/best".to_string(),
                "--merge-output-format".to_string(),
                "mp4".to_string(),
            ],
            Self::AudioMp3 => vec![
                "-x".to_string(),
                "--audio-format".to_string(),
                "mp3".to_string(),
                "--audio-quality".to_string(),
                "0".to_string(),
            ],
            Self::AudioM4a => vec![
                "-x".to_string(),
                "--audio-format".to_string(),
                "m4a".to_string(),
                "--audio-quality".to_string(),
                "0".to_string(),
            ],
            Self::CustomFormat(fmt) => vec!["-f".to_string(), fmt.clone()],
        }
    }
}

/// Request parameters for downloading a Reel or online media item.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaDownloadRequest {
    pub download_id: Option<String>,
    pub url: String,
    pub output_dir: PathBuf,
    pub quality: QualityPreset,
    pub filename_template: Option<String>,
    pub category: DownloadCategory,
}

impl MediaDownloadRequest {
    /// Convenience constructor for downloading a Reel/Short into `output_dir`.
    pub fn new_reel(
        url: impl Into<String>,
        output_dir: impl Into<PathBuf>,
        quality: QualityPreset,
    ) -> Self {
        Self {
            download_id: None,
            url: url.into(),
            output_dir: output_dir.into(),
            quality,
            filename_template: None,
            category: DownloadCategory::Reel,
        }
    }
}

/// High-level execution stage of a media download.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaStage {
    Probing,
    Downloading,
    PostProcessing,
    Completed,
    Paused,
    Failed,
}

/// Real-time progress event broadcast by `MediaDownloader`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaProgressEvent {
    pub download_id: String,
    pub percent: f32,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub speed_bps: Option<u64>,
    pub eta_secs: Option<u64>,
    pub stage: MediaStage,
    pub status_text: Option<String>,
}
