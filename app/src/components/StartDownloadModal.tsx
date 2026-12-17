import { useEffect, useState } from "react";
import { Clapperboard, Download, X } from "lucide-react";
import { probeReelUrl, type PrepareDownloadEvent } from "../api";
import { strings, type Lang } from "../i18n";
import type { QualityPreset } from "../types";

interface StartDownloadModalProps {
  lang: Lang;
  defaultDir: string;
  event: PrepareDownloadEvent;
  onClose: () => void;
  onConfirmReel: (params: {
    url: string;
    outputDir: string;
    quality: QualityPreset;
  }) => Promise<void>;
  onConfirmFile: (params: {
    url: string;
    saveDir: string;
    filename: string;
    connections: number;
    speedLimitBps: number | null;
  }) => Promise<void>;
}

export function StartDownloadModal({
  lang,
  defaultDir,
  event,
  onClose,
  onConfirmReel,
  onConfirmFile,
}: StartDownloadModalProps) {
  const t = strings[lang];
  const [quality, setQuality] = useState<QualityPreset>(
    event.quality || "best_mp4"
  );
  const [saveDir, setSaveDir] = useState("");
  const [title, setTitle] = useState(event.title ?? "");
  const [thumbnail, setThumbnail] = useState(event.thumbnail ?? "");
  const [connections, setConnections] = useState(8);
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const isFile = event.kind === "file";

  useEffect(() => {
    if (isFile || (title && thumbnail)) return;
    let active = true;
    probeReelUrl(event.url)
      .then((info) => {
        if (!active) return;
        if (info.title) setTitle(info.title);
        if (info.thumbnail) setThumbnail(info.thumbnail);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [event.url, isFile, title, thumbnail]);

  const handleConfirm = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setSubmitting(true);
    try {
      if (isFile) {
        await onConfirmFile({
          url: event.url,
          saveDir: saveDir.trim(),
          filename: "",
          connections,
          speedLimitBps: null,
        });
      } else {
        await onConfirmReel({
          url: event.url,
          outputDir: saveDir.trim(),
          quality,
        });
      }
      onClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setSubmitting(false);
    }
  };

  const autoSubfolder =
    quality === "audio_mp3" || quality === "audio_m4a"
      ? `${defaultDir}\\Music`
      : isFile
      ? `${defaultDir}\\...`
      : `${defaultDir}\\Reels`;

  return (
    <div className="fixed inset-0 z-50 bg-black/50 backdrop-blur-sm flex items-center justify-center p-4">
      <div className="w-full max-w-lg rounded-2xl border border-slate-200 dark:border-[#2a303c] bg-white dark:bg-[#161b22] shadow-2xl overflow-hidden">
        <div className="flex items-center justify-between px-5 py-4 border-b border-slate-200 dark:border-[#2a303c] bg-slate-50/70 dark:bg-[#1c222b]">
          <div className="flex items-center gap-2">
            {isFile ? (
              <Download className="w-4 h-4 text-emerald-600 dark:text-emerald-400" />
            ) : (
              <Clapperboard className="w-4 h-4 text-emerald-600 dark:text-emerald-400" />
            )}
            <h2 className="text-sm font-semibold text-slate-900 dark:text-slate-100">
              {t.startDialogTitle}
            </h2>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="p-1.5 rounded-lg text-slate-400 hover:text-slate-700 dark:hover:text-slate-200 hover:bg-slate-200/50 dark:hover:bg-slate-800"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <form onSubmit={handleConfirm} className="p-5 space-y-4">
          <div className="flex gap-3 p-3 rounded-xl border border-slate-200 dark:border-[#2a303c] bg-slate-50 dark:bg-[#10141a]">
            {thumbnail && (
              <img
                src={thumbnail}
                alt={title || "preview"}
                className="w-16 h-20 object-cover rounded-lg border border-slate-200 dark:border-[#2e3644] shrink-0"
              />
            )}
            <div className="min-w-0 flex-1 space-y-1">
              <div className="text-xs font-semibold text-slate-900 dark:text-slate-100 line-clamp-2">
                {title || event.format_label || event.url}
              </div>
              <div
                dir="ltr"
                className="text-[11px] font-mono text-slate-500 dark:text-slate-400 truncate"
              >
                {event.url}
              </div>
            </div>
          </div>

          {!isFile ? (
            <div>
              <label className="block text-xs font-medium text-slate-600 dark:text-slate-300 mb-1">
                {t.selectedFormatLabel}
              </label>
              <select
                value={typeof quality === "string" ? quality : "best_mp4"}
                onChange={(e) => setQuality(e.target.value as QualityPreset)}
                className="w-full px-3 py-2 text-xs rounded-lg border border-slate-200 dark:border-[#2e3644] bg-white dark:bg-[#10141a] text-slate-900 dark:text-slate-100 focus:outline-none focus:ring-1 focus:ring-emerald-500"
              >
                <option value="best_mp4">{t.qBestMp4}</option>
                <option value="height1080">{t.q1080}</option>
                <option value="height720">{t.q720}</option>
                <option value="height480">{t.q480}</option>
                <option value="audio_mp3">{t.qMp3}</option>
                <option value="audio_m4a">{t.qM4a}</option>
              </select>
            </div>
          ) : (
            <div>
              <label className="block text-xs font-medium text-slate-600 dark:text-slate-300 mb-1">
                {t.connectionsLabel}: {connections}
              </label>
              <input
                type="range"
                min={1}
                max={16}
                value={connections}
                onChange={(e) => setConnections(Number(e.target.value))}
                className="w-full accent-emerald-600"
              />
            </div>
          )}

          <div>
            <label className="block text-xs font-medium text-slate-600 dark:text-slate-300 mb-1">
              {t.saveDirLabel}
            </label>
            <input
              type="text"
              dir="ltr"
              value={saveDir}
              onChange={(e) => setSaveDir(e.target.value)}
              placeholder={`Auto (${autoSubfolder})`}
              className="w-full px-3 py-2 text-xs rounded-lg border border-slate-200 dark:border-[#2e3644] bg-white dark:bg-[#10141a] text-slate-900 dark:text-slate-100 focus:outline-none focus:ring-1 focus:ring-emerald-500"
            />
          </div>

          {error && (
            <div className="text-xs text-rose-600 dark:text-rose-400">
              {error}
            </div>
          )}

          <div className="flex justify-end gap-2 pt-1">
            <button
              type="button"
              onClick={onClose}
              className="px-4 py-2 text-xs font-medium rounded-lg border border-slate-200 dark:border-[#2e3644] text-slate-600 dark:text-slate-300 hover:bg-slate-50 dark:hover:bg-[#1f2630]"
            >
              {t.cancel}
            </button>
            <button
              type="submit"
              disabled={submitting}
              className="px-4 py-2 text-xs font-semibold rounded-lg bg-gradient-to-r from-emerald-600 to-teal-600 text-white hover:opacity-95 disabled:opacity-50 shadow-sm"
            >
              {t.startNowBtn}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
