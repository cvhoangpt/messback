//! Cài đặt người dùng + cửa sổ "Cài đặt" (trang cục bộ dist/settings.html).
//!
//! Lưu ở ~/Library/Application Support/<bundle-id>/settings.json.
//! Các lệnh ở đây chỉ dành cho cửa sổ "settings": capability `settings` chỉ cấp cho cửa sổ
//! đó (trang cục bộ, không có remote URL) và mỗi lệnh tự kiểm tra lại nhãn cửa sổ gọi tới.
//! Trang messenger.com (cửa sổ "main") không gọi được lệnh nào trong file này.

use std::sync::RwLock;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, Webview};

use crate::{selftest, truncate};

pub const LABEL: &str = "settings";
/// Các mức tần suất kiểm tra cập nhật cho phép (giờ).
pub const INTERVALS: [u32; 5] = [1, 6, 12, 24, 168];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    /// Tự kiểm tra bản mới (vẫn luôn hỏi trước khi cài).
    pub auto_update: bool,
    /// Bao lâu kiểm tra một lần (giờ), một trong INTERVALS.
    pub update_interval_hours: u32,
    /// Phát âm thanh khi có thông báo.
    pub notify_sound: bool,
    /// Hiện số tin chưa đọc trên icon Dock.
    pub dock_badge: bool,
    /// Ngôn ngữ giao diện của app: "system" | "vi" | "en" | "fr".
    pub language: String,
    /// Tắt thông báo đến thời điểm này (giây Unix). 0 = không tắt, MUTE_FOREVER = đến khi bật lại.
    /// Chỉ đổi qua set_mute() (menu hoặc lệnh notif_mute), settings_set giữ nguyên giá trị này.
    pub mute_until: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            auto_update: true,
            update_interval_hours: 6,
            notify_sound: true,
            dock_badge: true,
            language: "system".into(),
            mute_until: 0,
        }
    }
}

impl Settings {
    fn sanitized(mut self) -> Self {
        if !INTERVALS.contains(&self.update_interval_hours) {
            self.update_interval_hours = 6;
        }
        if !crate::i18n::CHOICES.contains(&self.language.as_str()) {
            self.language = "system".into();
        }
        self
    }
}

static CURRENT: RwLock<Option<Settings>> = RwLock::new(None);

fn path(app: &AppHandle) -> Option<std::path::PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join("settings.json"))
}

/// Nạp từ đĩa (gọi lúc khởi động). File hỏng/không có -> mặc định.
pub fn load(app: &AppHandle) {
    let s = path(app)
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|b| serde_json::from_slice::<Settings>(&b).ok())
        .unwrap_or_default()
        .sanitized();
    if let Ok(mut c) = CURRENT.write() {
        *c = Some(s);
    }
}

pub fn get() -> Settings {
    CURRENT.read().ok().and_then(|c| c.clone()).unwrap_or_default()
}

fn save(app: &AppHandle, s: &Settings) -> Result<(), String> {
    let p = path(app).ok_or(crate::i18n::t("error.config_dir"))?;
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(s).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &p).map_err(|e| e.to_string())
}

