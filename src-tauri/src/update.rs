//! Tự cập nhật qua GitHub Releases (tauri-plugin-updater).
//!
//! - Endpoint và public key nằm trong tauri.conf.json (plugins.updater). Plugin chỉ cài gói
//!   có chữ ký khớp public key đó -> không cài được bản giả, kể cả khi file trên mạng bị tráo.
//! - Toàn bộ chạy phía Rust; trang messenger.com KHÔNG có quyền gọi updater (capability không cấp).
//! - Luôn hỏi người dùng trước khi tải/cài. Từ chối một phiên bản thì lần kiểm tra định kỳ
//!   sau không hỏi lại bản đó (kiểm tra thủ công từ menu vẫn hỏi).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind, MessageDialogResult};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::i18n::{t, tf};
use crate::{persist_session_cookies, selftest, show_main, truncate, QUITTING};

const FIRST_CHECK: Duration = Duration::from_secs(20);
/// Vòng nền thức dậy mỗi phút để làm theo cài đặt mới ngay (bật/tắt, đổi tần suất).
const TICK: Duration = Duration::from_secs(60);

static BUSY: AtomicBool = AtomicBool::new(false);
static DECLINED: Mutex<Option<String>> = Mutex::new(None);

/// Selftest (chỉ bản debug, MESSBACK_SELFTEST=update): kiểm tra sớm và tự đồng ý cài.
fn auto_accept() -> bool {
    cfg!(debug_assertions) && std::env::var("MESSBACK_SELFTEST").as_deref() == Ok("update")
}

/// Kiểm tra lúc mở app (sau FIRST_CHECK) rồi định kỳ theo cài đặt
/// (Cài đặt → Cập nhật: bật/tắt, mỗi 1/6/12/24 giờ hoặc 1 tuần).
pub fn start_background(app: &AppHandle) {
    if selftest() && !auto_accept() {
        return;
    }
    let app = app.clone();
    if selftest() { eprintln!("[selftest] UPDATE background started"); }
    std::thread::spawn(move || {
        std::thread::sleep(if auto_accept() { Duration::from_secs(5) } else { FIRST_CHECK });
        let mut last: Option<std::time::Instant> = None;
        loop {
            let s = crate::settings::get();
            let every = Duration::from_secs(u64::from(s.update_interval_hours) * 3600);
            let due = last.is_none_or(|t| t.elapsed() >= every);
            if (s.auto_update || auto_accept()) && due {
                tauri::async_runtime::block_on(check(&app, false));
                last = Some(std::time::Instant::now());
            }
            std::thread::sleep(TICK);
        }
    });
}

// ---------- Cửa sổ tiến trình nhỏ ("Đang kiểm tra…", "Đang tải 42%", "Đang cài…") ----------
// Trang cục bộ dist/progress.html, KHÔNG có capability (không gọi được lệnh nào của app);
// app chỉ đẩy trạng thái vào bằng eval với chuỗi JSON (trang hiển thị bằng textContent).

const PROGRESS: &str = "update-progress";
/// Trạng thái hiện tại (JSON) để đẩy lại khi trang vừa tải xong.
static PROGRESS_STATE: Mutex<Option<String>> = Mutex::new(None);
/// Lúc cửa sổ hiện, để không đóng quá nhanh (tránh nháy).
static PROGRESS_SINCE: Mutex<Option<std::time::Instant>> = Mutex::new(None);
const PROGRESS_MIN: Duration = Duration::from_millis(700);

fn push_progress(w: &tauri::WebviewWindow, state: &str) {
    let _ = w.eval(format!("window.__mbProgress && window.__mbProgress({state})"));
}

