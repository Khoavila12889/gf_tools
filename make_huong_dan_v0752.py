#!/usr/bin/env python3
# Build drop_v0.7.52/HUONG-DAN.txt from the v0.7.51 file: bump the header
# version and insert the v0.7.52 section before the v0.7.51 section.
SRC = "/home/hatch/workspace/utility_rebuild/drop_v0.7.51/HUONG-DAN.txt"
DST = "/home/hatch/workspace/utility_rebuild/drop_v0.7.52/HUONG-DAN.txt"

text = open(SRC, encoding="utf-8").read()
text = text.replace(
    "UTILITY REBUILD v0.7.51 — BẢN TEST (Rust)",
    "UTILITY REBUILD v0.7.52 — BẢN TEST (Rust)", 1)

NEW = """MỚI TRONG v0.7.52 — MODULE TỰ MỞ LẠI QUA SHELL KHI TOKEN BỊ TƯỚC QUYỀN
--------------------------------------------------------------------
Bản .51 đã đo được
tận gốc lỗi DISM
1314 khi mở qua
launcher:

- Token của module
  có đủ tên 5 quyền
  DISM, nhưng 3 quyền
  cốt lõi (SeBackup,
  SeRestore,
  SeTakeOwnership) bị
  đánh dấu ĐÃ TƯỚC
  (REMOVED): còn tên
  trong danh sách
  nhưng bật lại trả
  lỗi 1300, DISM
  không chạy được.
- Mở TRỰC TIẾP trong
  thư mục modules
  thì token sạch nên
  cài được — vì tiến
  trình do Explorer
  của WinPE tạo mang
  token đầy đủ.

Cách chữa ở bản này:
- Module tự chữa:
  mở trong WinPE mà
  thấy token bị
  tước, nó tự mở lại
  chính nó qua
  explorer.exe (nhận
  token của shell)
  rồi mới chạy. Anh
  không phải làm gì
  thêm; cửa sổ
  module có thể chớp
  một lần lúc mở.
- Có tem chống lặp
  120 giây: nếu bản
  mở lại vẫn bị
  tước, module chạy
  tiếp và ghi rõ vào
  log, không lặp vô
  hạn.
- Log thống nhất
  (UtilityRebuild.log)
  nay ghi thêm attrs
  của từng quyền +
  danh tính token +
  tiến trình cha ở
  cả launcher lẫn
  module.

CA TEST ƯU TIÊN:
1. Mở UtilityRebuild
   (launcher) trong
   WinPE → mở module
   Cài Windows →
   chạy lại ca
   Tiny11: DISM phải
   bung tới 100%.
2. Nếu vẫn lỗi: gửi
   file
   UtilityRebuild.log
   về như lần trước.

BẢN PORTABLE CHO WINPE:
- Gói
  UtilityRebuild-WinPE-Portable-v0.7.52.zip
  cũng đã cập nhật
  module mới; cách
  tích hợp vào
  boot.wim như bản
  .49.

"""

anchor = "MỚI TRONG v0.7.51 — FONT TIẾNG VIỆT KHI CHỌN Ổ/FILE + MỞ QUA LAUNCHER BẰNG CREATEPROCESS"
assert anchor in text, "anchor .51 section not found"
text = text.replace(anchor, NEW + anchor, 1)
open(DST, "w", encoding="utf-8").write(text)
print("OK ->", DST)