/// Mở (hoặc đưa lên trước) cửa sổ Cài đặt.
pub fn open(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let built = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("settings.html".into()))
        .title(crate::i18n::t("window.settings"))
        .inner_size(480.0, 680.0)
        .resizable(false)
        .minimizable(false)
        .maximizable(false)
        .center()
        // Trang cục bộ: chỉ được ở lại trong chính app, không đi đâu khác.
        .on_navigation(|u| matches!(u.scheme(), "tauri" | "about") || u.host_str() == Some("tauri.localhost"))
        .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
        .on_permission_request(|_, _| tauri::webview::PermissionResponse::Deny)
        .on_document_title_changed(|_, t| {
            if selftest() { eprintln!("[selftest] SETTINGS-TITLE {t}"); }
        })
        .build();
    // Selftest (MESSBACK_SELFTEST=settings): gọi thử các lệnh từ chính cửa sổ Cài đặt,
    // trả kết quả qua document.title.
    #[cfg(debug_assertions)]
    if std::env::var("MESSBACK_SELFTEST").as_deref() == Ok("settings") {
        if let Some(w) = app.get_webview_window(LABEL) {
            let _ = w.eval(r#"setTimeout(async () => {
              const inv = (c, a) => window.__TAURI_INTERNALS__.invoke(c, a);
              const r = {};
              try { r.get = await inv("settings_get"); } catch (e) { r.get = "ERR " + e; }
              try { r.set = await inv("settings_set", { settings: { auto_update: false, update_interval_hours: 999, notify_sound: false, dock_badge: false, language: "xx" } }); } catch (e) { r.set = "ERR " + e; }
              try { r.status = await inv("notif_status"); } catch (e) { r.status = "ERR " + e; }
              try { await inv("notif_test"); r.test = "ok"; } catch (e) { r.test = "ERR " + e; }
              try { await inv("notif_open_system_settings"); r.open = "ok"; } catch (e) { r.open = "ERR " + e; }
              try { const m = await inv("notif_mute", { mode: "8h" }); r.mute = m.muted + " " + m.mute_text + " | ui=" + document.getElementById("mute").selectedOptions[0].textContent; } catch (e) { r.mute = "ERR " + e; }
              try { const k = await inv("settings_set", { settings: { auto_update: true, update_interval_hours: 6, notify_sound: true, dock_badge: true, language: "system", mute_until: 0 } }); r.keepMute = k.mute_until > 0; } catch (e) { r.keepMute = "ERR " + e; }
              try { await inv("notif_mute", { mode: "bogus" }); r.muteBad = "ACCEPTED(FAIL)"; } catch (e) { r.muteBad = "rejected"; }
              try { r.unmute = (await inv("notif_mute", { mode: "off" })).muted; } catch (e) { r.unmute = "ERR " + e; }
              try { await inv("notify", { title: "x", body: "y" }); r.notify = "ALLOWED(FAIL)"; } catch (e) { r.notify = "denied"; }
              try { await inv("plugin:opener|open_url", { url: "https://example.com" }); r.opener = "ALLOWED(FAIL)"; } catch (e) { r.opener = "denied"; }
              r.toggles = [document.getElementById("nsound").checked, document.getElementById("nbadge").checked].join(",");
              try { r.fr = (await inv("settings_set", { settings: { auto_update: true, update_interval_hours: 6, notify_sound: true, dock_badge: true, language: "fr" } })).language; r.frlang = (await inv("settings_get")).lang; } catch (e) { r.fr = "ERR " + e; }
              r.ui = document.getElementById("ntext").textContent + " | " + document.getElementById("version").textContent;
              try { r.restore = await inv("settings_set", { settings: { auto_update: true, update_interval_hours: 6, notify_sound: true, dock_badge: true, language: "system" } }); } catch (e) { r.restore = "ERR " + e; }
              document.title = "RESULT " + JSON.stringify(r);
            }, 1500);"#);
        }
    }
    if let Err(e) = built {
        eprintln!("messback: không mở được cửa sổ Cài đặt: {e}");
    }
}

fn only_settings(webview: &Webview) -> Result<(), String> {
    if webview.label() == LABEL {
        Ok(())
    } else {
        if selftest() {
            eprintln!("[selftest] SETTINGS-CMD refused from {}", webview.label());
        }
        Err("not allowed".into())
    }
}

#[derive(Serialize)]
pub struct Info {
    version: String,
    settings: Settings,
    intervals: Vec<u32>,
    /// Ngôn ngữ đang dùng thật sự ("vi" | "en" | "fr") sau khi xét "system".
    lang: &'static str,
    /// Ngôn ngữ của macOS (để ghi "Theo hệ thống (…)").
    system_lang: &'static str,
    /// Đang tắt thông báo và mô tả ("Đã tắt đến 14:30"…), đã dịch.
    muted: bool,
    mute_text: Option<String>,
}

#[tauri::command]
pub fn settings_get(app: AppHandle, webview: Webview) -> Result<Info, String> {
    only_settings(&webview)?;
    Ok(Info {
        version: app.package_info().version.to_string(),
        settings: get(),
        intervals: INTERVALS.to_vec(),
        lang: crate::i18n::lang().code(),
        system_lang: crate::i18n::system_lang().code(),
        muted: muted(),
        mute_text: mute_text(),
    })
}

#[tauri::command]
pub fn settings_set(app: AppHandle, webview: Webview, settings: Settings) -> Result<Settings, String> {
    only_settings(&webview)?;
    let mut s = settings.sanitized();
    s.mute_until = get().mute_until; // đổi qua notif_mute, không qua đây
    save(&app, &s)?;
    let lang_changed = get().language != s.language;
    if let Ok(mut c) = CURRENT.write() {
        *c = Some(s.clone());
    }
    if lang_changed {
        // Menu, tiêu đề cửa sổ Cài đặt và các hộp thoại sau đó dùng ngôn ngữ mới ngay;
        // chuỗi do macOS hiện (xin quyền camera/micro) theo ngôn ngữ mới từ lần mở app sau.
        crate::i18n::apply_app_language(&s.language);
        crate::rebuild_menu(&app);
        let _ = webview.window().set_title(crate::i18n::t("window.settings"));
        if selftest() {
            eprintln!(
                "[selftest] LANG -> {} | menu.quit={} | window={}",
                crate::i18n::lang().code(),
                crate::i18n::t("menu.quit"),
                crate::i18n::t("window.settings")
            );
        }
    }
    // Áp dụng ngay số đếm Dock (bật/tắt) mà không cần chờ tin mới.
    crate::apply_badge(&app);
    Ok(s)
}

