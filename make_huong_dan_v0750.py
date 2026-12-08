#!/usr/bin/env python3
# Build drop_v0.7.50/HUONG-DAN.txt from the v0.7.49 file: bump the header
# version and insert the v0.7.50 section before the v0.7.49 section,
# keeping the cumulative layout of previous drops.
SRC = "/home/hatch/workspace/utility_rebuild/drop_v0.7.49/HUONG-DAN.txt"
DST = "/home/hatch/workspace/utility_rebuild/drop_v0.7.50/HUONG-DAN.txt"

text = open(SRC, encoding="utf-8").read()
text = text.replace(
    "UTILITY REBUILD v0.7.49 — BẢN TEST (Rust)",
    "UTILITY REBUILD v0.7.50 — BẢN TEST (Rust)", 1)

NEW = """MỚI TRONG v0.7.50 — LAUNCHER HẾT LỖI DISM 1314 + KHUNG CHỌN Ổ ĐÍCH LỚN HƠN
--------------------------------------------------------------------
Đây là bản sửa hai
điểm từ vòng test
thực địa 08/12/2026
trên máy ảo w11
(WinPE Anhdv).

1) LAUNCHER MỞ MODULE
   TRONG WINPE:
- Bản .49 đã chứng
  minh bằng log: ca
  cài Tiny11 qua
  module chỉ chết ở
  DISM Error 1314 khi
  module được mở QUA
  LAUNCHER
  UtilityRebuild, còn
  mở TRỰC TIẾP trong
  thư mục modules thì
  cài trọn ca (bung
  ảnh 100%, chốt boot
  xong, sẵn sàng khởi
  động lại vào
  Windows mới).
- Gốc lỗi: launcher
  mở mọi module bằng
  verb "runas". Trên
  bản WinPE mod,
  đường runas sinh
  token bị tước ba
  privilege DISM cần
  (SeBackup,
  SeRestore,
  SeTakeOwnership)
  nên DISM không chạy
  được; mở thường thì
  token của phiên đầy
  đủ như CMD.
- Từ bản này, launcher
  tự nhận diện môi
  trường: trong WinPE
  mở module bằng
  "open", trong
  Windows thường vẫn
  "runas" như trước.
  Mở theo quy trình
  UtilityRebuild bình
  thường là cài được,
  không cần mở tay
  trong modules nữa.

2) GIAO DIỆN MODULE
   CÀI WINDOWS TRONG
   WINPE:
- Khung danh sách Ổ
  ĐĨA ĐÍCH (mục 3)
  trước đây chỉ cao
  56px, thấy được
  khoảng 1 dòng phân
  vùng — quá nhỏ khi
  máy có nhiều ổ/phân
  vùng.
- Nay danh sách cao
  68px ngay cả ở màn
  hình 1024×768, và
  tự cao thêm theo
  chiều cao màn hình
  (tối đa +120px):
  màn hình 864 thấy
  khoảng 6 dòng. Cửa
  sổ và các nhóm dưới
  tự dịch theo, bố
  cục/font/nút giữ
  đúng chuẩn giao
  diện của bộ công
  cụ.

CA TEST ƯU TIÊN:
1. Mở UtilityRebuild
   (launcher) trong
   WinPE như quy
   trình thường → mở
   module Cài Windows
   trong WinPE → chạy
   lại ca Tiny11: DISM
   phải bung tới 100%
   như khi mở trực
   tiếp (đây là ca
   chốt cho sửa lỗi
   runas).
2. Nhìn khung Ổ đĩa
   đích ở mục 3: phải
   thấy được nhiều
   dòng phân vùng
   cùng lúc (màn hình
   864: khoảng 6
   dòng), không bị
   che/chồng chữ ở
   các nhóm khác.
3. Nếu còn lỗi: gửi
   file log trong thư
   mục QSU-Logs trên
   ổ dữ liệu về.

BẢN PORTABLE CHO WINPE:
- Gói
  UtilityRebuild-WinPE-Portable-v0.7.50.zip
  cũng đã cập nhật
  module mới (giao
  diện mới); cách
  tích hợp vào
  boot.wim như bản
  .49.

"""

anchor = "MỚI TRONG v0.7.49 — SỬA DISM LỖI QUYỀN + THIẾU BỘ NHỚ TRONG WINPE"
assert anchor in text, "anchor section not found"
text = text.replace(anchor, NEW + anchor, 1)

open(DST, "w", encoding="utf-8").write(text)
print("HUONG-DAN v0.7.50 written")
