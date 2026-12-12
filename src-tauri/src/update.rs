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

use tauri::AppHandle;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_updater::{Update, UpdaterExt};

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
    let result = match app.updater() {
        Ok(u) => u.check().await,
        Err(e) => Err(e),
    };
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
                    format!("Bạn đang dùng bản mới nhất ({}).", app.package_info().version),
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
                    "Không kiểm tra được cập nhật",
                    format!("Vui lòng thử lại sau.\n\n{}", truncate(&e.to_string(), 300)),
                    MessageDialogKind::Warning,
                );
            }
            BUSY.store(false, Ordering::SeqCst);
        }
    }
}

fn ask(app: AppHandle, update: Update) {
    let notes = update
        .body
        .as_deref()
        .map(|b| format!("\n\n{}", truncate(b.trim(), 600)))
        .unwrap_or_default();
    let msg = format!(
        "Bản {} đã sẵn sàng (bạn đang dùng {}).{}\n\nCập nhật ngay? Messback sẽ tự mở lại sau khi cài.",
        update.version, update.current_version, notes
    );
    show_main(&app);
    let app2 = app.clone();
    app.dialog()
        .message(msg)
        .title("Có bản Messback mới")
        .kind(MessageDialogKind::Info)
        .buttons(MessageDialogButtons::OkCancelCustom("Cập nhật".into(), "Để sau".into()))
        .show(move |yes| {
            if !yes {
                if let Ok(mut d) = DECLINED.lock() {
                    *d = Some(update.version.clone());
                }
                BUSY.store(false, Ordering::SeqCst);
                return;
            }
            tauri::async_runtime::spawn(install(app2, update));
        });
}

async fn install(app: AppHandle, update: Update) {
    crate::notify::show(&app, "Đang cập nhật Messback", &format!("Đang tải bản {}…", update.version));
    // Tải + kiểm chữ ký (minisign, public key trong tauri.conf.json) + thay app.
    match update.download_and_install(|_, _| {}, || {}).await {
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
            if auto_accept() { eprintln!("[selftest] UPDATE install-failed: {e}"); BUSY.store(false, Ordering::SeqCst); return; }
            info(
                &app,
                "Cập nhật thất bại",
                format!(
                    "Không cài được bản {}. Bạn vẫn có thể tải thủ công ở trang Releases.\n\n{}",
                    update.version,
                    truncate(&e.to_string(), 300)
                ),
                MessageDialogKind::Error,
            );
            BUSY.store(false, Ordering::SeqCst);
        }
    }
}
