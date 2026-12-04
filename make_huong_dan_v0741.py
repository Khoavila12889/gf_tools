#!/usr/bin/env python3
# Build drop_v0.7.41/HUONG-DAN.txt from the v0.7.40 file: bump the header
# version and insert the v0.7.41 section before the v0.7.40 section,
# keeping the cumulative layout of previous drops.
SRC = "/home/hatch/workspace/utility_rebuild/drop_v0.7.40/HUONG-DAN.txt"
DST = "/home/hatch/workspace/utility_rebuild/drop_v0.7.41/HUONG-DAN.txt"

text = open(SRC, encoding="utf-8").read()
text = text.replace(
    "UTILITY REBUILD v0.7.40 — BẢN TEST (Rust)",
    "UTILITY REBUILD v0.7.41 — BẢN TEST (Rust)", 1)

NEW = """MỚI TRONG v0.7.41 — WIZARD MỞ LÀ DÙNG NGAY, KHÔNG QUÉT LÚC KHỞI ĐỘNG
--------------------------------------------------------------------
Trước đây mỗi lần mở wizard
Cài Đặt Windows Tự Động là nó
chạy hết một lượt kiểm tra
"theo từng bước": liệt kê đĩa
kèm chẩn đoán, dò firmware,
kiểm BitLocker, trạng thái
nguồn, key OEM, rồi quét file
ISO trên mọi ổ — mở wizard chỉ
để cấu hình thông báo hay lấy
QR cũng phải chờ đủ các bước
đó mới thao tác được.

Bản này bỏ hẳn lượt quét lúc
khởi động: mở wizard là dùng
ngay, log chỉ ghi một dòng
"Sẵn sàng". Lượt quét tiền đề
nay chạy THEO NHU CẦU tại đúng
hai điểm:

1. Khi CHỌN ISO để cài — quét
   tự chạy song song với việc
   đọc danh sách phiên bản
   trong ISO.
2. Khi bấm nút "Quét lại".

Mọi kiểm tra trong luồng cài
giữ nguyên vẹn: nút TIẾN HÀNH
CÀI ĐẶT vẫn chỉ bật khi đã có
kết quả quét + danh sách phiên
bản, dữ liệu staging vẫn là
kết quả quét đầy đủ — chỉ đổi
THỜI ĐIỂM chạy quét, không bỏ
bước kiểm tra nào.

Ghi chú: bộ công cụ vốn KHÔNG
có cơ chế tự kiểm tra cập
nhật (update) ở bất cứ đâu —
thứ chạy lúc khởi động trước
đây chỉ là lượt quét hệ thống
nói trên.

CA TEST ƯU TIÊN:
1. Mở wizard: cửa sổ phải hiện
   ngay, log chỉ có dòng "Sẵn
   sàng...", vào tab Thông báo
   thao tác được liền, không
   còn các dòng [Đĩa]/[Firmware]
   chạy lúc mở.
2. Chọn một ISO: log xuất hiện
   lượt quét hệ thống + đọc
   phiên bản; quét xong, chọn
   đĩa/điều kiện xong thì nút
   TIẾN HÀNH bật như cũ.
3. Ca .40 còn treo: tài khoản
   máy mới khớp đúng ô đã điền.
4. Ca .39 còn treo: tin
   SETUP_COMPLETED sau cài.

"""

anchor = "MỚI TRONG v0.7.40 — Ô TÀI KHOẢN KHÔNG CÒN TỰ ĐIỀN THEO MÁY CHẠY WIZARD"
assert anchor in text, "anchor section not found"
text = text.replace(anchor, NEW + anchor, 1)

open(DST, "w", encoding="utf-8").write(text)
print("written", DST, len(text))
