import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { AnimatePresence } from "framer-motion";
import { Toaster, toast } from "sonner";
import {
  Activity,
  ArrowLeftRight,
  CheckCircle2,
  Chrome,
  Clapperboard,
  Clipboard,
  Download,
  Globe,
  Moon,
  Plus,
  Search,
  Sparkles,
  Sun,
  X,
} from "lucide-react";
import {
  deleteDownload,
  getAppStatus,
  getBrowserIntegrationStatus,
  getDownloadSegments,
  isTauri,
  listDownloads,
  onDownloadProgress,
  onExternalEnqueue,
  onMediaProgress,
  onPrepareDownload,
  openDownloadFolder,
  openDownloadedFile,
  pauseDownload,
  setAutostartEnabled,
  startFileDownload,
  startReelDownload,
  takePendingPrepare,
  type PrepareDownloadEvent,
} from "./api";
import { BrowserSetupModal } from "./components/BrowserSetupModal";
import { ConvertModal } from "./components/ConvertModal";
import { DownloadCompleteModal } from "./components/DownloadCompleteModal";
import { DownloadRow } from "./components/DownloadRow";
import { NewFileModal } from "./components/NewFileModal";
import { NewReelModal } from "./components/NewReelModal";
import { Sidebar } from "./components/Sidebar";
import { SpeedSparkline } from "./components/SpeedSparkline";
import { StartDownloadModal } from "./components/StartDownloadModal";
import { formatSpeed, strings, type Lang } from "./i18n";
import type {
  AppStatus,
  BrowserIntegrationStatus,
  DownloadRecord,
  MediaStage,
  QualityPreset,
  SegmentProgress,
  SidebarFilter,
} from "./types";

interface LiveMetrics {
  speedBps: number;
  percentOverride?: number;
  mediaStage?: MediaStage;
  segments?: SegmentProgress[];
}

const REEL_HOSTS = [
  "instagram.com/reel",
  "instagram.com/reels",
  "instagram.com/p/",
  "tiktok.com/",
  "vm.tiktok.com/",
  "youtube.com/shorts",
  "youtube.com/watch",
  "youtu.be/",
  "facebook.com/reel",
  "fb.watch/",
  "x.com/",
  "twitter.com/",
];

const BROWSER_PROMPT_DISMISSED_KEY = "rustidm_browser_prompt_dismissed";

function isReelUrl(url: string): boolean {
  const lower = url.toLowerCase();
  return REEL_HOSTS.some((h) => lower.includes(h));
}