#[tauri::command]
pub async fn update_check_now(app: AppHandle, webview: Webview) -> Result<(), String> {
    only_settings(&webview)?;
    crate::update::check_manual(&app);
    Ok(())
}

/// "authorized" | "denied" | "notDetermined" | "provisional" | "ephemeral" | "unavailable" | "unknown"
#[tauri::command]
pub async fn notif_status(webview: Webview) -> Result<String, String> {
    only_settings(&webview)?;
    Ok(tauri::async_runtime::spawn_blocking(crate::notify::status)
        .await
        .map_err(|e| e.to_string())?
        .to_string())
}

/// Xin quyền (chỉ có hộp thoại hệ thống ở lần đầu), trả về trạng thái sau đó.
#[tauri::command]
pub async fn notif_request(webview: Webview) -> Result<String, String> {
    only_settings(&webview)?;
    Ok(tauri::async_runtime::spawn_blocking(|| {
        crate::notify::request();
        crate::notify::status()
    })
    .await
    .map_err(|e| e.to_string())?
    .to_string())
}

#[tauri::command]
pub fn notif_test(app: AppHandle, webview: Webview) -> Result<(), String> {
    only_settings(&webview)?;
    crate::notify::show_always(&app, "Messback", crate::i18n::t("notify.test"));
    Ok(())
}

