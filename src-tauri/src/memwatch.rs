//! Tự tải lại trang Messenger khi nó chiếm quá nhiều bộ nhớ.
//!
//! Trang chạy liên tục (để có thông báo khi chạy nền) nên phình dần: sau ~17 giờ tiến trình web
//! lên ~1 GB và thao tác bị khựng. Cứ 5 phút (và ngay sau khi Mac thức dậy) kiểm tra; chỉ nhờ
//! trang tải lại khi TẤT CẢ đều đúng:
//!   - bộ nhớ (phys_footprint) của tiến trình web > 900 MB;
//!   - người dùng không dùng app ít nhất 10 phút (cửa sổ ẩn/không ở phía trước, hoặc máy không
//!     có thao tác chuột/bàn phím);
//!   - không có cửa sổ cuộc gọi;
//!   - lần tải lại tự động trước đã cách ít nhất 1 giờ.
//!
//! Trang (inject.js) kiểm tra thêm ô soạn tin trống, lưu số chưa đọc và báo tin đến quanh lúc tải lại.

use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};

use crate::{selftest, QUITTING};

/// Cửa sổ chính bắt đầu "không được xem" từ lúc nào (None = đang được xem).
static AWAY_SINCE: Mutex<Option<Instant>> = Mutex::new(None);
/// Lần nhờ trang tải lại gần nhất, và lần trang thực sự tải lại sau đó.
static ATTEMPT_AT: Mutex<Option<Instant>> = Mutex::new(None);
static LAST_RELOAD: Mutex<Option<Instant>> = Mutex::new(None);
static STARTED: AtomicBool = AtomicBool::new(false);
static WEB_PID: AtomicI32 = AtomicI32::new(0);

struct Limits {
    footprint_mb: u64,
    idle: Duration,
    every: Duration,
    min_gap: Duration,
}

fn limits() -> Limits {
    let mut l = Limits {
        footprint_mb: 900,
        idle: Duration::from_secs(10 * 60),
        every: Duration::from_secs(5 * 60),
        min_gap: Duration::from_secs(60 * 60),
    };
    // Chỉ bản debug + selftest: hạ ngưỡng để thử nhanh.
    if cfg!(debug_assertions) && selftest() {
        let num = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<u64>().ok());
        if let Some(v) = num("MESSBACK_RELOAD_MB") { l.footprint_mb = v; }
        if let Some(v) = num("MESSBACK_RELOAD_IDLE_SECS") { l.idle = Duration::from_secs(v); }
        if let Some(v) = num("MESSBACK_RELOAD_CHECK_SECS") { l.every = Duration::from_secs(v); }
        if let Some(v) = num("MESSBACK_RELOAD_GAP_SECS") { l.min_gap = Duration::from_secs(v); }
    }
    l
}

/// Gọi từ set_away: ghi lại lúc cửa sổ chính thôi được xem.
pub fn note_away(away: bool) {
    if let Ok(mut a) = AWAY_SINCE.lock() {
        match (away, a.is_some()) {
            (true, false) => *a = Some(Instant::now()),
            (false, _) => *a = None,
            _ => {}
        }
    }
}

/// Gọi khi trang chính tải xong: nếu ngay sau lần nhờ tải lại -> tính là đã tải lại.
pub fn note_page_loaded() {
    let attempted = ATTEMPT_AT.lock().ok().and_then(|a| *a);
    if attempted.is_some_and(|t| t.elapsed() < Duration::from_secs(60)) {
        if let Ok(mut r) = LAST_RELOAD.lock() {
            *r = Some(Instant::now());
        }
        if let Ok(mut a) = ATTEMPT_AT.lock() {
            *a = None;
        }
        if selftest() { eprintln!("[selftest] MEMWATCH page reloaded"); }
    }
}

/// Giây kể từ lần cuối người dùng chạm chuột/bàn phím (toàn hệ thống).
#[cfg(target_os = "macos")]
fn system_idle() -> Duration {
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGEventSourceSecondsSinceLastEventType(state: i32, event_type: u32) -> f64;
    }
    // kCGEventSourceStateCombinedSessionState = 0, kCGAnyInputEventType = ~0
    let s = unsafe { CGEventSourceSecondsSinceLastEventType(0, u32::MAX) };
    Duration::from_secs_f64(if s.is_finite() && s > 0.0 { s } else { 0.0 })
}

