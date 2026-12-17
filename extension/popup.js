const BRIDGE_URL = "http://127.0.0.1:47621";

const statusBadge = document.getElementById("status-badge");
const qualitySelect = document.getElementById("quality");
const downloadPageBtn = document.getElementById("btn-download-page");
const autoInterceptCheckbox = document.getElementById("auto-intercept");
const feedbackEl = document.getElementById("feedback");

async function checkHealth() {
  try {
    const res = await fetch(`${BRIDGE_URL}/health`);
    const data = await res.json();
    if (res.ok && data.ok) {
      statusBadge.textContent = "متصل بـ RustIDM";
      statusBadge.className = "badge badge-online";
      downloadPageBtn.disabled = false;
      return true;
    }
  } catch {
    // offline
  }
  statusBadge.textContent = "RustIDM غير مشغّل";
  statusBadge.className = "badge badge-offline";
  downloadPageBtn.disabled = true;
  return false;
}

async function init() {
  const saved = await chrome.storage.local.get({
    autoIntercept: false,
    preferredQuality: "best_mp4",
  });
  autoInterceptCheckbox.checked = Boolean(saved.autoIntercept);
  qualitySelect.value = saved.preferredQuality;
  await checkHealth();
}

autoInterceptCheckbox.addEventListener("change", async () => {
  await chrome.storage.local.set({
    autoIntercept: autoInterceptCheckbox.checked,
  });
});

qualitySelect.addEventListener("change", async () => {
  await chrome.storage.local.set({
    preferredQuality: qualitySelect.value,
  });
});

downloadPageBtn.addEventListener("click", async () => {
  feedbackEl.textContent = "جاري الإرسال...";
  const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
  if (!tab || !tab.url) {
    feedbackEl.textContent = "لا يوجد رابط متاح في التبويب الحالي.";
    return;
  }

  try {
    const res = await fetch(`${BRIDGE_URL}/prepare`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        url: tab.url,
        kind: "reel",
        quality: qualitySelect.value,
        title: tab.title || null,
      }),
    });
    const data = await res.json();
    if (res.ok && data.ok) {
      feedbackEl.textContent = "تم فتح نافذة بدء التحميل في RustIDM.";
    } else {
      feedbackEl.textContent = data.error || "تعذر إرسال الرابط.";
    }
  } catch {
    feedbackEl.textContent = "تعذر الاتصال بتطبيق RustIDM.";
  }
});

init();
