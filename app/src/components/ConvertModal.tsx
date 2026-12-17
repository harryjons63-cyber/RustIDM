import { useEffect, useMemo, useState } from "react";
import { motion } from "framer-motion";
import {
  ArrowLeftRight,
  CheckCircle2,
  ExternalLink,
  FileUp,
  FolderOpen,
  RefreshCw,
  Search,
  Sparkles,
  X,
} from "lucide-react";
import { toast } from "sonner";
import {
  convertFile,
  getFileeFormats,
  openDownloadedFile,
  pickLocalFile,
} from "../api";
import { strings, type Lang } from "../i18n";
import type { DownloadRecord } from "../types";

interface ConvertModalProps {
  lang: Lang;
  record?: DownloadRecord | null;
  completedDownloads?: DownloadRecord[];
  fileeVersion?: string | null;
  onRefreshStatus?: () => void;
  onClose: () => void;
  onOpenFolder: (path: string) => void;
}

const PINNED_ORDER = [
  "mp4",
  "mp3",
  "wav",
  "m4a",
  "gif",
  "webp",
  "jpg",
  "png",
  "pdf",
  "docx",
  "mkv",
];

function extractBaseName(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

export function ConvertModal({
  lang,
  record = null,
  completedDownloads = [],
  fileeVersion = null,
  onRefreshStatus,
  onClose,
  onOpenFolder,
}: ConvertModalProps) {
  const t = strings[lang];
  const [filePath, setFilePath] = useState<string>(record?.save_path ?? "");
  const [formats, setFormats] = useState<string[]>([]);
  const [loading, setLoading] = useState(false);
  const [search, setSearch] = useState("");
  const [selected, setSelected] = useState<string>("");
  const [useQuality, setUseQuality] = useState(false);
  const [quality, setQuality] = useState(85);
  const [converting, setConverting] = useState(false);
  const [convertedOutPath, setConvertedOutPath] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (record?.save_path) {
      setFilePath(record.save_path);
      setConvertedOutPath(null);
    }
  }, [record]);

  const fileName = useMemo(() => {
    if (!filePath) return "";
    return extractBaseName(filePath);
  }, [filePath]);

  const sourceExt = useMemo(() => {
    if (!fileName) return "";
    const parts = fileName.split(".");
    return parts.length > 1 ? parts[parts.length - 1].toLowerCase() : "";
  }, [fileName]);

  useEffect(() => {
    if (!sourceExt) {
      setFormats([]);
      setSelected("");
      return;
    }
    let active = true;
    setLoading(true);
    setError(null);
    setConvertedOutPath(null);
    getFileeFormats(sourceExt)
      .then((list) => {
        if (!active) return;
        const pinned = PINNED_ORDER.filter((f) => list.includes(f));
        const rest = list.filter((f) => !PINNED_ORDER.includes(f));
        const ordered = [...pinned, ...rest];
        setFormats(ordered);
        setSelected(ordered[0] ?? "");
      })
      .catch((e) => {
        if (!active) return;
        setFormats([]);
        setSelected("");
        setError(String(e));
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [sourceExt]);

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase();
    if (!q) return formats;
    return formats.filter((f) => f.includes(q));
  }, [formats, search]);

  const handleBrowse = async () => {
    try {
      const picked = await pickLocalFile();
      if (picked) {
        setFilePath(picked);
        setError(null);
        setConvertedOutPath(null);
      }
    } catch (e) {
      setError(String(e));
    }
  };

  const handleConvert = async () => {
    if (!filePath || !selected) return;
    setError(null);
    setConverting(true);
    try {
      const outPath = await convertFile(
        filePath,
        selected,
        useQuality ? quality : null
      );
      setConvertedOutPath(outPath);
      toast.success(`${t.convertSuccess}: .${selected.toUpperCase()}`, {
        description: outPath,
      });
    } catch (e) {
      setError(String(e));
    } finally {
      setConverting(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 bg-black/50 backdrop-blur-sm flex items-center justify-center p-4">
      <motion.div
        initial={{ opacity: 0, scale: 0.96, y: 8 }}
        animate={{ opacity: 1, scale: 1, y: 0 }}
        exit={{ opacity: 0, scale: 0.96, y: 8 }}
        transition={{ duration: 0.16 }}
        className="w-full max-w-xl rounded-2xl border border-slate-200 dark:border-[#2a303c] bg-white dark:bg-[#161b22] shadow-2xl overflow-hidden"
      >
        <div className="flex items-center justify-between px-5 py-4 border-b border-slate-200 dark:border-[#2a303c] bg-slate-50/70 dark:bg-[#1c222b]">
          <div className="flex items-center gap-2.5 min-w-0">
            <div className="w-8 h-8 rounded-lg bg-gradient-to-br from-emerald-500 to-teal-600 text-white flex items-center justify-center shrink-0 shadow-sm">
              <ArrowLeftRight className="w-4 h-4" />
            </div>
            <div className="min-w-0">
              <h2 className="text-sm font-semibold text-slate-900 dark:text-slate-100 truncate">
                {t.convertModalTitle}
              </h2>
              <p className="text-[11px] text-slate-500 dark:text-slate-400 truncate">
                {t.convertAnyFileHint}
              </p>
            </div>
          </div>

          <div className="flex items-center gap-2 shrink-0">
            <span
              className={`inline-flex items-center gap-1.5 text-[11px] font-medium px-2.5 py-1 rounded-full border ${
                fileeVersion
                  ? "border-emerald-200 bg-emerald-50 text-emerald-700 dark:border-emerald-900/60 dark:bg-emerald-950/40 dark:text-emerald-300"
                  : "border-amber-200 bg-amber-50 text-amber-700 dark:border-amber-900/60 dark:bg-amber-950/40 dark:text-amber-300"
              }`}
            >
              <span
                className={`w-1.5 h-1.5 rounded-full ${
                  fileeVersion ? "bg-emerald-500" : "bg-amber-500"
                }`}
              />
              <span>{fileeVersion ? fileeVersion : t.fileeNotFound}</span>
            </span>
            {onRefreshStatus && (
              <button
                type="button"
                onClick={onRefreshStatus}
                title={t.refreshStatus}
                className="p-1.5 rounded-lg text-slate-400 hover:text-slate-700 dark:hover:text-slate-200 hover:bg-slate-200/50 dark:hover:bg-slate-800"
              >
                <RefreshCw className="w-3.5 h-3.5" />
              </button>
            )}
            <button
              type="button"
              onClick={onClose}
              className="p-1.5 rounded-lg text-slate-400 hover:text-slate-700 dark:hover:text-slate-200 hover:bg-slate-200/50 dark:hover:bg-slate-800"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        </div>

        <div className="p-5 space-y-4">
          {/* Source file selector */}
          <div className="space-y-2">
            <div className="flex items-center justify-between gap-2">
              <span className="text-xs font-medium text-slate-700 dark:text-slate-300">
                {t.selectedFileLabel}
              </span>
              <button
                type="button"
                onClick={handleBrowse}
                className="px-3 py-1.5 rounded-lg border border-slate-200 dark:border-[#2e3644] bg-white dark:bg-[#1f2630] text-xs font-medium text-slate-800 dark:text-slate-100 hover:bg-slate-50 dark:hover:bg-[#262f3b] inline-flex items-center gap-1.5 transition-colors"
              >
                <FileUp className="w-3.5 h-3.5 text-emerald-600 dark:text-emerald-400" />
                <span>{t.pickAnyFile}</span>
              </button>
            </div>

            {filePath ? (
              <div className="px-3 py-2.5 rounded-xl border border-slate-200 dark:border-[#2a303c] bg-slate-50 dark:bg-[#10141a] flex items-center justify-between gap-2">
                <div className="min-w-0">
                  <div className="text-xs font-semibold text-slate-900 dark:text-slate-100 truncate">
                    {fileName}
                  </div>
                  <div
                    dir="ltr"
                    className="text-[11px] font-mono text-slate-500 dark:text-slate-400 truncate"
                  >
                    {filePath}
                  </div>
                </div>
                {sourceExt && (
                  <span className="text-[11px] font-mono font-semibold px-2 py-0.5 rounded-md bg-slate-200/80 dark:bg-[#252c37] text-slate-700 dark:text-slate-200 uppercase shrink-0">
                    .{sourceExt}
                  </span>
                )}
              </div>
            ) : (
              <div className="px-3.5 py-3 rounded-xl border border-dashed border-slate-300 dark:border-[#323946] bg-slate-50/50 dark:bg-[#11151b] text-xs text-slate-500 dark:text-slate-400 text-center">
                {t.noFileSelected}
              </div>
            )}

            {!record && completedDownloads.length > 0 && (
              <select
                value={
                  completedDownloads.some((d) => d.save_path === filePath)
                    ? filePath
                    : ""
                }
                onChange={(e) => {
                  if (e.target.value) {
                    setFilePath(e.target.value);
                    setError(null);
                  }
                }}
                className="w-full px-3 py-2 text-xs rounded-lg border border-slate-200 dark:border-[#2a303c] bg-white dark:bg-[#10141a] text-slate-800 dark:text-slate-200 focus:outline-none focus:ring-1 focus:ring-emerald-500"
              >
                <option value="">{t.orChooseCompleted}</option>
                {completedDownloads.slice(0, 20).map((d) => (
                  <option key={d.id} value={d.save_path}>
                    {d.filename}
                  </option>
                ))}
              </select>
            )}
          </div>

          {/* Search & format grid */}
          {sourceExt && (
            <>
              <div className="relative">
                <Search className="w-3.5 h-3.5 text-slate-400 absolute top-1/2 -translate-y-1/2 start-3" />
                <input
                  type="text"
                  value={search}
                  onChange={(e) => setSearch(e.target.value)}
                  placeholder={t.searchFormatPlaceholder}
                  className="w-full ps-8 pe-3 py-2 text-xs rounded-lg border border-slate-200 dark:border-[#2a303c] bg-white dark:bg-[#10141a] text-slate-900 dark:text-slate-100 focus:outline-none focus:ring-1 focus:ring-emerald-500"
                />
              </div>

              <div className="max-h-44 overflow-y-auto border border-slate-200 dark:border-[#2a303c] rounded-xl p-2.5 bg-slate-50/70 dark:bg-[#10141a]">
                {loading ? (
                  <div className="py-6 text-center text-xs text-slate-500">
                    {t.loadingFormats}
                  </div>
                ) : filtered.length === 0 ? (
                  <div className="py-6 text-center text-xs text-slate-500">
                    {t.noFormatsFound}
                  </div>
                ) : (
                  <div className="flex flex-wrap gap-1.5">
                    {filtered.map((fmt) => {
                      const active = selected === fmt;
                      return (
                        <button
                          key={fmt}
                          type="button"
                          onClick={() => setSelected(fmt)}
                          className={`px-2.5 py-1 rounded-lg text-xs font-mono font-semibold border transition-all ${
                            active
                              ? "bg-emerald-600 text-white border-emerald-600 shadow-sm"
                              : "bg-white dark:bg-[#1c222b] text-slate-700 dark:text-slate-300 border-slate-200 dark:border-[#2d3542] hover:border-emerald-400 dark:hover:border-emerald-500/60"
                          }`}
                        >
                          .{fmt}
                        </button>
                      );
                    })}
                  </div>
                )}
              </div>

              <div className="flex items-center justify-between gap-3">
                <label className="flex items-center gap-2 text-xs text-slate-700 dark:text-slate-300 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={useQuality}
                    onChange={(e) => setUseQuality(e.target.checked)}
                    className="accent-emerald-600"
                  />
                  <span>{t.qualityOptional}</span>
                </label>
                {useQuality && (
                  <div className="flex items-center gap-2">
                    <input
                      type="range"
                      min={10}
                      max={100}
                      value={quality}
                      onChange={(e) => setQuality(Number(e.target.value))}
                      className="w-28 accent-emerald-600"
                    />
                    <span className="text-xs tabular-nums w-8">{quality}%</span>
                  </div>
                )}
              </div>
            </>
          )}

          {convertedOutPath && (
            <div className="p-3 rounded-xl border border-emerald-200 dark:border-emerald-900/60 bg-emerald-50/80 dark:bg-emerald-950/30 flex items-center justify-between gap-3">
              <div className="min-w-0 flex items-center gap-2">
                <CheckCircle2 className="w-4 h-4 text-emerald-600 dark:text-emerald-400 shrink-0" />
                <div className="min-w-0">
                  <div className="text-xs font-semibold text-emerald-800 dark:text-emerald-300">
                    {t.convertSuccess}
                  </div>
                  <div
                    dir="ltr"
                    className="text-[11px] font-mono text-emerald-700/80 dark:text-emerald-400/80 truncate"
                  >
                    {convertedOutPath}
                  </div>
                </div>
              </div>
              <div className="flex items-center gap-1.5 shrink-0">
                <button
                  type="button"
                  onClick={() => openDownloadedFile(convertedOutPath)}
                  className="px-2.5 py-1 rounded-md bg-emerald-600 text-white text-[11px] font-medium hover:bg-emerald-700 inline-flex items-center gap-1"
                >
                  <ExternalLink className="w-3 h-3" />
                  <span>{t.openConvertedFile}</span>
                </button>
                <button
                  type="button"
                  onClick={() => onOpenFolder(convertedOutPath)}
                  className="p-1.5 rounded-md border border-emerald-300 dark:border-emerald-800 text-emerald-700 dark:text-emerald-300 hover:bg-emerald-100 dark:hover:bg-emerald-900/40"
                  title={t.openFolder}
                >
                  <FolderOpen className="w-3.5 h-3.5" />
                </button>
              </div>
            </div>
          )}

          {error && (
            <div className="p-2.5 rounded-lg border border-rose-200 dark:border-rose-900/60 bg-rose-50 dark:bg-rose-950/30 text-xs text-rose-600 dark:text-rose-400">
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
              type="button"
              onClick={handleConvert}
              disabled={converting || !filePath || !selected}
              className="px-4 py-2 text-xs font-semibold rounded-lg bg-gradient-to-r from-emerald-600 to-teal-600 text-white hover:opacity-95 disabled:opacity-45 inline-flex items-center gap-1.5 shadow-sm"
            >
              <Sparkles className="w-3.5 h-3.5" />
              <span>{converting ? t.converting : t.convertNow}</span>
            </button>
          </div>
        </div>
      </motion.div>
    </div>
  );
}
