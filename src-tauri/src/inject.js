// Chạy trước mọi script của messenger.com (chỉ main frame).
(function () {
  if (window.__messback__) return;
  window.__messback__ = true;

  const invoke = (cmd, args) => {
    try {
      return window.__TAURI_INTERNALS__.invoke(cmd, args).catch(() => {});
    } catch (_) {}
  };

  // Lần cuối chính trang Messenger tạo thông báo (để thông báo dự phòng không bị trùng).
  let lastPageNotification = 0;

  const ALLOWED = /(^|\.)(messenger\.com|facebook\.com|fbcdn\.net|fbsbx\.com)$/i;

  // --- Web Notification API -> thông báo macOS ---
  class MessbackNotification extends EventTarget {
    constructor(title, options = {}) {
      super();
      this.title = String(title ?? "");
      this.body = String(options.body ?? "");
      this.tag = options.tag ?? "";
      this.icon = options.icon ?? "";
      this.data = options.data ?? null;
      this.silent = !!options.silent;
      this.onclick = this.onshow = this.onclose = this.onerror = null;
      lastPageNotification = Date.now();
      invoke("notify", { title: this.title, body: this.body });
      setTimeout(() => {
        const ev = new Event("show");
        this.dispatchEvent(ev);
        if (typeof this.onshow === "function") this.onshow(ev);
      }, 0);
    }
    static get permission() { return "granted"; }
    static requestPermission(cb) {
      if (typeof cb === "function") cb("granted");
      return Promise.resolve("granted");
    }
    static get maxActions() { return 0; }
    close() {
      const ev = new Event("close");
      this.dispatchEvent(ev);
      if (typeof this.onclose === "function") this.onclose(ev);
    }
  }
  Object.defineProperty(window, "Notification", {
    value: MessbackNotification, writable: true, configurable: true,
  });
  if (window.ServiceWorkerRegistration) {
    ServiceWorkerRegistration.prototype.showNotification = function (title, options = {}) {
      lastPageNotification = Date.now();
      invoke("notify", { title: String(title ?? ""), body: String(options.body ?? "") });
      return Promise.resolve();
    };
  }
  // Báo cho trang biết quyền thông báo đã được cấp.
  if (navigator.permissions && navigator.permissions.query) {
    const q = navigator.permissions.query.bind(navigator.permissions);
    navigator.permissions.query = (d) =>
      d && d.name === "notifications"
        ? Promise.resolve({ state: "granted", onchange: null, addEventListener() {}, removeEventListener() {} })
        : q(d);
  }

  // --- Số tin chưa đọc từ tiêu đề "(3) Messenger" -> badge Dock ---
  // Khi có tin mới, Messenger đổi luân phiên tiêu đề giữa "(1) Messenger" và câu kiểu
  // "Giang đã nhắn tin cho bạn". Chỉ đếm từ tiêu đề dạng "(n) …" hoặc "Messenger";
  // tiêu đề luân phiên được giữ lại làm nội dung thông báo dự phòng, không làm số về 0.
  let last = -1;
  let altTitle = "", altAt = 0;
  let fallbackTimer = 0;
  const COUNT_RE = /^\((\d+)\)\s/;
  const PLAIN_RE = /^\s*messenger\s*$/i;
  const away = () => document.hidden || !document.hasFocus();

  // Thông báo dự phòng: trong WKWebView không có Web Push nên Messenger thường không tự
  // gửi thông báo. Khi số tin chưa đọc tăng trong lúc người dùng không xem app, tự báo —
  // trừ khi chính trang vừa tạo thông báo (tránh trùng).
  const scheduleFallback = (n) => {
    clearTimeout(fallbackTimer);
    const at = Date.now();
    fallbackTimer = setTimeout(() => {
      if (lastPageNotification >= at - 1000) return;   // trang đã tự thông báo
      if (!away() || last < n) return;                 // đã quay lại app / số đã giảm
      const recent = Date.now() - altAt < 10000 ? altTitle : "";
      invoke("notify", { title: recent || "Messenger", body: recent ? "" : `(${n})` });
    }, 3000);
  };

  const updateBadge = () => {
    const title = (document.title || "").trim();
    const m = COUNT_RE.exec(title);
    let n;
    if (m) n = parseInt(m[1], 10);
    else if (PLAIN_RE.test(title) || !title) n = 0;
    else {
      // tiêu đề luân phiên ("… đã nhắn tin cho bạn"): ghi nhớ, giữ nguyên số đếm
      if (title !== altTitle) { altTitle = title; }
      altAt = Date.now();
      return;
    }
    if (n !== last) {
      if (last >= 0 && n > last && away()) scheduleFallback(n);
      last = n;
      invoke("set_unread", { count: n });
    }
  };
  setInterval(updateBadge, 1500);
  document.addEventListener("DOMContentLoaded", () => {
    updateBadge();
    const t = document.querySelector("head");
    if (t) new MutationObserver(updateBadge).observe(t, { subtree: true, childList: true, characterData: true });
  });

  // --- Link ngoài (target=_blank / window.open) -> trình duyệt mặc định ---
  const isExternal = (url) => {
    try {
      const u = new URL(url, location.href);
      return /^https?:$/.test(u.protocol) && !ALLOWED.test(u.hostname);
    } catch (_) { return false; }
  };
  const openExternal = (url) => invoke("open_external", { url: new URL(url, location.href).href });
  document.addEventListener("click", (e) => {
    const a = e.target && e.target.closest && e.target.closest("a[href]");
    if (!a || a.hasAttribute("download")) return;
    const href = a.href;
    if (!/^https?:/i.test(href)) return;
    if (a.target === "_blank" || isExternal(href)) {
      e.preventDefault();
      e.stopImmediatePropagation();
      openExternal(href);
    }
  }, true);
  const origOpen = window.open;
  window.open = function (url, target, features) {
    let href = "";
    try { href = url ? new URL(url, location.href).href : ""; } catch (_) {}
    // Cửa sổ cuộc gọi của Messenger (https://*.messenger.com) -> mở trong app
    // (Rust kiểm tra lại). Mọi http(s) khác -> trình duyệt mặc định.
    let inApp = false;
    try {
      const u = new URL(href);
      inApp = u.protocol === "https:" && !u.port && /(^|\.)messenger\.com$/i.test(u.hostname);
    } catch (_) {}
    if (/^https?:/i.test(href) && !inApp) {
      openExternal(href);
      return null;
    }
    return origOpen.call(window, url, target, features);
  };
})();
