## Messback cho macOS

Ứng dụng Messenger (messenger.com) gọn nhẹ cho Mac, viết bằng Rust + Tauri.

### Có gì mới trong 0.2.1
- **Cửa sổ Cài đặt** (menu *Messback → Cài đặt…* hoặc **Cmd+,**):
  - **Cập nhật:** bật/tắt tự kiểm tra bản mới, chọn tần suất (mỗi giờ, 6, 12, 24 giờ hoặc mỗi tuần), nút *Kiểm tra ngay*.
  - **Thông báo:** xem macOS có đang cho phép thông báo của Messback không, nút xin quyền hoặc mở thẳng *Cài đặt hệ thống → Thông báo → Messback*, nút gửi thông báo thử, công tắc **âm thanh** và **số tin chưa đọc trên Dock**.
- **Sửa thông báo:** chuyển sang API thông báo hiện đại của macOS. Trạng thái quyền giờ là thật (bản cũ luôn báo "đã cho phép"), banner hiện cả khi Messback đang mở phía trước, bấm vào thông báo sẽ mở cửa sổ Messback.
- **Lưu ý:** nếu không thấy thông báo tin nhắn, mở Cài đặt (Cmd+,) và làm theo hướng dẫn ở mục Thông báo.

Đang dùng 0.2.0? App sẽ tự hỏi cập nhật lên bản này (hoặc vào *Messback → Kiểm tra cập nhật…*).

### Tải về
- **`Messback_*_universal.dmg`**: một file chạy được trên cả **Mac Intel** và **Mac chip Apple (M1/M2/M3/M4…)**.
- `SHA256SUMS.txt`: mã kiểm tra file (tuỳ chọn): `shasum -a 256 Messback_*_universal.dmg`.

### Tính năng chính
- Giữ đăng nhập sau khi thoát app, kể cả khi Quit từ Dock, đăng xuất hay tắt máy.
- Gọi thoại và video ngay trong app; camera/micro **chỉ** cấp cho messenger.com.
- Thông báo macOS, số tin chưa đọc trên icon Dock (bật/tắt trong Cài đặt).
- Đóng cửa sổ vẫn chạy nền; bấm icon Dock (hoặc Cmd+0) để mở lại. Tuỳ chọn mở cùng macOS.
- Link ngoài mở bằng trình duyệt; file tải về vào Downloads và được macOS kiểm tra khi mở.
- **Tự cập nhật:** app tự kiểm tra bản mới theo lịch bạn chọn, hỏi bạn trước khi cài, chỉ cài gói có chữ ký đúng. Kiểm tra thủ công: menu *Messback → Kiểm tra cập nhật…*.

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
