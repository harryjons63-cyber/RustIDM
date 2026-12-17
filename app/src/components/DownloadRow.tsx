import { useState } from "react";
import { motion } from "framer-motion";
import {
  Archive,
  ArrowLeftRight,
  ChevronDown,
  ChevronUp,
  Clapperboard,
  ExternalLink,
  File,
  FileText,
  Film,
  FolderOpen,
  Music,
  Package,
  Pause,
  Play,
  Trash2,
} from "lucide-react";
import type {
  DownloadCategory,
  DownloadRecord,
  MediaStage,
  SegmentProgress,
} from "../types";
import {
  categorySubfolder,
  formatBytes,
  formatSpeed,
  strings,
  type Lang,
} from "../i18n";

interface DownloadRowProps {
  lang: Lang;
  record: DownloadRecord;
  speedBps?: number;
  percentOverride?: number;
  mediaStage?: MediaStage;
  segments?: SegmentProgress[];
  onPause: (id: string) => void;
  onResume: (record: DownloadRecord) => void;
  onDelete: (id: string) => void;
  onOpenFile: (path: string) => void;
  onOpenFolder: (path: string) => void;
  onLoadSegments: (id: string) => void;
  onConvert: (record: DownloadRecord) => void;
}

function CategoryIconBadge({ category }: { category: DownloadCategory }) {
  const styles: Record<
    DownloadCategory,
    { bg: string; icon: React.ComponentType<{ className?: string }> }
  > = {
    reel: {
      bg: "bg-rose-50 text-rose-600 border-rose-200/80 dark:bg-rose-950/40 dark:text-rose-400 dark:border-rose-900/50",
      icon: Clapperboard,
    },
    video: {
      bg: "bg-indigo-50 text-indigo-600 border-indigo-200/80 dark:bg-indigo-950/40 dark:text-indigo-400 dark:border-indigo-900/50",
      icon: Film,
    },
    document: {
      bg: "bg-sky-50 text-sky-600 border-sky-200/80 dark:bg-sky-950/40 dark:text-sky-400 dark:border-sky-900/50",
      icon: FileText,
    },
    archive: {
      bg: "bg-amber-50 text-amber-600 border-amber-200/80 dark:bg-amber-950/40 dark:text-amber-400 dark:border-amber-900/50",
      icon: Archive,
    },
    audio: {
      bg: "bg-emerald-50 text-emerald-600 border-emerald-200/80 dark:bg-emerald-950/40 dark:text-emerald-400 dark:border-emerald-900/50",
      icon: Music,
    },
    software: {
      bg: "bg-violet-50 text-violet-600 border-violet-200/80 dark:bg-violet-950/40 dark:text-violet-400 dark:border-violet-900/50",
      icon: Package,
    },
    other: {
      bg: "bg-slate-100 text-slate-600 border-slate-200 dark:bg-slate-800/70 dark:text-slate-300 dark:border-slate-700",
      icon: File,
    },
  };

  const entry = styles[category] ?? styles.other;
  const Icon = entry.icon;
  return (
    <div
      className={`w-10 h-10 rounded-xl border flex items-center justify-center shrink-0 ${entry.bg}`}
    >
      <Icon className="w-4.5 h-4.5" />
    </div>
  );
}

