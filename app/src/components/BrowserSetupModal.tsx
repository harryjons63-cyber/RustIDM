import { useEffect, useState } from "react";
import { motion } from "framer-motion";
import {
  Check,
  CheckCircle2,
  Chrome,
  Copy,
  ExternalLink,
  FolderOpen,
  Link2,
  RefreshCw,
  ShieldCheck,
  X,
} from "lucide-react";
import { toast } from "sonner";
import {
  getBrowserIntegrationStatus,
  openBrowserExtensionSetup,
  registerBrowserExtension,
} from "../api";
import { strings, type Lang } from "../i18n";
import type { BrowserIntegrationStatus } from "../types";

interface BrowserSetupModalProps {
  lang: Lang;
  initialStatus: BrowserIntegrationStatus | null;
  onStatusUpdated: (status: BrowserIntegrationStatus) => void;
  onClose: () => void;
  onDontShowAgain: () => void;
}

export function BrowserSetupModal({
  lang,
  initialStatus,
  onStatusUpdated,
  onClose,
  onDontShowAgain,
}: BrowserSetupModalProps) {
  const t = strings[lang];
  const [status, setStatus] = useState<BrowserIntegrationStatus | null>(
    initialStatus
  );
  const [extensionId, setExtensionId] = useState<string>(
    initialStatus?.registered_extension_id ??
      initialStatus?.detected_extension_id ??
      ""
  );
  const [busy, setBusy] = useState(false);
  const [copied, setCopied] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const refreshStatus = async (silent = false) => {
    try {
      const next = await getBrowserIntegrationStatus();
      setStatus(next);
      onStatusUpdated(next);
      if (!extensionId) {
        const candidate =
          next.registered_extension_id ?? next.detected_extension_id ?? "";
        if (candidate) setExtensionId(candidate);
      }
    } catch (e) {
      if (!silent) setError(String(e));
    }
  };

  useEffect(() => {
    refreshStatus(true);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const handleOpenBrowser = async (browserId: string) => {
    setError(null);
    try {
      await openBrowserExtensionSetup(browserId);
    } catch (e) {
      setError(String(e));
    }
  };

  const handleCopyPath = async () => {
    if (!status?.extension_dir) return;
    try {
      await navigator.clipboard.writeText(status.extension_dir);
      setCopied(true);
      toast.success(t.pathCopied);
      setTimeout(() => setCopied(false), 1800);
    } catch {
      // ignore
    }
  };

  const handleAutoLink = async () => {
    setError(null);
    setBusy(true);
    try {
      const fresh = await getBrowserIntegrationStatus();
      const candidate =
        extensionId.trim() ||
        fresh.detected_extension_id ||
        fresh.registered_extension_id ||
        "";

      if (!candidate) {
        setStatus(fresh);
        onStatusUpdated(fresh);
        setError(t.noExtensionDetected);
        return;
      }

      const updated = await registerBrowserExtension(candidate);
      setStatus(updated);
      setExtensionId(
        updated.registered_extension_id ?? candidate
      );
      onStatusUpdated(updated);
      toast.success(t.browserLinkSuccess);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const browsers = status?.browsers ?? [];
  const connected = Boolean(status?.is_registered);

  return (
    <div className="fixed inset-0 z-50 bg-black/55 backdrop-blur-sm flex items-center justify-center p-4">
      <motion.div
        initial={{ opacity: 0, scale: 0.96, y: 10 }}
        animate={{ opacity: 1, scale: 1, y: 0 }}
        exit={{ opacity: 0, scale: 0.96, y: 10 }}
        transition={{ duration: 0.16 }}
        className="w-full max-w-2xl rounded-2xl border border-slate-200 dark:border-[#2a303c] bg-white dark:bg-[#161b22] shadow-2xl overflow-hidden"
      >
        {/* Header */}
        <div className="flex items-center justify-between px-5 py-4 border-b border-slate-200 dark:border-[#2a303c] bg-slate-50/70 dark:bg-[#1c222b]">
          <div className="flex items-center gap-3 min-w-0">
            <div className="w-9 h-9 rounded-xl bg-gradient-to-br from-blue-600 to-indigo-600 text-white flex items-center justify-center shrink-0 shadow-sm">
              <Chrome className="w-4.5 h-4.5" />
            </div>
            <div className="min-w-0">
              <h2 className="text-sm font-semibold text-slate-900 dark:text-slate-100 truncate">
                {t.browserSetupTitle}
              </h2>
              <p className="text-[11px] text-slate-500 dark:text-slate-400 truncate">
                {t.browserSetupSubtitle}
              </p>
            </div>
          </div>

          <div className="flex items-center gap-2 shrink-0">
            <span
              className={`inline-flex items-center gap-1.5 text-[11px] font-semibold px-2.5 py-1 rounded-full border ${
                connected
                  ? "border-emerald-200 bg-emerald-50 text-emerald-700 dark:border-emerald-900/60 dark:bg-emerald-950/40 dark:text-emerald-300"
                  : "border-amber-200 bg-amber-50 text-amber-700 dark:border-amber-900/60 dark:bg-amber-950/40 dark:text-amber-300"
              }`}
            >
              <ShieldCheck className="w-3.5 h-3.5" />
              <span>{connected ? t.browserConnected : t.browserNotConnected}</span>
            </span>

            <button
              type="button"
              onClick={() => refreshStatus()}
              title={t.refreshStatus}
              className="p-1.5 rounded-lg text-slate-400 hover:text-slate-700 dark:hover:text-slate-200 hover:bg-slate-200/50 dark:hover:bg-slate-800"
            >
              <RefreshCw className="w-3.5 h-3.5" />
            </button>

            <button
              type="button"
              onClick={onClose}
              className="p-1.5 rounded-lg text-slate-400 hover:text-slate-700 dark:hover:text-slate-200 hover:bg-slate-200/50 dark:hover:bg-slate-800"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        </div>

        {/* Body */}
        <div className="p-5 space-y-4">
          {/* Step 1 */}
          <div className="p-4 rounded-xl border border-slate-200 dark:border-[#2a303c] bg-slate-50/60 dark:bg-[#10141a] space-y-3">
            <div>
              <div className="text-xs font-semibold text-slate-900 dark:text-slate-100">
                {t.step1Title}
              </div>
              <div className="text-[11px] text-slate-500 dark:text-slate-400 mt-0.5">
                {t.step1Desc}
              </div>
            </div>

            <div className="flex flex-wrap gap-2">
              {browsers.length > 0 ? (
                browsers.map((b) => (
                  <button
                    key={b.id}
                    type="button"
                    onClick={() => handleOpenBrowser(b.id)}
                    className="px-3 py-2 rounded-lg bg-white dark:bg-[#1c222b] border border-slate-200 dark:border-[#2e3644] hover:border-blue-400 dark:hover:border-blue-500/70 text-xs font-medium text-slate-800 dark:text-slate-100 inline-flex items-center gap-2 transition-colors shadow-xs"
                  >
                    <ExternalLink className="w-3.5 h-3.5 text-blue-600 dark:text-blue-400" />
                    <span>{b.name}</span>
                  </button>
                ))
              ) : (
                <button
                  type="button"
                  onClick={() => handleOpenBrowser("chrome")}
                  className="px-3 py-2 rounded-lg bg-white dark:bg-[#1c222b] border border-slate-200 dark:border-[#2e3644] text-xs font-medium text-slate-800 dark:text-slate-100 inline-flex items-center gap-2"
                >
                  <FolderOpen className="w-3.5 h-3.5 text-blue-500" />
                  <span>{t.openBrowserAndFolder}</span>
                </button>
              )}
            </div>

            {status?.extension_dir && (
              <div className="flex items-center justify-between gap-2 px-3 py-2 rounded-lg border border-slate-200/80 dark:border-[#262d38] bg-white dark:bg-[#161b22]">
                <span
                  dir="ltr"
                  className="text-[11px] font-mono text-slate-600 dark:text-slate-300 truncate"
                >
                  {status.extension_dir}
                </span>
                <button
                  type="button"
                  onClick={handleCopyPath}
                  className="px-2.5 py-1 rounded-md text-[11px] font-medium bg-slate-100 dark:bg-[#232a35] text-slate-700 dark:text-slate-200 hover:bg-slate-200 dark:hover:bg-[#2c3442] inline-flex items-center gap-1 shrink-0"
                >
                  {copied ? (
                    <Check className="w-3 h-3 text-emerald-500" />
                  ) : (
                    <Copy className="w-3 h-3" />
                  )}
                  <span>{t.copyExtensionPath}</span>
                </button>
              </div>
            )}
          </div>

          {/* Step 2 */}
          <div className="p-4 rounded-xl border border-slate-200 dark:border-[#2a303c] bg-slate-50/60 dark:bg-[#10141a]">
            <div className="text-xs font-semibold text-slate-900 dark:text-slate-100">
              {t.step2Title}
            </div>
            <div className="text-[11px] text-slate-500 dark:text-slate-400 mt-1 leading-relaxed">
              {t.step2Desc}
            </div>
          </div>

          {/* Step 3 */}
          <div className="p-4 rounded-xl border border-slate-200 dark:border-[#2a303c] bg-slate-50/60 dark:bg-[#10141a] space-y-2.5">
            <div>
              <div className="text-xs font-semibold text-slate-900 dark:text-slate-100">
                {t.step3Title}
              </div>
              <div className="text-[11px] text-slate-500 dark:text-slate-400 mt-0.5">
                {t.step3Desc}
              </div>
            </div>

            <div className="flex flex-col sm:flex-row gap-2">
              <input
                type="text"
                dir="ltr"
                value={extensionId}
                onChange={(e) => setExtensionId(e.target.value)}
                placeholder={t.extensionIdPlaceholder}
                className="flex-1 px-3 py-2 text-xs font-mono rounded-lg border border-slate-200 dark:border-[#2e3644] bg-white dark:bg-[#161b22] text-slate-900 dark:text-slate-100 focus:outline-none focus:ring-1 focus:ring-blue-500"
              />
              <button
                type="button"
                disabled={busy}
                onClick={handleAutoLink}
                className="px-4 py-2 rounded-lg bg-gradient-to-r from-blue-600 to-indigo-600 text-white text-xs font-semibold hover:opacity-95 disabled:opacity-50 inline-flex items-center justify-center gap-1.5 shadow-sm shrink-0"
              >
                <Link2 className="w-3.5 h-3.5" />
                <span>
                  {extensionId.trim()
                    ? t.linkExtensionBtn
                    : t.autoDetectAndLink}
                </span>
              </button>
            </div>

            {connected && status?.registered_extension_id && (
              <div className="flex items-center gap-1.5 text-[11px] text-emerald-600 dark:text-emerald-400">
                <CheckCircle2 className="w-3.5 h-3.5 shrink-0" />
                <span dir="ltr" className="font-mono">
                  {status.registered_extension_id}
                </span>
              </div>
            )}
          </div>

          {error && (
            <div className="p-2.5 rounded-lg border border-rose-200 dark:border-rose-900/60 bg-rose-50 dark:bg-rose-950/30 text-xs text-rose-600 dark:text-rose-400">
              {error}
            </div>
          )}

          {/* Footer */}
          <div className="flex items-center justify-between pt-1">
            <button
              type="button"
              onClick={onDontShowAgain}
              className="text-xs text-slate-500 hover:text-slate-800 dark:text-slate-400 dark:hover:text-slate-200 underline underline-offset-2"
            >
              {t.dontShowAgain}
            </button>
            <button
              type="button"
              onClick={onClose}
              className="px-4 py-2 text-xs font-medium rounded-lg border border-slate-200 dark:border-[#2e3644] text-slate-700 dark:text-slate-200 hover:bg-slate-50 dark:hover:bg-[#1f2630]"
            >
              {connected ? t.closeBtn : t.remindLater}
            </button>
          </div>
        </div>
      </motion.div>
    </div>
  );
}