export function App() {
  const [lang, setLang] = useState<Lang>("ar");
  const [dark, setDark] = useState(false);
  const [filter, setFilter] = useState<SidebarFilter>("all");
  const [search, setSearch] = useState("");
  const [downloads, setDownloads] = useState<DownloadRecord[]>([]);
  const [appStatus, setAppStatus] = useState<AppStatus | null>(null);
  const [browserStatus, setBrowserStatus] =
    useState<BrowserIntegrationStatus | null>(null);
  const [liveMap, setLiveMap] = useState<Record<string, LiveMetrics>>({});
  const [speedSamples, setSpeedSamples] = useState<number[]>([0, 0]);
  const [showFileModal, setShowFileModal] = useState(false);
  const [showReelModal, setShowReelModal] = useState(false);
  const [showStandaloneConvert, setShowStandaloneConvert] = useState(false);
  const [showBrowserSetup, setShowBrowserSetup] = useState(false);
  const [convertTarget, setConvertTarget] = useState<DownloadRecord | null>(
    null
  );
  const [prepareTarget, setPrepareTarget] =
    useState<PrepareDownloadEvent | null>(null);
  const [completedTarget, setCompletedTarget] = useState<DownloadRecord | null>(
    null
  );
  const shownCompleteIdsRef = useRef<Set<string>>(new Set());
  const [clipboardEnabled, setClipboardEnabled] = useState<boolean>(() => {
    try {
      return localStorage.getItem("rustidm_clipboard") !== "false";
    } catch {
      return true;
    }
  });
  const [clipboardCandidate, setClipboardCandidate] = useState<{
    url: string;
    isReel: boolean;
  } | null>(null);
  const lastSeenClipboardRef = useRef<string>("");
  const langRef = useRef<Lang>(lang);
  langRef.current = lang;

  const t = strings[lang];

  useEffect(() => {
    const root = document.documentElement;
    root.classList.toggle("dark", dark);
    root.dir = lang === "ar" ? "rtl" : "ltr";
    root.lang = lang;
  }, [dark, lang]);

  const refreshStatus = useCallback(() => {
    getAppStatus().then(setAppStatus).catch(() => {});
    getBrowserIntegrationStatus().then(setBrowserStatus).catch(() => {});
  }, []);

  const refreshDownloads = useCallback(async () => {
    const list = await listDownloads();
    setDownloads(list);
    return list;
  }, []);

  const showCompleteDialog = useCallback(
    async (downloadId: string) => {
      if (shownCompleteIdsRef.current.has(downloadId)) return;
      shownCompleteIdsRef.current.add(downloadId);
      const list = await refreshDownloads();
      const rec = list.find((d) => d.id === downloadId);
      if (rec) {
        setCompletedTarget(rec);
      }
    },
    [refreshDownloads]
  );

  useEffect(() => {
    let promptTimer: ReturnType<typeof setTimeout> | undefined;
    getAppStatus().then(setAppStatus).catch(() => {});
    getBrowserIntegrationStatus()
      .then((st) => {
        setBrowserStatus(st);
        const dismissed =
          localStorage.getItem(BROWSER_PROMPT_DISMISSED_KEY) === "true";
        if (isTauri() && !st.is_registered && !dismissed) {
          promptTimer = setTimeout(() => {
            setShowBrowserSetup(true);
          }, 500);
        }
      })
      .catch(() => {});

    refreshDownloads().catch(() => {});
    takePendingPrepare()
      .then((pending) => {
        if (pending) setPrepareTarget(pending);
      })
      .catch(() => {});

    let unlistenFile: (() => void) | undefined;
    let unlistenMedia: (() => void) | undefined;
    let unlistenExternal: (() => void) | undefined;
    let unlistenPrepare: (() => void) | undefined;

    onPrepareDownload((ev) => {
      setPrepareTarget(ev);
    }).then((fn) => {
      unlistenPrepare = fn;
    });

    onExternalEnqueue((ev) => {
      toast.info(strings[langRef.current].capturedFromBrowser, {
        description: ev.url,
      });
      refreshDownloads().catch(() => {});
    }).then((fn) => {
      unlistenExternal = fn;
    });

    onDownloadProgress((ev) => {
      setLiveMap((prev) => ({
        ...prev,
        [ev.download_id]: {
          ...prev[ev.download_id],
          speedBps: ev.speed_bps,
          segments: ev.segments,
        },
      }));
      setDownloads((prev) => {
        const idx = prev.findIndex((d) => d.id === ev.download_id);
        if (idx === -1) return prev;
        const next = [...prev];
        next[idx] = {
          ...next[idx],
          downloaded_bytes: ev.downloaded_bytes,
          total_bytes: ev.total_bytes ?? next[idx].total_bytes,
          status: ev.status,
        };
        return next;
      });
      if (ev.status === "completed") {
        toast.success(strings[langRef.current].downloadCompleteToast);
        showCompleteDialog(ev.download_id).catch(() => {});
      } else if (ev.status === "failed" || ev.status === "paused") {
        refreshDownloads().catch(() => {});
      }
    }).then((fn) => {
      unlistenFile = fn;
    });

    onMediaProgress((ev) => {
      setLiveMap((prev) => ({
        ...prev,
        [ev.download_id]: {
          ...prev[ev.download_id],
          speedBps: ev.speed_bps ?? 0,
          percentOverride: ev.percent,
          mediaStage: ev.stage,
        },
      }));
      setDownloads((prev) => {
        const idx = prev.findIndex((d) => d.id === ev.download_id);
        if (idx === -1) return prev;
        const next = [...prev];
        next[idx] = {
          ...next[idx],
          downloaded_bytes: ev.downloaded_bytes,
          total_bytes: ev.total_bytes ?? next[idx].total_bytes,
        };
        return next;
      });
      if (ev.stage === "completed") {
        toast.success(strings[langRef.current].downloadCompleteToast);
        showCompleteDialog(ev.download_id).catch(() => {});
      } else if (ev.stage === "failed" || ev.stage === "paused") {
        refreshDownloads().catch(() => {});
      }
    }).then((fn) => {
      unlistenMedia = fn;
    });

    return () => {
      if (promptTimer) clearTimeout(promptTimer);
      unlistenFile?.();
      unlistenMedia?.();
      unlistenExternal?.();
      unlistenPrepare?.();
    };
  }, [refreshDownloads, showCompleteDialog]);

  useEffect(() => {
    try {
      localStorage.setItem("rustidm_clipboard", String(clipboardEnabled));
    } catch {
      // ignore
    }
    if (!clipboardEnabled) {
      setClipboardCandidate(null);
      return;
    }

    const checkClipboard = async () => {
      try {
        const text = (await navigator.clipboard?.readText?.())?.trim() ?? "";
        if (!text || text === lastSeenClipboardRef.current) return;
        if (!(text.startsWith("http://") || text.startsWith("https://"))) return;
        lastSeenClipboardRef.current = text;
        setClipboardCandidate({
          url: text,
          isReel: isReelUrl(text),
        });
      } catch {
        // clipboard read denied or unavailable
      }
    };

    window.addEventListener("focus", checkClipboard);
    return () => window.removeEventListener("focus", checkClipboard);
  }, [clipboardEnabled]);

  const activeCount = useMemo(
    () =>
      downloads.filter(
        (d) => d.status === "downloading" || d.status === "queued"
      ).length,
    [downloads]
  );

  const completedDownloads = useMemo(
    () => downloads.filter((d) => d.status === "completed"),
    [downloads]
  );

  const totalLiveSpeed = useMemo(() => {
    let sum = 0;
    for (const d of downloads) {
      if (d.status === "downloading") {
        sum += liveMap[d.id]?.speedBps ?? 0;
      }
    }
    return sum;
  }, [downloads, liveMap]);

  useEffect(() => {
    const id = setInterval(() => {
      setSpeedSamples((prev) => [...prev.slice(-29), totalLiveSpeed]);
    }, 800);
    return () => clearInterval(id);
  }, [totalLiveSpeed]);

  const filteredDownloads = useMemo(() => {
    return downloads.filter((d) => {
      if (filter === "downloading") {
        if (d.status !== "downloading" && d.status !== "queued") return false;
      } else if (filter === "completed") {
        if (d.status !== "completed") return false;
      } else if (filter !== "all") {
        if (d.category !== filter) return false;
      }

      if (search.trim()) {
        const q = search.trim().toLowerCase();
        return (
          d.filename.toLowerCase().includes(q) ||
          d.url.toLowerCase().includes(q)
        );
      }
      return true;
    });
  }, [downloads, filter, search]);

  const handleStartFile = async (params: {
    url: string;
    saveDir: string;
    filename: string;
    connections: number;
    speedLimitBps: number | null;
  }) => {
    await startFileDownload({
      url: params.url,
      saveDir: params.saveDir ? params.saveDir : null,
      filename: params.filename || null,
      connections: params.connections,
      speedLimitBps: params.speedLimitBps,
    });
    setTimeout(() => {
      refreshDownloads().catch(() => {});
    }, 150);
  };

  const handleStartReels = async (params: {
    urls: string[];
    outputDir: string;
    quality: QualityPreset;
  }) => {
    for (const url of params.urls) {
      await startReelDownload({
        url,
        outputDir: params.outputDir ? params.outputDir : null,
        quality: params.quality,
      });
    }
    setTimeout(() => {
      refreshDownloads().catch(() => {});
    }, 150);
  };

  const handlePause = async (id: string) => {
    await pauseDownload(id);
    setTimeout(() => {
      refreshDownloads().catch(() => {});
    }, 150);
  };

  const handleResume = async (record: DownloadRecord) => {
    if (record.category === "reel" || record.category === "audio") {
      const parent = record.save_path.replace(/[\\/][^\\/]+$/, "");
      await startReelDownload({
        downloadId: record.id,
        url: record.url,
        outputDir: parent || null,
        quality: record.category === "audio" ? "audio_mp3" : "best_mp4",
      });
    } else {
      const parent = record.save_path.replace(/[\\/][^\\/]+$/, "");
      await startFileDownload({
        downloadId: record.id,
        url: record.url,
        saveDir: parent || null,
        filename: record.filename,
        connections: 8,
      });
    }
    setTimeout(() => {
      refreshDownloads().catch(() => {});
    }, 150);
  };

  const handleDelete = async (id: string) => {
    await deleteDownload(id, false);
    await refreshDownloads();
  };

  const handleLoadSegments = async (id: string) => {
    const segs = await getDownloadSegments(id);
    setLiveMap((prev) => ({
      ...prev,
      [id]: {
        ...prev[id],
        speedBps: prev[id]?.speedBps ?? 0,
        segments: segs,
      },
    }));
  };

  const handleToggleAutostart = async (enabled: boolean) => {
    try {
      const actual = await setAutostartEnabled(enabled);
      setAppStatus((prev) =>
        prev ? { ...prev, autostart_enabled: actual } : prev
      );
      toast.success(actual ? t.autostartSavedOn : t.autostartSavedOff);
    } catch (e) {
      toast.error(String(e));
    }
  };

  const defaultDir = appStatus?.default_download_dir ?? "Downloads";
  const converterOpen = showStandaloneConvert || Boolean(convertTarget);

  return (
    <div className="h-screen w-screen flex bg-[#f8fafc] dark:bg-[#0e1116] text-slate-900 dark:text-slate-100 overflow-hidden">
      <Toaster
        position="bottom-left"
        theme={dark ? "dark" : "light"}
        richColors
      />

      <Sidebar
        lang={lang}
        filter={filter}
        onFilterChange={setFilter}
        downloads={downloads}
        appStatus={appStatus}
        browserStatus={browserStatus}
        onToggleAutostart={handleToggleAutostart}
        onOpenConverter={() => {
          setConvertTarget(null);
          setShowStandaloneConvert(true);
        }}
        onOpenBrowserSetup={() => setShowBrowserSetup(true)}
      />

      <main className="flex-1 flex flex-col min-w-0">
        {/* Top Command Bar */}
        <header className="h-16 shrink-0 border-b border-slate-200 dark:border-[#242b35] bg-white/85 dark:bg-[#13171e]/90 backdrop-blur-md px-5 flex items-center justify-between gap-3">
          <div className="relative flex-1 max-w-md">
            <Search className="w-4 h-4 text-slate-400 absolute top-1/2 -translate-y-1/2 start-3" />
            <input
              type="text"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder={t.searchPlaceholder}
              className="w-full ps-9 pe-8 py-2 text-xs rounded-xl border border-slate-200 dark:border-[#28303d] bg-slate-50 dark:bg-[#0e1116] text-slate-900 dark:text-slate-100 focus:outline-none focus:ring-1 focus:ring-emerald-500"
            />
            {search && (
              <button
                type="button"
                onClick={() => setSearch("")}
                title={t.clearSearch}
                className="absolute top-1/2 -translate-y-1/2 end-2.5 text-slate-400 hover:text-slate-600 dark:hover:text-slate-200"
              >
                <X className="w-3.5 h-3.5" />
              </button>
            )}
          </div>

          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => setClipboardEnabled((v) => !v)}
              title={t.clipboardMonitor}
              className={`p-2 rounded-xl border text-xs font-medium transition-colors ${
                clipboardEnabled
                  ? "border-emerald-200 bg-emerald-50/70 text-emerald-700 dark:border-emerald-900/60 dark:bg-emerald-950/30 dark:text-emerald-300"
                  : "border-slate-200 dark:border-[#28303d] text-slate-500 dark:text-slate-400 hover:bg-slate-100 dark:hover:bg-[#1f2630]"
              }`}
            >
              <Clipboard className="w-4 h-4" />
            </button>

            <button
              type="button"
              onClick={() => setLang((l) => (l === "ar" ? "en" : "ar"))}
              className="px-2.5 py-2 rounded-xl border border-slate-200 dark:border-[#28303d] text-xs font-medium text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-[#1f2630] flex items-center gap-1.5"
            >
              <Globe className="w-3.5 h-3.5" />
              <span>{lang === "ar" ? "EN" : "عربي"}</span>
            </button>

            <button
              type="button"
              onClick={() => setDark((d) => !d)}
              className="p-2 rounded-xl border border-slate-200 dark:border-[#28303d] text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-[#1f2630]"
            >
              {dark ? (
                <Sun className="w-4 h-4" />
              ) : (
                <Moon className="w-4 h-4" />
              )}
            </button>

            <div className="h-5 w-px bg-slate-200 dark:bg-[#28303d] mx-0.5 hidden sm:block" />

            <button
              type="button"
              onClick={() => {
                setConvertTarget(null);
                setShowStandaloneConvert(true);
              }}
              className="px-3 py-2 rounded-xl border border-emerald-200 dark:border-emerald-900/60 bg-emerald-50/80 dark:bg-emerald-950/30 text-xs font-semibold text-emerald-700 dark:text-emerald-300 hover:bg-emerald-100 dark:hover:bg-emerald-950/60 flex items-center gap-1.5 transition-colors"
            >
              <ArrowLeftRight className="w-3.5 h-3.5" />
              <span className="hidden md:inline">{t.fileeConverterBtn}</span>
            </button>

            <button
              type="button"
              onClick={() => setShowFileModal(true)}
              className="px-3 py-2 rounded-xl border border-slate-200 dark:border-[#28303d] bg-white dark:bg-[#191f27] text-xs font-semibold text-slate-800 dark:text-slate-100 hover:bg-slate-50 dark:hover:bg-[#212833] flex items-center gap-1.5 transition-colors"
            >
              <Plus className="w-3.5 h-3.5" />
              <span>{t.newFile}</span>
            </button>

            <button
              type="button"
              onClick={() => setShowReelModal(true)}
              className="px-3.5 py-2 rounded-xl bg-gradient-to-r from-emerald-600 to-teal-600 text-white text-xs font-semibold hover:opacity-95 flex items-center gap-1.5 shadow-sm transition-opacity"
            >
              <Clapperboard className="w-3.5 h-3.5" />
              <span>{t.newReel}</span>
            </button>
          </div>
        </header>

        {/* Live Telemetry KPI Strip */}
        <section className="px-5 py-3 border-b border-slate-200 dark:border-[#242b35] bg-slate-50/70 dark:bg-[#11151b] grid grid-cols-3 gap-3">
          <div className="flex items-center gap-3 px-3.5 py-2.5 rounded-xl border border-slate-200/80 dark:border-[#242b35] bg-white dark:bg-[#161b22] shadow-xs">
            <div className="w-8 h-8 rounded-lg bg-blue-50 dark:bg-blue-950/50 text-blue-600 dark:text-blue-400 flex items-center justify-center shrink-0">
              <Download className="w-4 h-4" />
            </div>
            <div className="min-w-0">
              <div className="text-[11px] text-slate-500 dark:text-slate-400">
                {t.activeMetric}
              </div>
              <div className="text-base font-bold tabular-nums text-slate-900 dark:text-white">
                {activeCount}
              </div>
            </div>
          </div>

          <div className="flex items-center justify-between gap-2 px-3.5 py-2.5 rounded-xl border border-slate-200/80 dark:border-[#242b35] bg-white dark:bg-[#161b22] shadow-xs">
            <div className="flex items-center gap-3 min-w-0">
              <div className="w-8 h-8 rounded-lg bg-emerald-50 dark:bg-emerald-950/50 text-emerald-600 dark:text-emerald-400 flex items-center justify-center shrink-0">
                <Activity className="w-4 h-4" />
              </div>
              <div className="min-w-0">
                <div className="text-[11px] text-slate-500 dark:text-slate-400">
                  {t.liveSpeedMetric}
                </div>
                <div className="text-base font-bold tabular-nums truncate text-slate-900 dark:text-white">
                  {totalLiveSpeed > 0 ? formatSpeed(totalLiveSpeed) : "0 B/s"}
                </div>
              </div>
            </div>
            <SpeedSparkline samples={speedSamples} />
          </div>

          <div className="flex items-center gap-3 px-3.5 py-2.5 rounded-xl border border-slate-200/80 dark:border-[#242b35] bg-white dark:bg-[#161b22] shadow-xs">
            <div className="w-8 h-8 rounded-lg bg-teal-50 dark:bg-teal-950/50 text-teal-600 dark:text-teal-400 flex items-center justify-center shrink-0">
              <CheckCircle2 className="w-4 h-4" />
            </div>
            <div className="min-w-0">
              <div className="text-[11px] text-slate-500 dark:text-slate-400">
                {t.completedMetric}
              </div>
              <div className="text-base font-bold tabular-nums text-slate-900 dark:text-white">
                {completedDownloads.length}
              </div>
            </div>
          </div>
        </section>

        {/* Browser integration banner if not registered */}
        {isTauri() && browserStatus && !browserStatus.is_registered && (
          <div className="px-5 py-2.5 border-b border-blue-200/80 dark:border-blue-900/50 bg-blue-50/70 dark:bg-blue-950/25 flex items-center justify-between gap-3">
            <div className="flex items-center gap-2.5 min-w-0">
              <Chrome className="w-4 h-4 text-blue-600 dark:text-blue-400 shrink-0" />
              <span className="text-xs font-medium text-blue-900 dark:text-blue-200 truncate">
                {t.browserSetupSubtitle}
              </span>
            </div>
            <button
              type="button"
              onClick={() => setShowBrowserSetup(true)}
              className="px-3 py-1 rounded-lg bg-blue-600 text-white text-xs font-semibold hover:bg-blue-700 shrink-0"
            >
              {t.browserExtInstallNow}
            </button>
          </div>
        )}

        {!isTauri() && (
          <div className="px-5 py-2 text-xs bg-amber-50 dark:bg-amber-950/40 text-amber-800 dark:text-amber-300 border-b border-amber-200 dark:border-amber-900">
            {t.browserPreviewNotice}
          </div>
        )}

        {clipboardCandidate && (
          <div className="px-5 py-2.5 border-b border-slate-200 dark:border-[#242b35] bg-white dark:bg-[#161b22] flex items-center justify-between gap-3">
            <div className="min-w-0 flex items-center gap-2.5">
              <span className="text-[11px] font-semibold px-2.5 py-0.5 rounded-full border border-emerald-200 dark:border-emerald-900/60 bg-emerald-50 dark:bg-emerald-950/40 text-emerald-700 dark:text-emerald-300 shrink-0">
                {clipboardCandidate.isReel
                  ? t.clipboardReelBadge
                  : t.clipboardFileBadge}
              </span>
              <span className="text-xs text-slate-600 dark:text-slate-300 shrink-0">
                {t.clipboardDetected}:
              </span>
              <span
                dir="ltr"
                className="text-xs font-mono text-slate-900 dark:text-slate-100 truncate"
              >
                {clipboardCandidate.url}
              </span>
            </div>
            <div className="flex items-center gap-1.5 shrink-0">
              <button
                type="button"
                onClick={async () => {
                  const cand = clipboardCandidate;
                  setClipboardCandidate(null);
                  if (cand.isReel) {
                    await handleStartReels({
                      urls: [cand.url],
                      outputDir: "",
                      quality: "best_mp4",
                    });
                  } else {
                    await handleStartFile({
                      url: cand.url,
                      saveDir: "",
                      filename: "",
                      connections: 8,
                      speedLimitBps: null,
                    });
                  }
                }}
                className="px-3 py-1 rounded-lg bg-emerald-600 text-white text-xs font-semibold hover:bg-emerald-700"
              >
                {t.downloadNow}
              </button>
              <button
                type="button"
                onClick={() => setClipboardCandidate(null)}
                title={t.dismiss}
                className="p-1 rounded-lg text-slate-400 hover:text-slate-700 dark:hover:text-slate-200"
              >
                <X className="w-3.5 h-3.5" />
              </button>
            </div>
          </div>
        )}

        {/* Download list / Pro Empty State */}
        <div className="flex-1 overflow-y-auto p-5 space-y-3">
          {filteredDownloads.length === 0 ? (
            <div className="h-full flex flex-col items-center justify-center text-center px-6">
              <div className="w-12 h-12 rounded-2xl bg-gradient-to-br from-emerald-500/15 to-indigo-500/15 border border-emerald-500/20 flex items-center justify-center mb-4 text-emerald-600 dark:text-emerald-400">
                <Sparkles className="w-6 h-6" />
              </div>
              <div className="text-base font-bold text-slate-900 dark:text-white">
                {t.emptyTitle}
              </div>
              <div className="text-xs text-slate-500 dark:text-slate-400 mt-1 max-w-md leading-relaxed">
                {t.emptyBody}
              </div>

              <div className="mt-6 grid grid-cols-1 sm:grid-cols-3 gap-3 w-full max-w-xl">
                <button
                  type="button"
                  onClick={() => setShowReelModal(true)}
                  className="p-4 rounded-2xl border border-slate-200 dark:border-[#242b35] bg-white dark:bg-[#161b22] hover:border-emerald-400 dark:hover:border-emerald-500/60 transition-all text-start group"
                >
                  <Clapperboard className="w-5 h-5 text-rose-500 mb-2" />
                  <div className="text-xs font-semibold text-slate-900 dark:text-slate-100">
                    {t.newReel}
                  </div>
                  <div className="text-[11px] text-slate-500 dark:text-slate-400 mt-0.5">
                    Instagram / TikTok / YouTube
                  </div>
                </button>

                <button
                  type="button"
                  onClick={() => setShowFileModal(true)}
                  className="p-4 rounded-2xl border border-slate-200 dark:border-[#242b35] bg-white dark:bg-[#161b22] hover:border-blue-400 dark:hover:border-blue-500/60 transition-all text-start"
                >
                  <Download className="w-5 h-5 text-blue-500 mb-2" />
                  <div className="text-xs font-semibold text-slate-900 dark:text-slate-100">
                    {t.newFile}
                  </div>
                  <div className="text-[11px] text-slate-500 dark:text-slate-400 mt-0.5">
                    Multi-segment HTTP/HTTPS
                  </div>
                </button>

                <button
                  type="button"
                  onClick={() => {
                    setConvertTarget(null);
                    setShowStandaloneConvert(true);
                  }}
                  className="p-4 rounded-2xl border border-slate-200 dark:border-[#242b35] bg-white dark:bg-[#161b22] hover:border-emerald-400 dark:hover:border-emerald-500/60 transition-all text-start"
                >
                  <ArrowLeftRight className="w-5 h-5 text-emerald-500 mb-2" />
                  <div className="text-xs font-semibold text-slate-900 dark:text-slate-100">
                    {t.fileeConverterBtn}
                  </div>
                  <div className="text-[11px] text-slate-500 dark:text-slate-400 mt-0.5">
                    50+ Offline Formats
                  </div>
                </button>
              </div>
            </div>
          ) : (
            <AnimatePresence initial={false}>
              {filteredDownloads.map((record) => {
                const live = liveMap[record.id];
                return (
                  <DownloadRow
                    key={record.id}
                    lang={lang}
                    record={record}
                    speedBps={live?.speedBps}
                    percentOverride={live?.percentOverride}
                    mediaStage={live?.mediaStage}
                    segments={live?.segments}
                    onPause={handlePause}
                    onResume={handleResume}
                    onDelete={handleDelete}
                    onOpenFile={openDownloadedFile}
                    onOpenFolder={openDownloadFolder}
                    onLoadSegments={handleLoadSegments}
                    onConvert={setConvertTarget}
                  />
                );
              })}
            </AnimatePresence>
          )}
        </div>
      </main>

      {showFileModal && (
        <NewFileModal
          lang={lang}
          defaultDir={defaultDir}
          onClose={() => setShowFileModal(false)}
          onStart={handleStartFile}
        />
      )}

      {showReelModal && (
        <NewReelModal
          lang={lang}
          defaultDir={defaultDir}
          onClose={() => setShowReelModal(false)}
          onStartReels={handleStartReels}
        />
      )}

      {converterOpen && (
        <ConvertModal
          lang={lang}
          record={convertTarget}
          completedDownloads={completedDownloads}
          fileeVersion={appStatus?.filee_version ?? null}
          onRefreshStatus={refreshStatus}
          onClose={() => {
            setConvertTarget(null);
            setShowStandaloneConvert(false);
          }}
          onOpenFolder={openDownloadFolder}
        />
      )}

      {showBrowserSetup && (
        <BrowserSetupModal
          lang={lang}
          initialStatus={browserStatus}
          onStatusUpdated={setBrowserStatus}
          onClose={() => setShowBrowserSetup(false)}
          onDontShowAgain={() => {
            try {
              localStorage.setItem(BROWSER_PROMPT_DISMISSED_KEY, "true");
            } catch {
              // ignore
            }
            setShowBrowserSetup(false);
          }}
        />
      )}

      {prepareTarget && (
        <StartDownloadModal
          lang={lang}
          defaultDir={defaultDir}
          event={prepareTarget}
          onClose={() => setPrepareTarget(null)}
          onConfirmReel={async (params) => {
            await handleStartReels({
              urls: [params.url],
              outputDir: params.outputDir,
              quality: params.quality,
            });
          }}
          onConfirmFile={handleStartFile}
        />
      )}

      {completedTarget && (
        <DownloadCompleteModal
          lang={lang}
          record={completedTarget}
          onClose={() => setCompletedTarget(null)}
          onOpenFile={openDownloadedFile}
          onOpenFolder={openDownloadFolder}
          onConvert={setConvertTarget}
        />
      )}
    </div>
  );
}

export default App;
