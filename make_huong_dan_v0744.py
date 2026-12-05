#!/usr/bin/env python3
# Build drop_v0.7.44/HUONG-DAN.txt from the v0.7.43 file: bump the header
# version and insert the v0.7.44 section before the v0.7.43 section,
# keeping the cumulative layout of previous drops.
SRC = "/home/hatch/workspace/utility_rebuild/drop_v0.7.43/HUONG-DAN.txt"
DST = "/home/hatch/workspace/utility_rebuild/drop_v0.7.44/HUONG-DAN.txt"

text = open(SRC, encoding="utf-8").read()
text = text.replace(
    "UTILITY REBUILD v0.7.43 — BẢN TEST (Rust)",
    "UTILITY REBUILD v0.7.44 — BẢN TEST (Rust)", 1)

NEW = """MỚI TRONG v0.7.44 — BẢN CHẨN ĐOÁN: MODULE WINPE TỰ GHI LOG RA FILE
--------------------------------------------------------------------
Bản này KHÔNG sửa lỗi và
KHÔNG đổi cách chạy — chỉ
thêm một cơ chế: module
"Cài Windows trong WinPE"
(CaiDatWinWinPE.exe) tự ghi
nhật ký ra file, để lần
chạy sau nếu module có
biểu hiện lạ thì chẩn đoán
đi từ file log thay vì
chụp hình mô tả qua lại.

File log:
- Tên: CaiDatWinWinPE.log
- Nằm NGAY CẠNH file
  CaiDatWinWinPE.exe (trong
  thư mục modules của bộ
  công cụ trên USB/ổ chứa
  công cụ).
- Mỗi lần mở module là một
  phiên mới ghi nối vào
  cuối file, mở đầu bằng
  dòng ghi rõ phiên bản
  v0.7.44.
- Ghi đầy đủ các mốc: khởi
  động, liệt kê ổ đĩa (từng
  lần gọi diskpart/vol),
  mỗi lần bấm nút, các bước
  mở trình duyệt file, hộp
  thoại sắp hiện, và dòng
  nhịp tim mỗi 2 giây. Dòng
  nào cũng được đẩy xuống
  đĩa ngay — máy có treo
  thì phần đã ghi vẫn còn
  nguyên để đọc lại.

Khi module đứng hình/không
bấm được (ca WinPE Anhdv
ngày 05/12/2026: module
hiện đủ giao diện và dòng
trạng thái liệt kê xong
nhưng không thao tác nào
có tác dụng, kể cả nút
Đóng):
1. Cứ để nguyên vậy, chờ
   thêm khoảng 10 giây.
2. Sau đó tắt module/mở
   lại cũng được — file log
   giữ nguyên, không mất.
3. Gửi file
   CaiDatWinWinPE.log về
   (gửi cả file, không cần
   chụp màn hình). Dòng
   mốc cuối cùng trong log
   chỉ đúng bước module
   đang kẹt.

CA TEST ƯU TIÊN:
1. Chép gói .44 vào USB
   Anhdv, boot WinPE, mở
   module Cài Windows trong
   WinPE, thao tác như ca
   ngày 05/12 (bấm Chọn
   file..., Nạp nguồn — kể
   cả khi bấm không ăn) rồi
   gửi file
   CaiDatWinWinPE.log về.
2. Các ca còn treo của
   .43/.42/.41/.40/.39 giữ
   nguyên (đóng dấu phiên
   bản, VLC cài trọn, sremote
   cùng bước Tailscale, tắt
   hẳn Windows Update,
   wizard mở dùng ngay, tài
   khoản khớp ô điền, tin
   SETUP_COMPLETED).

"""

anchor = "MỚI TRONG v0.7.43 — ĐÓNG DẤU PHIÊN BẢN, SỬA CÀI VLC, CÀI THÊM SREMOTE"
assert anchor in text, "anchor section not found"
text = text.replace(anchor, NEW + anchor, 1)

open(DST, "w", encoding="utf-8").write(text)
print("written", DST, len(text))
