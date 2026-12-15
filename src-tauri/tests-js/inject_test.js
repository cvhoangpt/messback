// Test logic đếm tin / thông báo dự phòng của src/inject.js (chạy: node tests-js/inject_test.js src/inject.js)
const fs = require("fs"), vm = require("vm");
const src = fs.readFileSync(process.argv[2], "utf8");
const calls = [];
const state = { title: "Messenger", hidden: false, focus: true };
class ET { addEventListener() {} dispatchEvent() {} }
let tick;
const document = {
  get title() { return state.title }, get hidden() { return state.hidden }, hasFocus: () => state.focus,
  addEventListener: () => {}, querySelector: () => null,
  querySelectorAll: () => state.boxes || [],
};
const storage = () => { const m = new Map(); return { getItem: (k) => (m.has(k) ? m.get(k) : null), setItem: (k, v) => m.set(k, String(v)), removeItem: (k) => m.delete(k) }; };
let reloads = 0;
// Đồng hồ giả lập: inject.js và bài test dùng chung Date/setTimeout ảo, nên các khoảng chờ
// (ALT_WINDOW, EPISODE_END, SETTLE…) chạy tức thì nhưng vẫn đúng thứ tự và đúng mốc thời gian.
let now = 1_700_000_000_000, seq = 0, timers = [];
const fakeSetTimeout = (fn, ms = 0) => { const id = ++seq; timers.push({ id, at: now + Math.max(0, Number(ms) || 0), fn }); return id; };
const fakeClearTimeout = (id) => { timers = timers.filter((t) => t.id !== id); };
class FakeDate extends Date {
  constructor(...a) { super(...(a.length ? a : [now])); }
  static now() { return now; }
}
// WebSocket giả: ghi lại các kết nối và lần đóng.
class FakeWS {
  constructor(url) { this.url = url; this.readyState = 1; this.l = {}; this.closedWith = null; }
  addEventListener(t, f) { (this.l[t] = this.l[t] || []).push(f); }
  close(code) { this.closedWith = code; this.readyState = 3; (this.l.close || []).forEach((f) => f({ code })); }
}
const events = [];
const makeCtx = (sessionStorage) => {
const ctx = { document, EventTarget: ET, Event: class { constructor(t) { this.type = t; } }, Date: FakeDate,
  WebSocket: FakeWS, dispatchEvent: (e) => { events.push(e.type); return true; }, setTimeout: fakeSetTimeout, clearTimeout: fakeClearTimeout, setInterval: (f) => { tick = f; return 0; },
  navigator: {}, location: { href: "https://www.messenger.com/", hostname: "www.messenger.com", reload: () => { reloads++; } },
  URL, MutationObserver: class { observe() {} }, sessionStorage };
ctx.window = ctx;
ctx.window.__TAURI_INTERNALS__ = { invoke: (c, a) => { calls.push([c, a]); return Promise.resolve(); } };
vm.createContext(ctx); vm.runInContext(src, ctx);
return ctx;
};
const ss1 = storage();
const ctx = makeCtx(ss1);

const flush = async () => { for (let i = 0; i < 10; i++) await Promise.resolve(); };
// Tiến đồng hồ ảo ms mili giây, chạy lần lượt các hẹn giờ đến hạn (kèm promise sau mỗi cái).
const sleep = async (ms) => {
  const end = now + ms;
  for (;;) {
    await flush();
    timers.sort((a, b) => a.at - b.at || a.id - b.id);
    const t = timers[0];
    if (!t || t.at > end) break;
    timers.shift(); now = t.at; t.fn();
  }
  now = end; await flush();
};
const step = async (title, ms = 50) => { state.title = title; tick(); await sleep(ms); };
const alternate = async (alt, count, times = 3) => { for (let i = 0; i < times; i++) { await step(alt, 700); await step(count, 700); } };
const notifs = () => calls.filter((c) => c[0] === "notify").map((c) => c[1]);
const unread = () => calls.filter((c) => c[0] === "set_unread").map((c) => c[1].count);
const away = () => { state.hidden = true; state.focus = false; };
const back = () => { state.hidden = false; state.focus = true; };
let ok = true;
const check = (name, cond, extra = "") => { console.log((cond ? "PASS " : "FAIL ") + name + (cond ? "" : "  " + extra)); ok = ok && cond; };
const reset = async () => { back(); await step("Messenger"); await sleep(9000); calls.length = 0; };