export function DownloadRow({
  lang,
  record,
  speedBps = 0,
  percentOverride,
  mediaStage,
  segments,
  onPause,
  onResume,
  onDelete,
  onOpenFile,
  onOpenFolder,
  onLoadSegments,
  onConvert,
}: DownloadRowProps) {
  const t = strings[lang];
  const [expanded, setExpanded] = useState(false);

  const percent =
    percentOverride != null
      ? Math.min(100, Math.max(0, percentOverride))
      : record.total_bytes && record.total_bytes > 0
      ? Math.min(100, (record.downloaded_bytes / record.total_bytes) * 100)
      : record.status === "completed"
      ? 100
      : 0;

  const statusLabel = (() => {
    if (mediaStage === "post_processing") return t.postProcessing;
    switch (record.status) {
      case "queued":
        return t.statusQueued;
      case "downloading":
        return t.statusDownloading;
      case "paused":
        return t.statusPaused;
      case "completed":
        return t.statusCompleted;
      case "failed":
        return t.statusFailed;
      case "cancelled":
        return t.statusCancelled;
    }
  })();

  const statusBadgeClass = (() => {
    switch (record.status) {
      case "completed":
        return "bg-emerald-50 text-emerald-700 border-emerald-200 dark:bg-emerald-950/50 dark:text-emerald-300 dark:border-emerald-900/60";
      case "downloading":
        return "bg-blue-50 text-blue-700 border-blue-200 dark:bg-blue-950/50 dark:text-blue-300 dark:border-blue-900/60";
      case "paused":
        return "bg-amber-50 text-amber-700 border-amber-200 dark:bg-amber-950/50 dark:text-amber-300 dark:border-amber-900/60";
      case "failed":
        return "bg-rose-50 text-rose-700 border-rose-200 dark:bg-rose-950/50 dark:text-rose-300 dark:border-rose-900/60";
      default:
        return "bg-slate-100 text-slate-600 border-slate-200 dark:bg-slate-800 dark:text-slate-300 dark:border-slate-700";
    }
  })();

  const toggleSegments = () => {
    const next = !expanded;
    setExpanded(next);
    if (next && (!segments || segments.length === 0)) {
      onLoadSegments(record.id);
    }
  };

  const canPause = record.status === "downloading";
  const canResume = record.status === "paused" || record.status === "failed";

  return (
    <motion.div
      layout
      initial={{ opacity: 0, y: 6 }}
      animate={{ opacity: 1, y: 0 }}
      exit={{ opacity: 0, y: -4 }}
      transition={{ duration: 0.16 }}
      className="border border-slate-200/90 dark:border-[#242b35] rounded-2xl bg-white dark:bg-[#161b22] p-4 hover:border-slate-300 dark:hover:border-[#323c4a] shadow-xs transition-all"
    >
      <div className="flex items-start justify-between gap-3">
        <div className="flex items-start gap-3 min-w-0 flex-1">
          <CategoryIconBadge category={record.category} />

          <div className="min-w-0 flex-1">
            <div className="flex items-center gap-2 flex-wrap">
              <span className="text-sm font-semibold text-slate-900 dark:text-slate-100 truncate">
                {record.filename}
              </span>
              <span className="text-[11px] px-1.5 py-0.5 rounded-md border border-slate-200 dark:border-[#2b3340] text-slate-600 dark:text-slate-300">
                {t[record.category]}
              </span>
              <span
                dir="ltr"
                className="text-[11px] px-1.5 py-0.5 rounded-md bg-slate-100 dark:bg-[#1f2630] text-slate-500 dark:text-slate-400 font-mono"
              >
                {categorySubfolder(record.category)}
              </span>
              <span
                className={`text-[11px] px-2 py-0.5 rounded-full border font-medium ${statusBadgeClass}`}
              >
                {statusLabel}
              </span>
            </div>

            <div className="mt-1.5 flex items-center gap-3 text-xs text-slate-500 dark:text-slate-400 tabular-nums flex-wrap">
              <span>
                {formatBytes(record.downloaded_bytes)}
                {record.total_bytes != null
                  ? ` / ${formatBytes(record.total_bytes)}`
                  : ` (${t.unknownSize})`}
              </span>
              <span className="font-medium text-slate-700 dark:text-slate-300">
                {percent.toFixed(1)}%
              </span>
              {speedBps > 0 && record.status === "downloading" && (
                <span className="text-emerald-600 dark:text-emerald-400 font-semibold">
                  {formatSpeed(speedBps)}
                </span>
              )}
            </div>
            {record.error_message && record.status === "failed" && (
              <div className="mt-1 text-xs text-rose-600 dark:text-rose-400 truncate">
                {record.error_message}
              </div>
            )}
          </div>
        </div>

        <div className="flex items-center gap-1.5 shrink-0 flex-wrap justify-end">
          {canPause && (
            <button
              type="button"
              onClick={() => onPause(record.id)}
              title={t.pause}
              className="p-2 rounded-lg border border-slate-200 dark:border-[#2a313d] text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-[#1f2630]"
            >
              <Pause className="w-3.5 h-3.5" />
            </button>
          )}
          {canResume && (
            <button
              type="button"
              onClick={() => onResume(record)}
              title={t.resume}
              className="p-2 rounded-lg border border-slate-200 dark:border-[#2a313d] text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-[#1f2630]"
            >
              <Play className="w-3.5 h-3.5" />
            </button>
          )}
          {record.supports_range && (
            <button
              type="button"
              onClick={toggleSegments}
              title={expanded ? t.hideSegments : t.showSegments}
              className="p-2 rounded-lg border border-slate-200 dark:border-[#2a313d] text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-[#1f2630]"
            >
              {expanded ? (
                <ChevronUp className="w-3.5 h-3.5" />
              ) : (
                <ChevronDown className="w-3.5 h-3.5" />
              )}
            </button>
          )}
          {record.status === "completed" && (
            <>
              <button
                type="button"
                onClick={() => onConvert(record)}
                className="px-2.5 py-1.5 rounded-lg border border-emerald-200 dark:border-emerald-900/60 bg-emerald-50/70 dark:bg-emerald-950/30 text-emerald-700 dark:text-emerald-300 hover:bg-emerald-100 dark:hover:bg-emerald-950/60 text-xs font-semibold inline-flex items-center gap-1.5 transition-colors"
              >
                <ArrowLeftRight className="w-3.5 h-3.5" />
                <span>{t.convert}</span>
              </button>
              <button
                type="button"
                onClick={() => onOpenFile(record.save_path)}
                title={t.openFileBtn}
                className="p-2 rounded-lg border border-slate-200 dark:border-[#2a313d] text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-[#1f2630]"
              >
                <ExternalLink className="w-3.5 h-3.5" />
              </button>
            </>
          )}
          <button
            type="button"
            onClick={() => onOpenFolder(record.save_path)}
            title={t.openFolder}
            className="p-2 rounded-lg border border-slate-200 dark:border-[#2a313d] text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-[#1f2630]"
          >
            <FolderOpen className="w-3.5 h-3.5" />
          </button>
          <button
            type="button"
            onClick={() => onDelete(record.id)}
            title={t.delete}
            className="p-2 rounded-lg border border-slate-200 dark:border-[#2a313d] text-slate-500 hover:text-rose-600 dark:text-slate-400 dark:hover:text-rose-400 hover:bg-slate-100 dark:hover:bg-[#1f2630]"
          >
            <Trash2 className="w-3.5 h-3.5" />
          </button>
        </div>
      </div>

      {/* Main progress bar */}
      <div className="mt-3.5 h-2 w-full rounded-full bg-slate-100 dark:bg-[#212731] overflow-hidden relative">
        <div
          className={`h-full rounded-full transition-all duration-150 ${
            record.status === "completed"
              ? "bg-emerald-500"
              : record.status === "failed"
              ? "bg-rose-500"
              : record.status === "paused"
              ? "bg-amber-500"
              : "bg-gradient-to-r from-emerald-500 via-teal-500 to-blue-500"
          }`}
          style={{ width: `${percent}%` }}
        />
      </div>

      {/* Per-segment progress bars */}
      {expanded && segments && segments.length > 0 && (
        <div className="mt-3 pt-3 border-t border-slate-100 dark:border-[#212731]">
          <div className="text-[11px] font-medium text-slate-500 dark:text-slate-400 mb-2">
            {t.segments} ({segments.length})
          </div>
          <div className="grid grid-cols-4 sm:grid-cols-8 gap-1.5">
            {segments.map((seg) => {
              const total = Math.max(1, seg.end_byte - seg.start_byte + 1);
              const segPct = Math.min(100, (seg.downloaded_bytes / total) * 100);
              return (
                <div key={seg.id} className="space-y-1">
                  <div className="h-1.5 rounded bg-slate-100 dark:bg-[#212731] overflow-hidden">
                    <div
                      className={`h-full ${
                        seg.completed
                          ? "bg-emerald-500"
                          : "bg-blue-500 dark:bg-blue-400"
                      }`}
                      style={{ width: `${segPct}%` }}
                    />
                  </div>
                  <div className="text-[10px] text-center tabular-nums text-slate-400">
                    #{seg.id + 1} · {segPct.toFixed(0)}%
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      )}
    </motion.div>
  );
}