/// Mở Cài đặt hệ thống → Thông báo → Messback.
#[tauri::command]
pub fn notif_open_system_settings(app: AppHandle, webview: Webview) -> Result<(), String> {
    only_settings(&webview)?;
    use tauri_plugin_opener::OpenerExt;
    let id = &app.config().identifier;
    let url = format!(
        "x-apple.systempreferences:com.apple.Notifications-Settings.extension?id={}",
        truncate(id, 100)
    );
    if selftest() {
        eprintln!("[selftest] OPEN-SETTINGS {url}");
        return Ok(());
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

// ---------- Tắt thông báo (Mute) ----------

pub const MUTE_FOREVER: u64 = u64::MAX;
/// Các lựa chọn: (mã, số giờ; 0 = tắt mute, None = đến khi bật lại)
pub const MUTE_CHOICES: [(&str, Option<u64>); 4] = [("off", Some(0)), ("1h", Some(1)), ("8h", Some(8)), ("forever", None)];

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn is_muted(until: u64, now: u64) -> bool {
    until == MUTE_FOREVER || until > now
}

/// Đang tắt thông báo tin nhắn? (số đếm Dock vẫn chạy bình thường)
pub fn muted() -> bool {
    is_muted(get().mute_until, now_secs())
}

/// "Đã tắt đến <giờ>" / "Đã tắt cho đến khi bạn bật lại", hoặc None nếu không tắt.
pub fn mute_text() -> Option<String> {
    let until = get().mute_until;
    if !is_muted(until, now_secs()) {
        return None;
    }
    Some(if until == MUTE_FOREVER {
        crate::i18n::t("mute.status_forever").to_string()
    } else {
        crate::i18n::tf("mute.status_until", &[&format_time(until)])
    })
}

/// Giờ theo kiểu của ngôn ngữ app, kèm "hôm nay/ngày mai" (NSDateFormatter, relative).
#[cfg(target_os = "macos")]
fn format_time(secs: u64) -> String {
    use objc2::runtime::{AnyClass, AnyObject, Bool};
    use objc2_foundation::NSString;
    unsafe {
        let (Some(fc), Some(dc), Some(lc)) =
            (AnyClass::get(c"NSDateFormatter"), AnyClass::get(c"NSDate"), AnyClass::get(c"NSLocale"))
        else {
            return secs.to_string();
        };
        let f: *mut AnyObject = objc2::msg_send![fc, new];
        let Some(f) = f.as_ref() else { return secs.to_string() };
        let id = NSString::from_str(crate::i18n::lang().code());
        let loc: *mut AnyObject = objc2::msg_send![lc, localeWithLocaleIdentifier: &*id];
        let _: () = objc2::msg_send![f, setLocale: loc];
        let d: *mut AnyObject = objc2::msg_send![dc, dateWithTimeIntervalSince1970: secs as f64];
        // Hôm nay: chỉ giờ ("19:54"); ngày khác: kèm ngày tương đối ("ngày mai 02:54").
        let cal_cls = AnyClass::get(c"NSCalendar");
        let today = cal_cls.is_some_and(|c| {
            let cal: *mut AnyObject = objc2::msg_send![c, currentCalendar];
            let b: Bool = objc2::msg_send![cal, isDateInToday: d];
            b.as_bool()
        });
        let _: () = objc2::msg_send![f, setDateStyle: if today { 0usize } else { 2usize }];
        let _: () = objc2::msg_send![f, setTimeStyle: 1usize]; // short
        let _: () = objc2::msg_send![f, setDoesRelativeDateFormatting: Bool::YES];
        let s: *mut NSString = objc2::msg_send![f, stringFromDate: d];
        let out = s.as_ref().map(|s| s.to_string()).unwrap_or_default();
        let _: () = objc2::msg_send![f, release];
        out
    }
}

#[cfg(not(target_os = "macos"))]
fn format_time(secs: u64) -> String {
    secs.to_string()
}

/// Đặt chế độ tắt thông báo: "off" | "1h" | "8h" | "forever". Lưu, dựng lại menu,
/// báo cửa sổ Cài đặt (nếu đang mở) và hẹn giờ cập nhật lại khi hết hạn.
pub fn set_mute(app: &AppHandle, mode: &str) -> Result<Settings, String> {
    let (_, hours) = MUTE_CHOICES.iter().find(|(m, _)| *m == mode).ok_or("invalid mode")?;
    let until = match hours {
        Some(0) => 0,
        Some(h) => now_secs() + h * 3600,
        None => MUTE_FOREVER,
    };
    let mut s = get();
    s.mute_until = until;
    save(app, &s)?;
    if let Ok(mut c) = CURRENT.write() {
        *c = Some(s.clone());
    }
    if selftest() { eprintln!("[selftest] MUTE {mode} until={until} muted={}", muted()); }
    mute_changed(app);
    watch_mute_expiry(app);
    Ok(s)
}

fn mute_changed(app: &AppHandle) {
    crate::rebuild_menu(app);
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.eval("window.__mbMuteChanged && window.__mbMuteChanged()");
    }
}

/// Khi hết hạn tắt thông báo: dựng lại menu / cửa sổ Cài đặt để hiện đúng trạng thái.
/// Kiểm tra theo đồng hồ thật mỗi phút (máy ngủ thì thread::sleep không tính giờ).
pub fn watch_mute_expiry(app: &AppHandle) {
    let until = get().mute_until;
    if until == 0 || until == MUTE_FOREVER || until <= now_secs() {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || loop {
        let now = now_secs();
        if get().mute_until != until {
            return; // đã đổi chế độ, hẹn giờ khác lo
        }
        if now >= until {
            mute_changed(&app);
            return;
        }
        std::thread::sleep(std::time::Duration::from_secs((until - now).min(60)));
    });
}

#[tauri::command]
pub fn notif_mute(app: AppHandle, webview: Webview, mode: String) -> Result<Info, String> {
    only_settings(&webview)?;
    set_mute(&app, &mode)?;
    settings_get(app, webview)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_file_gets_new_defaults() {
        let s: Settings = serde_json::from_str(r#"{"auto_update":false,"update_interval_hours":24}"#).unwrap();
        assert_eq!(s, Settings { auto_update: false, update_interval_hours: 24, notify_sound: true, dock_badge: true, language: "system".into(), mute_until: 0 });
    }

    #[test]
    fn invalid_interval_is_sanitized() {
        let s = Settings { update_interval_hours: 999, language: "de".into(), ..Default::default() }.sanitized();
        assert_eq!(s.update_interval_hours, 6);
        assert_eq!(s.language, "system");
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s, Settings::default());
    }

    #[test]
    fn mute_states() {
        use super::{is_muted, MUTE_FOREVER};
        assert!(!is_muted(0, 1_000));
        assert!(is_muted(MUTE_FOREVER, 1_000));
        assert!(is_muted(2_000, 1_000));
        assert!(!is_muted(1_000, 1_000));
        assert!(!is_muted(500, 1_000));
        // file cũ không có mute_until -> không tắt
        let s: super::Settings = serde_json::from_str(r#"{"auto_update":true}"#).unwrap();
        assert_eq!(s.mute_until, 0);
    }
}
