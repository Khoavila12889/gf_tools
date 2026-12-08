#!/usr/bin/env python3
# Build drop_v0.7.49/HUONG-DAN.txt from the v0.7.48 file: bump the header
# version and insert the v0.7.49 section before the v0.7.48 section,
# keeping the cumulative layout of previous drops.
SRC = "/home/hatch/workspace/utility_rebuild/drop_v0.7.48/HUONG-DAN.txt"
DST = "/home/hatch/workspace/utility_rebuild/drop_v0.7.49/HUONG-DAN.txt"

text = open(SRC, encoding="utf-8").read()
text = text.replace(
    "UTILITY REBUILD v0.7.48 — BẢN TEST (Rust)",
    "UTILITY REBUILD v0.7.49 — BẢN TEST (Rust)", 1)

NEW = """MỚI TRONG v0.7.49 — SỬA DISM LỖI QUYỀN + THIẾU BỘ NHỚ TRONG WINPE
--------------------------------------------------------------------
Đây là bản SỬA LỖI cho
bước bung ảnh DISM khi
cài Windows trong
WinPE (áp cho cả
module Cài Windows
trong WinPE lẫn engine
của wizard).

ĐÃ SỬA GÌ:
- Ca thực địa 08/12/2026
  (máy ảo w11, WinPE
  Anhdv): bản .48 đã
  qua bước format trong
  ~1 giây, nhưng DISM
  do module gọi chết
  Error 1314 "A required
  privilege is not held"
  ngay lúc khởi động —
  module chạy trong
  phiên desktop của bản
  WinPE mod, không
  phải tài khoản SYSTEM
  như WinPE gốc nên
  thiếu privilege.
- Cùng lệnh DISM chạy
  từ CMD cùng phiên
  thì qua được bước
  quyền nhưng chết
  Error 14 "Not enough
  memory resources"
  giữa chừng: RAM máy
  ảo ít và vùng scratch
  mặc định của DISM
  nằm trên ramdisk X:
  quá nhỏ cho ảnh ESD
  9 GB.
- Nay trước khi gọi
  DISM, tool tự kiểm
  tra 5 privilege DISM
  cần trên token của
  mình, privilege nào
  có sẵn mà đang tắt
  thì BẬT lên, và ghi
  rõ từng privilege
  vào log (đã bật sẵn /
  vừa bật / không có).
- DISM chạy kèm
  /ScratchDir trỏ vào
  thư mục QSU-Scratch
  trên chính phân vùng
  đích (ổ cứng thật)
  thay vì ramdisk;
  thư mục này được xoá
  sau khi bung xong.
- Đầu ca cài, log ghi
  thêm dòng RAM của
  máy để lần sau nhìn
  log là thấy ngay nếu
  máy thiếu bộ nhớ.

LƯU Ý MÔI TRƯỜNG:
- Máy ảo test nên để
  RAM 8 GB trở lên khi
  bung ảnh lớn trong
  WinPE.

CA TEST ƯU TIÊN:
1. Máy ảo w11 đã tăng
   RAM 8 GB, boot WinPE
   Anhdv, mở module Cài
   Windows trong WinPE,
   chạy lại ca Tiny11:
   chọn ISO → Nạp nguồn
   → chọn đích C: →
   tick Format + Ảnh
   rút gọn (Tiny11
   Core) → BẮT ĐẦU CÀI
   ĐẶT.
2. Bước format qua như
   bản .48; bước DISM
   phải bung tới 100%.
   Trong log phải có:
   dòng RAM, 5 dòng
   privilege, dòng
   "DISM scratch:
   C:\\QSU-Scratch",
   rồi "Apply-Image
   hoàn tất."
3. Máy khởi động lại
   vào Windows mới (tài
   khoản Admin như đã
   đặt). Nếu còn lỗi:
   gửi file log cài đặt
   trong thư mục
   QSU-Logs trên ổ dữ
   liệu về (gửi cả
   file, không cần chụp
   màn hình).

BẢN PORTABLE CHO WINPE:
- Kèm gói này còn có
  file
  UtilityRebuild-WinPE-Portable-v0.7.49.zip:
  chỉ gồm module
  CaiDatWinWinPE.exe +
  hướng dẫn tích hợp
  thẳng vào ảnh WinPE
  (boot.wim), để tool
  nằm sẵn trong WinPE
  mỗi lần boot.

"""

anchor = "MỚI TRONG v0.7.48 — SỬA TREO BƯỚC FORMAT TRONG WINPE"
assert anchor in text, "anchor section not found"
text = text.replace(anchor, NEW + anchor, 1)

open(DST, "w", encoding="utf-8").write(text)
print("HUONG-DAN v0.7.49 written")
