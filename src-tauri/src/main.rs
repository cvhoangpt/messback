#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::{Path, PathBuf};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tauri::menu::{
    AboutMetadata, CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu,
};
use tauri::webview::DownloadEvent;
use tauri::{AppHandle, Manager, RunEvent, Url, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt as _};
use tauri_plugin_opener::OpenerExt;

const HOME: &str = "https://www.messenger.com/";
const USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/27.2 Safari/605.1.15";
const HIDDEN_ARG: &str = "--hidden";

/// Chế độ tự kiểm tra (chỉ bản debug, bật bằng MESSBACK_SELFTEST=1):
/// không mở trình duyệt / không hiện thông báo thật, chỉ ghi log ra stderr.
fn selftest() -> bool {
    cfg!(debug_assertions) && std::env::var_os("MESSBACK_SELFTEST").is_some()
}

/// Selftest riêng cho việc lưu đăng nhập (MESSBACK_SELFTEST=cookie): tắt lưu tự động
/// để bài thử tự điều khiển.
fn cookie_lab_mode() -> bool {
    selftest() && std::env::var("MESSBACK_SELFTEST").as_deref() == Ok("cookie")
}

/// Chỉ cho phép tải trong app các trang HTTPS thuộc Messenger/Facebook.
fn host_allowed(url: &Url) -> bool {
    if url.scheme() != "https" {
        return false;
    }
    let Some(host) = url.host_str() else { return false };
    // reCAPTCHA khi đăng nhập
    if host == "www.google.com" && url.path().starts_with("/recaptcha") {
        return true;
    }
    [
        "messenger.com", "facebook.com", "fbcdn.net", "fbsbx.com", "meta.com",
        "recaptcha.net", "www.gstatic.com",
    ]
        .iter()
        .any(|d| host == *d || host.ends_with(&format!(".{d}")))
}

#[derive(Debug, PartialEq, Eq)]
enum FbNav {
    /// Không phải facebook.com: theo luật chung.
    NotFacebook,
    /// Trang đăng nhập / xác minh / khôi phục / đồng ý cookie / đăng xuất: cho chạy trong app.
    Allow,
    /// Người dùng bấm link tới trang Facebook khác: mở trình duyệt.
    Browser,
    /// Trang hay server tự chuyển sang Facebook (ví dụ sau khi đăng xuất): quay về messenger.com.
    BackToMessenger,
}

/// Đường dẫn facebook.com thuộc luồng đăng nhập/đăng xuất của Messenger.
fn fb_auth_path(path: &str) -> bool {
    let p = path.to_ascii_lowercase();
    let segs: Vec<&str> = p.trim_start_matches('/').split('/').collect();
    let first = segs.first().copied().unwrap_or("");
    let second = segs.get(1).copied().unwrap_or("");
    let is_version = |s: &str| {
        s.strip_prefix('v').is_some_and(|v| {
            let mut it = v.split('.');
            matches!((it.next(), it.next(), it.next()), (Some(a), Some(b), None)
                if !a.is_empty() && !b.is_empty() && a.chars().all(|c| c.is_ascii_digit()) && b.chars().all(|c| c.is_ascii_digit()))
        })
    };
    matches!(
        first,
        "login" | "login.php" | "checkpoint" | "two_step_verification" | "two_factor" | "auth_platform"
            | "recover" | "confirmemail.php" | "confirm_code" | "captcha" | "logout" | "logout.php" | "consent"
    ) || (first == "x" && second == "checkpoint")
        || (first == "privacy" && second == "consent")
        || (first == "cookie" && second == "consent")
        || (first == "dialog" && second == "oauth")
        || (is_version(first) && second == "dialog" && segs.get(2).copied() == Some("oauth"))
}

/// Luật cho điều hướng MAIN FRAME tới facebook.com (iframe/tài nguyên không qua đây: giữ nguyên
/// để cuộc gọi, ảnh, video không hỏng). Messenger cần facebook.com cho đăng nhập, nhưng không
/// được để người dùng ở lại trên Facebook đầy đủ (ví dụ trang chủ facebook.com sau khi đăng xuất).
fn facebook_main_frame(url: &Url, user_link: bool) -> FbNav {
    let is_fb = url.host_str().is_some_and(|h| {
        let h = h.to_ascii_lowercase();
        h == "facebook.com" || h.ends_with(".facebook.com")
    });
    if !is_fb || url.scheme() != "https" {
        return FbNav::NotFacebook;
    }
    if fb_auth_path(url.path()) {
        FbNav::Allow
    } else if user_link {
        FbNav::Browser
    } else {
        FbNav::BackToMessenger
    }
}

/// Đưa cửa sổ chính về messenger.com (chạy sau, ngoài lúc WebKit đang quyết định điều hướng).
/// Chống vòng lặp: tối đa 3 lần trong 20 giây.
fn back_to_messenger(app: &AppHandle) {
    use std::sync::Mutex;
    static RECENT: Mutex<Vec<std::time::Instant>> = Mutex::new(Vec::new());
    if let Ok(mut r) = RECENT.lock() {
        r.retain(|t| t.elapsed() < Duration::from_secs(20));
        if r.len() >= 3 {
            eprintln!("messback: bỏ qua chuyển về messenger.com (lặp quá nhiều lần)");
            return;
        }
        r.push(std::time::Instant::now());
    }
    let h = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(w) = h.get_webview_window("main") {
            let _ = w.navigate(HOME.parse().unwrap());
        }
    });
}

/// Chính sách điều hướng chung cho cửa sổ chính và cửa sổ cuộc gọi.
/// Lưu ý: WKWebView gọi hàm này cho cả main frame lẫn iframe.
fn nav_allowed(app: &AppHandle, url: &Url) -> bool {
    #[cfg(target_os = "macos")]
    let ctx = navctx::current();
    #[cfg(not(target_os = "macos"))]
    let ctx: Option<()> = None;
    #[cfg(target_os = "macos")]
    if let Some(c) = ctx.filter(|c| c.main_frame) {
        match facebook_main_frame(url, c.user_link) {
            FbNav::NotFacebook | FbNav::Allow => {}
            FbNav::Browser => {
                if selftest() { eprintln!("[selftest] NAV FB-BROWSER {url}"); }
                open_in_browser(app, url);
                return false;
            }
            FbNav::BackToMessenger => {
                if selftest() { eprintln!("[selftest] NAV FB-BACK {url}"); }
                if navctx::is_main_webview(&c) {
                    back_to_messenger(app);
                }
                return false;
            }
        }
    }
    let _ = ctx;
    let ok = match url.scheme() {
        _ if host_allowed(url) => true,
        // about:blank / blob: / data: dùng cho iframe nội bộ và tải file
        "about" | "blob" | "data" => true,
        "https" | "http" | "mailto" | "tel" => {
            open_in_browser(app, url);
            false
        }
        // file:, javascript:, scheme lạ (itms-apps:, fb-messenger:...) -> chặn
        _ => false,
    };
    if selftest() { eprintln!("[selftest] NAV {} {url}", if ok { "ALLOW" } else { "BLOCK" }); }
    ok
}

