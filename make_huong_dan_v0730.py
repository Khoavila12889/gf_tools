#!/usr/bin/env python3
# Build drop_v0.7.30/HUONG-DAN.txt from the v0.7.28 file: bump the header
# version and insert the v0.7.30 (+ brief v0.7.29) sections before the
# v0.7.28 section, keeping the cumulative layout of previous drops.
SRC = "/home/hatch/workspace/utility_rebuild/drop_v0.7.28/HUONG-DAN.txt"
DST = "/home/hatch/workspace/utility_rebuild/drop_v0.7.30/HUONG-DAN.txt"

text = open(SRC, encoding="utf-8").read()
text = text.replace(
    "UTILITY REBUILD v0.7.28 — BẢN TEST (Rust)",
    "UTILITY REBUILD v0.7.30 — BẢN TEST (Rust)", 1)

NEW = """MỚI TRONG v0.7.30 — ĐƯỜNG VÀO SAU CÀI (RDP + TAILSCALE) CHO CÀI MỚI
--------------------------------------------------------------------
Máy cài mới xong thường không có ai
ngồi cạnh để mở UltraViewer lấy ID —
bản này cho máy TỰ mở đường vào ngay
ở lần đăng nhập đầu tiên:

- Wizard, tab Tuỳ chọn, mục 5 "ĐƯỜNG
  VÀO SAU CÀI" — CHỈ hiện ở chế độ Cài
  mới (Cài đè thì ẩn), mặc định BẬT.
  Ô nhập Tailscale auth key (che ký
  tự). Hộp xác nhận cuối có dòng trạng
  thái đường vào.
- Cuối quá trình cài, một script chạy
  MỘT LẦN: bật Remote Desktop (giữ
  NLA, mở nhóm tường lửa Remote
  Desktop) + cài Tailscale lặng từ thư
  mục custom rồi join tailnet bằng
  auth key với đúng tên máy đã đặt,
  thử lại 10 lần. Kết quả ghi 2 dòng
  vào ReentryReport.txt trên ổ Data.
  Script tự xoá dù thành công hay
  thất bại.
- Auth key KHÔNG vào stage.json/log:
  đi bằng file riêng reentry.key trong
  staging, engine nhúng vào script
  xong ghi đè rỗng + xoá file.
- Áp dụng cả hồ sơ STANDARD và CORE.

CHUẨN BỊ TRƯỚC KHI CÀI: bỏ sẵn bộ cài
Tailscale vào thư mục custom (cơ chế
custom chép vào ProgramData\\QSU của
máy mới, script lấy từ đó để cài).

LƯU Ý:
- Edition Home → tự bỏ qua RDP
  (Home không làm host RDP được).
- Admin TRỐNG mật khẩu → wizard cảnh
  báo ngay từ đầu: RDP không đăng
  nhập qua mạng được. Tailscale vẫn
  join bình thường.
- Không điền auth key → chỉ bật RDP,
  không join tailnet.

CA TEST ƯU TIÊN CỦA BẢN NÀY (T1–T6):
- T1: Cài mới (preserve) + BẬT đường
  vào + admin CÓ mật khẩu + có auth
  key, edition Pro → máy tự về
  desktop; hiện trong tailnet đúng
  tên máy; RDP từ PC của anh bằng tên
  MagicDNS + tài khoản wizard thành
  công; nhận đủ thông báo.
- T2: Như T1 nhưng hồ sơ CORE → vào
  thẳng desktop, RDP + Tailscale vẫn
  áp dụng đủ.
- T3: Admin TRỐNG mật khẩu + bật tuỳ
  chọn → wizard cảnh báo trước khi
  bắt đầu; Tailscale vẫn join; không
  kẹt bước nào.
- T4: TẮT tuỳ chọn → hành vi y hệt
  bản hiện tại (hồi quy).
- T5: Auth key SAI/hết hạn → cài vẫn
  hoàn tất về desktop; lỗi nằm trong
  log + ReentryReport.txt trên ổ
  Data; script + key vẫn tự xoá.
- T6: Kiểm tra rò rỉ: tìm mật khẩu
  admin + auth key trong install-*.log,
  stage.json, báo cáo → phải KHÔNG có.

MỚI TRONG v0.7.29 — ĐÓNG GÓI 1 FILE EXE + QR (bản phát hành từ máy PC)
--------------------------------------------------------------------
Đóng gói dạng single-exe; wizard thêm
module QR + Wi-Fi; tab Thông báo có 4
nút QR. (Bản này do anh build và phát
hành thẳng từ PC ngày 2026-11-30.)

"""

anchor = "MỚI TRONG v0.7.28"
assert text.count(anchor) == 1, "anchor count=%d" % text.count(anchor)
text = text.replace(anchor, NEW + anchor, 1)
open(DST, "w", encoding="utf-8").write(text)
print("HUONG-DAN v0.7.30 OK, %d chars" % len(text))
