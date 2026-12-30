#!/usr/bin/env python3
# Build drop_v0.7.46/HUONG-DAN.txt from the v0.7.45 file: bump the header
# version and insert the v0.7.46 section before the v0.7.45 section,
# keeping the cumulative layout of previous drops.
SRC = "/home/hatch/workspace/utility_rebuild/drop_v0.7.45/HUONG-DAN.txt"
DST = "/home/hatch/workspace/utility_rebuild/drop_v0.7.46/HUONG-DAN.txt"

text = open(SRC, encoding="utf-8").read()
text = text.replace(
    "UTILITY REBUILD v0.7.45 — BẢN TEST (Rust)",
    "UTILITY REBUILD v0.7.46 — BẢN TEST (Rust)", 1)

NEW = """MỚI TRONG v0.7.46 — BẢN CHẨN ĐOÁN #3: LOG GHI THÊM TOẠ ĐỘ VÀ BẢNG RECT
--------------------------------------------------------------------
Bản này vẫn KHÔNG sửa lỗi
và KHÔNG đổi cách chạy —
chỉ bổ sung cho nhật ký
của bản .45.

Log thực địa của bản .45
đã cho thấy: module khởi
động bình thường, dòng
kiểm tra ghi cửa sổ và
mọi nút đều hiện và mở
khoá — nhưng 52 lần
nhấn/thả chuột trong
phiên không trúng một
nút bấm nào (chỉ trúng
ô nhập driver và một
nhãn, còn lại là nền
cửa sổ) và số lần bấm
nút bằng 0 từ đầu tới
cuối. Bản .45 chưa ghi
toạ độ cú nhấn và hình
chữ nhật của các nút
nên chưa kết luận được
vì sao cú bấm trượt.

Bản .46 ghi thêm vào
cùng file
CaiDatWinWinPE.log:
- Mỗi dòng nhấn/thả
  chuột kèm TOẠ ĐỘ
  at=(x,y).
- Sau khi mở module và
  sau mỗi lần làm mới
  giao diện: BẢNG hình
  chữ nhật của các nút
  và control chính (mỗi
  control một dòng
  "rect: ..."), cùng hệ
  toạ độ với cú nhấn —
  đối chiếu là biết cú
  bấm rơi vào đâu so
  với vùng của nút.
- Một dòng DPI của cửa
  sổ chính lúc khởi
  động.

KHI MODULE KHÔNG PHẢN
HỒI, CHẠY CA CHẨN ĐOÁN
NHƯ SAU:
1. Mở module Cài Windows
   trong WinPE.
2. Bấm MỖI nút MỘT LẦN
   THẬT CHẬM: Chọn file...,
   Nạp nguồn, Quét lại
   ổ đĩa, Đóng — bấm kể
   cả khi bấm không ăn.
3. Chờ khoảng 10 giây.
4. Gửi file
   CaiDatWinWinPE.log về
   (file nằm cạnh
   CaiDatWinWinPE.exe
   trong thư mục modules;
   gửi cả file, không
   cần chụp màn hình).

CA TEST ƯU TIÊN:
1. Chép gói .46 vào USB
   Anhdv, boot WinPE, mở
   module và chạy ca chẩn
   đoán ở trên rồi gửi
   file log về.
2. Các ca còn treo của
   .45/.44/.43/.42/.41/.40/.39
   giữ nguyên (nhật ký
   chẩn đoán .45/.44, đóng
   dấu phiên bản, VLC cài
   trọn, sremote cùng
   bước Tailscale, tắt
   hẳn Windows Update,
   wizard mở dùng ngay,
   tài khoản khớp ô điền,
   tin SETUP_COMPLETED).

"""

anchor = "MỚI TRONG v0.7.45 — BẢN CHẨN ĐOÁN #2: LOG GHI THÊM LOẠI SỰ KIỆN"
assert anchor in text, "anchor section not found"
text = text.replace(anchor, NEW + anchor, 1)

open(DST, "w", encoding="utf-8").write(text)
print("written", DST, len(text))
