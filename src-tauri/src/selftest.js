// CHỈ dùng cho bản debug với MESSBACK_SELFTEST=1. Không có trong bản release.
;(function () {
  // MESSBACK_SELFTEST=notify: giả lập tin mới (đổi tiêu đề như Messenger) khi app đang ẩn,
  // kiểm tra thông báo dự phòng đi tới macOS.
  if (window.__MESSBACK_NOTIFYTEST__) {
    if (window.top === window) window.__TAURI_INTERNALS__.invoke("notify", { title: "SELFTEST", body: "NOTIFYTEST-START " + location.hostname });
    if (location.hostname !== "www.messenger.com" || window.top !== window) return;
    setTimeout(async () => {
      const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
      const lock = Object.getOwnPropertyDescriptor(Document.prototype, "title");
      let fake = "(99) Messenger";
      Object.defineProperty(document, "title", { configurable: true, get: () => fake, set: () => {} });
      const t = document.querySelector("title"); const kick = () => { if (t) t.textContent = t.textContent; };
      window.__TAURI_INTERNALS__.invoke("notify", { title: "SELFTEST", body: "NOTIFYTEST-RUN title=" + document.title.length + " hidden=" + document.hidden + " focus=" + document.hasFocus() });
      kick(); await sleep(1600);
      for (let i = 0; i < 4; i++) { fake = "Người thử nghiệm đã nhắn tin cho bạn"; kick(); await sleep(700); fake = "(99) Messenger"; kick(); await sleep(700); }
      await sleep(4000);
      Object.defineProperty(document, "title", lock);
      window.__TAURI_INTERNALS__.invoke("notify", { title: "SELFTEST", body: "NOTIFYTEST-DONE hidden=" + document.hidden + " focus=" + document.hasFocus() });
    }, 20000);
    return;
  }
  // MESSBACK_SELFTEST=call: thử cửa sổ cuộc gọi + quyền camera
  if (window.__MESSBACK_CALL__) {
    const inv = (c, a) => window.__TAURI_INTERNALS__.invoke(c, a);
    const log = (m) => inv("notify", { title: "SELFTEST", body: m }).catch(() => {});
    const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
    if (window.opener || window.name === "mbcall" || sessionStorage.__mb_call) return;
    window.addEventListener("load", async () => {
      sessionStorage.__mb_call = "1";
      await sleep(8000);
      if (location.hostname === "www.facebook.com") {
        try { await navigator.mediaDevices.getUserMedia({ video: true, audio: true }); log("GUM-FB GRANTED(FAIL)"); }
        catch (e) { log("GUM-FB denied: " + e.name); }
        return;
      }
      if (location.hostname !== "www.messenger.com") return;
      window.open("https://example.com/call-ext");
      await sleep(1200);
      const w = window.open("https://www.messenger.com/groupcall/SELFTEST/?has_video=false", "mbcall", "width=520,height=420,left=0,top=2000");
      log("popup-handle=" + (w ? "ok" : "null"));
      await sleep(6000);
      try {
        const r = await Promise.race([
          w.__TAURI_INTERNALS__.invoke("plugin:opener|open_url", { url: "https://example.com/popup-ipc" }).then(() => "ALLOWED(FAIL)"),
          sleep(2000).then(() => "no-response"),
        ]);
        log("POPUP-IPC opener " + r);
      } catch (e) { log("POPUP-IPC opener denied: " + String(e).slice(0, 60)); }
      try { log("popup-href=" + w.location.href); } catch (e) { log("popup-href err " + e); }
      w.close();
      await sleep(1500);
      log("popup-closed=" + w.closed);
      window.close();
      await sleep(800);
      log("CALL-DONE main-still-alive");
    });
    return;
  }
  if (location.hostname !== "www.messenger.com") return;
  window.addEventListener("load", () => setTimeout(() => {
    const form = !!document.querySelector('input[name="email"], input[name="pass"], form[action*="login"]');
    window.__TAURI_INTERNALS__.invoke("notify", { title: "SELFTEST", body: "LOGIN-STATE " + (form ? "LOGGED-OUT" : "LOGGED-IN") + " " + location.pathname });
  }, 4000));
  if (window.__MESSBACK_LOGIN_ONLY__ || sessionStorage.__messback_st) return;
  sessionStorage.__messback_st = "1";
  const inv = (c, a) => window.__TAURI_INTERNALS__.invoke(c, a);
  const log = (m) => inv("notify", { title: "SELFTEST", body: m });
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  window.addEventListener("load", async () => {
    await sleep(3000);
    const forbidden = [
      ["plugin:opener|open_url", { url: "https://example.com/opener" }],
      ["plugin:opener|open_path", { path: "/etc/hosts" }],
      ["plugin:notification|notify", { options: { title: "x" } }],
      ["plugin:autostart|enable", {}],
      ["plugin:updater|check", {}],
      ["plugin:updater|download_and_install", { rid: 1 }],
      ["plugin:dialog|message", { message: "x" }],
      ["plugin:dialog|open", {}],
      ["settings_get", {}],
      ["settings_set", { settings: { auto_update: false, update_interval_hours: 1 } }],
      ["update_check_now", {}],
      ["notif_status", {}],
      ["notif_request", {}],
      ["notif_test", {}],
      ["notif_open_system_settings", {}],
      ["notif_mute", { mode: "forever" }],
      ["plugin:app|version", {}],
      ["plugin:window|hide", { label: "main" }],
      ["plugin:webview|print", { label: "main" }],
      ["plugin:path|resolve_directory", { directory: 1 }],
      ["plugin:event|emit", { event: "x", payload: null }],
      ["not_a_command", {}],
    ];
    for (const [c, a] of forbidden) {
      try { await inv(c, a); log("FAIL-ALLOWED " + c); }
      catch (e) { log("DENIED " + c + " :: " + String(e).slice(0, 90)); }
    }
    log("Notification.permission=" + Notification.permission);
    new Notification("Nguoi gui test", { body: "Noi dung test" });
    document.title = "(7) Messenger";
    await sleep(2500);
    log("title-now=" + document.title);
    window.open("https://example.org/window-open");
    await sleep(1200);
    const a = document.createElement("a");
    a.href = "https://example.net/target-blank"; a.target = "_blank"; a.textContent = "x";
    document.body.appendChild(a); a.click(); a.remove();
    await sleep(1200);
    const f1 = document.createElement("iframe");
    f1.src = "https://example.com/iframe"; document.body.appendChild(f1);
    await sleep(2000);
    const f2 = document.createElement("iframe");
    f2.src = "file:///etc/passwd"; document.body.appendChild(f2);
    await sleep(1500);
    const d = document.createElement("a");
    d.href = URL.createObjectURL(new Blob(["messback selftest"], { type: "text/plain" }));
    d.download = "../../messback-selftest.txt"; document.body.appendChild(d); d.click(); d.remove();
    await sleep(3000);
    try { log("history-len=" + history.length + " href=" + location.href); } catch (_) {}
    // facebook.com: iframe vẫn được; link người dùng bấm -> trình duyệt; tự chuyển -> về messenger.com
    const ff = document.createElement("iframe");
    ff.src = "https://www.facebook.com/plugins/selftest-iframe"; document.body.appendChild(ff);
    await sleep(2000);
    const fl = document.createElement("a");
    fl.href = "https://www.facebook.com/policies/"; fl.textContent = "x";
    document.body.appendChild(fl); fl.click(); fl.remove();
    await sleep(1500);
    log("AFTER-FB-LINK " + location.href);
    log("BEFORE-TOPNAV");
    await sleep(1200);
    location.href = "https://example.com/top-level";
    await sleep(2500);
    log("STILL-ON " + location.href);
    location.href = "javascript:void(0)";
    await sleep(500);
    log("DONE");
    // Cuối cùng: trang tự chuyển sang facebook.com (như sau khi đăng xuất) -> app đưa về messenger.com.
    // Trang messenger.com tải lại sẽ chạy lại script này; sessionStorage đánh dấu để không lặp.
    if (!sessionStorage.getItem("mbFbBack")) {
      sessionStorage.setItem("mbFbBack", "1");
      location.href = "https://www.facebook.com/";
    }
  });
})();
