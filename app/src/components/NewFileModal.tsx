import { useState } from "react";
import { X } from "lucide-react";
import { probeFileUrl } from "../api";
import { formatBytes, strings, type Lang } from "../i18n";
import type { ProbeInfoDto } from "../types";

interface NewFileModalProps {
  lang: Lang;
  defaultDir: string;
  onClose: () => void;
  onStart: (params: {
    url: string;
    saveDir: string;
    filename: string;
    connections: number;
    speedLimitBps: number | null;
  }) => Promise<void>;
}

export function NewFileModal({
  lang,
  defaultDir,
  onClose,
  onStart,
}: NewFileModalProps) {
  const t = strings[lang];
  const [url, setUrl] = useState("");
  const [filename, setFilename] = useState("");
  const [saveDir, setSaveDir] = useState("");
  const [connections, setConnections] = useState(8);
  const [speedLimitKbps, setSpeedLimitKbps] = useState(0);
  const [probe, setProbe] = useState<ProbeInfoDto | null>(null);
  const [probing, setProbing] = useState(false);
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const handleProbe = async () => {
    if (!url.trim()) return;
    setError(null);
    setProbing(true);
    try {
      const res = await probeFileUrl(url.trim());
      setProbe(res);
      if (!filename.trim()) {
        setFilename(res.filename);
      }
    } catch (e) {
      setError(String(e));
    } finally {
      setProbing(false);
    }
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!url.trim()) return;
    setError(null);
    setSubmitting(true);
    try {
      await onStart({
        url: url.trim(),
        saveDir: saveDir.trim(),
        filename: filename.trim(),
        connections,
        speedLimitBps: speedLimitKbps > 0 ? speedLimitKbps * 1024 : null,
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
          <h2 className="text-sm font-semibold text-neutral-900 dark:text-neutral-100">
            {t.fileModalTitle}
          </h2>
          <button
            type="button"
            onClick={onClose}
            className="text-neutral-400 hover:text-neutral-700 dark:hover:text-neutral-200"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <form onSubmit={handleSubmit} className="p-5 space-y-4">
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
                placeholder="https://example.com/archive.zip"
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

          {probe && (
            <div className="p-3 rounded-md border border-neutral-200 dark:border-[#2f2f2f] bg-neutral-50 dark:bg-[#191919] text-xs space-y-1">
              <div className="font-medium text-neutral-800 dark:text-neutral-200">
                {probe.filename} · {formatBytes(probe.total_bytes)}
              </div>
              <div className="text-neutral-500 dark:text-neutral-400">
                {probe.supports_range ? t.rangeSupported : t.rangeUnsupported}
              </div>
            </div>
          )}

          <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
            <div>
              <label className="block text-xs font-medium text-neutral-600 dark:text-neutral-300 mb-1">
                {t.filenameLabel}
              </label>
              <input
                type="text"
                dir="ltr"
                value={filename}
                onChange={(e) => setFilename(e.target.value)}
                placeholder="auto"
                className="w-full px-3 py-2 text-xs rounded-md border border-neutral-200 dark:border-[#333] bg-white dark:bg-[#191919] text-neutral-900 dark:text-neutral-100 focus:outline-none focus:ring-1 focus:ring-neutral-400"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-neutral-600 dark:text-neutral-300 mb-1">
                {t.saveDirLabel}
              </label>
              <input
                type="text"
                dir="ltr"
                value={saveDir}
                onChange={(e) => setSaveDir(e.target.value)}
                placeholder={`Auto (${defaultDir}\\...)`}
                className="w-full px-3 py-2 text-xs rounded-md border border-neutral-200 dark:border-[#333] bg-white dark:bg-[#191919] text-neutral-900 dark:text-neutral-100 focus:outline-none focus:ring-1 focus:ring-neutral-400"
              />
            </div>
          </div>

          <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
            <div>
              <label className="block text-xs font-medium text-neutral-600 dark:text-neutral-300 mb-1">
                {t.connectionsLabel}: {connections}
              </label>
              <input
                type="range"
                min={1}
                max={16}
                value={connections}
                onChange={(e) => setConnections(Number(e.target.value))}
                className="w-full accent-neutral-900 dark:accent-neutral-100"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-neutral-600 dark:text-neutral-300 mb-1">
                {t.speedLimitLabel}
              </label>
              <input
                type="number"
                min={0}
                value={speedLimitKbps}
                onChange={(e) => setSpeedLimitKbps(Math.max(0, Number(e.target.value)))}
                className="w-full px-3 py-1.5 text-xs rounded-md border border-neutral-200 dark:border-[#333] bg-white dark:bg-[#191919] text-neutral-900 dark:text-neutral-100"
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
              disabled={submitting || !url.trim()}
              className="px-4 py-2 text-xs font-medium rounded-md bg-neutral-900 dark:bg-neutral-100 text-white dark:text-neutral-900 hover:opacity-90 disabled:opacity-50"
            >
              {t.startDownload}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
