// Test logic đếm tin / thông báo dự phòng của src/inject.js (chạy: node tests-js/inject_test.js src/inject.js)
const fs = require("fs"), vm = require("vm");
const src = fs.readFileSync(process.argv[2], "utf8");
const calls = [];
const state = { title: "Messenger", hidden: false, focus: true };
class ET { addEventListener() {} dispatchEvent() {} }
const document = {
  get title() { return state.title }, get hidden() { return state.hidden }, hasFocus: () => state.focus,
  addEventListener: (ev, f) => { if (ev === "DOMContentLoaded") setTimeout(f, 0); },
  querySelector: () => null,
};
const ctx = { window: {}, document, EventTarget: ET, Event: class {}, setTimeout, clearTimeout, setInterval: () => 0,
  navigator: {}, location: { href: "https://www.messenger.com/" }, URL, MutationObserver: class { observe() {} } };
ctx.window = ctx; ctx.window.__TAURI_INTERNALS__ = { invoke: (c, a) => { calls.push([c, a]); return Promise.resolve(); } };
vm.createContext(ctx); vm.runInContext(src, ctx);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
// Hàm updateBadge không lộ ra ngoài: kích hoạt qua setInterval giả -> gọi lại bằng cách chạy lại MutationObserver? Dùng mẹo: chạy DOMContentLoaded handler (gọi updateBadge).
let tick;
ctx.setInterval = (f) => { tick = f; return 0; };
vm.runInContext("window.__messback__ = false;", ctx);
ctx.window.__messback__ = undefined;
vm.runInContext(src, ctx);
const step = async (title, ms = 50) => { state.title = title; tick(); await sleep(ms); };
const notifs = () => calls.filter((c) => c[0] === "notify").map((c) => c[1]);
const unread = () => calls.filter((c) => c[0] === "set_unread").map((c) => c[1].count);
let ok = true; const check = (name, cond) => { console.log((cond ? "PASS " : "FAIL ") + name); ok = ok && cond; };
(async () => {
  await step("Messenger");
  // 1) người dùng đang xem app: không thông báo
  await step("(1) Messenger", 3300);
  check("no fallback while focused", notifs().length === 0);
  await step("Messenger");
  // 2) app ẩn: tiêu đề luân phiên không làm số về 0 (hết nhấp nháy) + có thông báo dự phòng
  state.hidden = true; state.focus = false; calls.length = 0;
  await step("(1) Messenger");
  for (let i = 0; i < 3; i++) { await step("Giang đã nhắn tin cho bạn", 400); await step("(1) Messenger", 400); }
  await sleep(1500);
  check("badge does not flicker to 0", !unread().includes(0) && unread().join() === "1");
  check("fallback notification once with alt title", notifs().length === 1 && notifs()[0].title === "Giang đã nhắn tin cho bạn");
  // 3) trang tự tạo Notification -> không gửi trùng
  calls.length = 0;
  await step("(2) Messenger", 100);
  new ctx.window.Notification("Tú", { body: "hi" });
  await sleep(3300);
  check("no duplicate when page notified itself", notifs().length === 1 && notifs()[0].title === "Tú");
  // 4) số giảm (đã đọc) -> không thông báo
  calls.length = 0;
  await step("(1) Messenger", 3300);
  check("no notification when count decreases", notifs().length === 0);
  // 5) không có tiêu đề luân phiên -> vẫn báo với số
  calls.length = 0; await sleep(10500);
  await step("(3) Messenger", 3300);
  check("fallback without alt title uses count", notifs().length === 1 && notifs()[0].title === "Messenger" && notifs()[0].body === "(3)");
  process.exit(ok ? 0 : 1);
})();
