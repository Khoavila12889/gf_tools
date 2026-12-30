#!/usr/bin/env python3
# Build drop_v0.7.47/HUONG-DAN.txt from the v0.7.46 file: bump the header
# version and insert the v0.7.47 section before the v0.7.46 section,
# keeping the cumulative layout of previous drops.
SRC = "/home/hatch/workspace/utility_rebuild/drop_v0.7.46/HUONG-DAN.txt"
DST = "/home/hatch/workspace/utility_rebuild/drop_v0.7.47/HUONG-DAN.txt"

text = open(SRC, encoding="utf-8").read()
text = text.replace(
    "UTILITY REBUILD v0.7.46 — BẢN TEST (Rust)",
    "UTILITY REBUILD v0.7.47 — BẢN TEST (Rust)", 1)

NEW = """MỚI TRONG v0.7.47 — SỬA LỖI BẤM NÚT TRONG WINPE + MỘT LOG CHUNG
--------------------------------------------------------------------
Đây là bản SỬA LỖI cho
module Cài Windows trong
WinPE (ca bấm nút không
ăn trong WinPE Anhdv mà
các bản .44-.46 đã ghi
log chẩn đoán), kèm quy
định log mới cho cả bộ.

ĐÃ SỬA GÌ:
- Ba log chẩn đoán cho
  thấy: module khởi động
  bình thường, nút hiện
  và mở khoá, cú nhấn
  chuột rơi ĐÚNG vào
  hình chữ nhật của nút
  (kể cả nút Đóng) —
  nhưng lệnh bấm không
  bao giờ tới được nút.
  Trong cùng WinPE đó,
  wizard Cài Đặt Win Tự
  Động thao tác bình
  thường, nên bản này
  dựng lại module WinPE
  đúng mẫu wizard: MỘT
  cửa sổ duy nhất, MỘT
  handler sự kiện duy
  nhất; trình duyệt file
  chọn ISO thôi là cửa
  sổ riêng, chuyển thành
  PANEL ngay trong cửa
  sổ chính (mở panel thì
  các cụm chính ẩn đi,
  đóng panel thì hiện
  lại); năm khung nhóm
  chỉ còn là trang trí
  và bị đẩy xuống dưới
  cùng thứ tự hiển thị.
  Mọi tính năng giữ
  nguyên: chọn file, nạp
  nguồn, liệt kê ổ đĩa,
  cài đặt, chuẩn bị.

- MỘT FILE LOG CHO CẢ
  BỘ (quy định mới): từ
  bản này MỌI module đều
  ghi vào MỘT file duy
  nhất UtilityRebuild.log
  ở thư mục GỐC của bộ
  công cụ (cạnh
  UtilityRebuild.exe),
  mỗi dòng gắn thẻ tên
  module. Module nào có
  sự cố, chỉ cần gửi
  ĐÚNG file đó về. File
  CaiDatWinWinPE.log
  riêng KHÔNG còn nữa —
  nhật ký của module
  WinPE nay nằm trong
  file chung với thẻ
  [CaiDatWinWinPE].

CA TEST ƯU TIÊN:
1. Chép gói .47 vào USB
   Anhdv, boot WinPE, mở
   module Cài Windows
   trong WinPE: bấm Chọn
   file... (panel trình
   duyệt hiện trong cửa
   sổ chính), chọn một
   file ISO, bấm Nạp
   nguồn, bấm Quét lại
   ổ đĩa, cuối cùng bấm
   Đóng — các nút phải
   phản hồi bình thường.
2. Mở thêm wizard và một
   module nhỏ bất kỳ từ
   launcher: file
   UtilityRebuild.log ở
   thư mục gốc phải có
   dòng mở phiên (PHIÊN
   MỚI) của từng module
   đã mở.
3. Nếu module vẫn không
   phản hồi: gửi file
   UtilityRebuild.log về
   (gửi cả file, không
   cần chụp màn hình).
4. Các ca còn treo của
   .46/.45/.44/.43/.42/
   .41/.40/.39 giữ nguyên
   (đóng dấu phiên bản,
   VLC cài trọn, sremote
   cùng bước Tailscale,
   tắt hẳn Windows
   Update, wizard mở dùng
   ngay, tài khoản khớp ô
   điền, tin
   SETUP_COMPLETED).

"""

anchor = "MỚI TRONG v0.7.46 — BẢN CHẨN ĐOÁN #3: LOG GHI THÊM TOẠ ĐỘ VÀ BẢNG RECT"
assert anchor in text, "anchor section not found"
text = text.replace(anchor, NEW + anchor, 1)

open(DST, "w", encoding="utf-8").write(text)
print("written", DST, len(text))
