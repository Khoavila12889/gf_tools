#!/usr/bin/env python3
# Build drop_v0.7.40/HUONG-DAN.txt from the v0.7.39 file: bump the header
# version and insert the v0.7.40 section before the v0.7.39 section,
# keeping the cumulative layout of previous drops.
SRC = "/home/hatch/workspace/utility_rebuild/drop_v0.7.39/HUONG-DAN.txt"
DST = "/home/hatch/workspace/utility_rebuild/drop_v0.7.40/HUONG-DAN.txt"

text = open(SRC, encoding="utf-8").read()
text = text.replace(
    "UTILITY REBUILD v0.7.39 — BẢN TEST (Rust)",
    "UTILITY REBUILD v0.7.40 — BẢN TEST (Rust)", 1)

NEW = """MỚI TRONG v0.7.40 — Ô TÀI KHOẢN KHÔNG CÒN TỰ ĐIỀN THEO MÁY CHẠY WIZARD
--------------------------------------------------------------------
Thực địa 04/12/2026, hai ca liên
tiếp cùng vấp một lỗi: máy
"khoa-2" (buổi sáng) và máy
"demo" (buổi trưa) đều cài xong
với tài khoản "licen" — trong
khi người cài chỉ đặt TÊN MÁY,
không hề gõ "licen". Nguyên
nhân: ô Tài khoản trong wizard
có cơ chế tự điền — ô trống thì
nó tự nạp tên user hiện tại
(%USERNAME%) của MÁY ĐANG CHẠY
WIZARD. Máy test có user là
"licen" nên ô tài khoản lặng lẽ
thành "licen", máy mới tạo đúng
tài khoản đó, còn người cài
remote bằng tên mình đặt thì
trượt cả hai ca.

Bản này bỏ hẳn nguồn tự điền
đó: ô Tài khoản nay LUÔN khởi
đầu là "Admin" — cố định,
giống nhau trên mọi máy chạy
wizard, không phụ thuộc user
của máy chủ. Muốn đặt tài
khoản khác thì gõ thẳng vào ô
trước khi bấm cài; tên không
hợp lệ vẫn bị chặn ở bước
staging như trước.

Lưu ý ca demo còn một vấn đề
riêng đã ghi nhận, CHƯA sửa ở
bản này: máy khởi động lại giữa
chừng trong cửa sổ đăng nhập
đầu (AutoLogon chỉ có 1 lượt)
thì chuỗi hậu cài khựng ở màn
hình đăng nhập và máy mất
Tailscale — gặp ca này thì
đăng nhập tay một lần tại máy
bằng đúng tài khoản đã đặt,
hậu cài sẽ chạy tiếp.

CA TEST ƯU TIÊN:
1. Cài mới một máy: mở wizard
   trên máy chủ bất kỳ — kỳ
   vọng ô Tài khoản hiện sẵn
   "Admin" (không phải tên user
   của máy chủ); gõ tài khoản
   tuỳ ý (ví dụ "demo") rồi cài
   — máy mới phải có đúng tài
   khoản đã gõ, remote vào được
   bằng tài khoản đó.
2. Ca .39 còn treo: cài mới
   bằng wizard có sẵn cấu hình
   Telegram — kỳ vọng máy mới
   tự gửi SETUP_COMPLETED,
   Installers trống sau khi
   hoàn tất.

"""

anchor = "MỚI TRONG v0.7.39 — MÁY MỚI TỰ CÓ CẤU HÌNH TELEGRAM + TRÌNH TỰ HOÀN TẤT HẬU CÀI"
assert anchor in text, "anchor section not found"
text = text.replace(anchor, NEW + anchor, 1)

open(DST, "w", encoding="utf-8").write(text)
print("written", DST, len(text))