/// window.open được mở thành cửa sổ trong app (cuộc gọi Messenger) chỉ khi là trang
/// https của messenger.com, hoặc about:blank (popup trống rồi trang tự điều hướng —
/// điều hướng sau đó vẫn qua nav_allowed). Còn lại -> trình duyệt ngoài.
fn popup_in_app(url: &Url) -> bool {
    if url.as_str() == "about:blank" {
        return true;
    }
    url.scheme() == "https"
        && url.port().is_none()
        && url.host_str().is_some_and(|h| {
            let h = h.to_ascii_lowercase();
            h == "messenger.com" || h.ends_with(".messenger.com")
        })
}

/// Đặt cửa sổ cuộc gọi: giữ kích thước trang yêu cầu (thu nhỏ nếu vượt vùng nhìn thấy),
/// căn giữa theo cửa sổ chính, nằm trọn trong vùng nhìn thấy của màn hình đó (trừ thanh menu
/// và Dock), rồi đưa lên trước.
///
/// Không dùng toạ độ x/y của window.open: WebKit trên macOS đưa toạ độ tính từ góc DƯỚI màn
/// hình, còn cửa sổ được đặt theo góc TRÊN -> cửa sổ bị đẩy xuống thấp / tràn khỏi màn hình.
fn place_call_window(app: &AppHandle, call: &tauri::WebviewWindow) {
    use tauri::{PhysicalPosition, PhysicalSize};
    let main = app.get_webview_window("main");
    let monitor = main
        .as_ref()
        .and_then(|m| m.current_monitor().ok().flatten())
        .or_else(|| call.primary_monitor().ok().flatten());
    let Some(monitor) = monitor else { return };
    let wa = monitor.work_area();
    let (wx, wy) = (wa.position.x, wa.position.y);
    let (ww, wh) = (wa.size.width as i32, wa.size.height as i32);
    let size = call.outer_size().unwrap_or(PhysicalSize::new(900, 640));
    // Không lớn hơn 92% vùng nhìn thấy
    let w = (size.width as i32).min(ww * 92 / 100).max(320);
    let h = (size.height as i32).min(wh * 92 / 100).max(240);
    if w != size.width as i32 || h != size.height as i32 {
        let inner = call.inner_size().unwrap_or(size);
        let dw = size.width as i32 - inner.width as i32;
        let dh = size.height as i32 - inner.height as i32;
        let _ = call.set_size(PhysicalSize::new((w - dw).max(1) as u32, (h - dh).max(1) as u32));
    }
    // Tâm = tâm cửa sổ chính (nếu nằm trên màn hình này), không thì tâm vùng nhìn thấy
    let (cx, cy) = main
        .as_ref()
        .and_then(|m| Some((m.outer_position().ok()?, m.outer_size().ok()?)))
        .map(|(p, s)| (p.x + s.width as i32 / 2, p.y + s.height as i32 / 2))
        .filter(|(x, y)| *x >= wx && *x < wx + ww && *y >= wy && *y < wy + wh)
        .unwrap_or((wx + ww / 2, wy + wh / 2));
    let x = (cx - w / 2).clamp(wx, wx + ww - w);
    let y = (cy - h / 2).clamp(wy, wy + wh - h);
    let _ = call.set_position(PhysicalPosition::new(x, y));
    let _ = call.show();
    let _ = call.set_focus();
    if selftest() {
        eprintln!(
            "[selftest] CALLWIN requested={}x{} placed={w}x{h}@{x},{y} workarea={ww}x{wh}@{wx},{wy} inside={}",
            size.width, size.height,
            x >= wx && y >= wy && x + w <= wx + ww && y + h <= wy + wh
        );
    }
}

/// Xử lý window.open: cửa sổ cuộc gọi trong app hoặc mở trình duyệt ngoài.
fn handle_new_window(
    app: &AppHandle,
    url: Url,
    features: tauri::webview::NewWindowFeatures,
) -> tauri::webview::NewWindowResponse<tauri::Wry> {
    use tauri::webview::NewWindowResponse;
    if !popup_in_app(&url) {
        if selftest() { eprintln!("[selftest] NEWWINDOW external {url}"); }
        open_in_browser(app, &url);
        return NewWindowResponse::Deny;
    }
    static N: AtomicU64 = AtomicU64::new(0);
    let label = format!("call-{}", N.fetch_add(1, Ordering::SeqCst));
    let (nav_app, nw_app) = (app.clone(), app.clone());
    // WebKit tự nạp URL vào webview trả về (cùng cấu hình/kho cookie với cửa sổ mở nó).
    let built = WebviewWindowBuilder::new(app, &label, WebviewUrl::External("about:blank".parse().unwrap()))
        .window_features(features)
        .title(i18n::t("window.call"))
        .min_inner_size(320.0, 240.0)
        .user_agent(USER_AGENT)
        .on_navigation(move |u| nav_allowed(&nav_app, u))
        .on_new_window(move |u, f| handle_new_window(&nw_app, u, f))
        // Dự phòng nếu hook origin (media.rs) không cài được: từ chối hết.
        .on_permission_request(|_, _| tauri::webview::PermissionResponse::Deny)
        .on_document_title_changed(|w, t| {
            let _ = w.set_title(&format!("Messback – {}", truncate(&t, 80)));
        })
        .build();
    match built {
        Ok(window) => {
            if selftest() { eprintln!("[selftest] NEWWINDOW in-app {label} {url}"); }
            place_call_window(app, &window);
            NewWindowResponse::Create { window }
        }
        Err(e) => {
            eprintln!("messback: không tạo được cửa sổ cuộc gọi: {e}");
            NewWindowResponse::Deny
        }
    }
}

/// Người dùng KHÔNG đang xem cửa sổ chính (ẩn / thu nhỏ / app khác ở phía trước).
/// WebKit đôi khi báo sai document.hidden/hasFocus cho cửa sổ ẩn, nên báo thêm trạng thái
/// thật của cửa sổ cho trang (window.__messbackAway) để thông báo dự phòng quyết định đúng.
static AWAY: AtomicBool = AtomicBool::new(false);

fn set_away(app: &AppHandle, away: bool) {
    AWAY.store(away, Ordering::SeqCst);
    memwatch::note_away(away);
    push_away(app);
}