/// Hiện/cập nhật cửa sổ tiến trình. `pct` = None -> thanh chạy không xác định.
fn progress(app: &AppHandle, text: &str, pct: Option<u8>) {
    let state = serde_json::json!({ "text": text, "pct": pct, "lang": crate::i18n::lang().code() }).to_string();
    if let Ok(mut s) = PROGRESS_STATE.lock() {
        *s = Some(state.clone());
    }
    if selftest() { eprintln!("[selftest] UPDATE-PROGRESS {text} {pct:?}"); }
    if let Some(w) = app.get_webview_window(PROGRESS) {
        push_progress(&w, &state);
        return;
    }
    if let Ok(mut s) = PROGRESS_SINCE.lock() {
        *s = Some(std::time::Instant::now());
    }
    // Tạo trên luồng chính. progress_close() cũng huỷ qua luồng chính, nên thứ tự
    // tạo -> huỷ luôn được giữ (hàng đợi FIFO), kể cả khi kiểm tra xong rất nhanh.
    let app2 = app.clone();
    let _ = app.run_on_main_thread(move || {
        if app2.get_webview_window(PROGRESS).is_some() {
            return;
        }
        let built = WebviewWindowBuilder::new(&app2, PROGRESS, WebviewUrl::App("progress.html".into()))
            .title(t("window.update"))
            .inner_size(380.0, 92.0)
            .resizable(false)
            .minimizable(false)
            .maximizable(false)
            .center()
            .focused(true)
            .on_navigation(|u| matches!(u.scheme(), "tauri" | "about") || u.host_str() == Some("tauri.localhost"))
            .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
            .on_permission_request(|_, _| tauri::webview::PermissionResponse::Deny)
            .on_page_load(|w, p| {
                if p.event() == PageLoadEvent::Finished {
                    if let Some(st) = PROGRESS_STATE.lock().ok().and_then(|s| s.clone()) {
                        push_progress(&w, &st);
                    }
                }
            })
            .build();
        if let Ok(w) = built {
            let _ = w.set_focus();
        }
    });
}

/// Đóng cửa sổ tiến trình (chờ cho đủ PROGRESS_MIN kể từ lúc hiện để không bị nháy).
fn progress_close(app: &AppHandle) {
    let since = PROGRESS_SINCE.lock().ok().and_then(|s| *s);
    if let Some(left) = since.and_then(|t| PROGRESS_MIN.checked_sub(t.elapsed())) {
        std::thread::sleep(left);
    }
    if let Ok(mut s) = PROGRESS_STATE.lock() {
        *s = None;
    }
    // Huỷ hẳn trên luồng chính và chờ xong, để lần progress() kế tiếp tạo cửa sổ mới
    // chứ không dùng lại cửa sổ đang đóng dở (sẽ trắng trơn).
    let (tx, rx) = std::sync::mpsc::channel();
    let app2 = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(w) = app2.get_webview_window(PROGRESS) {
            let _ = w.destroy();
        }
        let _ = tx.send(());
    });
    let _ = rx.recv_timeout(Duration::from_secs(2));
}

/// Menu "Kiểm tra cập nhật…": luôn báo kết quả.
pub fn check_manual(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move { check(&app, true).await });
}

fn info(app: &AppHandle, title: &str, msg: String, kind: MessageDialogKind) {
    app.dialog()
        .message(msg)
        .title(title)
        .kind(kind)
        .buttons(MessageDialogButtons::OkCustom("OK".into()))
        .show(|_| {});
}

async fn check(app: &AppHandle, manual: bool) {
    if QUITTING.load(Ordering::SeqCst) || BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    if selftest() { eprintln!("[selftest] UPDATE checking…"); }
    if manual {
        progress(app, t("update.checking"), None);
    }
    let result = match app.updater() {
        Ok(u) => u.check().await,
        Err(e) => Err(e),
    };
    if manual {
        progress_close(app);
    }
    match result {
        Ok(Some(update)) => {
            let declined = DECLINED.lock().ok().and_then(|d| d.clone());
            if !manual && declined.as_deref() == Some(update.version.as_str()) {
                BUSY.store(false, Ordering::SeqCst);
                return;
            }
            if auto_accept() {
                eprintln!("[selftest] UPDATE found {} -> installing", update.version);
                tauri::async_runtime::spawn(install(app.clone(), update));
                return;
            }
            ask(app.clone(), update); // ask() tự trả BUSY khi xong
        }
        Ok(None) => {
            if selftest() { eprintln!("[selftest] UPDATE none (current {})", app.package_info().version); }
            if manual {
                info(
                    app,
                    "Messback",
                    tf("update.latest", &[&app.package_info().version.to_string()]),
                    MessageDialogKind::Info,
                );
            }
            BUSY.store(false, Ordering::SeqCst);
        }
        Err(e) => {
            eprintln!("messback: kiểm tra cập nhật lỗi: {e}");
            if manual {
                info(
                    app,
                    t("update.check_failed.title"),
                    format!("{}\n\n{}", t("update.check_failed.body"), truncate(&e.to_string(), 300)),
                    MessageDialogKind::Warning,
                );
            }
            BUSY.store(false, Ordering::SeqCst);
        }
    }
}

