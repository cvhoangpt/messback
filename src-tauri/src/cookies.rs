//! Lưu đăng nhập Messenger qua các lần mở app (macOS / WKWebView).
//!
//! Làm trực tiếp với WKHTTPCookieStore, KHÔNG qua webview.cookies()/set_cookie() của
//! Tauri/wry vì đường đó làm hỏng cookie: crate `cookie` bỏ dấu "." đầu domain
//! (".messenger.com" -> cookie chỉ cho host "messenger.com", www.messenger.com không nhận)
//! và wry gắn HttpOnly cho cả cookie không HttpOnly.

use std::ptr::NonNull;
use std::sync::mpsc;
use std::time::Duration;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_foundation::{
    NSArray, NSDate, NSHTTPCookie, NSHTTPCookieDiscard, NSHTTPCookieExpires,
    NSHTTPCookieMaximumAge, NSHTTPCookieVersion, NSMutableCopying, NSString,
};
use objc2_web_kit::{WKHTTPCookieStore, WKWebView};
use tauri::{AppHandle, Manager};

use crate::selftest;

const KEEP_DAYS: f64 = 90.0;

pub fn is_ours(domain: &str) -> bool {
    let d = domain.trim_start_matches('.').to_ascii_lowercase();
    ["messenger.com", "facebook.com"]
        .iter()
        .any(|o| d == *o || d.ends_with(&format!(".{o}")))
}

/// Chạy `f` trên luồng chính với kho cookie của webview "main".
/// `f` nhận Sender để báo kết quả (có thể gửi muộn, từ completion handler).
/// Gọi từ luồng nền; chờ tối đa `timeout`.
pub fn with_store<T: Send + 'static>(
    app: &AppHandle,
    timeout: Duration,
    f: impl FnOnce(Retained<WKHTTPCookieStore>, mpsc::Sender<T>) + Send + 'static,
) -> Option<T> {
    let w = app.get_webview_window("main")?;
    let (tx, rx) = mpsc::channel::<T>();
    w.with_webview(move |pv| unsafe {
        let wk: &WKWebView = &*(pv.inner() as *const WKWebView);
        let store = wk.configuration().websiteDataStore().httpCookieStore();
        f(store, tx);
    })
    .ok()?;
    rx.recv_timeout(timeout).ok()
}

/// Bản sao bền (hết hạn sau KEEP_DAYS) của một session cookie, giữ nguyên mọi thuộc tính
/// khác (domain có dấu chấm, path, Secure, HttpOnly, SameSite).
fn persistent_copy(c: &NSHTTPCookie) -> Option<Retained<NSHTTPCookie>> {
    let props = c.properties()?;
    let m = props.mutableCopy();
    unsafe {
        m.removeObjectForKey(NSHTTPCookieDiscard);
        m.removeObjectForKey(NSHTTPCookieMaximumAge);
        // Version 1 (RFC 2965) bỏ qua Expires -> ép Version 0 (kiểu Netscape)
        m.insert(NSHTTPCookieVersion, &*NSString::from_str("0") as &AnyObject);
        let exp = NSDate::dateWithTimeIntervalSinceNow(KEEP_DAYS * 86400.0);
        m.insert(NSHTTPCookieExpires, &*exp as &AnyObject);
        NSHTTPCookie::cookieWithProperties(&m).filter(|nc| !nc.isSessionOnly())
    }
}

/// Đổi session cookie (không có hạn) của Messenger/Facebook thành cookie bền,
/// để đăng nhập không mất khi thoát app (kể cả khi bỏ tick "Giữ đăng nhập").
/// Trả về số cookie đã đổi; chỉ trả về khi WebKit đã xác nhận đặt xong và đã ép ghi đĩa.
pub fn persist_session_cookies(app: &AppHandle) -> usize {
    let n = convert_session_cookies(app);
    if n > 0 {
        let ok = flush_to_disk(app);
        if selftest() { eprintln!("[selftest] FLUSH ok={ok}"); }
    }
    n
}

fn convert_session_cookies(app: &AppHandle) -> usize {
    let st = selftest();
    with_store(app, Duration::from_secs(4), move |store, tx| {
        let setter = store.clone();
        let block = RcBlock::new(move |arr: NonNull<NSArray<NSHTTPCookie>>| {
            let arr = unsafe { arr.as_ref() };
            let todo: Vec<_> = arr
                .iter()
                .filter(|c| c.isSessionOnly() && is_ours(&c.domain().to_string()))
                .filter_map(|c| {
                    let nc = persistent_copy(&c);
                    if st {
                        eprintln!("[selftest] PERSIST-COOKIE {} {} ok={}", c.domain(), c.name(), nc.is_some());
                    }
                    nc
                })
                .collect();
            let n = todo.len();
            if n == 0 {
                let _ = tx.send(0);
                return;
            }
            // Đếm completion; gửi kết quả khi cái cuối cùng xong.
            let left = std::rc::Rc::new(std::cell::Cell::new(n));
            for nc in todo {
                let left = left.clone();
                let tx = tx.clone();
                let done = RcBlock::new(move || {
                    left.set(left.get() - 1);
                    if left.get() == 0 {
                        let _ = tx.send(n);
                    }
                });
                // Cùng tên/domain/path -> thay thế bản session trong kho.
                unsafe { setter.setCookie_completionHandler(&nc, Some(&done)) };
            }
        });
        unsafe { store.getAllCookies(&block) };
    })
    .unwrap_or(0)
}