fn push_away(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let away = AWAY.load(Ordering::SeqCst);
        let _ = w.eval(format!("window.__messbackAway = {away};"));
        if selftest() { eprintln!("[selftest] AWAY {away}"); }
    }
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Mở URL bằng trình duyệt mặc định. Chỉ http/https/mailto/tel, giới hạn độ dài
/// và tối đa 1 lần/giây để trang (hoặc iframe lạ) không thể spam mở tab.
fn open_in_browser(app: &AppHandle, url: &Url) {
    static LAST: AtomicU64 = AtomicU64::new(0);
    if !matches!(url.scheme(), "http" | "https" | "mailto" | "tel") || url.as_str().len() > 8192 {
        return;
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
    let prev = LAST.load(Ordering::Relaxed);
    if now.saturating_sub(prev) < 1000 {
        if selftest() { eprintln!("[selftest] OPEN-RATELIMITED {url}"); }
        return;
    }
    LAST.store(now, Ordering::Relaxed);
    if selftest() {
        eprintln!("[selftest] OPEN {url}");
        return;
    }
    let _ = app.opener().open_url(url.as_str(), None::<&str>);
}

#[cfg(target_os = "macos")]
mod cookies;
#[cfg(target_os = "macos")]
mod media;
#[cfg(target_os = "macos")]
mod navctx;
mod memwatch;
mod update;
mod i18n;
mod settings;
#[cfg(target_os = "macos")]
mod notify;
/// Ngoài macOS: dùng thẳng plugin thông báo.
#[cfg(not(target_os = "macos"))]
mod notify {
    use tauri_plugin_notification::NotificationExt;
    pub fn show(app: &tauri::AppHandle, title: &str, body: &str) {
        let _ = app.notification().builder().title(title).body(body).show();
    }
    pub fn init(_: bool) {}
    pub fn status() -> &'static str { "unavailable" }
    pub fn request() -> bool { false }
}
#[cfg(target_os = "macos")]
use cookies::persist_session_cookies;
#[cfg(not(target_os = "macos"))]
fn persist_session_cookies(_app: &AppHandle) -> usize {
    0
}

/// Bài thử lưu đăng nhập (bản debug, MESSBACK_SELFTEST=cookie): tạo session cookie
/// giống c_user/xs, đổi thành cookie bền, đo thời gian; lần chạy sau kiểm tra còn không.
#[cfg(all(target_os = "macos", debug_assertions))]
fn cookie_lab(app: AppHandle) {
    use std::time::Instant;
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(6));
        let before = cookies::list(&app, "mb_");
        eprintln!("[selftest] LAB start {before:?}");
        if std::env::var_os("MESSBACK_CLEAN").is_some() {
            eprintln!("[selftest] LAB clean {}", cookies::clean_test_cookies(&app));
            return;
        }
        if before.iter().any(|(n, _, s)| n.starts_with("mb_nat") && !*s) {
            eprintln!("[selftest] LAB RESULT persisted-from-previous-run");
            return;
        }
        let t = Instant::now();
        eprintln!("[selftest] LAB make ok={}", cookies::make_session_cookies(&app));
        loop {
            let v = cookies::list(&app, "mb_nat");
            if v.len() >= 2 || t.elapsed() > Duration::from_secs(15) {
                eprintln!("[selftest] LAB visible after {:?}: {v:?}", t.elapsed());
                break;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        let t = Instant::now();
        let n = persist_session_cookies(&app);
        eprintln!("[selftest] LAB persist n={n} in {:?}", t.elapsed());
        let v = cookies::list(&app, "mb_nat");
        eprintln!("[selftest] LAB after-persist {v:?}");
    });
}

static QUITTING: AtomicBool = AtomicBool::new(false);
static APP: OnceLock<AppHandle> = OnceLock::new();
/// Đã trả NSTerminateLater cho applicationShouldTerminate:
static TERMINATE_LATER: AtomicBool = AtomicBool::new(false);

/// Thoát êm: ẩn cửa sổ, lưu cookie, chờ WebKit NetworkProcess ghi xuống đĩa rồi mới thoát.
/// Thoát đột ngột (app.exit ngay) có thể giết NetworkProcess khi đang ghi
/// ~/Library/HTTPStorages/<bundle-id>.binarycookies -> mất đăng nhập.
fn graceful_quit(app: &AppHandle) {
    if QUITTING.swap(true, Ordering::SeqCst) {
        return;
    }
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
    }
    // Chốt an toàn: nếu luồng chính bị treo (cookies() chờ mãi) vẫn thoát được.
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(6));
        if selftest() { eprintln!("[selftest] QUIT watchdog"); }
        std::process::exit(0);
    });
    let app = app.clone();
    std::thread::spawn(move || {
        let n = persist_session_cookies(&app);
        // Luôn ép ghi kho cookie xuống đĩa trước khi thoát (cả cookie server vừa đặt).
        #[cfg(target_os = "macos")]
        let flushed = cookies::flush_to_disk(&app);
        #[cfg(not(target_os = "macos"))]
        let flushed = false;
        if selftest() { eprintln!("[selftest] QUIT persisted={n} flushed={flushed}"); }
        std::thread::sleep(Duration::from_millis(if flushed { 300 } else { 1500 }));
        // Đang chờ trả lời applicationShouldTerminate (NSTerminateLater): AppKit đang ở
        // vòng lặp modal, app.exit() không có tác dụng -> trả lời YES để NSApp tự thoát.
        #[cfg(target_os = "macos")]
        if TERMINATE_LATER.load(Ordering::SeqCst) {
            let _ = app.run_on_main_thread(|| unsafe {
                use objc2::runtime::{AnyClass, AnyObject, Bool};
                let Some(cls) = AnyClass::get(c"NSApplication") else { return };
                let ns_app: *mut AnyObject = objc2::msg_send![cls, sharedApplication];
                let _: () = objc2::msg_send![ns_app, replyToApplicationShouldTerminate: Bool::YES];
            });
            return;
        }
        app.exit(0);
    });
}

/// Thanh cuộn kiểu overlay cho riêng Messback.
///
/// Khi macOS hiện thanh cuộn kiểu cũ (chuột rời, "Tự động"), WebKit chừa một rãnh cuộn
/// trong suốt; ở các đoạn chat có chủ đề màu, Messenger vẽ dải màu chủ đề phía sau khung
/// tin nhắn nên rãnh cuộn hiện thành một dải tím–xanh dày. Thanh cuộn overlay không chiếm
/// rãnh nên không lộ gì. Đặt ở registration domain (ưu tiên thấp nhất): nếu người dùng đã
/// chọn "Luôn luôn" trong Cài đặt hệ thống thì vẫn theo lựa chọn đó. Phải gọi trước khi
/// tạo webview (WebKit đọc kiểu thanh cuộn từ tiến trình app lúc tạo WebContent).
#[cfg(target_os = "macos")]
fn prefer_overlay_scrollbars() {
    use objc2::runtime::{AnyClass, AnyObject};
    use objc2_foundation::{NSDictionary, NSString};
    unsafe {
        let Some(cls) = AnyClass::get(c"NSUserDefaults") else { return };
        let defaults: *mut AnyObject = objc2::msg_send![cls, standardUserDefaults];
        if defaults.is_null() {
            return;
        }
        let key = NSString::from_str("AppleShowScrollBars");
        let val = NSString::from_str("WhenScrolling");
        let dict = NSDictionary::from_slices(&[&*key], &[&*val]);
        let _: () = objc2::msg_send![defaults, registerDefaults: &*dict];
    }
}

