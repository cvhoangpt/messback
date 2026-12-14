//! Bối cảnh của lần điều hướng đang được quyết định: main frame hay iframe, người dùng bấm link
//! hay trang/server tự chuyển, và webview nào. Tauri/wry chỉ đưa URL cho `on_navigation`, nên
//! bọc phương thức `webView:decidePolicyForNavigationAction:decisionHandler:` của delegate
//! điều hướng (lớp của wry, dùng chung cho mọi webview): ghi bối cảnh vào biến thread-local,
//! gọi hàm gốc của wry (hàm này gọi `on_navigation` ngay, cùng luồng), rồi xoá bối cảnh.

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use block2::DynBlock;
use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, Sel};

use crate::selftest;

#[derive(Clone, Copy, Debug)]
pub struct NavCtx {
    /// Điều hướng của main frame (không phải iframe).
    pub main_frame: bool,
    /// Người dùng bấm link (WKNavigationTypeLinkActivated).
    pub user_link: bool,
    /// WKWebView thực hiện điều hướng.
    pub webview: usize,
}

thread_local! {
    static CTX: Cell<Option<NavCtx>> = const { Cell::new(None) };
}

static HOOKED: AtomicBool = AtomicBool::new(false);
static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static MAIN_WEBVIEW: AtomicUsize = AtomicUsize::new(0);

/// Bối cảnh của điều hướng đang xét (None nếu hook không cài được).
pub fn current() -> Option<NavCtx> {
    CTX.with(|c| c.get())
}

/// Điều hướng đang xét có phải của webview cửa sổ chính không.
pub fn is_main_webview(ctx: &NavCtx) -> bool {
    ctx.webview != 0 && ctx.webview == MAIN_WEBVIEW.load(Ordering::SeqCst)
}

type DecideFn = unsafe extern "C-unwind" fn(
    *mut AnyObject, Sel, *mut AnyObject, *mut AnyObject, *mut DynBlock<dyn Fn(isize)>,
);

/// WKNavigationTypeLinkActivated
const LINK_ACTIVATED: isize = 0;

unsafe extern "C-unwind" fn decide_policy(
    this: *mut AnyObject,
    cmd: Sel,
    webview: *mut AnyObject,
    action: *mut AnyObject,
    handler: *mut DynBlock<dyn Fn(isize)>,
) {
    let orig = ORIGINAL.load(Ordering::SeqCst);
    let ctx = action.as_ref().map(|a| {
        let frame: *mut AnyObject = objc2::msg_send![a, targetFrame];
        // targetFrame nil = mở cửa sổ mới (đã do on_new_window xử lý) -> coi như main frame
        let main_frame = match frame.as_ref() {
            Some(f) => {
                let b: Bool = objc2::msg_send![f, isMainFrame];
                b.as_bool()
            }
            None => true,
        };
        let kind: isize = objc2::msg_send![a, navigationType];
        NavCtx { main_frame, user_link: kind == LINK_ACTIVATED, webview: webview as usize }
    });
    CTX.with(|c| c.set(ctx));
    if orig != 0 {
        let f: DecideFn = std::mem::transmute::<usize, DecideFn>(orig);
        f(this, cmd, webview, action, handler);
    } else if let Some(h) = handler.as_ref() {
        h.call((1,)); // WKNavigationActionPolicyAllow (không có hàm gốc: không bao giờ xảy ra)
    }
    CTX.with(|c| c.set(None));
}

/// Cài một lần (lớp delegate của wry dùng chung cho mọi webview) và ghi nhớ webview chính.
pub fn install(window: &tauri::WebviewWindow) {
    let _ = window.with_webview(|pv| unsafe {
        let wk = pv.inner() as *mut AnyObject;
        MAIN_WEBVIEW.store(wk as usize, Ordering::SeqCst);
        if HOOKED.swap(true, Ordering::SeqCst) {
            return;
        }
        let delegate: *mut AnyObject = objc2::msg_send![wk, navigationDelegate];
        let Some(delegate) = delegate.as_ref() else {
            eprintln!("messback: webview không có navigationDelegate -> không phân biệt được main frame");
            HOOKED.store(false, Ordering::SeqCst);
            return;
        };
        let cls = delegate.class() as *const AnyClass as *mut AnyClass;
        let sel = objc2::sel!(webView:decidePolicyForNavigationAction:decisionHandler:);
        let method = objc2::ffi::class_getInstanceMethod(cls, sel);
        if method.is_null() {
            eprintln!("messback: không tìm thấy decidePolicyForNavigationAction");
            HOOKED.store(false, Ordering::SeqCst);
            return;
        }
        let f: DecideFn = decide_policy;
        let prev = objc2::ffi::method_setImplementation(method as *mut _, std::mem::transmute::<DecideFn, Imp>(f));
        ORIGINAL.store(prev.map_or(0, |p| p as usize), Ordering::SeqCst);
        if selftest() {
            eprintln!("[selftest] NAVCTX-HOOK installed on {}", (*cls).name().to_string_lossy());
        }
    });
}
