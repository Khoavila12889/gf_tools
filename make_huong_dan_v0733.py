#!/usr/bin/env python3
# Build drop_v0.7.33/HUONG-DAN.txt from the v0.7.32 file: bump the header
# version and insert the v0.7.33 section before the v0.7.32 section,
# keeping the cumulative layout of previous drops.
SRC = "/home/hatch/workspace/utility_rebuild/drop_v0.7.32/HUONG-DAN.txt"
DST = "/home/hatch/workspace/utility_rebuild/drop_v0.7.33/HUONG-DAN.txt"

text = open(SRC, encoding="utf-8").read()
text = text.replace(
    "UTILITY REBUILD v0.7.32 — BẢN TEST (Rust)",
    "UTILITY REBUILD v0.7.33 — BẢN TEST (Rust)", 1)

NEW = """MỚI TRONG v0.7.33 — TAILSCALE TỰ CHỮA (MÁY TỰ VÀO LẠI MẠNG, KHÔNG CẦN NGƯỜI TẠI CHỖ)
--------------------------------------------------------------------
Thực địa 02/12: một máy cài xong đã vào
tailnet và mở RDP được, nhưng ~7 phút
sau Tailscale tự văng về trạng thái
"Please log in" rồi nằm offline — phải
nhờ người tại chỗ chạy lại Reentry.cmd
bằng tay mới hồi. Với người dùng không
thạo máy tính, cách đó không đạt. Bản
này sửa theo hướng máy TỰ HỒI:

- Sau cài, máy có một "lính canh"
  (scheduled task chạy quyền SYSTEM,
  kiểm tra mỗi 5 phút và lúc khởi
  động): thấy Tailscale mất IP tailnet
  (bị văng đăng nhập, dịch vụ dừng...)
  là tự bật dịch vụ và join lại bằng
  auth key đã lưu — người tại chỗ
  không phải làm gì, máy tự lên lại
  trong vòng vài phút.
- Mọi lần lính canh phải xử lý đều
  ghi vào ProgramData\\QSU\\
  TailscaleGuard.log trên máy client
  (máy khỏe thì không ghi gì).
- Đánh đổi có chủ đích: auth key nay
  ĐƯỢC GIỮ LẠI trên máy trong file
  ProgramData\\QSU\\tskey.dat, khóa
  chặt chỉ SYSTEM + Administrators
  đọc được (trước đây key tự xoá
  cùng Reentry.cmd — an toàn hơn
  nhưng máy rớt mạng là chết hẳn
  đường vào). Reentry.cmd vẫn tự
  xoá như cũ.
- Bước join ở cuối setup nay được
  xác minh bằng IP tailnet thật,
  không chỉ dựa vào mã thoát của
  lệnh join như trước.

"""

anchor = "MỚI TRONG v0.7.32 — TỰ CÀI ỨNG DỤNG CƠ BẢN CHO CẢ HỒ SƠ CORE"
assert anchor in text, "anchor section not found"
text = text.replace(anchor, NEW + anchor, 1)

open(DST, "w", encoding="utf-8").write(text)
print("written", DST, len(text))