/// Giữ trang Messenger chạy ổn định khi cửa sổ bị ẩn (đóng bằng nút đỏ / mở cùng macOS).
///
/// Mặc định WebKit tạm dừng tiến trình trang ẩn và tăng dần độ trễ hẹn giờ JS lên nhiều phút;
/// với ứng dụng nhắn tin, việc đó làm tin mới/ thông báo đến trễ hoặc không đến. Tắt hai cơ chế
/// đó, vẫn giữ mức hạn chế hẹn giờ cơ bản (~1 giây) khi ẩn để tiết kiệm pin. Dùng SPI của
/// WKPreferences nếu có (respondsToSelector), không có thì bỏ qua.
#[cfg(target_os = "macos")]
/// Gọi `__messbackNudge` của trang (inject.js): đóng kết nối realtime đã chết, phát "online".
fn nudge_page(app: &AppHandle, reason: &str) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.eval(format!("window.__messbackNudge && window.__messbackNudge({reason:?})"));
    }
}

/// Mac thức dậy / người dùng quay lại phiên: kết nối realtime của Messenger đã chết trong lúc
/// ngủ -> nhắc trang nối lại ngay (sau 2 s, và lần nữa sau 10 s vì Wi-Fi có thể chưa kịp lên).
#[cfg(target_os = "macos")]
fn observe_wake(app: &AppHandle) {
    use objc2::runtime::{AnyClass, AnyObject};
    use objc2_foundation::NSString;
    unsafe {
        let Some(ws_cls) = AnyClass::get(c"NSWorkspace") else { return };
        let ws: *mut AnyObject = objc2::msg_send![ws_cls, sharedWorkspace];
        let nc: *mut AnyObject = objc2::msg_send![ws, notificationCenter];
        if nc.is_null() {
            return;
        }
        for name in ["NSWorkspaceDidWakeNotification", "NSWorkspaceSessionDidBecomeActiveNotification"] {
            let app = app.clone();
            let block = block2::RcBlock::new(move |_note: *mut AnyObject| {
                if selftest() { eprintln!("[selftest] WAKE {name}"); }
                let app = app.clone();
                std::thread::spawn(move || {
                    for delay in [2u64, 8] {
                        std::thread::sleep(Duration::from_secs(delay));
                        if QUITTING.load(Ordering::SeqCst) {
                            return;
                        }
                        nudge_page(&app, "wake");
                    }
                    // Vừa thức dậy sau khi để lâu: nếu trang đã phình bộ nhớ thì tải lại luôn.
                    memwatch::check(&app, "wake");
                });
            });
            let ns_name = NSString::from_str(name);
            let observer: *mut AnyObject = objc2::msg_send![
                nc,
                addObserverForName: &*ns_name,
                object: std::ptr::null::<AnyObject>(),
                queue: std::ptr::null::<AnyObject>(),
                usingBlock: &*block
            ];
            // Giữ đăng ký suốt đời app.
            if !observer.is_null() {
                let _: *mut AnyObject = objc2::msg_send![observer, retain];
            }
            std::mem::forget(block);
        }
    }
}

fn keep_running_when_hidden(window: &tauri::WebviewWindow) {
    let _ = window.with_webview(|pv| unsafe {
        use objc2::runtime::{AnyObject, Bool, Sel};
        let wk = pv.inner() as *mut AnyObject;
        let cfg: *mut AnyObject = objc2::msg_send![wk, configuration];
        let prefs: *mut AnyObject = objc2::msg_send![cfg, preferences];
        if prefs.is_null() {
            return;
        }
        // Cần tắt CẢ HAI. Đã thử chỉ tắt "AutoIncreases" để WebKit được tạm dừng tiến trình khi
        // ẩn (energy 1.50 -> 0.78): khi app ở nền hoặc mở ẩn cùng macOS, JavaScript của trang bị
        // treo -> không xử lý tin mới, không có thông báo. Chi phí giữ trang chạy khi ẩn
        // (~1.3–1.6 energy impact, tương đương lúc cửa sổ đang hiện) là chấp nhận được.
        let calls: [(&std::ffi::CStr, bool); 2] = [
            (c"_setPageVisibilityBasedProcessSuppressionEnabled:", false),
            (c"_setHiddenPageDOMTimerThrottlingAutoIncreases:", false),
        ];
        for (name, value) in calls {
            let sel = Sel::register(name);
            let ok: bool = objc2::msg_send![prefs, respondsToSelector: sel];
            if ok {
                // Selector động -> gọi objc_msgSend với chữ ký (id, SEL, BOOL)
                let f: unsafe extern "C-unwind" fn(*mut AnyObject, Sel, Bool) =
                    std::mem::transmute(objc2::ffi::objc_msgSend as unsafe extern "C-unwind" fn());
                f(prefs, sel, Bool::new(value));
            }
            if selftest() {
                eprintln!("[selftest] WEBKIT {} = {value} ({})", name.to_string_lossy(), if ok { "applied" } else { "unsupported" });
            }
        }
    });
}

/// Quit từ Dock, `osascript quit`, Đăng xuất/Tắt máy gửi `terminate:` thẳng tới NSApp:
/// tao không cài `applicationShouldTerminate:` nên app chết ngay, không qua ExitRequested
/// -> không kịp lưu cookie. Gắn thêm method này vào app delegate của tao:
/// trả NSTerminateLater rồi để graceful_quit tự thoát (tao thoát bằng process::exit).
#[cfg(target_os = "macos")]
fn hook_should_terminate() {
    use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
    unsafe extern "C-unwind" fn should_terminate(
        _this: *mut AnyObject,
        _cmd: Sel,
        _sender: *mut AnyObject,
    ) -> usize {
        // NSTerminateNow = 1, NSTerminateLater = 2
        match APP.get() {
            Some(app) => {
                if selftest() { eprintln!("[selftest] SHOULD-TERMINATE"); }
                // Nếu đang thoát êm sẵn (Cmd+Q) thì luồng thoát sẽ thấy cờ này và trả lời YES;
                // trường hợp xấu nhất có watchdog.
                TERMINATE_LATER.store(true, Ordering::SeqCst);
                graceful_quit(app);
                2
            }
            None => 1,
        }
    }
    let Some(cls) = AnyClass::get(c"TaoAppDelegateParent") else {
        eprintln!("messback: không tìm thấy app delegate của tao");
        return;
    };
    unsafe {
        let f: unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> usize = should_terminate;
        let imp: Imp = std::mem::transmute(f);
        objc2::ffi::class_addMethod(
            cls as *const AnyClass as *mut AnyClass,
            objc2::sel!(applicationShouldTerminate:),
            imp,
            c"Q@:@".as_ptr(),
        );
    }
}

/// Gắn cờ com.apple.quarantine cho file tải về (WebKit ghi file từ tiến trình
/// NetworkProcess nên LSFileQuarantineEnabled không áp dụng) -> Gatekeeper sẽ kiểm tra
/// khi mở file .app/.pkg/script nhận qua tin nhắn.
fn quarantine(path: &Path) {
    use std::process::Command;
    let has = Command::new("/usr/bin/xattr")
        .args(["-p", "com.apple.quarantine"])
        .arg(path)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if has {
        return;
    }
    let ts = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let _ = Command::new("/usr/bin/xattr")
        .args(["-w", "com.apple.quarantine", &format!("0081;{ts:x};Messback;")])
        .arg(path)
        .status();
}

