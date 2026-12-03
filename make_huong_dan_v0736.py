#!/usr/bin/env python3
# Build drop_v0.7.36/HUONG-DAN.txt from the v0.7.35 file: bump the header
# version and insert the v0.7.36 section before the v0.7.35 section,
# keeping the cumulative layout of previous drops.
SRC = "/home/hatch/workspace/utility_rebuild/drop_v0.7.35/HUONG-DAN.txt"
DST = "/home/hatch/workspace/utility_rebuild/drop_v0.7.36/HUONG-DAN.txt"

text = open(SRC, encoding="utf-8").read()
text = text.replace(
    "UTILITY REBUILD v0.7.35 — BẢN TEST (Rust)",
    "UTILITY REBUILD v0.7.36 — BẢN TEST (Rust)", 1)

NEW = """MỚI TRONG v0.7.36 — SỬA 2 LỖI THỰC ĐỊA KHI CÀI TỪ USB BOOT
--------------------------------------------------------------------
Cả hai lỗi đều lộ ra trong buổi test
cài từ USB Anhdv Boot ngày 03/12/2026
trên máy hai ổ đĩa:

1. KẸT "Không tìm thấy boot.sdi": ISO
   rút gọn (kiểu Tiny11) thường bị lược
   mất file boot.sdi, còn môi trường
   WinPE trên USB thì không có sẵn
   file này như Windows thật. Nay
   wizard tự quét thêm MỌI ổ còn lại
   trong máy, mượn boot.sdi từ một bản
   Windows đã cài trên đĩa khác (máy
   hai đĩa gần như luôn có) — khỏi
   chép tay như trước. Vẫn ưu tiên
   ISO có sẵn sources\\boot.sdi nếu có.

2. TÊN TÀI KHOẢN "SYSTEM": khi chạy
   trong WinPE, wizard từng nạp sẵn
   tên tài khoản admin là "SYSTEM" —
   tên Windows cấm đặt cho tài khoản,
   cài xong sẽ không có admin nào để
   đăng nhập. Nay wizard tự rơi về
   "Admin", và tên tài khoản trùng
   tên hệ thống / chứa ký tự cấm /
   dài quá 20 ký tự sẽ bị chặn ngay
   tại wizard kèm hướng dẫn đổi tên.

CA TEST ƯU TIÊN:
1. Cài từ USB Anhdv bằng ISO rút gọn
   trên máy 2 đĩa — kỳ vọng qua bước
   boot.sdi mà không phải chép tay.
2. Cài mới 1 máy — kỳ vọng cả 7 ứng
   dụng hậu cài đều xong và tin
   Telegram "cài xong" về điện thoại
   (ca test còn treo từ bản .34/.35).
3. Thử để ô tài khoản admin là
   "SYSTEM" — wizard phải chặn và
   báo rõ lý do.

"""

anchor = "MỚI TRONG v0.7.35 — GỘP 2 NHÁNH .34 + NẠP CẤU HÌNH BẰNG QR ĐÃ THÔNG SUỐT"
assert anchor in text, "anchor section not found"
text = text.replace(anchor, NEW + anchor, 1)

open(DST, "w", encoding="utf-8").write(text)
print("written", DST, len(text))
