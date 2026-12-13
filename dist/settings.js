// Cửa sổ Cài đặt (trang cục bộ). Chỉ cửa sổ này được gọi các lệnh settings_* / notif_*.
(() => {
  const invoke = (cmd, args) => window.__TAURI_INTERNALS__.invoke(cmd, args);
  const $ = (id) => document.getElementById(id);

  // --- Bản dịch (vi / en / fr) ---
  const I18N = {
    vi: {
      mute: "Tắt thông báo", muteOff: "Không", mute1h: "Trong 1 giờ", mute8h: "Trong 8 giờ", muteForever: "Cho đến khi bật lại",
      muteBadge: "Số tin chưa đọc trên Dock vẫn được cập nhật.",
      general: "Chung", language: "Ngôn ngữ", system: "Theo hệ thống",
      updates: "Cập nhật", autoUpdate: "Tự động kiểm tra bản mới", checkEvery: "Kiểm tra",
      every1: "Mỗi giờ", everyN: "Mỗi {n} giờ", every168: "Mỗi tuần",
      version: "Phiên bản hiện tại: {v}", checkNow: "Kiểm tra ngay",
      updateHint: "Messback luôn hỏi bạn trước khi tải và cài bản mới.",
      notifications: "Thông báo", permission: "Quyền gửi thông báo", checking: "Đang kiểm tra…",
      sendTest: "Gửi thông báo thử", sound: "Phát âm thanh", badge: "Số tin chưa đọc trên Dock",
      notifHint: "Kiểu banner và thông báo trên màn hình khoá chỉnh trong Cài đặt hệ thống → Thông báo → Messback.",
      saved: "Đã lưu", saveFailed: "Không lưu được: ", testSent: "Đã gửi thông báo thử",
      allow: "Cho phép thông báo", openSystem: "Mở Cài đặt hệ thống",
      st_authorized: "Đã cho phép", st_provisional: "Cho phép tạm (âm thầm)", st_ephemeral: "Đã cho phép (tạm thời)",
      st_denied: "Đang bị tắt", st_notDetermined: "Chưa cấp quyền", st_unavailable: "Không kiểm tra được", st_unknown: "Không rõ",
      h_provisional: "Thông báo chỉ vào Trung tâm thông báo, không hiện banner.",
      h_denied: "Bật lại trong Cài đặt hệ thống để nhận thông báo tin nhắn.",
      h_notDetermined: "macOS sẽ hỏi bạn một lần.",
      h_unavailable: "Chỉ kiểm tra được khi chạy Messback từ thư mục Applications.",
      langNote: "Hộp thoại xin quyền của macOS đổi ngôn ngữ từ lần mở Messback sau.",
      error: "Lỗi: ",
    },
    en: {
      mute: "Mute notifications", muteOff: "Off", mute1h: "For 1 hour", mute8h: "For 8 hours", muteForever: "Until I turn them back on",
      muteBadge: "The unread count on the Dock icon keeps updating.",
      general: "General", language: "Language", system: "System default",
      updates: "Updates", autoUpdate: "Automatically check for updates", checkEvery: "Check",
      every1: "Every hour", everyN: "Every {n} hours", every168: "Every week",
      version: "Current version: {v}", checkNow: "Check Now",
      updateHint: "Messback always asks before downloading and installing an update.",
      notifications: "Notifications", permission: "Notification permission", checking: "Checking…",
      sendTest: "Send Test Notification", sound: "Play sound", badge: "Unread count on Dock icon",
      notifHint: "Banner style and Lock Screen options are in System Settings → Notifications → Messback.",
      saved: "Saved", saveFailed: "Couldn’t save: ", testSent: "Test notification sent",
      allow: "Allow Notifications", openSystem: "Open System Settings",
      st_authorized: "Allowed", st_provisional: "Delivered quietly", st_ephemeral: "Allowed (temporary)",
      st_denied: "Turned off", st_notDetermined: "Not allowed yet", st_unavailable: "Can’t check", st_unknown: "Unknown",
      h_provisional: "Notifications go to Notification Center only, without banners.",
      h_denied: "Turn them back on in System Settings to get message notifications.",
      h_notDetermined: "macOS will ask you once.",
      h_unavailable: "Only available when Messback runs from the Applications folder.",
      langNote: "macOS permission prompts switch language the next time Messback opens.",
      error: "Error: ",
    },
    fr: {
      mute: "Désactiver les notifications", muteOff: "Non", mute1h: "Pendant 1 heure", mute8h: "Pendant 8 heures", muteForever: "Jusqu’à ce que je les réactive",
      muteBadge: "La pastille de messages non lus sur le Dock continue d’être mise à jour.",
      general: "Général", language: "Langue", system: "Langue du système",
      updates: "Mises à jour", autoUpdate: "Rechercher automatiquement les mises à jour", checkEvery: "Vérifier",
      every1: "Toutes les heures", everyN: "Toutes les {n} heures", every168: "Chaque semaine",
      version: "Version actuelle : {v}", checkNow: "Vérifier maintenant",
      updateHint: "Messback vous demande toujours avant de télécharger et d’installer une mise à jour.",
      notifications: "Notifications", permission: "Autorisation des notifications", checking: "Vérification…",
      sendTest: "Envoyer une notification de test", sound: "Émettre un son", badge: "Pastille de messages non lus sur le Dock",
      notifHint: "Le style des bannières et l’écran verrouillé se règlent dans Réglages Système → Notifications → Messback.",
      saved: "Enregistré", saveFailed: "Échec de l’enregistrement : ", testSent: "Notification de test envoyée",
      allow: "Autoriser les notifications", openSystem: "Ouvrir les Réglages Système",
      st_authorized: "Autorisées", st_provisional: "Distribution discrète", st_ephemeral: "Autorisées (temporaire)",
      st_denied: "Désactivées", st_notDetermined: "Pas encore autorisées", st_unavailable: "Vérification impossible", st_unknown: "Inconnu",
      h_provisional: "Les notifications vont uniquement dans le Centre de notifications, sans bannière.",
      h_denied: "Réactivez-les dans Réglages Système pour recevoir les notifications de messages.",
      h_notDetermined: "macOS vous le demandera une fois.",
      h_unavailable: "Disponible uniquement quand Messback est lancé depuis le dossier Applications.",
      langNote: "Les demandes d’autorisation de macOS changeront de langue au prochain lancement de Messback.",
      error: "Erreur : ",
    },
  };
  // Tên ngôn ngữ luôn viết bằng chính ngôn ngữ đó.
  const NATIVE = { vi: "Tiếng Việt", en: "English", fr: "Français" };

  let L = I18N.en;
  const tr = (k, vars = {}) => (L[k] || I18N.en[k] || k).replace(/\{(\w+)\}/g, (_, n) => vars[n] ?? "");

  let info = null, settings = null, status = "unknown", savedTimer = 0;

  const flash = (msg) => {
    $("saved").textContent = msg;
    clearTimeout(savedTimer);
    savedTimer = setTimeout(() => ($("saved").textContent = ""), 2600);
  };

  function render() {
    L = I18N[info.lang] || I18N.en;
    document.documentElement.lang = info.lang;
    document.title = tr("general");
    document.querySelectorAll("[data-i18n]").forEach((el) => (el.textContent = tr(el.dataset.i18n)));
    $("version").textContent = tr("version", { v: info.version });

    const lang = $("lang");
    lang.replaceChildren(
      new Option(`${tr("system")} (${NATIVE[info.system_lang]})`, "system"),
      ...["vi", "en", "fr"].map((c) => new Option(NATIVE[c], c)),
    );
    lang.value = settings.language;

    const sel = $("interval");
    sel.replaceChildren(...info.intervals.map((h) =>
      new Option(h === 1 ? tr("every1") : h === 168 ? tr("every168") : tr("everyN", { n: h }), String(h))));
    sel.value = String(settings.update_interval_hours);
    sel.disabled = !settings.auto_update;
    $("auto").checked = settings.auto_update;
    $("nsound").checked = settings.notify_sound;
    $("nbadge").checked = settings.dock_badge;
    renderMute();
    showStatus(status);
  }

  // Tắt thông báo: trạng thái do app tính (info.muted / info.mute_text), chỉ hiện bằng textContent.
  function renderMute() {
    const m = $("mute");
    const opts = [["off", "muteOff"], ["1h", "mute1h"], ["8h", "mute8h"], ["forever", "muteForever"]]
      .map(([v, k]) => new Option(tr(k), v));
    if (info.muted) opts.splice(1, 0, new Option(String(info.mute_text || ""), "current"));
    m.replaceChildren(...opts);
    m.value = info.muted ? "current" : "off";
    $("mutehint").textContent = info.muted ? tr("muteBadge") : "";
    $("mutehintrow").hidden = !info.muted;
  }

  async function reloadInfo() {
    info = await invoke("settings_get");
    settings = info.settings;
    render();
  }

  async function save(msg) {
    try {
      settings = await invoke("settings_set", { settings });
      flash(msg || tr("saved"));
    } catch (e) { flash(tr("saveFailed") + e); }
    $("interval").disabled = !settings.auto_update;
  }

  const STATUS_CLASS = { authorized: "ok", ephemeral: "ok", provisional: "warn", denied: "bad" };

  function showStatus(s) {
    status = s;
    $("nstatus").className = "status " + (STATUS_CLASS[s] || "warn");
    $("ntext").textContent = tr("st_" + s) === "st_" + s ? tr("st_unknown") : tr("st_" + s);
    const hint = L["h_" + s] || "";
    $("nhint").textContent = hint;
    $("nhintrow").hidden = !hint;
    const act = $("naction");
    act.hidden = true;
    act.className = "";
    if (s === "notDetermined") { act.textContent = tr("allow"); act.dataset.act = "request"; act.hidden = false; act.className = "primary"; }
    else if (s === "denied" || s === "provisional") { act.textContent = tr("openSystem"); act.dataset.act = "open"; act.hidden = false; }
    $("ntest").disabled = s === "denied";
  }

  async function refreshStatus() {
    try { showStatus(await invoke("notif_status")); } catch (_) { showStatus("unknown"); }
  }

  async function init() {
    info = await invoke("settings_get");
    settings = info.settings;
    $("ntext").textContent = (I18N[info.lang] || I18N.en).checking;
    render();

    $("lang").addEventListener("change", async (e) => {
      settings.language = e.target.value;
      await save();
      info = await invoke("settings_get");   // ngôn ngữ thực sự sau khi xét "Theo hệ thống"
      settings = info.settings;
      render();
      flash(tr("langNote"));
    });
    $("auto").addEventListener("change", (e) => { settings.auto_update = e.target.checked; save(); });
    $("interval").addEventListener("change", (e) => { settings.update_interval_hours = Number(e.target.value); save(); });
    $("nsound").addEventListener("change", (e) => { settings.notify_sound = e.target.checked; save(); });
    $("nbadge").addEventListener("change", (e) => { settings.dock_badge = e.target.checked; save(); });
    $("mute").addEventListener("change", async (e) => {
      if (e.target.value === "current") return;
      try {
        info = await invoke("notif_mute", { mode: e.target.value });
        settings = info.settings;
        render();
        flash(tr("saved"));
      } catch (err) { flash(tr("saveFailed") + err); }
    });
    // Đổi từ menu Messback hoặc hết giờ tắt -> app báo vào đây.
    window.__mbMuteChanged = () => { reloadInfo().catch(() => {}); };
    $("check").addEventListener("click", async (e) => {
      e.target.disabled = true;
      try { await invoke("update_check_now"); } finally { setTimeout(() => (e.target.disabled = false), 3000); }
    });
    $("naction").addEventListener("click", async (e) => {
      const b = e.target; b.disabled = true;
      try {
        if (b.dataset.act === "request") showStatus(await invoke("notif_request"));
        else await invoke("notif_open_system_settings");
      } finally { b.disabled = false; }
    });
    $("ntest").addEventListener("click", async () => {
      await invoke("notif_test");
      flash(tr("testSent"));
    });
    // Người dùng có thể đổi quyền trong Cài đặt hệ thống rồi quay lại -> cập nhật lại.
    window.addEventListener("focus", refreshStatus);
    refreshStatus();
  }

  init().catch((e) => { document.body.textContent = tr("error") + e; });
})();