fn truncate(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

#[tauri::command]
fn notify(app: AppHandle, title: String, body: String) {
    // Vừa báo tổng hợp "Bạn có n đoạn chat chưa đọc" lúc mở app -> bỏ qua thông báo từ trang
    // trong LAUNCH_QUIET (trang và app tự tính giờ riêng nên có thể báo trùng).
    // (dòng log của selftest có tiêu đề "SELFTEST"/"CSS"…: luôn cho qua)
    let selftest_log = selftest() && title.chars().all(|c| c.is_ascii_uppercase());
    if let Some(at) = LAUNCH_SUMMARY_AT.get().filter(|_| !selftest_log) {
        if at.elapsed() < LAUNCH_QUIET {
            if selftest() { eprintln!("[selftest] NOTIFY suppressed (launch summary just sent): {title}"); }
            return;
        }
    }
    notify::show(&app, &title, &body);
}

static LAUNCH_SUMMARY_AT: OnceLock<std::time::Instant> = OnceLock::new();
const LAUNCH_QUIET: Duration = Duration::from_secs(30);

#[tauri::command]
fn set_unread(app: AppHandle, count: u32) {
    if selftest() { eprintln!("[selftest] UNREAD {count}"); }
    UNREAD.store(count, Ordering::SeqCst);
    apply_badge(&app);
    launch_summary(&app, count);
}

/// Mở app mà đã có tin chưa đọc từ trước: báo một lần "Bạn có n đoạn chat chưa đọc".
/// Chỉ xét trong LAUNCH_WINDOW kể từ lần đầu trang báo số đếm (trang vừa tải xong);
/// sau đó việc báo tin mới do inject.js lo (inject.js tự im lặng trong lúc này để không trùng).
fn launch_summary(app: &AppHandle, count: u32) {
    use std::sync::atomic::AtomicBool;
    use std::time::Instant;
    const LAUNCH_WINDOW: Duration = Duration::from_secs(45);
    static FIRST_REPORT: OnceLock<Instant> = OnceLock::new();
    static DONE: AtomicBool = AtomicBool::new(false);
    let first = *FIRST_REPORT.get_or_init(Instant::now);
    if count == 0 || DONE.load(Ordering::SeqCst) {
        return;
    }
    if first.elapsed() > LAUNCH_WINDOW {
        DONE.store(true, Ordering::SeqCst);
        return;
    }
    DONE.store(true, Ordering::SeqCst);
    let _ = LAUNCH_SUMMARY_AT.set(Instant::now());
    let n = count.to_string();
    let body = if count == 1 {
        i18n::t("notify.unread_on_launch_one").to_string()
    } else {
        i18n::tf("notify.unread_on_launch", &[&n])
    };
    notify::show(app, "Messback", &body);
}

/// Số tin chưa đọc gần nhất (để bật lại số đếm Dock ngay khi đổi cài đặt).
static UNREAD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Hiện/ẩn số đếm trên Dock theo cài đặt "Số tin chưa đọc trên Dock".
fn apply_badge(app: &AppHandle) {
    let count = UNREAD.load(Ordering::SeqCst);
    let show = settings::get().dock_badge && count > 0;
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.set_badge_count(if show { Some(count as i64) } else { None });
    }
}

#[tauri::command]
fn open_external(app: AppHandle, url: String) {
    if let Ok(u) = Url::parse(&url) {
        open_in_browser(&app, &u);
    }
}

/// Tên file không trùng trong thư mục Downloads (kể cả file đang tải): "a.pdf" -> "a (1).pdf".
fn unique_path(dir: &Path, name: &str, taken: &dyn Fn(&Path) -> bool) -> PathBuf {
    let name = Path::new(name)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "download".into());
    let mut p = dir.join(&name);
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (name.clone(), String::new()),
    };
    let mut i = 1;
    while p.exists() || taken(&p) {
        p = dir.join(format!("{stem} ({i}){ext}"));
        i += 1;
    }
    p
}

/// Dựng menu theo ngôn ngữ hiện tại (gọi lại khi đổi ngôn ngữ trong Cài đặt).
pub(crate) fn build_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    use i18n::t;
    let autostart_on = app.autolaunch().is_enabled().unwrap_or(false);
    let autostart = CheckMenuItem::with_id(
        app, "autostart", t("menu.autostart"), true, autostart_on, None::<&str>,
    )?;
    // Tắt thông báo: 1 giờ / 8 giờ / đến khi bật lại (đang tắt thì có dòng trạng thái + "Bật lại")
    let mute_text = settings::mute_text();
    let mute_info = MenuItem::with_id(app, "mute_info", mute_text.clone().unwrap_or_default(), false, None::<&str>)?;
    let mute_off = MenuItem::with_id(app, "mute_off", t("mute.turn_on"), true, None::<&str>)?;
    let mute_sep = PredefinedMenuItem::separator(app)?;
    let mute_1h = MenuItem::with_id(app, "mute_1h", t("mute.for_1h"), true, None::<&str>)?;
    let mute_8h = MenuItem::with_id(app, "mute_8h", t("mute.for_8h"), true, None::<&str>)?;
    let mute_forever = MenuItem::with_id(app, "mute_forever", t("mute.forever"), true, None::<&str>)?;
    let mut mute_items: Vec<&dyn tauri::menu::IsMenuItem<tauri::Wry>> = Vec::new();
    if mute_text.is_some() {
        mute_items.push(&mute_info);
        mute_items.push(&mute_off);
        mute_items.push(&mute_sep);
    }
    mute_items.push(&mute_1h);
    mute_items.push(&mute_8h);
    mute_items.push(&mute_forever);
    let mute_title = if mute_text.is_some() { t("mute.menu_muted") } else { t("mute.menu") };
    let mute_menu = Submenu::with_id_and_items(app, "mute", mute_title, true, &mute_items)?;
    let app_menu = Submenu::with_items(
        app,
        "Messback",
        true,
        &[
            &PredefinedMenuItem::about(app, Some(t("menu.about")), Some(AboutMetadata::default()))?,
            &MenuItem::with_id(app, "check_update", t("menu.check_update"), true, None::<&str>)?,
            &MenuItem::with_id(app, "settings", t("menu.settings"), true, Some("CmdOrCtrl+,"))?,
            &PredefinedMenuItem::separator(app)?,
            &mute_menu,
            &autostart,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::hide(app, Some(t("menu.hide")))?,
            &PredefinedMenuItem::hide_others(app, Some(t("menu.hide_others")))?,
            &PredefinedMenuItem::show_all(app, Some(t("menu.show_all")))?,
            &PredefinedMenuItem::separator(app)?,
            // Không dùng PredefinedMenuItem::quit (terminate: thoát ngay, không kịp lưu cookie)
            &MenuItem::with_id(app, "quit", t("menu.quit"), true, Some("CmdOrCtrl+Q"))?,
        ],
    )?;
    let edit = Submenu::with_items(
        app,
        t("menu.edit"),
        true,
        &[
            &PredefinedMenuItem::undo(app, Some(t("menu.undo")))?,
            &PredefinedMenuItem::redo(app, Some(t("menu.redo")))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::cut(app, Some(t("menu.cut")))?,
            &PredefinedMenuItem::copy(app, Some(t("menu.copy")))?,
            &PredefinedMenuItem::paste(app, Some(t("menu.paste")))?,
            &PredefinedMenuItem::select_all(app, Some(t("menu.select_all")))?,
        ],
    )?;
    let view = Submenu::with_items(
        app,
        t("menu.view"),
        true,
        &[
            &MenuItem::with_id(app, "reload", t("menu.reload"), true, Some("CmdOrCtrl+R"))?,
            &MenuItem::with_id(app, "home", t("menu.home"), true, Some("CmdOrCtrl+Shift+H"))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::fullscreen(app, Some(t("menu.fullscreen")))?,
        ],
    )?;
    let window = Submenu::with_items(
        app,
        t("menu.window"),
        true,
        &[
            // Không có icon thanh menu: mở lại cửa sổ bằng icon Dock (Reopen) hoặc Cmd+0
            &MenuItem::with_id(app, "show_main", t("menu.show_main"), true, Some("CmdOrCtrl+0"))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::minimize(app, Some(t("menu.minimize")))?,
            &PredefinedMenuItem::maximize(app, Some(t("menu.zoom")))?,
            &PredefinedMenuItem::separator(app)?,
            // performClose: -> CloseRequested -> ẩn cửa sổ (Cmd+W)
            &PredefinedMenuItem::close_window(app, Some(t("menu.close")))?,
        ],
    )?;
    Menu::with_items(app, &[&app_menu, &edit, &view, &window])
}

