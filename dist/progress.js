// Cửa sổ tiến trình cập nhật. Không gọi lệnh nào của app (cửa sổ này không có capability):
// app chỉ đẩy trạng thái vào qua window.__mbProgress({ text, pct, lang }). Chỉ dùng textContent.
(() => {
  const text = document.getElementById("text");
  const bar = document.getElementById("bar");
  const fill = document.getElementById("fill");
  window.__mbProgress = (s) => {
    if (!s || typeof s !== "object") return;
    if (typeof s.lang === "string") document.documentElement.lang = s.lang.slice(0, 5);
    text.textContent = String(s.text ?? "").slice(0, 200);
    const pct = Number(s.pct);
    if (s.pct === null || s.pct === undefined || !Number.isFinite(pct)) {
      bar.classList.add("indet");
      fill.style.width = "";
    } else {
      bar.classList.remove("indet");
      fill.style.width = Math.max(0, Math.min(100, pct)) + "%";
    }
  };
})();
