#!/usr/bin/env python3
# Build drop_v0.7.35/HUONG-DAN.txt from the v0.7.34 file: bump the header
# version and insert the v0.7.35 section before the v0.7.34 section,
# keeping the cumulative layout of previous drops.
SRC = "/home/hatch/workspace/utility_rebuild/drop_v0.7.34/HUONG-DAN.txt"
DST = "/home/hatch/workspace/utility_rebuild/drop_v0.7.35/HUONG-DAN.txt"

text = open(SRC, encoding="utf-8").read()
text = text.replace(
    "UTILITY REBUILD v0.7.34 — BẢN TEST (Rust)",
    "UTILITY REBUILD v0.7.35 — BẢN TEST (Rust)", 1)

NEW = """MỚI TRONG v0.7.35 — GỘP 2 NHÁNH .34 + NẠP CẤU HÌNH BẰNG QR ĐÃ THÔNG SUỐT
--------------------------------------------------------------------
Bản này gộp hai nhánh cùng mang tên
v0.7.34 thành một bản duy nhất:

- Nhánh PC: cải tiến cửa sổ popup QR
  (vẽ lại theo kích thước thật của cửa
  sổ, tương thích mọi mức DPI) + thêm
  bộ quy chuẩn giao diện gf-ui.
- Nhánh máy chủ: sửa danh mục ứng dụng
  hậu cài như v0.7.34 (hash VLC/UniKey
  đã đúng, SumatraPDF nhận diện cả bản
  cài theo người dùng) — giữ nguyên.

ĐIỂM MỚI CHÍNH — NẠP CẤU HÌNH QR ĐÃ
CHẠY ĐẦU-CUỐI (relay đã nâng cấp
03/12/2026): trước đây wizard hiện mã
QR "Liên kết / Nạp từ ĐT" nhưng phía
relay chưa có trang nhận, quét vào là
không có gì. Nay relay đã có đủ:

- Trang điện thoại: quét QR trên
  wizard -> điện thoại mở trang nạp
  cấu hình (Telegram Bot Token, Chat
  ID, Relay Secret) ngay trên trình
  duyệt điện thoại.
- Gửi xong quay lại wizard bấm "Nhận
  cấu hình QR" là cấu hình tự điền vào
  tab Thông báo — khỏi gõ tay trên
  máy khách.
- Nếu Secret gửi từ điện thoại đúng,
  relay tự cấp kèm one-time token cho
  ca cài.
- Phiên QR sống 15 phút, cấu hình chỉ
  giao đúng 1 lần rồi xoá khỏi relay,
  không ghi xuống đĩa máy khách.

CA TEST ƯU TIÊN:
1. Cài mới 1 máy bằng bản .35 — kỳ
   vọng cả 7 ứng dụng hậu cài đều xong
   và tin Telegram "cài xong" về điện
   thoại (ca test còn treo từ bản .34).
2. Mở tab Thông báo -> "QR Liên kết /
   Nạp từ ĐT" -> quét bằng điện thoại
   thật -> gửi cấu hình -> bấm "Nhận
   cấu hình QR" trên wizard, kỳ vọng
   các ô cấu hình tự điền đúng.

"""

anchor = "MỚI TRONG v0.7.34 — SỬA DANH MỤC ỨNG DỤNG HẬU CÀI"
assert anchor in text, "anchor section not found"
text = text.replace(anchor, NEW + anchor, 1)

open(DST, "w", encoding="utf-8").write(text)
print("written", DST, len(text))