/// Dựng lại menu (sau khi đổi ngôn ngữ).
pub(crate) fn rebuild_menu(app: &AppHandle) {
    match build_menu(app) {
        Ok(m) => { let _ = app.set_menu(m); }
        Err(e) => eprintln!("messback: không dựng lại được menu: {e}"),
    }
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec![HIDDEN_ARG]),
        ))
        .invoke_handler(tauri::generate_handler![
            // trang messenger.com (capability messenger-remote)
            notify, set_unread, open_external,
            // chỉ cửa sổ Cài đặt (capability settings-local)
            settings::settings_get, settings::settings_set, settings::update_check_now,
            settings::notif_status, settings::notif_request, settings::notif_test,
            settings::notif_open_system_settings,
            settings::notif_mute,
        ])
        .on_menu_event(|app, event| match event.id().as_ref() {
            "autostart" => {
                let al = app.autolaunch();
                let on = al.is_enabled().unwrap_or(false);
                let _ = if on { al.disable() } else { al.enable() };
                let now = al.is_enabled().unwrap_or(false);
                // Tìm lại mục theo id (menu có thể đã được dựng lại khi đổi ngôn ngữ)
                if let Some(item) = app.menu().and_then(|m| m.get("autostart")).and_then(|i| {
                    // mục nằm trong submenu "Messback"
                    i.as_check_menuitem().cloned()
                }) {
                    let _ = item.set_checked(now);
                } else if let Some(m) = app.menu() {
                    for sub in m.items().unwrap_or_default() {
                        if let Some(s) = sub.as_submenu() {
                            if let Some(c) = s.get("autostart").and_then(|i| i.as_check_menuitem().cloned()) {
                                let _ = c.set_checked(now);
                            }
                        }
                    }
                }
            }
            "reload" => {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.eval("location.reload()");
                }
            }
            "home" => {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.navigate(HOME.parse().unwrap());
                }
            }
            "show_main" => show_main(app),
            "check_update" => update::check_manual(app),
            "settings" => settings::open(app),
            id @ ("mute_off" | "mute_1h" | "mute_8h" | "mute_forever") => {
                if let Err(e) = settings::set_mute(app, &id["mute_".len()..]) {
                    eprintln!("messback: không đổi được chế độ tắt thông báo: {e}");
                }
            }
            "quit" => graceful_quit(app),
            _ => {}
        })
        .setup(|app| {
            let handle = app.handle().clone();
            let _ = APP.set(handle.clone());
            #[cfg(target_os = "macos")]
            prefer_overlay_scrollbars();
            settings::load(&handle);
            settings::watch_mute_expiry(&handle);
            // Selftest (MESSBACK_SELFTEST=mute): tắt/bật thông báo và kiểm tra thông báo bị chặn/được qua.
            #[cfg(debug_assertions)]
            if std::env::var("MESSBACK_SELFTEST").as_deref() == Ok("mute") {
                let h = handle.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(3));
                    let menu_title = |h: &AppHandle| {
                        h.menu().and_then(|m| m.items().ok()).and_then(|items| {
                            items.iter().find_map(|i| i.as_submenu().and_then(|s| s.get("mute")))
                        }).and_then(|i| i.as_submenu().and_then(|s| s.text().ok())).unwrap_or_default()
                    };
                    eprintln!("[selftest] MUTE-START muted={} menu={}", settings::muted(), menu_title(&h));
                    notify::show(&h, "Msg", "before mute");
                    let _ = settings::set_mute(&h, "1h");
                    std::thread::sleep(Duration::from_millis(500));
                    eprintln!("[selftest] MUTE-1H muted={} text={:?} menu={}", settings::muted(), settings::mute_text(), menu_title(&h));
                    notify::show(&h, "Msg", "while muted");
                    notify::show_always(&h, "Messback", "test notification while muted");
                    let _ = settings::set_mute(&h, "forever");
                    std::thread::sleep(Duration::from_millis(500));
                    eprintln!("[selftest] MUTE-FOREVER text={:?}", settings::mute_text());
                    eprintln!("[selftest] MUTE-BAD {:?}", settings::set_mute(&h, "999h").err());
                    let _ = settings::set_mute(&h, "off");
                    std::thread::sleep(Duration::from_millis(500));
                    eprintln!("[selftest] MUTE-OFF muted={} menu={}", settings::muted(), menu_title(&h));
                    notify::show(&h, "Msg", "after unmute");
                    eprintln!("[selftest] MUTE-DONE");
                });
            }
            // Thông báo qua UNUserNotificationCenter; lần đầu chạy thì xin quyền.
            notify::init(!selftest());
            #[cfg(target_os = "macos")]
            hook_should_terminate();
            // Menu cần plugin autostart đã khởi tạo -> tạo trong setup
            app.set_menu(build_menu(&handle)?)?;
            let start_hidden = std::env::args().any(|a| a == HIDDEN_ARG);
            AWAY.store(start_hidden, Ordering::SeqCst);

            let nav_handle = handle.clone();
            let dl_handle = handle.clone();
            let nw_handle = handle.clone();
            let load_handle = handle.clone();
            // url -> đường dẫn đích, vì DownloadEvent::Finished thường trả path = None
            let pending: Mutex<HashMap<String, PathBuf>> = Mutex::new(HashMap::new());
            #[allow(unused_mut)]
            let mut init = include_str!("inject.js").to_string();
            // selftest.js chỉ được nhúng vào bản debug
            #[cfg(debug_assertions)]
            if selftest() && !cookie_lab_mode() {
                if std::env::var("MESSBACK_SELFTEST").as_deref() == Ok("notify") {
                    init.push_str("\nwindow.__MESSBACK_NOTIFYTEST__ = true;\n");
                }
                if std::env::var("MESSBACK_SELFTEST").as_deref() == Ok("call") {
                    init.push_str("\nwindow.__MESSBACK_CALL__ = true;\n");
                }
                if std::env::var("MESSBACK_SELFTEST").as_deref() == Ok("reload") {
                    init.push_str("\nwindow.__MESSBACK_CONNLOG__ = true; window.__MESSBACK_LOGIN_ONLY__ = true;\n");
                }
                if std::env::var("MESSBACK_SELFTEST").as_deref() == Ok("conn") {
                    // Chỉ ghi nhật ký kết nối (không chạy các bài thử khác); MESSBACK_NO_NUDGE=1 để đo "trước khi sửa".
                    init.push_str("\nwindow.__MESSBACK_CONNLOG__ = true; window.__MESSBACK_LOGIN_ONLY__ = true;\n");
                    if std::env::var_os("MESSBACK_NO_NUDGE").is_some() {
                        init.push_str("window.__MESSBACK_NO_NUDGE__ = true;\n");
                    }
                }
                if std::env::var("MESSBACK_SELFTEST").as_deref() == Ok("login") {
                    init.push_str("\nwindow.__MESSBACK_LOGIN_ONLY__ = true;\n");
                }
                init.push_str(include_str!("selftest.js"));
            }
            let main_window = WebviewWindowBuilder::new(app, "main", WebviewUrl::External({
                #[cfg(debug_assertions)]
                let home = std::env::var("MESSBACK_HOME").ok().filter(|_| selftest()).unwrap_or(HOME.into());
                #[cfg(not(debug_assertions))]
                let home = HOME.to_string();
                home.parse().unwrap()
            }))
                .title("Messback")
                .inner_size(1100.0, 760.0)
                .min_inner_size(420.0, 500.0)
                .visible(!start_hidden)
                .user_agent(USER_AGENT)
                .initialization_script(&init)
                // Mỗi lần tải xong trang (vd. ngay sau khi đăng nhập) -> lưu session cookie
                .on_page_load(move |_webview, payload| {
                    // Trang mới tải: báo lại trạng thái "đang không xem" cho trang
                    if matches!(payload.event(), tauri::webview::PageLoadEvent::Finished) {
                        push_away(&load_handle);
                        memwatch::note_page_loaded();
                    }
                    if matches!(payload.event(), tauri::webview::PageLoadEvent::Finished)
                        && !QUITTING.load(Ordering::SeqCst)
                        && !cookie_lab_mode()
                    {
                        let h = load_handle.clone();
                        std::thread::spawn(move || {
                            std::thread::sleep(Duration::from_secs(2));
                            persist_session_cookies(&h);
                        });
                    }
                })
                .on_navigation(move |url| nav_allowed(&nav_handle, url))
                // Dự phòng khi hook origin trong media.rs KHÔNG cài được (Tauri không cho biết
                // origin): chỉ micro như trước, camera bị từ chối. Bình thường hook xử lý thay.
                .on_permission_request(move |_webview, kind| {
                    let res = match kind {
                        tauri::webview::PermissionKind::Microphone => tauri::webview::PermissionResponse::Allow,
                        _ => tauri::webview::PermissionResponse::Deny,
                    };
                    if selftest() { eprintln!("[selftest] PERMISSION(fallback) {kind:?} -> {res:?}"); }
                    res
                })
                // window.open: cửa sổ cuộc gọi messenger.com trong app, còn lại -> trình duyệt
                .on_new_window(move |url, features| handle_new_window(&nw_handle, url, features))
                .on_download(move |_webview, event| {
                    match event {
                        DownloadEvent::Requested { url, destination } => {
                            // Chỉ nhận file từ chính trang Messenger (blob/data) hoặc CDN của Meta.
                            if !(host_allowed(&url) || matches!(url.scheme(), "blob" | "data")) {
                                if selftest() { eprintln!("[selftest] DOWNLOAD-DENY {url}"); }
                                return false;
                            }
                            let dir = dl_handle
                                .path()
                                .download_dir()
                                .unwrap_or_else(|_| std::env::temp_dir());
                            let suggested = destination
                                .file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                                .or_else(|| {
                                    url.path_segments()
                                        .and_then(|mut s| s.next_back().map(str::to_owned))
                                })
                                .unwrap_or_default();
                            if let Ok(mut m) = pending.lock() {
                                *destination = unique_path(&dir, &suggested, &|p| m.values().any(|v| v == p));
                                m.insert(url.to_string(), destination.clone());
                            } else {
                                *destination = unique_path(&dir, &suggested, &|_| false);
                            }
                            if selftest() { eprintln!("[selftest] DOWNLOAD {url} -> {}", destination.display()); }
                        }
                        DownloadEvent::Finished { url, path, success } => {
                            let saved = pending.lock().ok().and_then(|mut m| m.remove(url.as_str()));
                            let full = path.or(saved);
                            if success {
                                if let Some(p) = full.as_ref().filter(|p| p.is_file()) {
                                    quarantine(p);
                                }
                            }
                            let name = full
                                .as_ref()
                                .and_then(|p| p.file_name())
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or_default();
                            if selftest() { eprintln!("[selftest] DOWNLOAD-DONE success={success} {name}"); }
                            let (title, body) = if success {
                                (i18n::t("download.done.title"), i18n::tf("download.done.body", &[&name]))
                            } else {
                                (i18n::t("download.failed.title"), name)
                            };
                            notify::show(&dl_handle, title, &body);
                        }
                        _ => {}
                    }
                    true
                })
                .build()?;
            #[cfg(target_os = "macos")]
            media::install(&main_window);
            #[cfg(target_os = "macos")]
            navctx::install(&main_window);
            #[cfg(target_os = "macos")]
            keep_running_when_hidden(&main_window);
            #[cfg(target_os = "macos")]
            observe_wake(&handle);
            // Tải lại trang khi bộ nhớ quá cao và người dùng không dùng app (xem memwatch.rs)
            memwatch::start(&handle);
            // Debug: MESSBACK_FAKE_WAKE_AFTER=<giây> gửi thông báo "máy vừa thức" giả để thử đường đi native.
            #[cfg(all(debug_assertions, target_os = "macos"))]
            if let Some(secs) = std::env::var("MESSBACK_FAKE_WAKE_AFTER").ok().filter(|_| selftest()).and_then(|v| v.parse::<u64>().ok()) {
                let h = handle.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(secs));
                    let _ = h.run_on_main_thread(|| unsafe {
                        use objc2::runtime::{AnyClass, AnyObject};
                        let Some(c) = AnyClass::get(c"NSWorkspace") else { return };
                        let ws: *mut AnyObject = objc2::msg_send![c, sharedWorkspace];
                        let nc: *mut AnyObject = objc2::msg_send![ws, notificationCenter];
                        let n = objc2_foundation::NSString::from_str("NSWorkspaceDidWakeNotification");
                        let _: () = objc2::msg_send![nc, postNotificationName: &*n, object: ws];
                        eprintln!("[selftest] FAKE-WAKE posted");
                    });
                });
            }
            #[cfg(target_os = "macos")]
            // Tự kiểm tra bản mới (GitHub Releases), luôn hỏi trước khi cài
            update::start_background(&handle);
            #[cfg(debug_assertions)]
            if std::env::var("MESSBACK_SELFTEST").as_deref() == Ok("settings") {
                settings::open(&handle);
            }

            // Định kỳ lưu session cookie (phòng khi bị Force Quit / tắt máy / Quit từ Dock)
            let bg = handle.clone();
            if !cookie_lab_mode() {
                std::thread::spawn(move || {
                    let mut tick: u32 = 0;
                    loop {
                        // Mỗi 60 s (trước: 15 s). Lúc tải trang và lúc thoát vẫn lưu ngay.
                        std::thread::sleep(Duration::from_secs(if selftest() { 5 } else { 60 }));
                        if QUITTING.load(Ordering::SeqCst) { break; }
                        persist_session_cookies(&bg);
                        // ~10 phút ép ghi đĩa 1 lần: cookie server mới đặt/xoay vòng (xs...) không
                        // mất khi Force Quit / mất điện. (persist_session_cookies tự ép ghi khi
                        // vừa chuyển cookie.)
                        tick = tick.wrapping_add(1);
                        #[cfg(target_os = "macos")]
                        if tick.is_multiple_of(10) {
                            cookies::flush_to_disk(&bg);
                        }
                    }
                });
            }
            // Selftest: tự ẩn cửa sổ chính sau N giây (giống bấm nút đỏ)
            #[cfg(debug_assertions)]
            if let Some(secs) = std::env::var("MESSBACK_HIDE_AFTER").ok().filter(|_| selftest()).and_then(|v| v.parse().ok()) {
                let h = handle.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(secs));
                    eprintln!("[selftest] HIDE main window");
                    let h2 = h.clone();
                    let _ = h.run_on_main_thread(move || {
                        if let Some(w) = h2.get_webview_window("main") { let _ = w.hide(); }
                        set_away(&h2, true);
                    });
                });
            }
            // Selftest: tự gọi đường thoát của Cmd+Q sau N giây
            #[cfg(debug_assertions)]
            if let Some(secs) = std::env::var("MESSBACK_AUTOQUIT").ok().filter(|_| selftest()).and_then(|v| v.parse().ok()) {
                let h = handle.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(secs));
                    eprintln!("[selftest] AUTOQUIT");
                    graceful_quit(&h);
                });
            }
            #[cfg(all(target_os = "macos", debug_assertions))]
            if cookie_lab_mode() {
                cookie_lab(handle.clone());
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            if selftest() {
                if let WindowEvent::Destroyed = event { eprintln!("[selftest] WINDOW-DESTROYED {}", window.label()); }
            }
            if window.label() == "main" {
                if let WindowEvent::Focused(focused) = event {
                    set_away(window.app_handle(), !*focused);
                    if *focused {
                        // Quay lại app: chỉ phát "online" (không đóng kết nối), trang tự giới hạn tần suất.
                        nudge_page(window.app_handle(), "focus");
                    }
                }
            }
            if let WindowEvent::CloseRequested { api, .. } = event {
                // Cửa sổ cuộc gọi: đóng thật (kết thúc cuộc gọi)
                if window.label() != "main" {
                    return;
                }
                // Cửa sổ chính, Cmd+W / nút đỏ: ẩn và chạy ngầm
                api.prevent_close();
                let _ = window.hide();
                set_away(window.app_handle(), true);
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| match event {
            // Bấm biểu tượng Dock khi cửa sổ đang ẩn
            RunEvent::Reopen { .. } => show_main(app),
            // Mọi yêu cầu thoát chưa qua graceful_quit -> chặn lại, thoát êm
            RunEvent::ExitRequested { api, .. } if !QUITTING.load(Ordering::SeqCst) => {
                api.prevent_exit();
                graceful_quit(app);
            }
            _ => {}
        });
}