(async () => {
  // 0) mở app khi đã có tin chưa đọc: trang KHÔNG tự báo (app báo tổng hợp một lần),
  //    số Dock vẫn cập nhật ngay
  away();
  await step("Messenger", 100);
  await step("(3) Messenger", 100); await alternate("Giang đã nhắn tin cho bạn", "(3) Messenger", 2); await sleep(4500);
  check("0 startup: badge set, page stays quiet (app sends summary)", notifs().length === 0 && unread().join() === "0,3", JSON.stringify(notifs()) + " " + unread().join());
  back(); await step("Messenger");
  await sleep(Math.max(0, 25500 - 4500 - 2900));   // hết khoảng khởi động 25 s
  calls.length = 0;
  await step("Messenger");

  // 1) đang xem app: không thông báo
  calls.length = 0;
  await step("(1) Messenger", 100); await alternate("Giang đã nhắn tin cho bạn", "(1) Messenger", 2); await sleep(4500);
  check("1 no notification while user is looking", notifs().length === 0, JSON.stringify(notifs()));
  await reset();

  // 2) app ẩn: số Dock không nhấp nháy về 0, đúng một thông báo với câu của Messenger
  away();
  await step("(1) Messenger", 100); await alternate("Giang đã nhắn tin cho bạn", "(1) Messenger", 4); await sleep(500);
  check("2a badge does not flicker to 0", unread().join() === "1", unread().join());
  check("2b one notification with sender text", notifs().length === 1 && notifs()[0].title === "Giang đã nhắn tin cho bạn", JSON.stringify(notifs()));
  await reset();

  // 3) trang tự tạo Notification -> không gửi trùng
  away();
  await step("(1) Messenger", 100);
  new ctx.window.Notification("Tú", { body: "hi" });
  await alternate("Tú đã nhắn tin cho bạn", "(1) Messenger", 2); await sleep(4500);
  check("3 no duplicate when the page notified itself", notifs().length === 1 && notifs()[0].title === "Tú", JSON.stringify(notifs()));
  await reset();

  // 4) LỖI 2: mở đoạn chat -> tiêu đề thành tên đoạn chat (không luân phiên) -> số về 0
  await step("(2) Messenger", 100);
  await step("Giang", 4600);
  check("4 chat-name title clears the Dock badge", unread()[unread().length - 1] === 0, unread().join());
  await reset();

  // 5) LỖI 1: tin mới trong đoạn chat đã có tin chưa đọc (số không đổi) -> vẫn thông báo mỗi đợt
  away();
  await step("(1) Messenger", 100); await alternate("Giang đã nhắn tin cho bạn", "(1) Messenger", 2);
  await sleep(9000);                                     // hết đợt 1
  await alternate("Giang đã nhắn tin cho bạn", "(1) Messenger", 2); await sleep(300);
  check("5 new episode with unchanged count notifies again", notifs().length === 2, JSON.stringify(notifs()));
  await reset();

  // 6) số tăng mà không có câu luân phiên -> "Messenger (n)"
  away();
  await step("(3) Messenger", 4500);
  check("6 count rise without alt text uses count", notifs().length === 1 && notifs()[0].title === "Messenger" && notifs()[0].body === "(3)", JSON.stringify(notifs()));
  await reset();

  // 7) số giảm (đã đọc ở thiết bị khác) -> không thông báo, badge cập nhật
  away();
  await step("(2) Messenger", 4500); calls.length = 0;
  await step("(1) Messenger", 4500);
  check("7 decrease: no notification, badge updated", notifs().length === 0 && unread().join() === "1", JSON.stringify(notifs()) + " " + unread().join());

  await reset();

  // 8) WebKit báo nhầm "đang xem" nhưng cửa sổ thật đang ẩn (window.__messbackAway) -> vẫn báo
  back(); ctx.window.__messbackAway = true;
  await step("(1) Messenger", 100); await alternate("Linh đã nhắn tin cho bạn", "(1) Messenger", 2); await sleep(300);
  check("8 native away flag overrides WebKit focus", notifs().length === 1 && notifs()[0].title === "Linh đã nhắn tin cho bạn", JSON.stringify(notifs()));
  ctx.window.__messbackAway = false;

  // 9) máy thức dậy (app gọi __messbackNudge): đóng WebSocket realtime đang mở, phát "online";
  //    không đụng kết nối của host khác; không phát "focus"; không nudge dồn dập
  const rt = new ctx.window.WebSocket("wss://edge-chat.messenger.com/chat?x=1");
  const other = new ctx.window.WebSocket("wss://example.com/socket");
  events.length = 0;
  const first = ctx.window.__messbackNudge("wake");
  const again = ctx.window.__messbackNudge("wake");
  check("9 wake closes stale realtime socket and fires online",
    first === true && again === false && rt.closedWith === 4000 && other.closedWith === null
      && events.includes("online") && !events.includes("focus"),
    JSON.stringify({ first, again, rt: rt.closedWith, other: other.closedWith, events }));

  // 10) không có lời gọi từ app nhưng nhịp 30 s bị hụt lâu (máy vừa ngủ) -> trang tự nudge
  const rt2 = new ctx.window.WebSocket("wss://edge-chat.facebook.com/chat");
  events.length = 0;
  tick(); await sleep(30000); tick();          // nhịp bình thường: không nudge
  const quiet = rt2.closedWith === null && events.length === 0;
  await sleep(5 * 60 * 1000); tick();          // hụt 5 phút
  check("10 missed heartbeat after sleep triggers a nudge", quiet && rt2.closedWith === 4000 && events.includes("online"),
    JSON.stringify({ quiet, rt2: rt2.closedWith, events }));

  // 11) tự tải lại khi bộ nhớ cao: không tải khi ô soạn tin có chữ hoặc người dùng đang xem;
  //     khi tải thì lưu số chưa đọc vào sessionStorage
  await reset(); away();
  await step("(2) Messenger", 4500);
  state.boxes = [{ textContent: "đang gõ dở" }];
  const r1 = ctx.window.__messbackMaybeReload();
  state.boxes = [{ textContent: "\u200b " }];
  back();
  const r2 = ctx.window.__messbackMaybeReload();
  away();
  const r3 = ctx.window.__messbackMaybeReload();
  const saved = JSON.parse(ss1.getItem("mbAutoReload") || "null");
  check("11 reload only with empty composer while away, unread saved",
    r1 === "skip-composer" && r2 === "skip-active" && r3 === "reload" && reloads === 1 && saved && saved.count === 2,
    JSON.stringify({ r1, r2, r3, reloads, saved }));

  // 12) sau khi tải lại: trang mới thấy số tăng (tin đến quanh lúc tải lại) -> báo một lần sau SETTLE;
  //     số không tăng -> không báo
  state.boxes = [];
  calls.length = 0;
  const ctx2 = makeCtx(ss1);                    // "trang mới" đọc sessionStorage đã lưu
  away();
  await step("Messenger", 100); await step("(3) Messenger", 100);
  await sleep(26000);
  const n12 = notifs();
  const cleared = ss1.getItem("mbAutoReload") === null;
  check("12 after auto-reload, messages that arrived meanwhile are notified",
    n12.length === 1 && n12[0].title === "Messenger" && n12[0].body === "(3)" && cleared && ctx2 !== ctx,
    JSON.stringify({ n12, cleared }));

  process.exit(ok ? 0 : 1);
})();
