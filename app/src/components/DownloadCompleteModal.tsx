import {
  ArrowLeftRight,
  CheckCircle2,
  ExternalLink,
  FolderOpen,
  X,
} from "lucide-react";
import { formatBytes, strings, type Lang } from "../i18n";
import type { DownloadRecord } from "../types";

interface DownloadCompleteModalProps {
  lang: Lang;
  record: DownloadRecord;
  onClose: () => void;
  onOpenFile: (path: string) => void;
  onOpenFolder: (path: string) => void;
  onConvert: (record: DownloadRecord) => void;
}

export function DownloadCompleteModal({
  lang,
  record,
  onClose,
  onOpenFile,
  onOpenFolder,
  onConvert,
}: DownloadCompleteModalProps) {
  const t = strings[lang];

  return (
    <div className="fixed inset-0 z-50 bg-black/45 flex items-center justify-center p-4">
      <div className="w-full max-w-md rounded-xl border border-neutral-200 dark:border-[#2f2f2f] bg-white dark:bg-[#202020] shadow-2xl">
        <div className="flex items-center justify-between px-5 py-3.5 border-b border-neutral-200 dark:border-[#2f2f2f]">
          <div className="flex items-center gap-2">
            <CheckCircle2 className="w-4 h-4 text-emerald-600 dark:text-emerald-400" />
            <h2 className="text-sm font-semibold text-neutral-900 dark:text-neutral-100">
              {t.completeDialogTitle}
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

        <div className="p-5 space-y-4">
          <div className="p-3.5 rounded-lg border border-neutral-200 dark:border-[#2f2f2f] bg-neutral-50 dark:bg-[#191919] space-y-1.5">
            <div className="text-sm font-semibold text-neutral-900 dark:text-neutral-100 break-words">
              {record.filename}
            </div>
            <div className="text-xs text-neutral-500 dark:text-neutral-400 tabular-nums">
              {formatBytes(record.downloaded_bytes)}
            </div>
            <div className="pt-1 border-t border-neutral-200/70 dark:border-[#2b2b2b]">
              <div className="text-[11px] text-neutral-500 dark:text-neutral-400">
                {t.savedToLabel}
              </div>
              <div
                dir="ltr"
                className="text-[11px] font-mono text-neutral-700 dark:text-neutral-300 break-all"
              >
                {record.save_path}
              </div>
            </div>
          </div>

          <div className="grid grid-cols-2 gap-2">
            <button
              type="button"
              onClick={() => {
                onOpenFile(record.save_path);
                onClose();
              }}
              className="px-3.5 py-2 text-xs font-medium rounded-md bg-neutral-900 dark:bg-neutral-100 text-white dark:text-neutral-900 hover:opacity-90 flex items-center justify-center gap-1.5"
            >
              <ExternalLink className="w-3.5 h-3.5" />
              <span>{t.openFileBtn}</span>
            </button>

            <button
              type="button"
              onClick={() => {
                onOpenFolder(record.save_path);
                onClose();
              }}
              className="px-3.5 py-2 text-xs font-medium rounded-md border border-neutral-200 dark:border-[#333] text-neutral-800 dark:text-neutral-100 hover:bg-neutral-50 dark:hover:bg-[#2a2a2a] flex items-center justify-center gap-1.5"
            >
              <FolderOpen className="w-3.5 h-3.5" />
              <span>{t.openFolder}</span>
            </button>
          </div>

          <div className="flex items-center justify-between pt-1">
            <button
              type="button"
              onClick={() => {
                onClose();
                onConvert(record);
              }}
              className="text-xs font-medium text-emerald-700 dark:text-emerald-400 hover:underline flex items-center gap-1.5"
            >
              <ArrowLeftRight className="w-3.5 h-3.5" />
              <span>{t.convert}</span>
            </button>

            <button
              type="button"
              onClick={onClose}
              className="px-3 py-1.5 text-xs font-medium rounded-md text-neutral-500 hover:text-neutral-800 dark:hover:text-neutral-200"
            >
              {t.closeBtn}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
