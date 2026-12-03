#!/usr/bin/env python3
# Build drop_v0.7.34/HUONG-DAN.txt from the v0.7.33 file: bump the header
# version and insert the v0.7.34 section before the v0.7.33 section,
# keeping the cumulative layout of previous drops.
SRC = "/home/hatch/workspace/utility_rebuild/drop_v0.7.33/HUONG-DAN.txt"
DST = "/home/hatch/workspace/utility_rebuild/drop_v0.7.34/HUONG-DAN.txt"

text = open(SRC, encoding="utf-8").read()
text = text.replace(
    "UTILITY REBUILD v0.7.33 — BẢN TEST (Rust)",
    "UTILITY REBUILD v0.7.34 — BẢN TEST (Rust)", 1)

NEW = """MỚI TRONG v0.7.34 — SỬA DANH MỤC ỨNG DỤNG HẬU CÀI (VLC, UNIKEY, SUMATRA)
--------------------------------------------------------------------
Thực địa 03/12 (máy client3 "khoa"):
bước tự cài ứng dụng cơ bản chạy, 4/7
ứng dụng cài xong (UltraViewer, Chrome,
7-Zip, Notepad++), nhưng 3 ứng dụng bị
chặn oan dù tải đúng file chính hãng:

- VLC: mã SHA256 ghim trong danh mục
  bị sai 1 ký tự khi gõ — file tải về
  đúng bản chính hãng vẫn bị coi là
  "SHA256 mismatch". Đã sửa đúng mã
  (đối chiếu lại từ file tải tại
  download.videolan.org ngày 03/12).
- UniKey: mã ghim thiếu 1 ký tự (chỉ
  63/64 ký tự) nên không bao giờ khớp.
  Đã bổ sung đủ 64 ký tự (đối chiếu từ
  unikey.org ngày 03/12). Từ bản này có
  thêm kiểm tra tự động: mọi mã ghim
  trong danh mục phải đủ 64 ký tự hex.
- SumatraPDF: bộ cài chạy xong nhưng
  ứng dụng cài theo người dùng (vào
  thư mục AppData), trong khi bước
  kiểm tra chỉ quét Program Files nên
  báo "thiếu file". Nay kiểm tra thêm
  cả thư mục AppData của người dùng.

Không đổi gì khác: lính canh Tailscale,
đường vào sau cài, wizard và engine
giữ nguyên như v0.7.33.

CA TEST ƯU TIÊN: cài mới 1 máy bằng
bản .34 — kỳ vọng cả 7 ứng dụng đều
xong (VLC/UniKey qua được bước đối
chiếu hash, SumatraPDF được nhận
diện đã cài), tin Telegram "cài xong"
về điện thoại đầy đủ.

"""

anchor = "MỚI TRONG v0.7.33 — TAILSCALE TỰ CHỮA"
assert anchor in text, "anchor section not found"
text = text.replace(anchor, NEW + anchor, 1)

open(DST, "w", encoding="utf-8").write(text)
print("written", DST, len(text))
