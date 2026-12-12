## Messback cho macOS

Ứng dụng Messenger (messenger.com) gọn nhẹ cho Mac, viết bằng Rust + Tauri.

### Có gì mới trong 0.2.4
- **Số tin chưa đọc trên Dock mất đúng lúc:** đọc xong (mở đoạn chat) là số trên Dock về 0 (bản 0.2.3 bị kẹt số).
- **Thông báo cho mọi tin mới:** mỗi khi có tin mới lúc bạn không xem Messback, có thông báo kiểu "Giang đã nhắn tin cho bạn" — kể cả tin trong đoạn chat vốn đã có tin chưa đọc.
- **Báo tin chưa đọc khi mở app:** mở Messback (hoặc tự mở cùng macOS) mà đã có tin chưa đọc thì có một thông báo "Bạn có n đoạn chat chưa đọc", số trên Dock hiện ngay.
- Messback nhận biết chính xác hơn khi nào bạn không xem app (cửa sổ đóng/ẩn, đang dùng app khác).

### Có gì mới trong 0.2.3
- **Sửa thông báo tin nhắn:** trước đây chỉ có số trên icon Dock mà không có thông báo. Giờ khi có tin mới lúc bạn không xem Messback (cửa sổ đóng/ẩn hoặc đang dùng app khác), Messback hiện thông báo kiểu "Giang đã nhắn tin cho bạn".
- **Số trên Dock không còn nhấp nháy** giữa 0 và số tin chưa đọc.
- **Chạy nền ổn định hơn:** Messenger vẫn hoạt động khi cửa sổ bị đóng/ẩn hoặc khi Messback tự mở cùng macOS.
- **Cửa sổ cuộc gọi** mở giữa màn hình, ngay trên cửa sổ Messback và ở phía trước (trước đây bị đẩy xuống dưới, phải kéo lên).

### Có gì mới trong 0.2.2
- **Đa ngôn ngữ:** giao diện của app (menu, hộp thoại, thông báo, cửa sổ Cài đặt, câu hỏi xin quyền camera/micro) có **tiếng Việt, tiếng Anh và tiếng Pháp**. Mặc định theo ngôn ngữ macOS; đổi trong *Cài đặt → Chung → Ngôn ngữ*. Nội dung Messenger vẫn theo ngôn ngữ tài khoản Facebook.
- **Sửa thanh cuộn:** ở các đoạn chat có chủ đề màu, thanh cuộn khung tin nhắn không còn hiện thành dải tím–xanh dày (xảy ra khi macOS hiện thanh cuộn kiểu cũ, ví dụ khi dùng chuột). Messback giờ dùng thanh cuộn mảnh kiểu overlay của macOS.
- **Spotlight:** các bản build thử nghiệm không còn hiện trong Spotlight (chỉ ảnh hưởng máy build).

### Có gì mới trong 0.2.1
- Cửa sổ **Cài đặt** (Cmd+,): tuỳ chọn tự kiểm tra cập nhật, trạng thái quyền thông báo thật, nút gửi thông báo thử, công tắc âm thanh và số tin chưa đọc trên Dock.
- Thông báo dùng API hiện đại của macOS (banner hiện cả khi app ở phía trước, bấm vào mở Messback).

Đang dùng bản cũ hơn? App sẽ tự hỏi cập nhật (hoặc vào *Messback → Kiểm tra cập nhật…*).

### Tải về
- **`Messback_*_universal.dmg`**: một file chạy được trên cả **Mac Intel** và **Mac chip Apple (M1/M2/M3/M4…)**.
- `SHA256SUMS.txt`: mã kiểm tra file (tuỳ chọn): `shasum -a 256 Messback_*_universal.dmg`.

### Tính năng chính
- Giữ đăng nhập sau khi thoát app, kể cả khi Quit từ Dock, đăng xuất hay tắt máy.
- Gọi thoại và video ngay trong app; camera/micro **chỉ** cấp cho messenger.com.
- Thông báo macOS, số tin chưa đọc trên icon Dock (bật/tắt trong Cài đặt).
- Giao diện tiếng Việt, tiếng Anh, tiếng Pháp.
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
