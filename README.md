# messback

Ứng dụng Messenger (messenger.com) cho macOS, viết bằng Rust + Tauri 2 (WKWebView).

## Tính năng
- Giữ đăng nhập sau khi thoát app (kể cả khi Quit từ Dock, đăng xuất hay tắt máy).
- Thông báo macOS, số tin chưa đọc trên icon Dock (không có icon trên thanh menu).
- Gọi thoại / video: camera và micro **chỉ** được cấp cho `https://*.messenger.com`; mọi origin khác bị từ chối.
- Chạy nền khi đóng cửa sổ; bấm icon Dock hoặc Cmd+0 để mở lại. Tuỳ chọn mở khi đăng nhập máy.
- Link ngoài mở bằng trình duyệt mặc định; file tải về vào Downloads và được gắn cờ quarantine.

## Tải về
Bản cài sẵn (`.dmg`, chạy trên cả Mac Intel và Apple Silicon) ở trang
[Releases](https://github.com/cvhoangpt/messback/releases/latest). Hướng dẫn mở lần đầu có trong ghi chú phát hành.

## Bảo mật
- Trang web chỉ gọi được 3 lệnh: `notify`, `set_unread`, `open_external` (xem `src-tauri/capabilities/`).
- Chỉ điều hướng trong app tới các trang HTTPS của Messenger/Meta; còn lại mở bằng trình duyệt hoặc bị chặn.

## Build
Cần Rust và `tauri-cli` (`cargo install tauri-cli`).

```sh
cd src-tauri
# Bản cho máy đang dùng
cargo tauri build
# Bản universal (Mac Intel + Apple Silicon) kèm .dmg
rustup target add x86_64-apple-darwin aarch64-apple-darwin
cargo tauri build --target universal-apple-darwin
```

Kết quả: `src-tauri/target/universal-apple-darwin/release/bundle/{macos,dmg}/`.

### Phát hành bản mới
Tăng `version` trong `src-tauri/tauri.conf.json` và `src-tauri/Cargo.toml`, sửa `RELEASE_NOTES.md`, rồi:
```sh
git tag v0.1.1 && git push origin v0.1.1
```
GitHub Actions (`.github/workflows/release.yml`) sẽ tự build bản universal và tạo Release kèm `.dmg` + `SHA256SUMS.txt`.

App được ký ad-hoc (không phải Developer ID): khi mở lần đầu trên máy khác, chuột phải vào app → **Mở**.

## Tự kiểm tra (chỉ bản debug)
Đặt biến môi trường `MESSBACK_SELFTEST`:
- `1`: thử quyền IPC, điều hướng, tải file, thông báo.
- `call`: thử cửa sổ cuộc gọi và quyền camera theo origin.
- `login`: báo trang đang đăng nhập hay không.
- `cookie`: thử lưu session cookie (dùng kèm `MESSBACK_HOME=about:blank`).

Mã tự kiểm tra không được nhúng vào bản release.
