#!/usr/bin/env python3
"""Đồng bộ tài liệu v0.7.51: thêm mục 31 vào TAI_LIEU_TEXT của
wizard (rust/cai_dat_win/src/main.rs) và sinh docs/co_che_v0.7.51.md
từ bản .50, rồi kiểm chứng thân tài liệu của file .md khớp
TAI_LIEU_TEXT từng ký tự."""
import re
import sys

ROOT = "/home/hatch/workspace/utility_rebuild"
RS = f"{ROOT}/rust/cai_dat_win/src/main.rs"
MD50 = f"{ROOT}/docs/co_che_v0.7.50.md"
MD51 = f"{ROOT}/docs/co_che_v0.7.51.md"

MUC31 = """
31. FONT CHỮ TRONG TRÌNH CHỌN Ổ ĐĨA/FILE VÀ ĐƯỜNG MỞ MODULE QUA LAUNCHER (v0.7.51)

- Trình duyệt chọn ổ đĩa/file của module Cài Đặt Win = WinPE: hai danh sách (ổ đĩa, mục trong thư mục) trước đây không được gắn font nên dùng font mặc định của NWG — trong các bản WinPE rút gọn font đó bị thay thế bừa, chữ tiếng Việt vỡ dấu thành ký tự rác (thực địa 08/12/2026: "ổ cố định" hiện thành ký tự không đọc được, "[Thư mục]" cũng vỡ). Từ bản này mọi danh sách và combo của module (danh sách phiên bản, hai danh sách của trình duyệt file, combo ổ đĩa ở chế độ chuẩn bị) đều gắn font chuẩn Segoe UI của bộ công cụ (ui::font_normal); nhãn đường dẫn đang ở cũng chuyển từ Consolas sang Segoe UI vì tên thư mục tiếng Việt trên ổ dữ liệu cũng vỡ dấu dưới Consolas. Danh sách ổ đĩa trong panel cao thêm 12px (68px, thấy 3 dòng) và các control phía dưới dịch tương ứng. Riêng bảng danh sách ổ đĩa đích (ListView) giữ nguyên: NWG 1.0.13 không có API đổi font cho ListView và nó dùng font GUI mặc định của hệ thống — vốn hiển thị tiếng Việt đúng ở thực địa.
- Đường mở module qua launcher trong WinPE: bản .50 đổi verb ShellExecute sang "open" nhưng thực địa 08/12/2026 10:18 cho thấy vẫn Error 1314 với đúng mẫu 2/5 privilege như "runas" — tức token bị tước ở khâu khác, chưa xác định được bằng suy luận. Từ bản này, trong WinPE launcher chạy module bằng CreateProcessW: tiến trình con kế thừa token của launcher nguyên vẹn, bỏ hẳn trung gian ShellExecute (CreateProcess lỗi mới lùi về "open"). Đồng thời cả launcher lẫn module đều ghi vào log thống nhất một dòng kiểm toán token lúc khởi động (hàm audit_token_privileges của qsu_common: từng privilege trong 5 privilege DISM cần là có-đang bật / có-đang tắt / vắng mặt) — đối chiếu hai dòng trong UtilityRebuild.log sẽ cho thấy token bị tước ở khâu nào nếu lỗi còn tái diễn. Trên Windows thường launcher vẫn dùng "runas" như trước."""

HEADER51 = """# Tài liệu cơ chế — Cài mới qua WinPE (v0.7.51)

> Đây là bản sao dạng file của nội dung tab "Tài liệu" trong wizard
> Cài Đặt Win Tự Động (hằng `TAI_LIEU_TEXT` trong
> `rust/cai_dat_win/src/main.rs`). Sửa nội dung thì sửa cả hai nơi
> cho khớp. So với v0.7.50, bản này thêm mục 31: font chuẩn
> Segoe UI cho mọi danh sách/combo của module WinPE (sửa lỗi vỡ
> dấu tiếng Việt trong trình chọn ổ đĩa/file — thực địa
> 08/12/2026) và đường mở module qua launcher trong WinPE bằng
> CreateProcessW kèm kiểm toán token ghi log (bản .50 đổi verb
> "open" vẫn chưa qua được Error 1314 ở thực địa 10:18
> 08/12/2026). Các mục 1–30 giữ nguyên như v0.7.50.
> (Dòng tài liệu này: v0.7.30 có mục 1–22, v0.7.43 thêm mục
> 23, v0.7.44 thêm mục 24, v0.7.45 thêm mục 25, v0.7.46 thêm
> mục 26, v0.7.47 thêm mục 27, v0.7.48 thêm mục 28, v0.7.49
> thêm mục 29, v0.7.50 thêm mục 30, v0.7.51 thêm mục 31; các
> bản v0.7.31–v0.7.42 không đổi nội dung tài liệu — thay đổi
> của chúng nằm ở BUILD_NOTES.md và HUONG-DAN.)

"""

# --- 1. Wizard source: append mục 31 into TAI_LIEU_TEXT ---
src = open(RS, encoding="utf-8").read()
m = re.search(r'const TAI_LIEU_TEXT: &str = r#"(.*?)"#;', src, re.S)
assert m, "TAI_LIEU_TEXT not found"
body_old = m.group(1)
assert "31. FONT CHỮ" not in body_old, "mục 31 already present"
body_new = body_old + MUC31
src = src[: m.start(1)] + body_new + src[m.end(1):]
open(RS, "w", encoding="utf-8").write(src)

# --- 2. md doc: header mới + thân = TAI_LIEU_TEXT mới ---
md_old = open(MD50, encoding="utf-8").read()
# Thân tài liệu bắt đầu tại dòng tiêu đề TÀI LIỆU CƠ CHẾ
idx = md_old.index("TÀI LIỆU CƠ CHẾ")
md_body_old = md_old[idx:]
assert md_body_old.rstrip("\n") == body_old, "md .50 body != TAI_LIEU_TEXT .50"
md_new = HEADER51 + body_new + "\n"
open(MD51, "w", encoding="utf-8").write(md_new)

# --- 3. Kiểm chứng khớp từng ký tự ---
src2 = open(RS, encoding="utf-8").read()
m2 = re.search(r'const TAI_LIEU_TEXT: &str = r#"(.*?)"#;', src2, re.S)
md2 = open(MD51, encoding="utf-8").read()
idx2 = md2.index("TÀI LIỆU CƠ CHẾ")
assert md2[idx2:].rstrip("\n") == m2.group(1), "md .51 body != TAI_LIEU_TEXT .51"
print(f"OK: mục 31 = {len(MUC31)} ký tự; thân tài liệu khớp wizard từng ký tự ({len(body_new)} ký tự)")
