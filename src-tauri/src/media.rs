//! Camera/micro cho cuộc gọi Messenger (macOS / WKWebView).
//!
//! wry nhận `webView:requestMediaCapturePermissionForOrigin:initiatedByFrame:type:decisionHandler:`
//! nhưng bỏ origin, chỉ đưa PermissionKind cho Tauri -> không phân biệt được trang nào xin quyền.
//! Ở đây thay method đó trên lớp delegate của wry bằng bản kiểm tra origin: chỉ cấp camera/micro
//! khi CẢ origin trang lẫn origin của frame xin quyền là https://(*.)messenger.com (cổng mặc định).
//! Mọi origin khác và mọi loại quyền khác -> từ chối.
//!
//! Đồng thời thêm `webViewDidClose:` (wry không có) để `window.close()` của cửa sổ cuộc gọi
//! đóng được cửa sổ đó (cửa sổ chính không bao giờ bị đóng theo cách này).

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use block2::DynBlock;
use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2_web_kit::{WKFrameInfo, WKMediaCaptureType, WKPermissionDecision, WKSecurityOrigin};

use crate::selftest;

/// Con trỏ NSWindow của cửa sổ chính (không cho webViewDidClose đóng nó).
static MAIN_NSWINDOW: AtomicUsize = AtomicUsize::new(0);
/// Hook quyền camera/micro đã cài thành công chưa.
pub static MEDIA_HOOKED: AtomicBool = AtomicBool::new(false);

/// Origin được phép dùng camera/micro: đúng https, host messenger.com hoặc *.messenger.com,
/// cổng mặc định (WebKit báo 0).
pub fn media_origin_allowed(protocol: &str, host: &str, port: isize) -> bool {
    let host = host.to_ascii_lowercase();
    protocol.eq_ignore_ascii_case("https")
        && port == 0
        && (host == "messenger.com" || host.ends_with(".messenger.com"))
}

unsafe fn origin_ok(o: *const WKSecurityOrigin) -> bool {
    let Some(o) = o.as_ref() else { return false };
    media_origin_allowed(&o.protocol().to_string(), &o.host().to_string(), o.port())
}

fn origin_str(o: *const WKSecurityOrigin) -> String {
    unsafe { o.as_ref() }
        .map(|o| unsafe { format!("{}://{}:{}", o.protocol(), o.host(), o.port()) })
        .unwrap_or_else(|| "nil".into())
}

unsafe extern "C-unwind" fn request_media_capture(
    _this: *mut AnyObject,
    _cmd: Sel,
    _webview: *mut AnyObject,
    origin: *mut WKSecurityOrigin,
    frame: *mut WKFrameInfo,
    kind: WKMediaCaptureType,
    handler: *mut DynBlock<dyn Fn(WKPermissionDecision)>,
) {
    let frame_origin = frame.as_ref().map(|f| f.securityOrigin());
    let frame_origin_ptr = frame_origin.as_deref().map_or(std::ptr::null(), |o| o as *const _);
    let media = kind == WKMediaCaptureType::Camera
        || kind == WKMediaCaptureType::Microphone
        || kind == WKMediaCaptureType::CameraAndMicrophone;
    let ok = media && origin_ok(origin) && origin_ok(frame_origin_ptr);
    let decision = if ok { WKPermissionDecision::Grant } else { WKPermissionDecision::Deny };
    if selftest() {
        eprintln!(
            "[selftest] MEDIA kind={} origin={} frame={} -> {}",
            kind.0,
            origin_str(origin),
            origin_str(frame_origin_ptr),
            if ok { "GRANT" } else { "DENY" }
        );
    }
    if let Some(h) = handler.as_ref() {
        h.call((decision,));
    }
}

unsafe extern "C-unwind" fn web_view_did_close(_this: *mut AnyObject, _cmd: Sel, webview: *mut AnyObject) {
    if webview.is_null() {
        return;
    }
    let win: *mut AnyObject = objc2::msg_send![webview, window];
    if win.is_null() || win as usize == MAIN_NSWINDOW.load(Ordering::SeqCst) {
        if selftest() { eprintln!("[selftest] DIDCLOSE ignored (main)"); }
        return;
    }
    if selftest() { eprintln!("[selftest] DIDCLOSE popup"); }
    let _: () = objc2::msg_send![win, performClose: std::ptr::null_mut::<AnyObject>()];
}

type MediaCaptureFn = unsafe extern "C-unwind" fn(
    *mut AnyObject, Sel, *mut AnyObject, *mut WKSecurityOrigin, *mut WKFrameInfo,
    WKMediaCaptureType, *mut DynBlock<dyn Fn(WKPermissionDecision)>,
);
type DidCloseFn = unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject);

/// Cài hook lên lớp UI delegate thật của webview chính (lấy từ `webView.UIDelegate`,
/// không đoán tên lớp của wry). Mọi webview của wry (kể cả cửa sổ cuộc gọi) dùng chung lớp này.
pub fn install(window: &tauri::WebviewWindow) {
    let _ = window.with_webview(|pv| unsafe {
        let wk = pv.inner() as *mut AnyObject;
        let delegate: *mut AnyObject = objc2::msg_send![wk, UIDelegate];
        let nswin: *mut AnyObject = objc2::msg_send![wk, window];
        MAIN_NSWINDOW.store(nswin as usize, Ordering::SeqCst);
        let Some(delegate) = delegate.as_ref() else {
            eprintln!("messback: webview không có UIDelegate -> camera bị từ chối");
            return;
        };
        let cls = delegate.class() as *const AnyClass as *mut AnyClass;

        let f: MediaCaptureFn = request_media_capture;
        let sel = objc2::sel!(webView:requestMediaCapturePermissionForOrigin:initiatedByFrame:type:decisionHandler:);
        // class_replaceMethod: thay nếu đã có (wry có), thêm nếu chưa.
        objc2::ffi::class_replaceMethod(cls, sel, std::mem::transmute::<MediaCaptureFn, Imp>(f), c"v@:@@@q@?".as_ptr());
        MEDIA_HOOKED.store(true, Ordering::SeqCst);

        let g: DidCloseFn = web_view_did_close;
        objc2::ffi::class_replaceMethod(
            cls,
            objc2::sel!(webViewDidClose:),
            std::mem::transmute::<DidCloseFn, Imp>(g),
            c"v@:@".as_ptr(),
        );
        if selftest() {
            eprintln!("[selftest] MEDIA-HOOK installed on {}", (*cls).name().to_string_lossy());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::media_origin_allowed as ok;

    #[test]
    fn allows_only_https_messenger() {
        assert!(ok("https", "www.messenger.com", 0));
        assert!(ok("https", "messenger.com", 0));
        assert!(ok("HTTPS", "WWW.Messenger.com", 0));
        assert!(ok("https", "edge-chat.messenger.com", 0));
    }

    #[test]
    fn denies_everything_else() {
        assert!(!ok("http", "www.messenger.com", 0));
        assert!(!ok("https", "www.messenger.com", 8443));
        assert!(!ok("https", "www.facebook.com", 0));
        assert!(!ok("https", "static.xx.fbcdn.net", 0));
        assert!(!ok("https", "evilmessenger.com", 0));
        assert!(!ok("https", "messenger.com.evil.com", 0));
        assert!(!ok("https", "", 0));
        assert!(!ok("file", "", 0));
        assert!(!ok("blob", "www.messenger.com", 0));
    }
}
