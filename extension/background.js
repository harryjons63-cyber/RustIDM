const BRIDGE_URL = "http://127.0.0.1:47621";
const NATIVE_HOST_NAME = "com.rustidm.host";

chrome.runtime.onInstalled.addListener(() => {
  chrome.contextMenus.create({
    id: "rustidm-download-file",
    title: "تحميل عبر RustIDM (متعدد الأجزاء)",
    contexts: ["link"],
  });

  chrome.contextMenus.create({
    id: "rustidm-download-reel",
    title: "تحميل الريلز / الفيديو عبر RustIDM",
    contexts: ["page", "link", "video"],
  });
});

function sendViaNativeHost(payload) {
  return new Promise((resolve) => {
    try {
      chrome.runtime.sendNativeMessage(NATIVE_HOST_NAME, payload, (response) => {
        if (chrome.runtime.lastError) {
          resolve({
            ok: false,
            error: chrome.runtime.lastError.message || "native_host_unavailable",
          });
          return;
        }
        resolve(response || { ok: false, error: "empty_native_response" });
      });
    } catch (err) {
      resolve({ ok: false, error: String(err) });
    }
  });
}

async function postBridge(endpoint, payload) {
  try {
    const res = await fetch(`${BRIDGE_URL}${endpoint}`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    });
    return await res.json();
  } catch {
    if (endpoint === "/probe") {
      return { ok: false, error: "unreachable" };
    }
    return await sendViaNativeHost({ endpoint, ...payload });
  }
}

chrome.runtime.onMessage.addListener((message, _sender, sendResponse) => {
  if (!message || !message.url) return false;

  if (message.type === "PROBE_MEDIA") {
    (async () => {
      const result = await postBridge("/probe", { url: message.url });
      sendResponse(result);
    })();
    return true;
  }

  if (message.type === "PREPARE_MEDIA") {
    (async () => {
      const result = await postBridge("/prepare", {
        url: message.url,
        kind: "reel",
        quality: message.quality || "best_mp4",
        title: message.title || null,
        thumbnail: message.thumbnail || null,
        format_label: message.format_label || null,
      });
      sendResponse(result);
    })();
    return true;
  }

  if (message.type === "ENQUEUE_MEDIA") {
    (async () => {
      const saved = await chrome.storage.local.get({
        preferredQuality: "best_mp4",
      });
      const result = await postBridge("/enqueue", {
        url: message.url,
        kind: "reel",
        quality: saved.preferredQuality,
      });
      sendResponse(result);
    })();
    return true;
  }

  return false;
});

chrome.contextMenus.onClicked.addListener(async (info, tab) => {
  if (info.menuItemId === "rustidm-download-file" && info.linkUrl) {
    await postBridge("/prepare", { url: info.linkUrl, kind: "file" });
    return;
  }

  if (info.menuItemId === "rustidm-download-reel") {
    const targetUrl = info.linkUrl || info.srcUrl || info.pageUrl || tab?.url;
    if (targetUrl) {
      await postBridge("/prepare", { url: targetUrl, kind: "reel" });
    }
  }
});

const ALLOWED_INTERCEPT_EXTS = new Set([
  "zip", "rar", "7z", "tar", "gz", "exe", "msi", "iso",
  "mp4", "mkv", "webm", "avi", "mov", "mp3", "wav", "flac", "m4a",
  "pdf", "docx", "xlsx", "pptx", "apk", "dmg",
]);

function extractExtension(text) {
  if (!text) return "";
  const clean = text.split("#")[0].split("?")[0].trim();
  const base = clean.split(/[\\/]/).pop() || "";
  const dot = base.lastIndexOf(".");
  if (dot <= 0 || dot === base.length - 1) return "";
  return base.slice(dot + 1).toLowerCase();
}

function isInterceptableDownload(item, url) {
  if (typeof item.fileSize === "number" && item.fileSize >= 5 * 1024 * 1024) {
    return true;
  }
  const fileExt = extractExtension(item.filename);
  if (fileExt && ALLOWED_INTERCEPT_EXTS.has(fileExt)) {
    return true;
  }
  const urlExt = extractExtension(url);
  return Boolean(urlExt && ALLOWED_INTERCEPT_EXTS.has(urlExt));
}

chrome.downloads.onCreated.addListener(async (item) => {
  if (item.byExtensionId || item.state !== "in_progress") {
    return;
  }

  const url = item.finalUrl || item.url || "";
  if (!(url.startsWith("http://") || url.startsWith("https://"))) {
    return;
  }

  const stored = await chrome.storage.local.get({ autoIntercept: false });
  if (stored.autoIntercept !== true) {
    return;
  }

  if (!isInterceptableDownload(item, url)) {
    return;
  }

  const result = await postBridge("/prepare", {
    url,
    kind: "file",
    title: item.filename || null,
  });
  if (result && result.ok) {
    try {
      await chrome.downloads.cancel(item.id);
      await chrome.downloads.erase({ id: item.id });
    } catch {
      // ignore if already finished
    }
  }
});
