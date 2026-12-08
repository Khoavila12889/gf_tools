#!/usr/bin/env python3
# Build drop_v0.7.51/HUONG-DAN.txt from the v0.7.50 file: bump the header
# version and insert the v0.7.51 section before the v0.7.50 section,
# keeping the cumulative layout of previous drops. Body text is wrapped
# to the same narrow column as previous drops.
import textwrap

SRC = "/home/hatch/workspace/utility_rebuild/drop_v0.7.50/HUONG-DAN.txt"
DST = "/home/hatch/workspace/utility_rebuild/drop_v0.7.51/HUONG-DAN.txt"

text = open(SRC, encoding="utf-8").read()
text = text.replace(
    "UTILITY REBUILD v0.7.50 — BẢN TEST (Rust)",
    "UTILITY REBUILD v0.7.51 — BẢN TEST (Rust)", 1)


def wrap_block(block: str) -> str:
    out = []
    for para in block.split("\n"):
        if not para.strip():
            out.append("")
            continue
        if para.startswith("- "):
            out.extend(textwrap.wrap(para, width=21, subsequent_indent="  "))
        elif len(para) > 2 and para[0].isdigit() and para[1] == ")":
            out.extend(textwrap.wrap(para, width=21, subsequent_indent="   "))
        elif para.isupper() or set(para) <= set("-"):
            out.append(para)
        else:
            out.extend(textwrap.wrap(para, width=21))
    return "\n".join(out)


RAW = """MỚI TRONG v0.7.51 — FONT TIẾNG VIỆT KHI CHỌN Ổ/FILE + MỞ QUA LAUNCHER BẰNG CREATEPROCESS
--------------------------------------------------------------------
Bản sửa hai điểm từ
vòng test thực địa
08/12/2026 trên máy
ảo w11 (WinPE Anhdv).

1) FONT KHI CHỌN Ổ ĐĨA/FILE:
- Ảnh anh chụp: trong
  trình chọn ổ đĩa và
  file của module, chữ
  tiếng Việt vỡ dấu
  ("ổ cố định",
  "[Thư mục]" thành ký
  tự rác, không đọc
  được).
- Nguyên nhân: hai
  danh sách chọn chưa
  được gắn font, nên
  dùng font mặc định;
  vào WinPE rút gọn
  font đó bị thay thế
  bừa.
- Nay mọi danh sách
  và combo của module
  gắn font chuẩn
  Segoe UI của bộ
  công cụ; nhãn đường
  dẫn cũng bỏ
  Consolas, chuyển
  sang Segoe UI. Danh
  sách ổ đĩa trong
  panel cao 68px,
  thấy 3 dòng.

2) MỞ MODULE QUA LAUNCHER:
- Ca chốt của bản .50
  (log 10:18): mở QUA
  LAUNCHER vẫn DISM
  Error 1314, đúng
  mẫu 2/5 privilege
  như trước. Nói rõ:
  đổi verb "open"
  KHÔNG sửa được lỗi
  này — token bị tước
  ở khâu khác.
- Nay trong WinPE,
  launcher chạy
  module bằng
  CreateProcess: tiến
  trình con kế thừa
  token của launcher
  nguyên vẹn, bỏ hẳn
  trung gian
  ShellExecute.
- Cả launcher lẫn
  module đều ghi một
  dòng "token audit"
  vào file
  UtilityRebuild.log
  lúc khởi động: từng
  privilege DISM cần
  là có/bật, có/tắt
  hay vắng mặt. Nếu
  còn lỗi, đối chiếu
  hai dòng là định vị
  được khâu tước
  quyền, không phải
  đoán nữa.

CA TEST ƯU TIÊN:
1. Mở UtilityRebuild
   (launcher) trong
   WinPE → mở module
   Cài Windows → bấm
   nút ba chấm chọn
   file nguồn: chữ
   trong danh sách ổ
   đĩa và thư mục
   phải nguyên dấu,
   đọc rõ.
2. Chạy lại ca cài
   Tiny11 qua launcher:
   DISM phải bung tới
   100% như khi mở
   trực tiếp.
3. Nếu còn lỗi 1314:
   gửi file
   UtilityRebuild.log
   (nằm ở thư mục gốc
   của bộ công cụ)
   kèm log cài đặt
   trong QSU-Logs về.

BẢN PORTABLE CHO WINPE:
- Gói
  UtilityRebuild-WinPE-Portable-v0.7.51.zip
  cũng đã cập nhật
  module mới (font
  mới); cách tích hợp
  vào boot.wim như
  bản .49.

"""

NEW = "\n".join(
    line if (line.isupper() or set(line) <= set("-") or not line)
    else line
    for line in RAW.split("\n")
)

anchor = "MỚI TRONG v0.7.50 — LAUNCHER HẾT LỖI DISM 1314 + KHUNG CHỌN Ổ ĐÍCH LỚN HƠN"
assert anchor in text, "anchor .50 section not found"
text = text.replace(anchor, NEW + anchor, 1)
open(DST, "w", encoding="utf-8").write(text)
print("OK ->", DST)
