#!/usr/bin/env python3
# Build drop_v0.7.39/HUONG-DAN.txt from the v0.7.38 file: bump the header
# version and insert the v0.7.39 section before the v0.7.38 section,
# keeping the cumulative layout of previous drops.
SRC = "/home/hatch/workspace/utility_rebuild/drop_v0.7.38/HUONG-DAN.txt"
DST = "/home/hatch/workspace/utility_rebuild/drop_v0.7.39/HUONG-DAN.txt"

text = open(SRC, encoding="utf-8").read()
text = text.replace(
    "UTILITY REBUILD v0.7.38 — BẢN TEST (Rust)",
    "UTILITY REBUILD v0.7.39 — BẢN TEST (Rust)", 1)

NEW = """MỚI TRONG v0.7.39 — MÁY MỚI TỰ CÓ CẤU HÌNH TELEGRAM + TRÌNH TỰ HOÀN TẤT HẬU CÀI
--------------------------------------------------------------------
Thực địa 04/12/2026 (máy khoa-2):
cài xong xuôi, ứng dụng hậu cài
đủ, nhưng KHÔNG có tin báo hoàn
tất về Telegram/Zalo. Nguyên
nhân: máy mới thiếu file
Telegram.json. Chuỗi hậu cài chỉ
nhận file này bằng đường sao
chép một file phải tồn tại sẵn
bên máy chạy wizard (do script
configure-telegram.ps1 tạo tay)
— chạy wizard từ USB thì file
không đi kèm, sao chép lặng lẽ
bỏ qua, PostInstall trên máy
mới gặp thiếu file thì ghi log
"Telegram not configured" rồi
bỏ qua luôn, không gửi, không
báo lỗi.

Bản này sửa tận gốc theo đúng
logic không thao tác tay:

1. Wizard TỰ SINH Telegram.json
   vào bộ cài ngay lúc staging,
   lấy từ Bot Token + Chat ID
   trong chính tab Thông báo
   của wizard (cùng cấu hình nó
   dùng để gửi tin thử và tin
   BẮT ĐẦU). Không còn cần chạy
   script nào trước, không cần
   file chuẩn bị sẵn. Nếu wizard
   chưa nhập cấu hình và cũng
   không có file sẵn, log staging
   CẢNH BÁO rõ máy mới sẽ không
   gửi tin hoàn tất — không còn
   lặng lẽ như trước.

2. Trình tự hoàn tất trong
   PostInstall chốt lại đúng thứ
   tự: cài xong hết -> XOÁ CACHE
   bộ cài đã tải (thư mục
   Installers) -> ghi log chốt ->
   GỬI BÁO HOÀN TẤT lên Telegram
   và Zalo (relay). Cache bị xoá
   chỉ là file bộ cài đã tải;
   ứng dụng cài tay đã giải nén
   sẵn vào thư mục Manual nên
   không mất gì.

CA TEST ƯU TIÊN:
1. Cài mới một máy bằng wizard
   có sẵn cấu hình Telegram
   trong tab Thông báo — kỳ
   vọng: staging ghi dòng "đã
   sinh Telegram.json", cài
   xong máy mới tự gửi tin
   SETUP_COMPLETED về Telegram,
   thư mục Installers trống,
   PostInstall.log có dòng
   "Installer cache cleared
   after completion".
2. Ca còn treo: mở lại module
   CaiDatWinWinPE trong WinPE
   của USB Anhdv (bản .38) +
   staging từ USB qua bước
   đăng ký BCD (bản .37).

"""

anchor = "MỚI TRONG v0.7.38 — SỬA MODULE \"CÀI WINDOWS TRONG WINPE\" MỞ LÊN MÀ KHÔNG BẤM ĐƯỢC GÌ"
assert anchor in text, "anchor section not found"
text = text.replace(anchor, NEW + anchor, 1)

open(DST, "w", encoding="utf-8").write(text)
print("written", DST, len(text))
