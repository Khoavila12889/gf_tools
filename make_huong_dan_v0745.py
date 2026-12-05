#!/usr/bin/env python3
# Build drop_v0.7.45/HUONG-DAN.txt from the v0.7.44 file: bump the header
# version and insert the v0.7.45 section before the v0.7.44 section,
# keeping the cumulative layout of previous drops.
SRC = "/home/hatch/workspace/utility_rebuild/drop_v0.7.44/HUONG-DAN.txt"
DST = "/home/hatch/workspace/utility_rebuild/drop_v0.7.45/HUONG-DAN.txt"

text = open(SRC, encoding="utf-8").read()
text = text.replace(
    "UTILITY REBUILD v0.7.44 — BẢN TEST (Rust)",
    "UTILITY REBUILD v0.7.45 — BẢN TEST (Rust)", 1)

NEW = """MỚI TRONG v0.7.45 — BẢN CHẨN ĐOÁN #2: LOG GHI THÊM LOẠI SỰ KIỆN
--------------------------------------------------------------------
Bản này vẫn KHÔNG sửa lỗi
và KHÔNG đổi cách chạy —
chỉ bổ sung cho nhật ký
của bản .44.

Log thực địa của bản .44
đã cho thấy: module khởi
động bình thường, liệt kê
ổ đĩa xong trong khoảng
1 giây, các nút được mở
khoá, nhịp tim chạy đều —
nhưng bấm nút nào cũng
không tới được phần xử
lý, kể cả nút Đóng. Bản
.44 mới đếm được số sự
kiện chứ chưa ghi loại
sự kiện nên chưa kết
luận được điểm gãy.

Bản .45 ghi thêm vào
cùng file
CaiDatWinWinPE.log:
- Từng sự kiện kèm LOẠI
  và tên control: nhấn/
  thả chuột, bấm nút,
  chọn trong danh sách,
  đóng cửa sổ, phím bấm
  (không ghi ký tự đã
  gõ, không ghi mã phím
  ở ô mật khẩu).
- Ngay sau khi mở module:
  trạng thái hiển thị
  ban đầu của cửa sổ
  trình duyệt file.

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
1. Chép gói .45 vào USB
   Anhdv, boot WinPE, mở
   module và chạy ca chẩn
   đoán ở trên rồi gửi
   file log về.
2. Các ca còn treo của
   .44/.43/.42/.41/.40/.39
   giữ nguyên (nhật ký
   chẩn đoán .44, đóng
   dấu phiên bản, VLC cài
   trọn, sremote cùng
   bước Tailscale, tắt
   hẳn Windows Update,
   wizard mở dùng ngay,
   tài khoản khớp ô điền,
   tin SETUP_COMPLETED).

"""

anchor = "MỚI TRONG v0.7.44 — BẢN CHẨN ĐOÁN: MODULE WINPE TỰ GHI LOG RA FILE"
assert anchor in text, "anchor section not found"
text = text.replace(anchor, NEW + anchor, 1)

open(DST, "w", encoding="utf-8").write(text)
print("written", DST, len(text))
