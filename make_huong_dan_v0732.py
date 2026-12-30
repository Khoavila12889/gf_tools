#!/usr/bin/env python3
# Build drop_v0.7.32/HUONG-DAN.txt from the v0.7.31 file: bump the header
# version and insert the v0.7.32 section before the v0.7.30 section,
# keeping the cumulative layout of previous drops.
SRC = "/home/hatch/workspace/utility_rebuild/drop_v0.7.31/HUONG-DAN.txt"
DST = "/home/hatch/workspace/utility_rebuild/drop_v0.7.32/HUONG-DAN.txt"

text = open(SRC, encoding="utf-8").read()
text = text.replace(
    "UTILITY REBUILD v0.7.31 — BẢN TEST (Rust)",
    "UTILITY REBUILD v0.7.32 — BẢN TEST (Rust)", 1)

NEW = """MỚI TRONG v0.7.32 — TỰ CÀI ỨNG DỤNG CƠ BẢN CHO CẢ HỒ SƠ CORE
--------------------------------------------------------------------
Bản .30/.31 có lỗi đã rõ nguyên nhân:
máy cài bằng hồ sơ CORE (Tiny11 Core)
KHÔNG tự cài ứng dụng nào — theo thiết
kế cũ hồ sơ CORE bỏ qua hẳn bước hậu
cài, chỉ hồ sơ STANDARD mới có (thực
địa 02/12: hai ca cài CORE đều thiếu
Chrome/7-Zip/UltraViewer). Bản này sửa
tận gốc:

- Hồ sơ CORE nay cũng tự cài ứng dụng
  như STANDARD: engine chuẩn bị sẵn
  PostInstall.ps1, unattend CORE mang
  thêm đúng một lệnh FirstLogonCommands
  để chạy nó ở lần đăng nhập đầu. Các
  quy tắc an toàn của CORE giữ nguyên:
  không inject driver offline, không
  chép WinRE.
- Danh mục ứng dụng cơ bản — script tự
  tải bản chính hãng và đối chiếu
  SHA256 trước khi cài lặng:
  UltraViewer, Chrome, 7-Zip,
  Notepad++, VLC, SumatraPDF (đọc PDF).
- Ứng dụng không có bản cài lặng thì
  script tải về + giải nén sẵn vào
  ProgramData\\QSU\\Manual\\<tên> kèm
  file CAN-CAI-TAY.txt để cài tay —
  hiện có UniKey (bản portable, chạy
  ngay file UniKeyNT.exe là gõ được
  tiếng Việt).
- Log của engine luôn ghi rõ đã chuẩn
  bị hay bỏ qua bước tự cài, không còn
  im lặng như trước.

"""

anchor = "MỚI TRONG v0.7.30 — ĐƯỜNG VÀO SAU CÀI (RDP + TAILSCALE) CHO CÀI MỚI"
assert anchor in text, "anchor section not found"
text = text.replace(anchor, NEW + anchor, 1)

open(DST, "w", encoding="utf-8").write(text)
print("written", DST, len(text))
