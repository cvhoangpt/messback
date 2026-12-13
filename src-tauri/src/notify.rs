//! Thông báo macOS qua UNUserNotificationCenter.
//!
//! tauri-plugin-notification dùng NSUserNotification (đã bị Apple bỏ từ macOS 11) và trên
//! desktop luôn báo "đã cho phép" mà không hỏi hệ thống. Ở đây dùng API hiện đại để:
//! - đọc đúng trạng thái quyền trong Cài đặt hệ thống, xin quyền đúng cách;
//! - hiện banner cả khi Messback đang ở phía trước (delegate willPresent);
//! - bấm vào thông báo -> mở cửa sổ Messback.
//!
//! Chỉ dùng được khi chạy từ gói .app; nếu không (vd. `cargo run`) thì quay về plugin cũ.

use std::sync::mpsc;
use std::sync::OnceLock;
use std::time::Duration;

use block2::{DynBlock, RcBlock};
use objc2::rc::Retained;
use objc2::runtime::{Bool, NSObject, NSObjectProtocol};
use objc2::{define_class, msg_send, AllocAnyThread};
use objc2_foundation::{NSError, NSString};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNAuthorizationStatus, UNMutableNotificationContent, UNNotification,
    UNNotificationPresentationOptions, UNNotificationRequest, UNNotificationResponse,
    UNNotificationSettings, UNNotificationSound, UNUserNotificationCenter,
    UNUserNotificationCenterDelegate,
};
use std::ptr::NonNull;
use tauri::AppHandle;
use tauri_plugin_notification::NotificationExt;

use crate::{selftest, show_main, truncate, APP};

/// Trạng thái quyền thông báo, dạng chuỗi gửi sang trang Cài đặt.
pub fn status_name(s: UNAuthorizationStatus) -> &'static str {
    match s {
        UNAuthorizationStatus::Authorized => "authorized",
        UNAuthorizationStatus::Denied => "denied",
        UNAuthorizationStatus::NotDetermined => "notDetermined",
        UNAuthorizationStatus::Provisional => "provisional",
        UNAuthorizationStatus::Ephemeral => "ephemeral",
        _ => "unknown",
    }
}

/// UNUserNotificationCenter chỉ dùng được trong một gói .app có bundle identifier.
pub fn available() -> bool {
    static AVAIL: OnceLock<bool> = OnceLock::new();
    *AVAIL.get_or_init(|| {
        std::env::current_exe()
            .map(|p| p.to_string_lossy().contains(".app/Contents/MacOS/"))
            .unwrap_or(false)
    })
}

fn center() -> Option<Retained<UNUserNotificationCenter>> {
    available().then(UNUserNotificationCenter::currentNotificationCenter)
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "MessbackNotificationDelegate"]
    struct NotifDelegate;

    unsafe impl NSObjectProtocol for NotifDelegate {}

    unsafe impl UNUserNotificationCenterDelegate for NotifDelegate {
        /// Hiện banner + âm thanh cả khi app đang ở phía trước.
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present(
            &self,
            _center: &UNUserNotificationCenter,
            _notification: &UNNotification,
            handler: &DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            handler.call((UNNotificationPresentationOptions::Banner
                | UNNotificationPresentationOptions::List
                | UNNotificationPresentationOptions::Sound,));
        }

        /// Bấm vào thông báo -> mở cửa sổ Messback.
        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn did_receive(
            &self,
            _center: &UNUserNotificationCenter,
            _response: &UNNotificationResponse,
            handler: &DynBlock<dyn Fn()>,
        ) {
            if let Some(app) = APP.get() {
                let h = app.clone();
                let _ = app.run_on_main_thread(move || show_main(&h));
            }
            handler.call(());
        }
    }
);

/// Gắn delegate (gọi một lần lúc khởi động) và xin quyền nếu chưa từng hỏi.
pub fn init(ask_if_needed: bool) {
    let Some(c) = center() else { return };
    let delegate: Retained<NotifDelegate> = unsafe { msg_send![NotifDelegate::alloc(), init] };
    c.setDelegate(Some(objc2::runtime::ProtocolObject::from_ref(&*delegate)));
    // Center chỉ giữ tham chiếu yếu tới delegate -> giữ sống suốt đời app.
    std::mem::forget(delegate);
    if ask_if_needed && status() == "notDetermined" {
        request();
    }
}

/// Đọc trạng thái quyền hiện tại (chặn tối đa 3 giây; gọi từ luồng nền hoặc lệnh async).
pub fn status() -> &'static str {
    let Some(c) = center() else { return "unavailable" };
    let (tx, rx) = mpsc::channel();
    let block = RcBlock::new(move |s: NonNull<UNNotificationSettings>| {
        let _ = tx.send(unsafe { s.as_ref() }.authorizationStatus());
    });
    c.getNotificationSettingsWithCompletionHandler(&block);
    rx.recv_timeout(Duration::from_secs(3)).map(status_name).unwrap_or("unknown")
}

/// Xin quyền (macOS chỉ hiện hộp thoại hỏi một lần; sau đó trả ngay kết quả cũ).
pub fn request() -> bool {
    let Some(c) = center() else { return false };
    let (tx, rx) = mpsc::channel();
    let block = RcBlock::new(move |granted: Bool, _err: *mut NSError| {
        let _ = tx.send(granted.as_bool());
    });
    c.requestAuthorizationWithOptions_completionHandler(
        UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound | UNAuthorizationOptions::Badge,
        &block,
    );
    // Chờ người dùng bấm trên hộp thoại hệ thống (tối đa 2 phút).
    rx.recv_timeout(Duration::from_secs(120)).unwrap_or(false)
}

/// Hiện một thông báo. Không chặn.
/// Thông báo thường (tin nhắn, tải xong…): bỏ qua khi người dùng đang tắt thông báo.
pub fn show(app: &AppHandle, title: &str, body: &str) {
    if crate::settings::muted() {
        if selftest() { eprintln!("[selftest] NOTIFY-MUTED {}", truncate(title, 200)); }
        return;
    }
    show_always(app, title, body);
}

/// Luôn hiện (nút "Gửi thông báo thử" trong Cài đặt).
pub fn show_always(app: &AppHandle, title: &str, body: &str) {
    let title = truncate(title, 200);
    let body = truncate(body, 1000);
    if selftest() {
        eprintln!("[selftest] NOTIFY {title} | {body}");
        if std::env::var("MESSBACK_SELFTEST").as_deref() != Ok("notify") {
            return;
        }
    }
    let Some(c) = center() else {
        let _ = app.notification().builder().title(title).body(body).show();
        return;
    };
    let content = UNMutableNotificationContent::new();
    content.setTitle(&NSString::from_str(&title));
    content.setBody(&NSString::from_str(&body));
    // Cài đặt → Thông báo → Âm thanh
    if crate::settings::get().notify_sound {
        content.setSound(Some(&UNNotificationSound::defaultSound()));
    }
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let id = format!(
        "messback-{}-{}",
        std::process::id(),
        SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    );
    let req = UNNotificationRequest::requestWithIdentifier_content_trigger(
        &NSString::from_str(&id),
        &content,
        None,
    );
    let done = RcBlock::new(|err: *mut NSError| {
        if let Some(e) = unsafe { err.as_ref() } {
            eprintln!("messback: không gửi được thông báo: {}", e.localizedDescription());
        }
    });
    c.addNotificationRequest_withCompletionHandler(&req, Some(&done));
}
