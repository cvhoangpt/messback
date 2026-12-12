// Cửa sổ Cài đặt (trang cục bộ). Chỉ cửa sổ này được gọi các lệnh settings_* / notif_*.
(() => {
  const invoke = (cmd, args) => window.__TAURI_INTERNALS__.invoke(cmd, args);
  const $ = (id) => document.getElementById(id);
  const intervalName = (h) => h === 1 ? "Mỗi giờ" : h === 168 ? "Mỗi tuần" : `Mỗi ${h} giờ`;
  let settings = null;
  let savedTimer = 0;

  const flashSaved = (msg = "Đã lưu") => {
    $("saved").textContent = msg;
    clearTimeout(savedTimer);
    savedTimer = setTimeout(() => ($("saved").textContent = ""), 1800);
  };

  async function save() {
    try {
      settings = await invoke("settings_set", { settings });
      flashSaved();
    } catch (e) { flashSaved("Không lưu được: " + e); }
    $("interval").disabled = !settings.auto_update;
  }

  const STATUS = {
    authorized:    ["ok",   "Đã cho phép", ""],
    provisional:   ["warn", "Cho phép tạm (âm thầm)", "Thông báo chỉ vào Trung tâm thông báo, không hiện banner."],
    ephemeral:     ["ok",   "Đã cho phép (tạm thời)", ""],
    denied:        ["bad",  "Đang bị tắt", "Bật lại trong Cài đặt hệ thống để nhận thông báo tin nhắn."],
    notDetermined: ["warn", "Chưa cấp quyền", "macOS sẽ hỏi bạn một lần."],
    unavailable:   ["warn", "Không kiểm tra được", "Chỉ kiểm tra được khi chạy Messback từ thư mục Applications."],
    unknown:       ["warn", "Không rõ", ""],
  };

  function showStatus(s) {
    const [cls, text, hint] = STATUS[s] || STATUS.unknown;
    $("nstatus").className = "status " + cls;
    $("ntext").textContent = text;
    $("nhint").textContent = hint;
    $("nhintrow").hidden = !hint;
    const act = $("naction");
    act.hidden = true;
    act.className = "";
    if (s === "notDetermined") { act.textContent = "Cho phép thông báo"; act.dataset.act = "request"; act.hidden = false; act.className = "primary"; }
    else if (s === "denied" || s === "provisional") { act.textContent = "Mở Cài đặt hệ thống"; act.dataset.act = "open"; act.hidden = false; }
    $("ntest").disabled = s === "denied";
  }

  async function refreshStatus() {
    try { showStatus(await invoke("notif_status")); } catch (_) { showStatus("unknown"); }
  }

  async function init() {
    const info = await invoke("settings_get");
    settings = info.settings;
    $("version").textContent = "Phiên bản hiện tại: " + info.version;
    const sel = $("interval");
    for (const h of info.intervals) sel.add(new Option(intervalName(h), String(h)));
    sel.value = String(settings.update_interval_hours);
    sel.disabled = !settings.auto_update;
    $("auto").checked = settings.auto_update;
    $("nsound").checked = settings.notify_sound;
    $("nbadge").checked = settings.dock_badge;
    $("nsound").addEventListener("change", (e) => { settings.notify_sound = e.target.checked; save(); });
    $("nbadge").addEventListener("change", (e) => { settings.dock_badge = e.target.checked; save(); });

    $("auto").addEventListener("change", (e) => { settings.auto_update = e.target.checked; save(); });
    sel.addEventListener("change", (e) => { settings.update_interval_hours = Number(e.target.value); save(); });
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
      flashSaved("Đã gửi thông báo thử");
    });
    // Người dùng có thể đổi quyền trong Cài đặt hệ thống rồi quay lại -> cập nhật lại.
    window.addEventListener("focus", refreshStatus);
    refreshStatus();
  }

  init().catch((e) => { document.body.textContent = "Lỗi: " + e; });
})();
