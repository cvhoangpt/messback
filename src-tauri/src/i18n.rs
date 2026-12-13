//! Đa ngôn ngữ cho giao diện của chính app (menu, hộp thoại, thông báo, tiêu đề cửa sổ):
//! tiếng Việt, tiếng Anh, tiếng Pháp. Nội dung trang Messenger theo ngôn ngữ tài khoản Facebook.
//!
//! Ngôn ngữ = cài đặt `language` ("system" | "vi" | "en" | "fr"). "system" lấy ngôn ngữ ưu tiên
//! đầu tiên của macOS mà app hỗ trợ, không có thì dùng tiếng Anh.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Vi,
    En,
    Fr,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::Vi => "vi",
            Lang::En => "en",
            Lang::Fr => "fr",
        }
    }

    pub fn from_code(code: &str) -> Option<Lang> {
        let c = code.to_ascii_lowercase();
        if c.starts_with("vi") {
            Some(Lang::Vi)
        } else if c.starts_with("fr") {
            Some(Lang::Fr)
        } else if c.starts_with("en") {
            Some(Lang::En)
        } else {
            None
        }
    }
}

/// Giá trị hợp lệ của cài đặt `language`.
pub const CHOICES: [&str; 4] = ["system", "vi", "en", "fr"];

/// Ngôn ngữ ưu tiên của macOS (NSLocale.preferredLanguages), theo thứ tự.
#[cfg(target_os = "macos")]
fn system_languages() -> Vec<String> {
    use objc2_foundation::NSLocale;
    NSLocale::preferredLanguages().iter().map(|s| s.to_string()).collect()
}

#[cfg(not(target_os = "macos"))]
fn system_languages() -> Vec<String> {
    std::env::var("LANG").map(|l| vec![l]).unwrap_or_default()
}

/// Ngôn ngữ hệ thống (bỏ qua ghi đè AppleLanguages của chính app để "Theo hệ thống" đúng nghĩa).
pub fn system_lang() -> Lang {
    #[cfg(target_os = "macos")]
    {
        // Đọc từ miền chung (NSGlobalDomain) để không bị ghi đè của app ảnh hưởng.
        if let Some(list) = global_apple_languages() {
            if let Some(l) = list.iter().find_map(|c| Lang::from_code(c)) {
                return l;
            }
        }
    }
    system_languages().iter().find_map(|c| Lang::from_code(c)).unwrap_or(Lang::En)
}

#[cfg(target_os = "macos")]
fn global_apple_languages() -> Option<Vec<String>> {
    use objc2::runtime::{AnyClass, AnyObject};
    use objc2_foundation::{NSArray, NSString};
    unsafe {
        let cls = AnyClass::get(c"NSUserDefaults")?;
        let d: *mut AnyObject = objc2::msg_send![cls, standardUserDefaults];
        let dom = NSString::from_str("NSGlobalDomain");
        let dict: *mut AnyObject = objc2::msg_send![d, persistentDomainForName: &*dom];
        let dict = dict.as_ref()?;
        let key = NSString::from_str("AppleLanguages");
        let arr: *mut NSArray<NSString> = objc2::msg_send![dict, objectForKey: &*key];
        Some(arr.as_ref()?.iter().map(|s| s.to_string()).collect())
    }
}

/// Ngôn ngữ đang dùng.
pub fn lang() -> Lang {
    let pref = crate::settings::get().language;
    Lang::from_code(&pref).unwrap_or_else(system_lang)
}

