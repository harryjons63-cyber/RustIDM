import { useState } from "react";
import { Clapperboard, X } from "lucide-react";
import { probeReelUrl } from "../api";
import { strings, type Lang } from "../i18n";
import type { MediaInfo, QualityPreset } from "../types";

interface NewReelModalProps {
  lang: Lang;
  defaultDir: string;
  onClose: () => void;
  onStartReels: (params: {
    urls: string[];
    outputDir: string;
    quality: QualityPreset;
  }) => Promise<void>;
}

export function NewReelModal({
  lang,
  defaultDir,
  onClose,
  onStartReels,
}: NewReelModalProps) {
  const t = strings[lang];
  const [tab, setTab] = useState<"single" | "batch">("single");
  const [url, setUrl] = useState("");
  const [batchText, setBatchText] = useState("");
  const [outputDir, setOutputDir] = useState("");
  const [quality, setQuality] = useState<QualityPreset>("best_mp4");
  const [info, setInfo] = useState<MediaInfo | null>(null);
  const [probing, setProbing] = useState(false);
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const handleProbe = async () => {
    if (!url.trim()) return;
    setError(null);
    setProbing(true);
    try {
      const res = await probeReelUrl(url.trim());
      setInfo(res);
    } catch (e) {
      setError(String(e));
    } finally {
      setProbing(false);
    }
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    const urls =
      tab === "single"
        ? url.trim()
          ? [url.trim()]
          : []
        : batchText
            .split(/\r?\n/)
            .map((s) => s.trim())
            .filter(Boolean);

    if (urls.length === 0) return;

    setSubmitting(true);
    try {
      await onStartReels({
        urls,
        outputDir: outputDir.trim(),
        quality,
      });
      onClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 bg-black/40 flex items-center justify-center p-4">
      <div className="w-full max-w-lg rounded-xl border border-neutral-200 dark:border-[#2f2f2f] bg-white dark:bg-[#202020] shadow-xl">
        <div className="flex items-center justify-between px-5 py-3.5 border-b border-neutral-200 dark:border-[#2f2f2f]">
          <div className="flex items-center gap-2">
            <Clapperboard className="w-4 h-4 text-neutral-700 dark:text-neutral-200" />
            <h2 className="text-sm font-semibold text-neutral-900 dark:text-neutral-100">
              {t.reelModalTitle}
            </h2>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="text-neutral-400 hover:text-neutral-700 dark:hover:text-neutral-200"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="px-5 pt-3 flex gap-2 border-b border-neutral-100 dark:border-[#2a2a2a]">
          <button
            type="button"
            onClick={() => setTab("single")}
            className={`pb-2 text-xs font-medium border-b-2 transition-colors ${
              tab === "single"
                ? "border-neutral-900 dark:border-neutral-100 text-neutral-900 dark:text-white"
                : "border-transparent text-neutral-500"
            }`}
          >
            {t.singleTab}
          </button>
          <button
            type="button"
            onClick={() => setTab("batch")}
            className={`pb-2 text-xs font-medium border-b-2 transition-colors ${
              tab === "batch"
                ? "border-neutral-900 dark:border-neutral-100 text-neutral-900 dark:text-white"
                : "border-transparent text-neutral-500"
            }`}
          >
            {t.batchTab}
          </button>
        </div>

        <form onSubmit={handleSubmit} className="p-5 space-y-4">
          {tab === "single" ? (
            <div>
              <label className="block text-xs font-medium text-neutral-600 dark:text-neutral-300 mb-1.5">
                {t.urlLabel}
              </label>
              <div className="flex gap-2">
                <input
                  type="url"
                  required
                  dir="ltr"
                  value={url}
                  onChange={(e) => setUrl(e.target.value)}
                  placeholder={t.reelUrlPlaceholder}
                  className="flex-1 px-3 py-2 text-xs rounded-md border border-neutral-200 dark:border-[#333] bg-white dark:bg-[#191919] text-neutral-900 dark:text-neutral-100 focus:outline-none focus:ring-1 focus:ring-neutral-400"
                />
                <button
                  type="button"
                  onClick={handleProbe}
                  disabled={probing || !url.trim()}
                  className="px-3 py-2 text-xs font-medium rounded-md border border-neutral-200 dark:border-[#333] bg-neutral-50 dark:bg-[#262626] text-neutral-800 dark:text-neutral-100 hover:bg-neutral-100 dark:hover:bg-[#2e2e2e] disabled:opacity-50"
                >
                  {probing ? t.probing : t.probeBtn}
                </button>
              </div>
            </div>
          ) : (
            <div>
              <textarea
                rows={4}
                dir="ltr"
                value={batchText}
                onChange={(e) => setBatchText(e.target.value)}
                placeholder={t.batchPlaceholder}
                className="w-full px-3 py-2 text-xs rounded-md border border-neutral-200 dark:border-[#333] bg-white dark:bg-[#191919] text-neutral-900 dark:text-neutral-100 focus:outline-none focus:ring-1 focus:ring-neutral-400"
              />
            </div>
          )}

          {tab === "single" && info && (
            <div className="flex gap-3 p-3 rounded-md border border-neutral-200 dark:border-[#2f2f2f] bg-neutral-50 dark:bg-[#191919]">
              {info.thumbnail && (
                <img
                  src={info.thumbnail}
                  alt={info.title}
                  className="w-16 h-20 object-cover rounded border border-neutral-200 dark:border-[#333] shrink-0"
                />
              )}
              <div className="min-w-0 flex-1 space-y-1">
                <div className="text-xs font-semibold text-neutral-900 dark:text-neutral-100 line-clamp-2">
                  {info.title}
                </div>
                <div className="text-[11px] text-neutral-500 dark:text-neutral-400">
                  {[
                    info.extractor,
                    info.uploader,
                    info.duration_secs
                      ? `${Math.round(info.duration_secs)}s`
                      : null,
                  ]
                    .filter(Boolean)
                    .join(" · ")}
                </div>
              </div>
            </div>
          )}

          <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
            <div>
              <label className="block text-xs font-medium text-neutral-600 dark:text-neutral-300 mb-1">
                {t.qualityLabel}
              </label>
              <select
                value={typeof quality === "string" ? quality : "best_mp4"}
                onChange={(e) => setQuality(e.target.value as QualityPreset)}
                className="w-full px-3 py-2 text-xs rounded-md border border-neutral-200 dark:border-[#333] bg-white dark:bg-[#191919] text-neutral-900 dark:text-neutral-100"
              >
                <option value="best_mp4">{t.qBestMp4}</option>
                <option value="height1080">{t.q1080}</option>
                <option value="height720">{t.q720}</option>
                <option value="height480">{t.q480}</option>
                <option value="audio_mp3">{t.qMp3}</option>
                <option value="audio_m4a">{t.qM4a}</option>
              </select>
            </div>
            <div>
              <label className="block text-xs font-medium text-neutral-600 dark:text-neutral-300 mb-1">
                {t.saveDirLabel}
              </label>
              <input
                type="text"
                dir="ltr"
                value={outputDir}
                onChange={(e) => setOutputDir(e.target.value)}
                placeholder={`Auto (${defaultDir}\\Reels)`}
                className="w-full px-3 py-2 text-xs rounded-md border border-neutral-200 dark:border-[#333] bg-white dark:bg-[#191919] text-neutral-900 dark:text-neutral-100"
              />
            </div>
          </div>

          {error && (
            <div className="text-xs text-rose-600 dark:text-rose-400">
              {error}
            </div>
          )}

          <div className="flex justify-end gap-2 pt-2">
            <button
              type="button"
              onClick={onClose}
              className="px-3.5 py-2 text-xs font-medium rounded-md border border-neutral-200 dark:border-[#333] text-neutral-600 dark:text-neutral-300 hover:bg-neutral-50 dark:hover:bg-[#2a2a2a]"
            >
              {t.cancel}
            </button>
            <button
              type="submit"
              disabled={submitting}
              className="px-4 py-2 text-xs font-medium rounded-md bg-neutral-900 dark:bg-neutral-100 text-white dark:text-neutral-900 hover:opacity-90 disabled:opacity-50"
            >
              {tab === "batch" ? t.queueBatch : t.startDownload}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