#[cfg(test)]
mod nav_tests {
    use super::{facebook_main_frame as fb, FbNav};
    use tauri::Url;

    fn u(s: &str) -> Url {
        s.parse().unwrap()
    }

    #[test]
    fn facebook_auth_pages_stay_in_app() {
        for s in [
            "https://www.facebook.com/login.php?next=https%3A%2F%2Fwww.messenger.com%2F",
            "https://www.facebook.com/login/device-based/regular/login/",
            "https://m.facebook.com/login/",
            "https://www.facebook.com/checkpoint/?next",
            "https://www.facebook.com/x/checkpoint/123/",
            "https://www.facebook.com/two_step_verification/two_factor/",
            "https://www.facebook.com/auth_platform/afad/",
            "https://www.facebook.com/recover/initiate/",
            "https://www.facebook.com/privacy/consent/user_cookie_choice/",
            "https://www.facebook.com/dialog/oauth?client_id=1",
            "https://www.facebook.com/v19.0/dialog/oauth",
            "https://www.facebook.com/logout.php",
            "https://web.facebook.com/LOGIN.PHP",
        ] {
            assert_eq!(fb(&u(s), false), FbNav::Allow, "{s}");
            assert_eq!(fb(&u(s), true), FbNav::Allow, "{s}");
        }
    }

    #[test]
    fn other_facebook_pages_leave_the_app() {
        for s in [
            "https://www.facebook.com/",
            "https://www.facebook.com/home.php",
            "https://www.facebook.com/marketplace/",
            "https://www.facebook.com/policies/",
            "https://www.facebook.com/privacy/policy",
            "https://www.facebook.com/someone.profile",
            "https://facebook.com/groups/1",
            "https://developers.facebook.com/products/messenger/",
            "https://www.facebook.com/loginx",
            "https://www.facebook.com/v1/dialog/oauth",
            "https://www.facebook.com/dialog/feed",
        ] {
            assert_eq!(fb(&u(s), false), FbNav::BackToMessenger, "{s}");
            assert_eq!(fb(&u(s), true), FbNav::Browser, "{s}");
        }
    }

    #[test]
    fn non_facebook_untouched() {
        for s in [
            "https://www.messenger.com/",
            "https://www.messenger.com/login/password/",
            "https://static.xx.fbcdn.net/x.js",
            "https://facebook.com.evil.com/",
            "https://notfacebook.com/",
            "http://www.facebook.com/",
        ] {
            assert_eq!(fb(&u(s), false), FbNav::NotFacebook, "{s}");
        }
    }
}
