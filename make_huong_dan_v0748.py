#!/usr/bin/env python3
# Build drop_v0.7.48/HUONG-DAN.txt from the v0.7.47 file: bump the header
# version and insert the v0.7.48 section before the v0.7.47 section,
# keeping the cumulative layout of previous drops.
SRC = "/home/hatch/workspace/utility_rebuild/drop_v0.7.47/HUONG-DAN.txt"
DST = "/home/hatch/workspace/utility_rebuild/drop_v0.7.48/HUONG-DAN.txt"

text = open(SRC, encoding="utf-8").read()
text = text.replace(
    "UTILITY REBUILD v0.7.47 — BẢN TEST (Rust)",
    "UTILITY REBUILD v0.7.48 — BẢN TEST (Rust)", 1)

NEW = """MỚI TRONG v0.7.48 — SỬA TREO BƯỚC FORMAT TRONG WINPE
--------------------------------------------------------------------
Đây là bản SỬA LỖI cho
bước format phân vùng
đích khi cài Windows
trong WinPE (áp cho cả
module Cài Windows
trong WinPE lẫn engine
của wizard).

ĐÃ SỬA GÌ:
- Ca thực địa 08/12/2026
  (máy ảo w11, WinPE
  Anhdv): chọn ISO
  Tiny11, nạp nguồn OK,
  bấm cài thì bước
  format ổ C: đứng im
  hơn 8 phút. Log cho
  thấy: WinPE rút gọn
  KHÔNG có format.com,
  tool vòng sang
  diskpart thì diskpart
  chờ dịch vụ Virtual
  Disk vô hạn — vì lệnh
  format chạy KHÔNG có
  giới hạn thời gian.
- Nay cơ chế format là
  MỘT hàm dùng chung
  trong thư viện chung:
  format.com gọi theo
  đường dẫn tuyệt đối
  trong thư mục hệ
  thống của WinPE;
  diskpart dự phòng có
  thêm dòng exit chốt
  script; CẢ HAI đường
  đều giới hạn 120 giây
  — quá hạn thì huỷ
  tiến trình con, bước
  format DỪNG và ghi
  rõ vào log thay vì
  treo im lặng.
- Đường nào báo thành
  công cũng phải qua
  một probe: tool tự
  ghi rồi xoá một file
  tạm trên chính phân
  vùng đích; ổ chưa
  ghi được (còn RAW)
  thì vẫn tính là
  format thất bại và
  bước cài dừng tại
  đó, không bung ảnh
  tiếp.

CA TEST ƯU TIÊN:
1. Chép gói .48 vào máy
   ảo w11 (WinPE Anhdv),
   mở module Cài Windows
   trong WinPE, chạy lại
   đúng ca đã treo: chọn
   ISO Tiny11 → Nạp
   nguồn → chọn đích C:
   → tick Format + Ảnh
   rút gọn (Tiny11 Core)
   → BẮT ĐẦU CÀI ĐẶT.
   Bước format phải qua
   trong vài giây (log
   có dòng probe ghi
   được sau format),
   hoặc nếu môi trường
   vẫn lỗi thì DỪNG
   trong vòng 120 giây
   kèm dòng log rõ ràng
   — tuyệt đối không
   treo im lặng như
   bản .47.
2. Cài phải chạy tiếp
   qua bung ảnh, chốt
   boot, và máy khởi
   động lại vào Windows
   mới (tài khoản Admin
   như đã đặt).
3. Nếu còn lỗi: gửi file
   UtilityRebuild.log ở
   thư mục gốc của bộ
   công cụ về (gửi cả
   file, không cần chụp
   màn hình).

"""

anchor = "MỚI TRONG v0.7.47 — SỬA LỖI BẤM NÚT TRONG WINPE + MỘT LOG CHUNG"
assert anchor in text, "anchor section not found"
text = text.replace(anchor, NEW + anchor, 1)

open(DST, "w", encoding="utf-8").write(text)
print("HUONG-DAN v0.7.48 written")
