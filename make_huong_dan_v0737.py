#!/usr/bin/env python3
# Build drop_v0.7.37/HUONG-DAN.txt from the v0.7.36 file: bump the header
# version and insert the v0.7.37 section before the v0.7.36 section,
# keeping the cumulative layout of previous drops.
SRC = "/home/hatch/workspace/utility_rebuild/drop_v0.7.36/HUONG-DAN.txt"
DST = "/home/hatch/workspace/utility_rebuild/drop_v0.7.37/HUONG-DAN.txt"

text = open(SRC, encoding="utf-8").read()
text = text.replace(
    "UTILITY REBUILD v0.7.36 — BẢN TEST (Rust)",
    "UTILITY REBUILD v0.7.37 — BẢN TEST (Rust)", 1)

NEW = """MỚI TRONG v0.7.37 — CÀI TỪ USB BOOT: ĐĂNG KÝ BCD ĐÚNG STORE + CHẶN QR THIẾU CẤU HÌNH
--------------------------------------------------------------------
Hai điểm nối tiếp buổi test cài từ
USB Anhdv Boot ngày 03/12/2026:

1. KẸT Ở BƯỚC ĐĂNG KÝ BCD KHI CHẠY
   WIZARD TỪ USB: wizard ghi mục boot
   WinPE vào BCD của hệ đang chạy nó.
   Chạy từ USB thì hệ đang chạy là
   WinPE của USB — bcdedit không mở
   được store đó ("The system cannot
   find the file specified") và dù
   mở được cũng là nhầm store. Nay
   khi wizard chạy trong WinPE, nó
   tự tìm đĩa trong có sẵn một bản
   Windows đã cài, mount phân vùng
   EFI của đĩa đó và ghi BCD bằng
   /store thẳng vào file BCD trên
   ESP. Không tìm thấy đĩa trong nào
   phù hợp thì wizard dừng và báo rõ
   lý do, trước mọi thao tác phá
   huỷ. Chạy wizard từ Windows thật
   của máy: giữ nguyên như cũ.

2. NÚT QR BÁO LỖI KHI CHƯA ĐIỀN
   CẤU HÌNH: trước đây bấm "Hiện QR
   Telegram" khi chưa nhập Bot Token
   thì mã QR trỏ tới bot mặc định
   @gfwin_bot (không phải bot của
   mình — quét vào mà không lấy được
   Chat ID); bấm QR Zalo khi chưa
   nhập Relay URL thì mã rơi về link
   zalo.me chung chung (quét chỉ mở
   Zalo). Nay cả hai nút đều báo lỗi
   rõ ràng và KHÔNG sinh mã cho tới
   khi đã điền đủ ô tương ứng.

CA TEST ƯU TIÊN:
1. Chạy wizard từ USB Anhdv trên máy
   hai đĩa (đĩa trong đã có sẵn một
   bản Windows) — kỳ vọng qua bước
   đăng ký BCD, log ghi rõ store đã
   chọn trên phân vùng EFI của đĩa
   trong, máy boot vào WinPE đã stage
   ở lần khởi động kế tiếp.
2. Cài mới 1 máy — kỳ vọng cả 7 ứng
   dụng hậu cài đều xong và tin
   Telegram "cài xong" về điện thoại
   (ca test còn treo từ bản .34/.35).
3. Tab Thông báo: để trống Bot Token
   rồi bấm "Hiện QR Telegram" — phải
   báo lỗi, không hiện QR; để trống
   Relay URL rồi bấm QR Zalo — phải
   báo lỗi, không hiện QR.

"""

anchor = "MỚI TRONG v0.7.36 — SỬA 2 LỖI THỰC ĐỊA KHI CÀI TỪ USB BOOT"
assert anchor in text, "anchor section not found"
text = text.replace(anchor, NEW + anchor, 1)

open(DST, "w", encoding="utf-8").write(text)
print("written", DST, len(text))
