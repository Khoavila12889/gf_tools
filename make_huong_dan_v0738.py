#!/usr/bin/env python3
# Build drop_v0.7.38/HUONG-DAN.txt from the v0.7.37 file: bump the header
# version and insert the v0.7.38 section before the v0.7.37 section,
# keeping the cumulative layout of previous drops.
SRC = "/home/hatch/workspace/utility_rebuild/drop_v0.7.37/HUONG-DAN.txt"
DST = "/home/hatch/workspace/utility_rebuild/drop_v0.7.38/HUONG-DAN.txt"

text = open(SRC, encoding="utf-8").read()
text = text.replace(
    "UTILITY REBUILD v0.7.37 — BẢN TEST (Rust)",
    "UTILITY REBUILD v0.7.38 — BẢN TEST (Rust)", 1)

NEW = """MỚI TRONG v0.7.38 — SỬA MODULE "CÀI WINDOWS TRONG WINPE" MỞ LÊN MÀ KHÔNG BẤM ĐƯỢC GÌ
--------------------------------------------------------------------
Thực địa 03/12/2026 trên WinPE của
USB Anhdv: module CaiDatWinWinPE
mở lên bình thường nhưng không
nút nào bấm được. Nguyên nhân:
ngay khi mở, module chạy một lượt
liệt kê ổ đĩa ở luồng nền và khoá
mọi nút cho tới khi liệt kê xong;
bên trong lượt liệt kê có bước đối
chiếu bằng diskpart — công cụ này
phụ thuộc dịch vụ Virtual Disk,
trên các bản WinPE rút gọn/mod
dịch vụ đó không lên được nên
diskpart chờ vô hạn, liệt kê không
bao giờ kết thúc, khoá không bao
giờ nhả (ngay cả nút "Quét lại"
cũng nằm trong nhóm bị khoá).
Bước đối chiếu vốn chỉ là phụ trợ
("không đọc được thì bỏ qua, dùng
số liệu Win32") nên không được
phép treo cả module.

Bản này đặt GIỚI HẠN THỜI GIAN
cho mọi lệnh ngoài trên đường
liệt kê: diskpart tối đa 20 giây,
lệnh vol 5 giây, hai đường dự
phòng liệt kê đĩa (PowerShell
30 giây, diskpart 20 giây) — quá
hạn thì huỷ lệnh và liệt kê kết
thúc bằng số liệu đọc trực tiếp
như thiết kế ban đầu. Liệt kê của
wizard và của engine cài đặt cũng
được hưởng cùng giới hạn này.

CA TEST ƯU TIÊN:
1. Mở lại module CaiDatWinWinPE
   ngay trong WinPE của USB Anhdv
   (đúng môi trường đã lỗi) — kỳ
   vọng: danh sách phân vùng/đĩa
   hiện ra và mọi nút bấm được
   (trường hợp xấu nhất là chờ
   thêm vài chục giây nếu diskpart
   của WinPE đó vẫn treo — log sẽ
   ghi đối chiếu bị bỏ qua).
2. Nếu qua được: chọn nguồn ISO +
   một phân vùng đích và chạy thử
   một lượt cài tương tác tới lúc
   hiện nút Khởi động lại.
3. Ca còn treo của wizard: staging
   từ USB qua bước đăng ký BCD
   (bản .37) + cài mới 7/7 ứng dụng
   hậu cài và tin Telegram.

"""

anchor = "MỚI TRONG v0.7.37 — CÀI TỪ USB BOOT: ĐĂNG KÝ BCD ĐÚNG STORE + CHẶN QR THIẾU CẤU HÌNH"
assert anchor in text, "anchor section not found"
text = text.replace(anchor, NEW + anchor, 1)

open(DST, "w", encoding="utf-8").write(text)
print("written", DST, len(text))
