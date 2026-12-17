(() => {
  const WRAP_ID = "rustidm-floating-wrap";
  const MENU_ID = "rustidm-format-menu";
  const MEDIA_PATTERNS = [
    "instagram.com/reel",
    "instagram.com/reels",
    "instagram.com/p/",
    "vm.tiktok.com/",
    "youtube.com/shorts",
    "youtube.com/watch",
    "youtu.be/",
    "facebook.com/reel",
    "facebook.com/videos/",
    "fb.watch/",
  ];

  const DEFAULT_FORMATS = [
    { label: "أفضل جودة MP4 (فيديو + صوت)", quality: "best_mp4", badge: "BEST" },
    { label: "دقة عالية 1080p", quality: "height1080", badge: "1080p" },
    { label: "دقة متوسطة 720p", quality: "height720", badge: "720p" },
    { label: "دقة خفيفة 480p", quality: "height480", badge: "480p" },
    { label: "استخراج الصوت MP3", quality: "audio_mp3", badge: "MP3" },
    { label: "استخراج الصوت M4A", quality: "audio_m4a", badge: "M4A" },
  ];

  let dismissedUrl = "";
  let lastUrl = window.location.href;
  let resetTimer = null;
  let menuOpen = false;
  let cachedProbe = null;
  let probedUrl = "";

  function isKnownMediaHost() {
    const href = window.location.href.toLowerCase();
    if (MEDIA_PATTERNS.some((p) => href.includes(p))) return true;
    if (href.includes("tiktok.com/@") && href.includes("/video/")) return true;
    if (
      (href.includes("x.com/") || href.includes("twitter.com/")) &&
      href.includes("/status/")
    ) {
      return true;
    }
    return false;
  }

  function findLargestVisibleVideo() {
    const knownHost = isKnownMediaHost();
    const videos = document.querySelectorAll("video");
    let best = null;
    let bestArea = 0;

    for (const v of videos) {
      if (!(v.currentSrc || v.src)) continue;
      if (v.muted && v.loop && !v.controls && !knownHost) continue;

      const rect = v.getBoundingClientRect();
      if (rect.width < 260 || rect.height < 160) continue;
      if (
        rect.bottom <= 0 ||
        rect.top >= window.innerHeight ||
        rect.right <= 0 ||
        rect.left >= window.innerWidth
      ) {
        continue;
      }
      const area = rect.width * rect.height;
      if (area > bestArea) {
        bestArea = area;
        best = rect;
      }
    }
    return best;
  }

  function formatBytes(bytes) {
    if (!bytes || bytes <= 0) return "";
    const units = ["B", "KB", "MB", "GB"];
    const i = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);
    const val = bytes / Math.pow(1024, i);
    return `${val >= 100 ? val.toFixed(0) : val.toFixed(1)} ${units[i]}`;
  }

  function buildFormatItems(info) {
    if (!info || !Array.isArray(info.formats) || info.formats.length === 0) {
      return DEFAULT_FORMATS;
    }

    const items = [];
    const seenHeights = new Set();
    const videoFormats = info.formats.filter((f) => f.has_video && f.height);

    for (const f of videoFormats) {
      if (seenHeights.has(f.height)) continue;
      seenHeights.add(f.height);
      const sizeStr = formatBytes(f.filesize);
      let preset = "best_mp4";
      if (f.height >= 1080) preset = "height1080";
      else if (f.height >= 720) preset = "height720";
      else preset = "height480";

      items.push({
        label: `MP4 · ${f.height}p${f.fps ? ` (${Math.round(f.fps)}fps)` : ""}`,
        quality: preset,
        badge: sizeStr || `${f.height}p`,
      });
      if (items.length >= 4) break;
    }

    if (items.length === 0) {
      items.push(DEFAULT_FORMATS[0]);
    }
    items.push(DEFAULT_FORMATS[4], DEFAULT_FORMATS[5]);
    return items;
  }

  function renderMenu(menu, btn) {
    menu.innerHTML = "";

    const header = document.createElement("div");
    header.className = "rustidm-menu-header";
    const titleEl = document.createElement("div");
    titleEl.className = "rustidm-menu-title";
    titleEl.textContent = cachedProbe?.title || document.title || "فيديو / ريلز";
    const subEl = document.createElement("div");
    subEl.className = "rustidm-menu-sub";
    subEl.textContent = cachedProbe
      ? "اختر الصيغة المطلوبة لفتح نافذة التحميل:"
      : "اختر الصيغة (جاري فحص الأحجام...)";
    header.appendChild(titleEl);
    header.appendChild(subEl);
    menu.appendChild(header);

    const items = buildFormatItems(cachedProbe);
    for (const item of items) {
      const row = document.createElement("button");
      row.type = "button";
      row.className = "rustidm-format-item";

      const labelSpan = document.createElement("span");
      labelSpan.className = "rustidm-format-label";
      labelSpan.textContent = item.label;

      const badgeSpan = document.createElement("span");
      badgeSpan.className = "rustidm-format-badge";
      badgeSpan.textContent = item.badge;

      row.appendChild(labelSpan);
      row.appendChild(badgeSpan);

      row.addEventListener("click", (e) => {
        e.stopPropagation();
        menuOpen = false;
        menu.classList.add("rustidm-hidden");
        btn.textContent = "جاري فتح نافذة التحميل...";

        chrome.runtime.sendMessage(
          {
            type: "PREPARE_MEDIA",
            url: window.location.href,
            quality: item.quality,
            title: cachedProbe?.title || document.title || null,
            thumbnail: cachedProbe?.thumbnail || null,
            format_label: item.label,
          },
          (resp) => {
            if (chrome.runtime.lastError || !resp || !resp.ok) {
              btn.textContent = "شغّل register-native-host أو التطبيق";
            } else {
              btn.textContent = "✓ تم فتح نافذة بدء التحميل";
            }
            clearTimeout(resetTimer);
            resetTimer = setTimeout(() => {
              btn.textContent = "⬇ تحميل عبر RustIDM ▾";
            }, 2400);
          }
        );
      });

      menu.appendChild(row);
    }
  }

  function ensureWrap() {
    let wrap = document.getElementById(WRAP_ID);
    if (wrap) return wrap;

    wrap = document.createElement("div");
    wrap.id = WRAP_ID;
    wrap.className = "rustidm-hidden";

    const bar = document.createElement("div");
    bar.id = "rustidm-floating-bar";

    const dot = document.createElement("span");
    dot.id = "rustidm-floating-dot";

    const btn = document.createElement("button");
    btn.id = "rustidm-floating-btn";
    btn.type = "button";
    btn.textContent = "⬇ تحميل عبر RustIDM ▾";

    const closeBtn = document.createElement("button");
    closeBtn.id = "rustidm-floating-close";
    closeBtn.type = "button";
    closeBtn.title = "إخفاء";
    closeBtn.textContent = "×";

    const menu = document.createElement("div");
    menu.id = MENU_ID;
    menu.className = "rustidm-hidden";

    closeBtn.addEventListener("click", (e) => {
      e.stopPropagation();
      dismissedUrl = window.location.href;
      menuOpen = false;
      menu.classList.add("rustidm-hidden");
      wrap.classList.add("rustidm-hidden");
    });

    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      menuOpen = !menuOpen;
      if (!menuOpen) {
        menu.classList.add("rustidm-hidden");
        return;
      }

      const currentUrl = window.location.href;
      if (probedUrl !== currentUrl) {
        cachedProbe = null;
        probedUrl = currentUrl;
        chrome.runtime.sendMessage(
          { type: "PROBE_MEDIA", url: currentUrl },
          (resp) => {
            if (!chrome.runtime.lastError && resp && resp.ok && resp.info) {
              if (probedUrl === window.location.href) {
                cachedProbe = resp.info;
                if (menuOpen) renderMenu(menu, btn);
              }
            }
          }
        );
      }

      renderMenu(menu, btn);
      menu.classList.remove("rustidm-hidden");
    });

    document.addEventListener("click", (e) => {
      if (menuOpen && !wrap.contains(e.target)) {
        menuOpen = false;
        menu.classList.add("rustidm-hidden");
      }
    });

    bar.appendChild(dot);
    bar.appendChild(btn);
    bar.appendChild(closeBtn);
    wrap.appendChild(bar);
    wrap.appendChild(menu);
    document.documentElement.appendChild(wrap);
    return wrap;
  }

  function positionOverVideo(wrap, rect) {
    const bar = document.getElementById("rustidm-floating-bar");
    const barWidth = bar ? bar.offsetWidth || 195 : 195;
    const margin = 10;

    if (rect) {
      const clampedTop = Math.max(
        8,
        Math.min(window.innerHeight - 44, rect.top + margin)
      );
      const desiredLeft = rect.right - barWidth - margin;
      const clampedLeft = Math.max(
        8,
        Math.min(window.innerWidth - barWidth - 8, desiredLeft)
      );
      wrap.style.top = `${Math.round(clampedTop)}px`;
      wrap.style.left = `${Math.round(clampedLeft)}px`;
    } else {
      wrap.style.top = "16px";
      wrap.style.left = `${Math.max(8, window.innerWidth - barWidth - 16)}px`;
    }
  }

  function refreshBar() {
    if (window.location.href !== lastUrl) {
      lastUrl = window.location.href;
      dismissedUrl = "";
      cachedProbe = null;
      menuOpen = false;
      const menu = document.getElementById(MENU_ID);
      if (menu) menu.classList.add("rustidm-hidden");
    }

    const wrap = ensureWrap();
    if (dismissedUrl === window.location.href) {
      wrap.classList.add("rustidm-hidden");
      return;
    }

    const videoRect = findLargestVisibleVideo();
    if (videoRect || isKnownMediaHost()) {
      wrap.classList.remove("rustidm-hidden");
      positionOverVideo(wrap, videoRect);
    } else {
      wrap.classList.add("rustidm-hidden");
    }
  }

  window.addEventListener("scroll", refreshBar, { passive: true });
  window.addEventListener("resize", refreshBar, { passive: true });
  refreshBar();
  setInterval(refreshBar, 500);
})();
