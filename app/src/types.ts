export type DownloadCategory =
  | "video"
  | "reel"
  | "document"
  | "archive"
  | "audio"
  | "software"
  | "other";

export type DownloadStatus =
  | "queued"
  | "downloading"
  | "paused"
  | "completed"
  | "failed"
  | "cancelled";

export interface SegmentState {
  id: number;
  start_byte: number;
  end_byte: number;
  downloaded_bytes: number;
  completed: boolean;
}

export interface DownloadRecord {
  id: string;
  url: string;
  filename: string;
  save_path: string;
  category: DownloadCategory;
  total_bytes: number | null;
  downloaded_bytes: number;
  status: DownloadStatus;
  etag: string | null;
  last_modified: string | null;
  supports_range: boolean;
  error_message: string | null;
  created_at: string;
  updated_at: string;
}

export interface SegmentProgress {
  id: number;
  start_byte: number;
  end_byte: number;
  downloaded_bytes: number;
  completed: boolean;
}

export interface ProgressEvent {
  download_id: string;
  total_bytes: number | null;
  downloaded_bytes: number;
  speed_bps: number;
  segments: SegmentProgress[];
  status: DownloadStatus;
}

export interface MediaFormat {
  format_id: string;
  ext: string;
  resolution: string | null;
  height: number | null;
  width: number | null;
  fps: number | null;
  filesize: number | null;
  vcodec: string | null;
  acodec: string | null;
  has_video: boolean;
  has_audio: boolean;
  format_note: string | null;
}

export interface MediaInfo {
  id: string | null;
  title: string;
  uploader: string | null;
  duration_secs: number | null;
  thumbnail: string | null;
  webpage_url: string;
  extractor: string | null;
  formats: MediaFormat[];
}

export type MediaStage =
  | "probing"
  | "downloading"
  | "post_processing"
  | "completed"
  | "paused"
  | "failed";

export interface MediaProgressEvent {
  download_id: string;
  percent: number;
  downloaded_bytes: number;
  total_bytes: number | null;
  speed_bps: number | null;
  eta_secs: number | null;
  stage: MediaStage;
  status_text: string | null;
}

export type QualityPreset =
  | "best_mp4"
  | "height1080"
  | "height720"
  | "height480"
  | "audio_mp3"
  | "audio_m4a"
  | { custom_format: string };

export interface ProbeInfoDto {
  total_bytes: number | null;
  supports_range: boolean;
  filename: string;
  final_url: string;
}

export interface AppStatus {
  default_download_dir: string;
  ytdlp_version: string | null;
  ffmpeg_version: string | null;
  filee_version: string | null;
  autostart_enabled: boolean;
}

export interface BrowserInfo {
  id: string;
  name: string;
  exe_path: string;
  extensions_url: string;
}

export interface BrowserIntegrationStatus {
  is_registered: boolean;
  registered_extension_id: string | null;
  detected_extension_id: string | null;
  extension_dir: string | null;
  host_exe_path: string | null;
  manifest_path: string | null;
  browsers: BrowserInfo[];
}

export type SidebarFilter =
  | "all"
  | "downloading"
  | "completed"
  | DownloadCategory;