/// Ghi/xoá AppleLanguages của riêng app (giống Cài đặt hệ thống → Ngôn ngữ & Vùng → Ứng dụng),
/// để các chuỗi do macOS hiện (hộp thoại xin quyền camera/micro…) theo cùng ngôn ngữ
/// sau lần mở app kế tiếp.
#[cfg(target_os = "macos")]
pub fn apply_app_language(choice: &str) {
    use objc2::runtime::{AnyClass, AnyObject};
    use objc2_foundation::{NSArray, NSString};
    unsafe {
        let Some(cls) = AnyClass::get(c"NSUserDefaults") else { return };
        let d: *mut AnyObject = objc2::msg_send![cls, standardUserDefaults];
        let key = NSString::from_str("AppleLanguages");
        match Lang::from_code(choice) {
            Some(l) => {
                let v = NSString::from_str(l.code());
                let arr = NSArray::from_slice(&[&*v]);
                let _: () = objc2::msg_send![d, setObject: &*arr, forKey: &*key];
            }
            None => {
                let _: () = objc2::msg_send![d, removeObjectForKey: &*key];
            }
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub fn apply_app_language(_choice: &str) {}

/// Chuỗi theo khoá. Khoá không có -> trả lại chính khoá (dễ thấy khi thiếu bản dịch).
pub fn t(key: &str) -> &'static str {
    let l = lang();
    for (k, vi, en, fr) in STRINGS {
        if *k == key {
            return match l {
                Lang::Vi => vi,
                Lang::En => en,
                Lang::Fr => fr,
            };
        }
    }
    Box::leak(key.to_string().into_boxed_str())
}

/// `t()` rồi thay `{0}`, `{1}`… bằng tham số.
pub fn tf(key: &str, args: &[&str]) -> String {
    let mut s = t(key).to_string();
    for (i, a) in args.iter().enumerate() {
        s = s.replace(&format!("{{{i}}}"), a);
    }
    s
}

/// (khoá, tiếng Việt, tiếng Anh, tiếng Pháp)
static STRINGS: &[(&str, &str, &str, &str)] = &[
    // --- Menu ứng dụng ---
    ("menu.about", "Giới thiệu Messback", "About Messback", "À propos de Messback"),
    ("menu.check_update", "Kiểm tra cập nhật…", "Check for Updates…", "Rechercher des mises à jour…"),
    ("menu.settings", "Cài đặt…", "Settings…", "Réglages…"),
    ("menu.autostart", "Mở khi đăng nhập", "Open at Login", "Ouvrir à la connexion"),
    ("menu.hide", "Ẩn Messback", "Hide Messback", "Masquer Messback"),
    ("menu.hide_others", "Ẩn ứng dụng khác", "Hide Others", "Masquer les autres"),
    ("menu.show_all", "Hiện tất cả", "Show All", "Tout afficher"),
    ("menu.quit", "Thoát Messback", "Quit Messback", "Quitter Messback"),
    // --- Menu Sửa ---
    ("menu.edit", "Sửa", "Edit", "Édition"),
    ("menu.undo", "Hoàn tác", "Undo", "Annuler"),
    ("menu.redo", "Làm lại", "Redo", "Rétablir"),
    ("menu.cut", "Cắt", "Cut", "Couper"),
    ("menu.copy", "Sao chép", "Copy", "Copier"),
    ("menu.paste", "Dán", "Paste", "Coller"),
    ("menu.select_all", "Chọn tất cả", "Select All", "Tout sélectionner"),
    // --- Menu Xem ---
    ("menu.view", "Xem", "View", "Présentation"),
    ("menu.reload", "Tải lại", "Reload", "Recharger"),
    ("menu.home", "Về trang chính", "Go to Home", "Aller à l’accueil"),
    ("menu.fullscreen", "Vào toàn màn hình", "Enter Full Screen", "Passer en plein écran"),
    // --- Menu Cửa sổ ---
    ("menu.window", "Cửa sổ", "Window", "Fenêtre"),
    ("menu.show_main", "Cửa sổ Messback", "Messback Window", "Fenêtre Messback"),
    ("menu.minimize", "Thu nhỏ", "Minimize", "Placer dans le Dock"),
    ("menu.zoom", "Phóng to/thu nhỏ", "Zoom", "Réduire/agrandir"),
    ("menu.close", "Đóng cửa sổ", "Close Window", "Fermer la fenêtre"),
    // --- Cửa sổ ---
    ("window.call", "Messback – Cuộc gọi", "Messback – Call", "Messback – Appel"),
    ("window.update", "Cập nhật Messback", "Messback Update", "Mise à jour de Messback"),
    ("window.settings", "Cài đặt Messback", "Messback Settings", "Réglages de Messback"),
    // --- Tắt thông báo ---
    ("mute.menu", "Tắt thông báo", "Mute Notifications", "Désactiver les notifications"),
    ("mute.menu_muted", "Thông báo: đang tắt", "Notifications: Muted", "Notifications : désactivées"),
    ("mute.for_1h", "Trong 1 giờ", "For 1 Hour", "Pendant 1 heure"),
    ("mute.for_8h", "Trong 8 giờ", "For 8 Hours", "Pendant 8 heures"),
    ("mute.forever", "Cho đến khi bật lại", "Until I Turn Them Back On", "Jusqu’à ce que je les réactive"),
    ("mute.turn_on", "Bật lại thông báo", "Turn Notifications Back On", "Réactiver les notifications"),
    ("mute.status_until", "Đã tắt đến {0}", "Muted until {0}", "Désactivées jusqu’à {0}"),
    ("mute.status_forever", "Đã tắt cho đến khi bạn bật lại", "Muted until you turn them back on", "Désactivées jusqu’à ce que vous les réactiviez"),
    // --- Tải file ---
    ("download.done.title", "Đã tải xong", "Download complete", "Téléchargement terminé"),
    ("download.done.body", "{0} đã lưu vào Downloads", "{0} was saved to Downloads", "{0} a été enregistré dans Téléchargements"),
    ("download.failed.title", "Tải file thất bại", "Download failed", "Échec du téléchargement"),
    // --- Thông báo thử ---
    ("notify.test", "Đây là thông báo thử. Thông báo đang hoạt động!", "This is a test notification. Notifications are working!", "Ceci est une notification de test. Les notifications fonctionnent !"),
    // --- Tin chưa đọc lúc mở app ---
    ("notify.unread_on_launch_one", "Bạn có 1 đoạn chat chưa đọc", "You have 1 unread chat", "Vous avez 1 conversation non lue"),
    ("notify.unread_on_launch", "Bạn có {0} đoạn chat chưa đọc", "You have {0} unread chats", "Vous avez {0} conversations non lues"),
    // --- Cập nhật ---
    ("update.latest", "Bạn đang dùng bản mới nhất ({0}).", "You’re on the latest version ({0}).", "Vous utilisez la dernière version ({0})."),
    ("update.check_failed.title", "Không kiểm tra được cập nhật", "Couldn’t check for updates", "Impossible de rechercher des mises à jour"),
    ("update.check_failed.body", "Vui lòng thử lại sau.", "Please try again later.", "Veuillez réessayer plus tard."),
    ("update.available.title", "Có bản Messback mới", "A new version of Messback is available", "Une nouvelle version de Messback est disponible"),
    ("update.available.body", "Bản {0} đã sẵn sàng (bạn đang dùng {1}).", "Version {0} is ready (you have {1}).", "La version {0} est prête (vous avez la {1})."),
    ("update.available.ask", "Cập nhật ngay? Messback sẽ tự mở lại sau khi cài.", "Update now? Messback will restart after installing.", "Mettre à jour maintenant ? Messback redémarrera après l’installation."),
    ("update.checking", "Đang kiểm tra cập nhật…", "Checking for updates…", "Recherche de mises à jour…"),
    ("update.installing", "Đang cài đặt…", "Installing…", "Installation…"),
    ("update.whats_new", "Có gì mới (tiếng Anh):", "What’s new:", "Nouveautés (en anglais) :"),
    ("update.button.notes", "Xem chi tiết", "Release Notes", "Notes de version"),
    ("update.button.install", "Cập nhật", "Update", "Mettre à jour"),
    ("update.button.later", "Để sau", "Later", "Plus tard"),
    ("update.downloading.body", "Đang tải bản {0}…", "Downloading version {0}…", "Téléchargement de la version {0}…"),
    ("update.failed.title", "Cập nhật thất bại", "Update failed", "Échec de la mise à jour"),
    ("update.failed.body", "Không cài được bản {0}. Bạn vẫn có thể tải thủ công ở trang Releases.", "Couldn’t install version {0}. You can still download it from the Releases page.", "Impossible d’installer la version {0}. Vous pouvez toujours la télécharger depuis la page Releases."),
    ("error.config_dir", "không tìm thấy thư mục cấu hình", "configuration folder not found", "dossier de configuration introuvable"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_string_is_translated() {
        for (k, vi, en, fr) in STRINGS {
            assert!(!vi.is_empty() && !en.is_empty() && !fr.is_empty(), "missing translation for {k}");
            // Các chỗ giữ chỗ {0}, {1} phải có đủ ở cả ba ngôn ngữ.
            for i in 0..3 {
                let p = format!("{{{i}}}");
                let n = [vi, en, fr].iter().filter(|s| s.contains(&p)).count();
                assert!(n == 0 || n == 3, "placeholder {p} mismatch in {k}");
            }
        }
        let mut keys: Vec<_> = STRINGS.iter().map(|s| s.0).collect();
        keys.sort();
        let n = keys.len();
        keys.dedup();
        assert_eq!(n, keys.len(), "duplicate keys");
    }

    #[test]
    fn language_codes() {
        assert_eq!(Lang::from_code("vi-VN"), Some(Lang::Vi));
        assert_eq!(Lang::from_code("fr-CA"), Some(Lang::Fr));
        assert_eq!(Lang::from_code("en-GB"), Some(Lang::En));
        assert_eq!(Lang::from_code("de-DE"), None);
        assert_eq!(Lang::from_code("system"), None);
    }
}
