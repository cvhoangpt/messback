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

  // --- Số tin chưa đọc từ tiêu đề "(3) Messenger" -> badge Dock + thông báo dự phòng ---
  // Messenger đặt tiêu đề:
  //  - "(n) Messenger" / "(n) <tên đoạn chat>": có n đoạn chat chưa đọc;
  //  - "Messenger" / "<tên đoạn chat>": không có tin chưa đọc;
  //  - khi có tin mới: LUÂN PHIÊN giữa "(n) …" và câu kiểu "Giang đã nhắn tin cho bạn".
  // Một tiêu đề không có số chỉ là "tiêu đề luân phiên" nếu tiêu đề "(n) …" quay lại trong
  // ALT_WINDOW ms; nếu không quay lại (vd. tên đoạn chat vừa mở) thì số đếm về 0.
  //
  // Trong WKWebView không có Web Push nên Messenger hầu như không tự gửi thông báo. Thông báo
  // dự phòng khi người dùng không xem app (cửa sổ ẩn / app khác ở phía trước):
  //  - mỗi ĐỢT luân phiên tiêu đề (Messenger chỉ luân phiên khi có tin mới) báo một lần,
  //    dùng chính câu của Messenger; và
  //  - số đếm tăng mà không có câu luân phiên -> báo "Messenger (n)".
  // Bỏ qua nếu chính trang vừa tạo Notification, và không báo hai lần trong NOTIFY_GAP ms.
  const COUNT_RE = /^\((\d+)\)\s/;
  const PLAIN_RE = /^\s*messenger\s*$/i;
  const ALT_WINDOW = 4000;     // tiêu đề luân phiên đổi lại trong khoảng này
  const EPISODE_END = 8000;    // không còn luân phiên trong khoảng này -> hết đợt
  const NOTIFY_GAP = 8000;
  // Lúc trang mới tải: tin chưa đọc có sẵn do app báo tổng hợp một lần ("Bạn có n đoạn
  // chat chưa đọc"), nên trong khoảng này không báo theo số tăng / tiêu đề luân phiên.
  const SETTLE = 25000;
  const loadedAt = Date.now();
  const settling = () => Date.now() - loadedAt < SETTLE;
  // Không đang xem app: theo cửa sổ thật từ phía app (window.__messbackAway) HOẶC theo WebKit.
  const away = () => window.__messbackAway === true || document.hidden || !document.hasFocus();

  let last = -1;               // số đếm đã báo cho app
  let lastTitle = null;
  let lastCountAt = 0;         // lần cuối thấy tiêu đề "(n) …"
  let otherTitle = "", otherAt = 0;   // tiêu đề không có số gần nhất
  let zeroTimer = 0, episodeTimer = 0, countTimer = 0;
  let episode = false;         // đang trong một đợt luân phiên
  let lastNotify = 0;

  const notifyOnce = (title, body) => {
    const now = Date.now();
    if (settling()) return;
    if (now - lastPageNotification < NOTIFY_GAP) return;  // trang đã tự thông báo
    if (now - lastNotify < NOTIFY_GAP) return;
    lastNotify = now;
    invoke("notify", { title, body });
  };

  const setCount = (n) => {
    if (n === last) return;
    const rose = last >= 0 && n > last;
    last = n;
    invoke("set_unread", { count: n });
    if (rose && away()) {
      // chờ xem có câu luân phiên không (đợt luân phiên sẽ tự báo kèm tên người gửi)
      clearTimeout(countTimer);
      countTimer = setTimeout(() => {
        if (!episode && away() && last >= n) notifyOnce("Messenger", `(${n})`);
      }, ALT_WINDOW);
    }
  };

  const alternation = (text) => {
    clearTimeout(episodeTimer);
    episodeTimer = setTimeout(() => { episode = false; }, EPISODE_END);
    if (episode) return;
    episode = true;
    clearTimeout(countTimer);
    if (away()) notifyOnce(text, "");
  };

  const updateBadge = () => {
    const title = (document.title || "").trim();
    if (title === lastTitle) return;      // chỉ xử lý khi tiêu đề thực sự đổi
    lastTitle = title;
    const now = Date.now();
    const m = COUNT_RE.exec(title);
    if (m) {
      clearTimeout(zeroTimer);
      lastCountAt = now;
      setCount(parseInt(m[1], 10));
      if (otherTitle && now - otherAt < ALT_WINDOW && !PLAIN_RE.test(otherTitle)) alternation(otherTitle);
      return;
    }
    if (!title || PLAIN_RE.test(title)) {
      clearTimeout(zeroTimer);
      setCount(0);
      return;
    }
    // Tiêu đề không có số: có thể là câu luân phiên, hoặc tên đoạn chat (= hết tin chưa đọc).
    otherTitle = title;
    otherAt = now;
    if (last > 0 && now - lastCountAt < ALT_WINDOW) alternation(title);
    clearTimeout(zeroTimer);
    zeroTimer = setTimeout(() => {
      if (Date.now() - lastCountAt >= ALT_WINDOW) setCount(0);
    }, ALT_WINDOW + 200);
  };
  // --- Kết nối lại nhanh sau khi máy ngủ / để lâu không dùng ---
  // Khi Mac ngủ, kết nối realtime (WebSocket) của Messenger chết nhưng trang không biết cho đến
  // khi hết hạn keepalive, rồi Messenger thử lại thưa dần -> rất lâu mới nhận tin trở lại.
  // Khi máy thức (app báo qua __messbackNudge, hoặc trang tự thấy nhịp 30 s bị hụt lâu):
  //  - đóng các WebSocket messenger/facebook đang mở (đã chết sau giấc ngủ) để Messenger nối lại ngay;
  //  - phát sự kiện "online" cho trang.
  // KHÔNG phát "focus" giả: Messenger có thể tưởng người dùng đang xem và đánh dấu đã đọc.
  const SLEEP_GAP = 75000;     // nhịp 30 s bị hụt quá mức này -> coi như vừa thức dậy
  const NUDGE_MIN = 5000;      // không đánh thức dồn dập
  const sockets = new Set();
  const connLog = (msg) => {
    if (window.__MESSBACK_CONNLOG__) invoke("notify", { title: "CONN", body: msg });
  };
  try {
    const NativeWS = window.WebSocket;
    const RT = /(^|\.)(messenger\.com|facebook\.com)$/i;
    class MessbackWebSocket extends NativeWS {
      constructor(url, protocols) {
        super(url, protocols);
        let host = "";
        try { host = new URL(String(url)).hostname; } catch (_) {}
        if (RT.test(host)) {
          const t0 = Date.now();
          sockets.add(this);
          this.addEventListener("open", () => connLog("ws-open " + host + " +" + (Date.now() - t0) + "ms"));
          this.addEventListener("close", (e) => { sockets.delete(this); connLog("ws-close " + host + " code=" + e.code); });
        }
      }
    }
    window.WebSocket = MessbackWebSocket;
  } catch (_) {}
  let lastNudge = 0;
  const nudge = (reason) => {
    const now = Date.now();
    if (now - lastNudge < NUDGE_MIN) return false;
    lastNudge = now;
    let closed = 0;
    if (!window.__MESSBACK_NO_NUDGE__) {
      if (reason !== "focus") {
        for (const ws of sockets) {
          if (ws.readyState === 1 || ws.readyState === 0) {
            try { ws.close(4000, "messback: reconnect after sleep"); closed++; } catch (_) {}
          }
        }
      }
      try { window.dispatchEvent(new Event("online")); } catch (_) {}
    }
    connLog("nudge " + reason + " closed=" + closed + (window.__MESSBACK_NO_NUDGE__ ? " (disabled)" : ""));
    return true;
  };
  window.__messbackNudge = nudge;

  // --- Tự tải lại khi trang chiếm quá nhiều bộ nhớ (app quyết định khi nào, xem memwatch.rs) ---
  // Trang Messenger phình dần khi chạy nhiều giờ liền -> khựng. App chỉ gọi hàm này khi bộ nhớ
  // cao, người dùng không dùng app một lúc và không có cuộc gọi; trang kiểm tra thêm ô soạn tin.
  // Trước khi tải lại lưu số chưa đọc; sau khi tải lại, hết khoảng SETTLE mà số tăng -> báo.
  window.__messbackMaybeReload = () => {
    if (location.hostname !== "www.messenger.com") { connLog("reload skip host"); return "skip-host"; }
    for (const b of document.querySelectorAll('[contenteditable="true"], textarea')) {
      const t = String(b.value ?? b.textContent ?? "").replace(/[\u200b\u00a0]/g, "").trim();
      if (t) { connLog("reload skip composer"); return "skip-composer"; }
    }
    if (!away()) { connLog("reload skip active"); return "skip-active"; }
    try { sessionStorage.setItem("mbAutoReload", JSON.stringify({ at: Date.now(), count: Math.max(last, 0) })); } catch (_) {}
    connLog("reload now (unread " + Math.max(last, 0) + ")");
    location.reload();
    return "reload";
  };
  try {
    const r = JSON.parse(sessionStorage.getItem("mbAutoReload") || "null");
    sessionStorage.removeItem("mbAutoReload");
    if (r && typeof r.count === "number" && Date.now() - r.at < 120000) {
      const before = r.count;
      connLog("after auto-reload, unread before " + before);
      setTimeout(() => {
        // Tin đến quanh lúc tải lại: trong SETTLE trang im lặng, nên báo gộp một lần ở đây.
        if (last > before && away()) { lastNotify = 0; lastPageNotification = 0; notifyOnce("Messenger", `(${last})`); }
        connLog("after auto-reload check: before " + before + " now " + last);
      }, SETTLE + 500);
    }
  } catch (_) {}

  // Nhịp 30 s: tiêu đề dự phòng (MutationObserver lo phần chính; trước: mỗi 1,5 s) + phát hiện ngủ.
  let lastBeat = Date.now();
  setInterval(() => {
    const now = Date.now();
    if (now - lastBeat > SLEEP_GAP) nudge("gap");
    lastBeat = now;
    updateBadge();
  }, 30000);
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
