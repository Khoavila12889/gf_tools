#!/usr/bin/env python3
# Build drop_v0.7.42/HUONG-DAN.txt from the v0.7.41 file: bump the header
# version and insert the v0.7.42 section before the v0.7.41 section,
# keeping the cumulative layout of previous drops.
SRC = "/home/hatch/workspace/utility_rebuild/drop_v0.7.41/HUONG-DAN.txt"
DST = "/home/hatch/workspace/utility_rebuild/drop_v0.7.42/HUONG-DAN.txt"

text = open(SRC, encoding="utf-8").read()
text = text.replace(
    "UTILITY REBUILD v0.7.41 — BẢN TEST (Rust)",
    "UTILITY REBUILD v0.7.42 — BẢN TEST (Rust)", 1)

NEW = """MỚI TRONG v0.7.42 — MÁY MỚI TẮT HẲN WINDOWS UPDATE NGAY TỪ WINPE
--------------------------------------------------------------------
Quan sát thực địa: ảnh cài bung
100% -> máy restart -> bản
Windows mới boot lên chạy các
bước đầu, trong đó có Windows
Update TỰ CHẠY (tự kiểm tra,
tải, cài — và có thể tự khởi
động lại máy giữa lúc hậu cài
đang chạy; ca máy "demo" ngày
04/12 mất kết nối Tailscale
giữa cửa sổ đăng nhập đầu,
nghi do update chen vào).

Bản này xử lý tận gốc theo
chốt "tắt hẳn, kỹ thuật chủ
động bật khi cần": ngay trong
WinPE, sau khi bung ảnh xong
và TRƯỚC lần boot đầu tiên,
engine ghi thẳng vào registry
offline của bản Windows mới
hai lớp:

1. Policy NoAutoUpdate = 1
   (Windows Update không tự
   kiểm tra/tải/cài ở mọi pha,
   kể cả bước kiểm tra update
   lúc OOBE).
2. Vô hiệu (Start = 4) ba
   dịch vụ: wuauserv (Windows
   Update), UsoSvc (Update
   Orchestrator), WaaSMedicSvc
   (dịch vụ chuyên tự bật lại
   Windows Update — tắt thiếu
   nó thì không bền).

Áp dụng cho cả hai hồ sơ
STANDARD và CORE (engine dùng
chung). Log cài đặt có dòng
"[Cơ chế] Windows Update
(v0.7.42): đã TẮT HẲN..." khi
xong trọn vẹn; nếu có lớp lỗi
sẽ ghi CẢNH BÁO nêu rõ phần
xong/phần lỗi và ca cài vẫn
tiếp tục.

CÁCH BẬT LẠI UPDATE (khi kỹ
thuật cần):
1. Xoá giá trị NoAutoUpdate
   tại HKLM\\SOFTWARE\\Policies\\
   Microsoft\\Windows\\
   WindowsUpdate\\AU (regedit).
2. Mở services.msc, đặt
   Startup type của Windows
   Update, Update Orchestrator
   và Windows Update Medic
   Service về Manual/Automatic
   rồi Start các dịch vụ.

Chưa áp dụng cho module Cài
Đặt Win Trong WinPE (cài
tương tác, kỹ thuật đứng
cạnh máy).

CA TEST ƯU TIÊN:
1. Cài mới một máy (wizard):
   kỳ vọng log WinPE có dòng
   "đã TẮT HẲN" của v0.7.42;
   máy lên desktop, vào
   Settings > Windows Update
   thấy không tự kiểm tra,
   services.msc thấy ba dịch
   vụ trên ở trạng thái
   Disabled.
2. Ca .41 còn treo: mở wizard
   dùng ngay, quét chạy khi
   chọn ISO.
3. Ca .40 còn treo: tài khoản
   máy mới khớp ô đã điền.
4. Ca .39 còn treo: tin
   SETUP_COMPLETED sau cài.

"""

anchor = "MỚI TRONG v0.7.41 — WIZARD MỞ LÀ DÙNG NGAY, KHÔNG QUÉT LÚC KHỞI ĐỘNG"
assert anchor in text, "anchor section not found"
text = text.replace(anchor, NEW + anchor, 1)

open(DST, "w", encoding="utf-8").write(text)
print("written", DST, len(text))
