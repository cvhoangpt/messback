## Messback cho macOS

Ứng dụng Messenger (messenger.com) gọn nhẹ cho Mac, viết bằng Rust + Tauri.

### Tải về
- **`Messback_*_universal.dmg`**: một file chạy được trên cả **Mac Intel** và **Mac chip Apple (M1/M2/M3/M4…)**.
- `SHA256SUMS.txt`: mã kiểm tra file (tuỳ chọn): `shasum -a 256 Messback_*_universal.dmg`.

### Tính năng chính
- Giữ đăng nhập sau khi thoát app, kể cả khi Quit từ Dock, đăng xuất hay tắt máy.
- Gọi thoại và video ngay trong app; camera/micro **chỉ** cấp cho messenger.com.
- Thông báo macOS, số tin chưa đọc trên icon Dock.
- Đóng cửa sổ vẫn chạy nền; bấm icon Dock (hoặc Cmd+0) để mở lại. Tuỳ chọn mở cùng macOS.
- Link ngoài mở bằng trình duyệt; file tải về vào Downloads và được macOS kiểm tra khi mở.
- **Tự cập nhật:** app tự kiểm tra bản mới, hỏi bạn trước khi cài, chỉ cài gói có chữ ký đúng. Kiểm tra thủ công: menu *Messback → Kiểm tra cập nhật…*.

### Yêu cầu
- macOS 11 Big Sur trở lên.

### Cài đặt & mở lần đầu
1. Mở file `.dmg`, kéo **Messback** vào **Applications**.
2. App chưa được ký bằng Apple Developer ID nên lần đầu macOS sẽ chặn. Cách mở:
   - **Cài đặt hệ thống → Quyền riêng tư & Bảo mật**, kéo xuống, bấm **Vẫn mở** (macOS 15 trở lên chỉ có cách này); hoặc
   - Trên macOS cũ hơn: **chuột phải (hoặc Control-click) vào Messback → Mở**, rồi bấm **Mở** lần nữa.
3. Lần gọi đầu tiên, cho phép Messback dùng **micro** và **camera** khi macOS hỏi.

Nếu macOS báo app "bị hỏng" (thường do tải qua một số trình duyệt), chạy lệnh sau trong Terminal rồi mở lại:
`xattr -dr com.apple.quarantine /Applications/Messback.app`
