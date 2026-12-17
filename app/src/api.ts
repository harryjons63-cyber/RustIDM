import { invoke } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";
import type {
  AppStatus,
  BrowserIntegrationStatus,
  DownloadRecord,
  MediaInfo,
  MediaProgressEvent,
  ProbeInfoDto,
  ProgressEvent,
  QualityPreset,
  SegmentState,
} from "./types";

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
  }
}

export function isTauri(): boolean {
  return typeof window !== "undefined" && Boolean(window.__TAURI_INTERNALS__);
}

export async function getAppStatus(): Promise<AppStatus> {
  if (!isTauri()) {
    return {
      default_download_dir: "Downloads",
      ytdlp_version: null,
      ffmpeg_version: null,
      filee_version: null,
      autostart_enabled: false,
    };
  }
  return invoke<AppStatus>("get_app_status");
}

export async function getFileeFormats(ext: string): Promise<string[]> {
  if (!isTauri()) return [];
  return invoke<string[]>("get_filee_formats", { ext });
}

export async function convertFile(
  inputPath: string,
  targetFormat: string,
  quality?: number | null
): Promise<string> {
  return invoke<string>("convert_file", {
    inputPath,
    targetFormat,
    quality: quality ?? null,
  });
}

export async function pickLocalFile(): Promise<string | null> {
  if (!isTauri()) return null;
  return invoke<string | null>("pick_local_file");
}

export async function getBrowserIntegrationStatus(): Promise<BrowserIntegrationStatus> {
  if (!isTauri()) {
    return {
      is_registered: false,
      registered_extension_id: null,
      detected_extension_id: null,
      extension_dir: "extension",
      host_exe_path: null,
      manifest_path: null,
      browsers: [],
    };
  }
  return invoke<BrowserIntegrationStatus>("get_browser_integration_status");
}

export async function openBrowserExtensionSetup(
  browserId: string
): Promise<void> {
  if (!isTauri()) return;
  return invoke("open_browser_extension_setup", { browserId });
}

export async function registerBrowserExtension(
  extensionId: string
): Promise<BrowserIntegrationStatus> {
  return invoke<BrowserIntegrationStatus>("register_browser_extension", {
    extensionId,
  });
}

export async function setAutostartEnabled(enabled: boolean): Promise<boolean> {
  if (!isTauri()) return enabled;
  return invoke<boolean>("set_autostart_enabled", { enabled });
}

export async function listDownloads(): Promise<DownloadRecord[]> {
  if (!isTauri()) return [];
  return invoke<DownloadRecord[]>("list_downloads");
}

export async function getDownloadSegments(
  downloadId: string
): Promise<SegmentState[]> {
  if (!isTauri()) return [];
  return invoke<SegmentState[]>("get_download_segments", { downloadId });
}

export async function probeFileUrl(url: string): Promise<ProbeInfoDto> {
  return invoke<ProbeInfoDto>("probe_file_url", { url });
}

export async function startFileDownload(params: {
  downloadId?: string | null;
  url: string;
  saveDir?: string | null;
  filename?: string | null;
  connections: number;
  speedLimitBps?: number | null;
}): Promise<string> {
  return invoke<string>("start_file_download", {
    downloadId: params.downloadId ?? null,
    url: params.url,
    saveDir: params.saveDir ?? null,
    filename: params.filename ?? null,
    connections: params.connections,
    speedLimitBps: params.speedLimitBps ?? null,
  });
}

export async function probeReelUrl(url: string): Promise<MediaInfo> {
  return invoke<MediaInfo>("probe_reel_url", { url });
}

export async function startReelDownload(params: {
  downloadId?: string | null;
  url: string;
  outputDir?: string | null;
  quality: QualityPreset;
}): Promise<string> {
  return invoke<string>("start_reel_download", {
    downloadId: params.downloadId ?? null,
    url: params.url,
    outputDir: params.outputDir ?? null,
    quality: params.quality,
  });
}

export async function pauseDownload(downloadId: string): Promise<void> {
  return invoke("pause_download", { downloadId });
}

export async function deleteDownload(
  downloadId: string,
  deleteFile: boolean
): Promise<void> {
  return invoke("delete_download", { downloadId, deleteFile });
}

export async function openDownloadFolder(path: string): Promise<void> {
  return invoke("open_download_folder", { path });
}

export async function openDownloadedFile(path: string): Promise<void> {
  return invoke("open_downloaded_file", { path });
}

export interface PrepareDownloadEvent {
  url: string;
  kind: "reel" | "file" | string;
  quality: QualityPreset;
  title: string | null;
  thumbnail: string | null;
  format_label: string | null;
}

export async function takePendingPrepare(): Promise<PrepareDownloadEvent | null> {
  if (!isTauri()) return null;
  return invoke<PrepareDownloadEvent | null>("take_pending_prepare");
}

export async function onPrepareDownload(
  handler: (ev: PrepareDownloadEvent) => void
): Promise<UnlistenFn> {
  if (!isTauri()) return () => {};
  return listen<PrepareDownloadEvent>("prepare-download", (e) =>
    handler(e.payload)
  );
}

export async function onDownloadProgress(
  handler: (ev: ProgressEvent) => void
): Promise<UnlistenFn> {
  if (!isTauri()) return () => {};
  return listen<ProgressEvent>("download-progress", (e) => handler(e.payload));
}

export async function onMediaProgress(
  handler: (ev: MediaProgressEvent) => void
): Promise<UnlistenFn> {
  if (!isTauri()) return () => {};
  return listen<MediaProgressEvent>("media-progress", (e) =>
    handler(e.payload)
  );
}

export interface ExternalEnqueueEvent {
  download_id: string;
  url: string;
  kind: "reel" | "file" | string;
}

export async function onExternalEnqueue(
  handler: (ev: ExternalEnqueueEvent) => void
): Promise<UnlistenFn> {
  if (!isTauri()) return () => {};
  return listen<ExternalEnqueueEvent>("external-enqueue", (e) =>
    handler(e.payload)
  );
}