/// phys_footprint (byte) của một tiến trình (cùng người dùng), như cột "Memory" của Activity Monitor.
#[cfg(target_os = "macos")]
fn footprint(pid: i32) -> Option<u64> {
    #[repr(C)]
    #[derive(Default)]
    struct RusageInfoV0 {
        uuid: [u8; 16],
        user_time: u64,
        system_time: u64,
        pkg_idle_wkups: u64,
        interrupt_wkups: u64,
        pageins: u64,
        wired_size: u64,
        resident_size: u64,
        phys_footprint: u64,
        proc_start_abstime: u64,
        proc_exit_abstime: u64,
    }
    extern "C" {
        fn proc_pid_rusage(pid: i32, flavor: i32, buffer: *mut RusageInfoV0) -> i32;
    }
    if pid <= 0 {
        return None;
    }
    let mut info = RusageInfoV0::default();
    let rc = unsafe { proc_pid_rusage(pid, 0 /* RUSAGE_INFO_V0 */, &mut info) };
    (rc == 0).then_some(info.phys_footprint)
}

/// PID tiến trình web của cửa sổ chính (WKWebView._webProcessIdentifier); hỏi trên luồng chính.
#[cfg(target_os = "macos")]
fn web_pid(app: &AppHandle) -> i32 {
    let Some(w) = app.get_webview_window("main") else { return 0 };
    let (tx, rx) = std::sync::mpsc::channel();
    let ok = w.with_webview(move |pv| unsafe {
        use objc2::runtime::{AnyObject, Sel};
        let wk = pv.inner() as *mut AnyObject;
        let sel = Sel::register(c"_webProcessIdentifier");
        let responds: bool = objc2::msg_send![wk, respondsToSelector: sel];
        let pid: i32 = if responds { objc2::msg_send![wk, _webProcessIdentifier] } else { 0 };
        let _ = tx.send(pid);
    });
    if ok.is_err() {
        return WEB_PID.load(Ordering::SeqCst);
    }
    let pid = rx.recv_timeout(Duration::from_secs(3)).unwrap_or(0);
    if pid > 0 {
        WEB_PID.store(pid, Ordering::SeqCst);
    }
    pid
}

/// Kiểm tra một lần; `why` chỉ để ghi log selftest.
#[cfg(target_os = "macos")]
pub fn check(app: &AppHandle, why: &str) {
    if QUITTING.load(Ordering::SeqCst) {
        return;
    }
    let l = limits();
    let pid = web_pid(app);
    let Some(bytes) = footprint(pid) else {
        if selftest() { eprintln!("[selftest] MEMWATCH {why}: no footprint (pid {pid})"); }
        return;
    };
    let mb = bytes / (1024 * 1024);
    let away_for = AWAY_SINCE.lock().ok().and_then(|a| *a).map(|t| t.elapsed()).unwrap_or_default();
    let idle = away_for.max(system_idle());
    let call_open = app.webview_windows().keys().any(|k| k.starts_with("call-"));
    let recent = LAST_RELOAD.lock().ok().and_then(|r| *r).is_some_and(|t| t.elapsed() < l.min_gap);
    let go = mb > l.footprint_mb && idle >= l.idle && !call_open && !recent;
    if selftest() {
        eprintln!(
            "[selftest] MEMWATCH {why}: web={mb}MB (limit {}) idle={}s call={call_open} recent={recent} -> {}",
            l.footprint_mb,
            idle.as_secs(),
            if go { "ASK-RELOAD" } else { "keep" }
        );
    }
    if !go {
        return;
    }
    if let Ok(mut a) = ATTEMPT_AT.lock() {
        *a = Some(Instant::now());
    }
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.eval("window.__messbackMaybeReload && window.__messbackMaybeReload()");
    }
}

#[cfg(not(target_os = "macos"))]
pub fn check(_app: &AppHandle, _why: &str) {}

/// Vòng kiểm tra định kỳ (một luồng, ngủ giữa các lần).
pub fn start(app: &AppHandle) {
    if STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(limits().every);
        if QUITTING.load(Ordering::SeqCst) {
            return;
        }
        check(&app, "timer");
    });
}