/// Trang Releases của dự án: chỉ link bắt đầu bằng tiền tố này mới được mở từ hộp thoại.
const RELEASES: &str = "https://github.com/cvhoangpt/messback/releases/";
const MAX_LINES: usize = 8;
const MAX_LINE: usize = 120;

/// Bỏ ký tự điều khiển và ký tự đảo chiều (bidi) — notes đến từ latest.json, không có chữ ký.
fn clean_line(s: &str) -> String {
    s.chars()
        .filter(|c| {
            !c.is_control() && !matches!(*c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .filter(|c| !matches!(c, '*' | '`'))
        .collect::<String>()
        .trim()
        .to_string()
}

/// Notes của bản cập nhật -> (tóm tắt thuần văn bản, link trang phát hành).
/// CI đã tóm tắt sẵn ("What's new:" + gạch đầu dòng + "Full release notes: <link>");
/// ở đây chỉ làm sạch, giới hạn số dòng/độ dài, và tách link ra để mở bằng nút riêng.
/// Hộp thoại là NSAlert (văn bản thuần), nên không có HTML/script nào được hiển thị.
pub(crate) fn dialog_notes(body: Option<&str>, version: &str) -> (String, String) {
    let mut url = None;
    let mut lines: Vec<String> = Vec::new();
    let mut dropped = 0usize;
    for raw in body.unwrap_or_default().lines() {
        let line = clean_line(raw);
        if let Some(u) = line.split_whitespace().find(|w| w.starts_with(RELEASES)) {
            let ok = u.len() <= 200 && !u.contains("..") && u.chars().all(|c| c.is_ascii_alphanumeric() || "/._-:".contains(c));
            if ok && url.is_none() {
                url = Some(u.to_string());
            }
            continue;
        }
        if line.contains("://") {
            continue; // link khác: bỏ, không hiện
        }
        let line = line.trim_start_matches('#').trim();
        if line.is_empty() || line.to_ascii_lowercase().starts_with("what's new") {
            continue;
        }
        let line = match line.strip_prefix("- ").or_else(|| line.strip_prefix("• ")) {
            Some(rest) => format!("• {}", rest.trim()),
            None => line.to_string(),
        };
        if lines.len() >= MAX_LINES {
            dropped += 1;
            continue;
        }
        lines.push(if line.chars().count() > MAX_LINE {
            format!("{}…", line.chars().take(MAX_LINE - 1).collect::<String>().trim_end())
        } else {
            line
        });
    }
    if dropped > 0 {
        lines.push("…".into());
    }
    let url = url.unwrap_or_else(|| format!("{RELEASES}tag/v{version}"));
    (lines.join("\n"), url)
}

fn ask(app: AppHandle, update: Update) {
    let (summary, url) = dialog_notes(update.body.as_deref(), &update.version);
    let notes = if summary.is_empty() {
        String::new()
    } else {
        format!("\n\n{}\n{}", t("update.whats_new"), summary)
    };
    let msg = format!(
        "{}{}\n\n{}",
        tf("update.available.body", &[&update.version, &update.current_version]),
        notes,
        t("update.available.ask")
    );
    show_main(&app);
    let app2 = app.clone();
    let install_label = t("update.button.install").to_string();
    let notes_label = t("update.button.notes").to_string();
    app.dialog()
        .message(msg)
        .title(t("update.available.title"))
        .kind(MessageDialogKind::Info)
        .buttons(MessageDialogButtons::YesNoCancelCustom(
            install_label.clone(),
            notes_label.clone(),
            t("update.button.later").into(),
        ))
        .show_with_result(move |res| match res {
            MessageDialogResult::Custom(l) if l == install_label => {
                tauri::async_runtime::spawn(install(app2, update));
            }
            MessageDialogResult::Yes => {
                tauri::async_runtime::spawn(install(app2, update));
            }
            MessageDialogResult::Custom(l) if l == notes_label => {
                // Mở trang phát hành rồi hỏi lại, để đọc xong vẫn bấm Cập nhật được.
                if let Ok(u) = tauri::Url::parse(&url) {
                    crate::open_in_browser(&app2, &u);
                }
                ask(app2, update);
            }
            MessageDialogResult::No => {
                if let Ok(u) = tauri::Url::parse(&url) {
                    crate::open_in_browser(&app2, &u);
                }
                ask(app2, update);
            }
            _ => {
                if let Ok(mut d) = DECLINED.lock() {
                    *d = Some(update.version.clone());
                }
                BUSY.store(false, Ordering::SeqCst);
            }
        });
}

async fn install(app: AppHandle, update: Update) {
    let downloading = tf("update.downloading.body", &[&update.version]);
    progress(&app, &downloading, None);
    let (mut got, mut shown) = (0u64, None::<u8>);
    let (app_p, app_i) = (app.clone(), app.clone());
    // Tải + kiểm chữ ký (minisign, public key trong tauri.conf.json) + thay app.
    let result = update
        .download_and_install(
            move |chunk, total| {
                got += chunk as u64;
                if let Some(total) = total.filter(|t| *t > 0) {
                    let pct = (got.saturating_mul(100) / total).min(100) as u8;
                    if shown != Some(pct) {
                        shown = Some(pct);
                        progress(&app_p, &format!("{downloading} {pct}%"), Some(pct));
                    }
                }
            },
            move || progress(&app_i, t("update.installing"), None),
        )
        .await;
    match result {
        Ok(()) => {
            if selftest() { eprintln!("[selftest] UPDATE installed -> restart"); }
            let h = app.clone();
            // Lưu đăng nhập trước khi mở lại (các hàm này chặn chờ luồng chính -> chạy blocking).
            let _ = tauri::async_runtime::spawn_blocking(move || {
                persist_session_cookies(&h);
                #[cfg(target_os = "macos")]
                crate::cookies::flush_to_disk(&h);
            })
            .await;
            // Không để ExitRequested chặn lại và chuyển thành graceful_quit (sẽ không mở lại).
            QUITTING.store(true, Ordering::SeqCst);
            app.restart();
        }
        Err(e) => {
            eprintln!("messback: cài cập nhật lỗi: {e}");
            progress_close(&app);
            if auto_accept() { eprintln!("[selftest] UPDATE install-failed: {e}"); BUSY.store(false, Ordering::SeqCst); return; }
            info(
                &app,
                t("update.failed.title"),
                format!("{}\n\n{}", tf("update.failed.body", &[&update.version]), truncate(&e.to_string(), 300)),
                MessageDialogKind::Error,
            );
            BUSY.store(false, Ordering::SeqCst);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::dialog_notes;

    #[test]
    fn ci_summary_is_kept_and_link_split_out() {
        let body = "What's new:\n• Dock badge clears\n• A notification for every new message\n\nFull release notes: https://github.com/cvhoangpt/messback/releases/tag/v0.2.5";
        let (s, url) = dialog_notes(Some(body), "0.2.5");
        assert_eq!(s, "• Dock badge clears\n• A notification for every new message");
        assert_eq!(url, "https://github.com/cvhoangpt/messback/releases/tag/v0.2.5");
    }

    #[test]
    fn old_style_notes_fall_back_to_release_link() {
        let (s, url) = dialog_notes(Some("Release notes: https://github.com/cvhoangpt/messback/releases/tag/v0.2.4"), "0.2.4");
        assert_eq!(s, "");
        assert_eq!(url, "https://github.com/cvhoangpt/messback/releases/tag/v0.2.4");
        let (s, url) = dialog_notes(None, "1.0.0");
        assert_eq!(s, "");
        assert!(url.ends_with("/releases/tag/v1.0.0"));
    }

    #[test]
    fn hostile_notes_are_sanitized_and_trimmed() {
        let long = "x".repeat(500);
        let mut body = format!("### **Bold** `code`\n- {long}\nevil \u{202e}txt\u{0007}\nclick https://evil.example/phish\nhttps://github.com/cvhoangpt/messback/releases/../../evil?a=<b>\n");
        for i in 0..20 {
            body.push_str(&format!("- item {i}\n"));
        }
        let (s, url) = dialog_notes(Some(&body), "0.2.5");
        assert!(!s.contains("evil.example") && !s.contains('*') && !s.contains('`'));
        assert!(!s.contains('\u{202e}') && !s.contains('\u{0007}'));
        assert!(s.lines().all(|l| l.chars().count() <= 120));
        assert!(s.lines().count() <= 9 && s.ends_with('…'));
        assert!(s.starts_with("Bold code\n• xxx"));
        // link có ký tự lạ bị bỏ -> dùng link mặc định
        assert_eq!(url, "https://github.com/cvhoangpt/messback/releases/tag/v0.2.5");
    }
}
