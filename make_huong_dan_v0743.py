#!/usr/bin/env python3
# Build drop_v0.7.43/HUONG-DAN.txt from the v0.7.42 file: bump the header
# version and insert the v0.7.43 section before the v0.7.42 section,
# keeping the cumulative layout of previous drops.
SRC = "/home/hatch/workspace/utility_rebuild/drop_v0.7.42/HUONG-DAN.txt"
DST = "/home/hatch/workspace/utility_rebuild/drop_v0.7.43/HUONG-DAN.txt"

text = open(SRC, encoding="utf-8").read()
text = text.replace(
    "UTILITY REBUILD v0.7.42 — BẢN TEST (Rust)",
    "UTILITY REBUILD v0.7.43 — BẢN TEST (Rust)", 1)

NEW = """MỚI TRONG v0.7.43 — ĐÓNG DẤU PHIÊN BẢN, SỬA CÀI VLC, CÀI THÊM SREMOTE
--------------------------------------------------------------------
1. ĐÓNG DẤU PHIÊN BẢN (anh
chốt 04/12/2026 sau ca máy
"vila" phải suy luận bản
build từ giờ gửi tin): từ
bản này, phiên bản lấy từ
MỘT hằng số chung trong thư
viện qsu_common và hiện ở:
- Tiêu đề cửa sổ wizard +
  dòng log đầu tiên của
  wizard.
- Chân màn hình tiến trình
  WinPE + dòng log đầu tiên
  của engine (kể cả dòng mở
  đầu ở console).
- Tiêu đề launcher (thanh
  tiêu đề và dòng chữ lớn
  trong cửa sổ).
- Dòng đầu của log hậu cài
  PostInstall.log trên máy
  mới.
Chụp màn hình hay gửi đoạn
log nào về cũng đọc ra ngay
đang chạy bản build nào.

2. SỬA CÀI VLC: bộ cài VLC
trong thư mục đệm của hậu
cài đổi tên file từ VLC.exe
thành VLCSetup.exe. Nguyên
nhân ca máy "vila": bộ cài
của VideoLAN tự nhận diện
tiến trình đang chạy theo
tên file — file đệm trùng
tên vlc.exe khiến nó tưởng
VLC đang mở, bấm OK là nó
tự đóng, ở chế độ im lặng
thì thoát êm mà không cài
gì. Đổi tên file đệm là hết;
nội dung bộ cài và mã băm
kiểm chứng giữ nguyên.

3. CÀI THÊM SREMOTE CÙNG
BƯỚC TAILSCALE (anh chốt
04/12/2026 — "Cài sremote
chung Tailscale, đường
remote khi không qua RDP"):
script đường vào sau cài
(Reentry) nay cài thêm
sremote từ thư mục custom,
ngay sau bộ cài Tailscale
và trước lệnh join tailnet,
cùng mẫu chạy im lặng:
- Có file *sremote*.msi
  trong custom: cài bằng
  msiexec /quiet /norestart.
- Có file *sremote*.exe:
  chạy với /quiet.
- Chỉ có *sremote*.zip:
  KHÔNG tự giải nén/cài —
  báo cáo ReentryReport.txt
  ghi rõ để kỹ thuật xử lý.
Báo cáo ReentryReport.txt
có thêm dòng "SRemote: ..."
(nêu đã cài / bỏ qua /
thấy zip không tự cài).
Việc cần làm phía kỹ thuật:
thả bộ cài sremote (.msi
hoặc .exe) vào thư mục
custom cạnh wizard trước
khi cài — như cách đang
thả bộ cài Tailscale. Máy
cài ảnh Lite bị cắt RDP
host (ca máy "nghe") sẽ có
sremote làm đường vào thay
thế, cạnh UltraViewer của
hậu cài.

Chưa có trong bản này:
trigger tự chạy hậu cài
cấy thẳng vào ảnh offline
(vụ ảnh Lite nuốt trigger
của unattend) và gói remote
đi qua thư mục custom kiểu
khác — hai mục này chờ anh
chốt riêng. AnyDesk không
đưa vào bản này.

CA TEST ƯU TIÊN:
1. Mở wizard + launcher:
   tiêu đề hiện v0.7.43;
   dòng log đầu tiên của
   wizard ghi v0.7.43.
2. Cài mới một máy: log
   WinPE dòng đầu và chân
   màn hình tiến trình đều
   ghi v0.7.43; hậu cài cài
   VLC trọn (không còn ca
   "VLC đang chạy" oan);
   PostInstall.log mở đầu
   bằng dòng v0.7.43.
3. Ca sremote: thả bộ cài
   sremote vào custom, cài
   mới một máy (có bật
   đường vào Tailscale):
   ReentryReport.txt có
   dòng "SRemote: đã cài
   sremote..." và vào lại
   máy được bằng sremote.
4. Các ca còn treo của
   .42/.41/.40/.39 giữ
   nguyên (tắt hẳn Windows
   Update, wizard mở dùng
   ngay, tài khoản khớp ô
   điền, tin SETUP_COMPLETED).

"""

anchor = "MỚI TRONG v0.7.42 — MÁY MỚI TẮT HẲN WINDOWS UPDATE NGAY TỪ WINPE"
assert anchor in text, "anchor section not found"
text = text.replace(anchor, NEW + anchor, 1)

open(DST, "w", encoding="utf-8").write(text)
print("written", DST, len(text))
