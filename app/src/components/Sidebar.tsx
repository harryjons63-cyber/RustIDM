import {
  Archive,
  ArrowLeftRight,
  CheckCircle2,
  Chrome,
  Clapperboard,
  Download,
  FileText,
  Film,
  FolderKanban,
  Layers,
  Music,
  Package,
  Power,
} from "lucide-react";
import type {
  AppStatus,
  BrowserIntegrationStatus,
  DownloadRecord,
  SidebarFilter,
} from "../types";
import { strings, type Lang } from "../i18n";

interface SidebarProps {
  lang: Lang;
  filter: SidebarFilter;
  onFilterChange: (f: SidebarFilter) => void;
  downloads: DownloadRecord[];
  appStatus: AppStatus | null;
  browserStatus: BrowserIntegrationStatus | null;
  onToggleAutostart: (enabled: boolean) => void;
  onOpenConverter: () => void;
  onOpenBrowserSetup: () => void;
}

export function Sidebar({
  lang,
  filter,
  onFilterChange,
  downloads,
  appStatus,
  browserStatus,
  onToggleAutostart,
  onOpenConverter,
  onOpenBrowserSetup,
}: SidebarProps) {
  const t = strings[lang];

  const countFor = (f: SidebarFilter): number => {
    if (f === "all") return downloads.length;
    if (f === "downloading") {
      return downloads.filter(
        (d) => d.status === "downloading" || d.status === "queued"
      ).length;
    }
    if (f === "completed") {
      return downloads.filter((d) => d.status === "completed").length;
    }
    return downloads.filter((d) => d.category === f).length;
  };

  const primaryItems: {
    id: SidebarFilter;
    label: string;
    icon: React.ComponentType<{ className?: string }>;
  }[] = [
    { id: "all", label: t.all, icon: Layers },
    { id: "downloading", label: t.downloading, icon: Download },
    { id: "completed", label: t.completed, icon: CheckCircle2 },
  ];

  const categoryItems: {
    id: SidebarFilter;
    label: string;
    icon: React.ComponentType<{ className?: string }>;
  }[] = [
    { id: "reel", label: t.reel, icon: Clapperboard },
    { id: "video", label: t.video, icon: Film },
    { id: "document", label: t.document, icon: FileText },
    { id: "archive", label: t.archive, icon: Archive },
    { id: "audio", label: t.audio, icon: Music },
    { id: "software", label: t.software, icon: Package },
    { id: "other", label: t.other, icon: FolderKanban },
  ];

  const ytdlpReady = Boolean(appStatus?.ytdlp_version);
  const ffmpegReady = Boolean(appStatus?.ffmpeg_version);
  const fileeReady = Boolean(appStatus?.filee_version);
  const browserConnected = Boolean(browserStatus?.is_registered);
  const autostart = Boolean(appStatus?.autostart_enabled);

  const renderNavButton = (item: {
    id: SidebarFilter;
    label: string;
    icon: React.ComponentType<{ className?: string }>;
  }) => {
    const Icon = item.icon;
    const active = filter === item.id;
    const count = countFor(item.id);
    return (
      <button
        key={item.id}
        type="button"
        onClick={() => onFilterChange(item.id)}
        className={`w-full flex items-center justify-between px-2.5 py-1.5 rounded-lg text-xs font-medium transition-all ${
          active
            ? "bg-white dark:bg-[#1f2630] text-slate-900 dark:text-white shadow-xs border border-slate-200/80 dark:border-[#2d3643]"
            : "text-slate-600 dark:text-slate-400 hover:bg-slate-200/50 dark:hover:bg-[#1b2129] border border-transparent"
        }`}
      >
        <span className="flex items-center gap-2">
          <Icon
            className={`w-3.5 h-3.5 ${
              active
                ? "text-emerald-600 dark:text-emerald-400"
                : "opacity-75"
            }`}
          />
          <span>{item.label}</span>
        </span>
        {count > 0 && (
          <span
            className={`text-[11px] tabular-nums px-1.5 py-0.5 rounded-md ${
              active
                ? "bg-emerald-50 text-emerald-700 dark:bg-emerald-950/60 dark:text-emerald-300"
                : "bg-slate-200/70 dark:bg-[#232933] text-slate-600 dark:text-slate-300"
            }`}
          >
            {count}
          </span>
        )}
      </button>
    );
  };

  return (
    <aside className="w-[268px] shrink-0 border-e border-slate-200 dark:border-[#242b35] bg-[#f1f5f9]/70 dark:bg-[#13171e] flex flex-col justify-between p-3.5 overflow-y-auto">
      <div className="space-y-4">
        {/* Brand Header */}
        <div className="px-1.5 py-1.5 flex items-center justify-between gap-2">
          <div className="flex items-center gap-2.5 min-w-0">
            <svg
              viewBox="0 0 128 128"
              className="w-9 h-9 rounded-xl shrink-0 shadow-sm"
              aria-hidden="true"
            >
              <defs>
                <linearGradient id="rustidmMintTeal" x1="0%" y1="0%" x2="100%" y2="100%">
                  <stop offset="0%" stopColor="#74f0b4" />
                  <stop offset="100%" stopColor="#11b8a6" />
                </linearGradient>
                <mask id="rustidmPlayMask">
                  <rect width="128" height="128" fill="white" />
                  <path
                    d="M56 50 L56 75 L76 62.5 Z"
                    fill="black"
                    stroke="black"
                    strokeWidth="3"
                    strokeLinejoin="round"
                  />
                </mask>
              </defs>
              <rect x="0" y="0" width="128" height="128" rx="28" fill="url(#rustidmMintTeal)" />
              <g mask="url(#rustidmPlayMask)">
                <path
                  d="M46 29 C46 25 49 22 53 22 L68 22 L84 38 L84 64 L96 64 C101 64 103 70 99 74 L68 104 C65.5 106.5 62.5 106.5 60 104 L29 74 C25 70 27 64 32 64 L44 64 L44 29 Z"
                  fill="#f4fffb"
                />
              </g>
            </svg>
            <div className="min-w-0">
              <div className="flex items-center gap-1.5">
                <span className="text-sm font-bold tracking-tight text-slate-900 dark:text-white">
                  {t.appTitle}
                </span>
                <span className="text-[10px] font-semibold px-1.5 py-0.5 rounded bg-emerald-100 text-emerald-700 dark:bg-emerald-950/70 dark:text-emerald-300">
                  PRO
                </span>
              </div>
              <div className="text-[11px] text-slate-500 dark:text-slate-400 truncate">
                {t.appSubtitle}
              </div>
            </div>
          </div>
        </div>

        {/* Downloads section */}
        <div>
          <div className="px-2 mb-1.5 text-[10px] font-semibold uppercase tracking-wider text-slate-400 dark:text-slate-500">
            {t.downloadsSection}
          </div>
          <nav className="space-y-0.5">
            {primaryItems.map(renderNavButton)}
          </nav>
        </div>

        {/* Categories section */}
        <div>
          <div className="px-2 mb-1.5 text-[10px] font-semibold uppercase tracking-wider text-slate-400 dark:text-slate-500">
            {t.categoriesSection}
          </div>
          <nav className="space-y-0.5">
            {categoryItems.map(renderNavButton)}
          </nav>
        </div>

        {/* Tools & Integration */}
        <div>
          <div className="px-2 mb-1.5 text-[10px] font-semibold uppercase tracking-wider text-slate-400 dark:text-slate-500">
            {t.toolsSection}
          </div>
          <div className="space-y-1.5">
            <button
              type="button"
              onClick={onOpenConverter}
              className="w-full p-2.5 rounded-xl border border-slate-200/90 dark:border-[#252c37] bg-white dark:bg-[#191f27] hover:border-emerald-400 dark:hover:border-emerald-500/60 transition-all text-start group"
            >
              <div className="flex items-center justify-between gap-2">
                <span className="flex items-center gap-2 text-xs font-semibold text-slate-800 dark:text-slate-100">
                  <ArrowLeftRight className="w-3.5 h-3.5 text-emerald-600 dark:text-emerald-400" />
                  <span>{t.fileeConverterBtn}</span>
                </span>
                <span
                  className={`w-2 h-2 rounded-full ${
                    fileeReady ? "bg-emerald-500" : "bg-amber-500"
                  }`}
                />
              </div>
              <div className="text-[11px] text-slate-500 dark:text-slate-400 mt-0.5 truncate">
                {fileeReady ? appStatus?.filee_version : t.fileeNotFound}
              </div>
            </button>

            <button
              type="button"
              onClick={onOpenBrowserSetup}
              className="w-full p-2.5 rounded-xl border border-slate-200/90 dark:border-[#252c37] bg-white dark:bg-[#191f27] hover:border-blue-400 dark:hover:border-blue-500/60 transition-all text-start"
            >
              <div className="flex items-center justify-between gap-2">
                <span className="flex items-center gap-2 text-xs font-semibold text-slate-800 dark:text-slate-100">
                  <Chrome className="w-3.5 h-3.5 text-blue-600 dark:text-blue-400" />
                  <span>{t.browserExtCardTitle}</span>
                </span>
                <span
                  className={`w-2 h-2 rounded-full ${
                    browserConnected
                      ? "bg-emerald-500"
                      : "bg-amber-500 animate-pulse"
                  }`}
                />
              </div>
              <div
                className={`text-[11px] mt-0.5 truncate ${
                  browserConnected
                    ? "text-emerald-600 dark:text-emerald-400"
                    : "text-amber-600 dark:text-amber-400 font-medium"
                }`}
              >
                {browserConnected
                  ? t.browserConnected
                  : t.browserExtInstallNow}
              </div>
            </button>
          </div>
        </div>
      </div>

      {/* Footer status & auto-start */}
      <div className="mt-4 pt-3 border-t border-slate-200 dark:border-[#242b35] px-1 space-y-2.5">
        <div className="flex items-center justify-between gap-2">
          <span className="flex items-center gap-1.5 text-xs text-slate-700 dark:text-slate-300 min-w-0">
            <Power className="w-3.5 h-3.5 text-slate-500 shrink-0" />
            <span className="truncate">{t.autostartLabel}</span>
          </span>
          <button
            type="button"
            role="switch"
            aria-checked={autostart}
            onClick={() => onToggleAutostart(!autostart)}
            className={`w-9 h-5 rounded-full transition-colors p-0.5 shrink-0 ${
              autostart
                ? "bg-emerald-600"
                : "bg-slate-300 dark:bg-[#2c3440]"
            }`}
          >
            <div
              className={`w-4 h-4 rounded-full bg-white shadow transition-transform ${
                autostart
                  ? lang === "ar"
                    ? "-translate-x-4"
                    : "translate-x-4"
                  : "translate-x-0"
              }`}
            />
          </button>
        </div>

        <div className="flex flex-wrap gap-1">
          <span
            className={`text-[10px] px-1.5 py-0.5 rounded border font-mono ${
              ytdlpReady
                ? "border-emerald-200 bg-emerald-50 text-emerald-700 dark:border-emerald-900/50 dark:bg-emerald-950/40 dark:text-emerald-300"
                : "border-amber-200 bg-amber-50 text-amber-700 dark:border-amber-900/50 dark:bg-amber-950/40 dark:text-amber-300"
            }`}
          >
            yt-dlp
          </span>
          <span
            className={`text-[10px] px-1.5 py-0.5 rounded border font-mono ${
              ffmpegReady
                ? "border-emerald-200 bg-emerald-50 text-emerald-700 dark:border-emerald-900/50 dark:bg-emerald-950/40 dark:text-emerald-300"
                : "border-amber-200 bg-amber-50 text-amber-700 dark:border-amber-900/50 dark:bg-amber-950/40 dark:text-amber-300"
            }`}
          >
            FFmpeg
          </span>
          <span
            className={`text-[10px] px-1.5 py-0.5 rounded border font-mono ${
              fileeReady
                ? "border-emerald-200 bg-emerald-50 text-emerald-700 dark:border-emerald-900/50 dark:bg-emerald-950/40 dark:text-emerald-300"
                : "border-amber-200 bg-amber-50 text-amber-700 dark:border-amber-900/50 dark:bg-amber-950/40 dark:text-amber-300"
            }`}
          >
            Filee
          </span>
        </div>

        {appStatus?.default_download_dir && (
          <div
            className="text-[10px] text-slate-400 dark:text-slate-500 truncate font-mono"
            dir="ltr"
            title={appStatus.default_download_dir}
          >
            {appStatus.default_download_dir}
          </div>
        )}
      </div>
    </aside>
  );
}