/// Ép WebKit ghi kho cookie xuống đĩa ngay (~/Library/HTTPStorages/<bundle-id>.binarycookies).
/// Bình thường NetworkProcess chỉ ghi theo chu kỳ; khi app thoát nó bị kết thúc trước khi
/// kịp ghi -> cookie mới (kể cả cookie vừa chuyển thành bền) mất. Dùng SPI
/// `-[WKHTTPCookieStore _flushCookiesToDiskWithCompletionHandler:]` nếu có.
pub fn flush_to_disk(app: &AppHandle) -> bool {
    with_store(app, Duration::from_secs(3), |store, tx| unsafe {
        let sel = objc2::sel!(_flushCookiesToDiskWithCompletionHandler:);
        let responds: bool = objc2::msg_send![&*store, respondsToSelector: sel];
        if !responds {
            let _ = tx.send(false);
            return;
        }
        let done = RcBlock::new(move || {
            let _ = tx.send(true);
        });
        let _: () = objc2::msg_send![&*store, _flushCookiesToDiskWithCompletionHandler: &*done];
    })
    .unwrap_or(false)
}

/// Danh sách (tên, domain, session?) của cookie có tên bắt đầu bằng `prefix` (để test).
#[cfg(debug_assertions)]
pub fn list(app: &AppHandle, prefix: &'static str) -> Vec<(String, String, bool)> {
    with_store(app, Duration::from_secs(3), move |store, tx| {
        let block = RcBlock::new(move |arr: NonNull<NSArray<NSHTTPCookie>>| {
            let v = unsafe { arr.as_ref() }
                .iter()
                .filter(|c| c.name().to_string().starts_with(prefix))
                .map(|c| (c.name().to_string(), c.domain().to_string(), c.isSessionOnly()))
                .collect();
            let _ = tx.send(v);
        });
        unsafe { store.getAllCookies(&block) };
    })
    .unwrap_or_default()
}

/// Selftest: tạo session cookie thẳng trong kho (giống Set-Cookie của server cho
/// c_user/xs khi bỏ tick "Giữ đăng nhập"): một cookie domain, một cookie host-only.
#[cfg(debug_assertions)]
pub fn make_session_cookies(app: &AppHandle) -> bool {
    use objc2_foundation::{
        NSHTTPCookieDomain, NSHTTPCookieName, NSHTTPCookiePath, NSHTTPCookieSecure,
        NSHTTPCookieValue, NSMutableDictionary,
    };
    with_store(app, Duration::from_secs(3), |store, tx| {
        let specs = [("mb_nat_dom", ".messenger.com"), ("mb_nat_host", "www.messenger.com")];
        let left = std::rc::Rc::new(std::cell::Cell::new(specs.len()));
        for (name, domain) in specs {
            let d: Retained<NSMutableDictionary<NSString, AnyObject>> = NSMutableDictionary::new();
            let t = NSString::from_str("TRUE");
            unsafe {
                d.insert(NSHTTPCookieName, &*NSString::from_str(name) as &AnyObject);
                d.insert(NSHTTPCookieValue, &*NSString::from_str("1") as &AnyObject);
                d.insert(NSHTTPCookieDomain, &*NSString::from_str(domain) as &AnyObject);
                d.insert(NSHTTPCookiePath, &*NSString::from_str("/") as &AnyObject);
                d.insert(NSHTTPCookieSecure, &*t as &AnyObject);
                d.insert(NSHTTPCookieDiscard, &*t as &AnyObject);
                d.insert(&*NSString::from_str("HttpOnly"), &*t as &AnyObject);
                let Some(c) = NSHTTPCookie::cookieWithProperties(&d) else { continue };
                let left = left.clone();
                let tx = tx.clone();
                let done = RcBlock::new(move || {
                    left.set(left.get() - 1);
                    if left.get() == 0 {
                        let _ = tx.send(true);
                    }
                });
                store.setCookie_completionHandler(&c, Some(&done));
            }
        }
    })
    .unwrap_or(false)
}

/// Selftest: xoá mọi cookie thử nghiệm (tên bắt đầu bằng "mb_").
#[cfg(debug_assertions)]
pub fn clean_test_cookies(app: &AppHandle) -> usize {
    with_store(app, Duration::from_secs(3), |store, tx| {
        let deleter = store.clone();
        let block = RcBlock::new(move |arr: NonNull<NSArray<NSHTTPCookie>>| {
            let mut n = 0;
            for c in unsafe { arr.as_ref() }.iter() {
                if c.name().to_string().starts_with("mb_") {
                    unsafe { deleter.deleteCookie_completionHandler(&c, None) };
                    n += 1;
                }
            }
            let _ = tx.send(n);
        });
        unsafe { store.getAllCookies(&block) };
    })
    .unwrap_or(0)
}

