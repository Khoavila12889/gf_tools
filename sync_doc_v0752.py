#!/usr/bin/env python3
"""Đồng bộ tài liệu v0.7.52: thêm mục 32 vào TAI_LIEU_TEXT của
wizard và sinh docs/co_che_v0.7.52.md (thân = đúng TAI_LIEU_TEXT),
kiểm chứng khớp từng ký tự."""
import re

ROOT = "/home/hatch/workspace/utility_rebuild"
RS = f"{ROOT}/rust/cai_dat_win/src/main.rs"
MD52 = f"{ROOT}/docs/co_che_v0.7.52.md"

MUC32 = """
32. TOKEN BỊ TƯỚC QUYỀN TRONG WINPE VÀ CƠ CHẾ TỰ MỞ LẠI QUA SHELL (v0.7.52)

- Kết quả đo của bản .51 (log thống nhất, ca 10:42 ngày 08/12/2026): launcher nhận diện đúng WinPE, chạy module bằng CreateProcess, token của launcher và của module giống hệt nhau — cả 5 privilege DISM cần đều có tên trong token ở trạng thái đang tắt. Nhưng khi module bật quyền, ba quyền cốt lõi SeBackupPrivilege, SeRestorePrivilege, SeTakeOwnershipPrivilege trả lỗi 1300 (ERROR_NOT_ALL_ASSIGNED) còn hai quyền kia bật bình thường, và DISM chết Error 1314. Cách giải thích khớp mọi dữ kiện: ba quyền đó mang dấu đã-tước (SE_PRIVILEGE_REMOVED) trong token — còn tên trong danh sách nhưng không bao giờ bật lại được bằng AdjustTokenPrivileges. Chuỗi khởi động qua launcher thừa hưởng token đã tước này; tiến trình do Explorer của WinPE mở trực tiếp (và CMD) mang token sạch nên cài được.
- Từ bản này, dòng kiểm toán token ghi thêm attrs thô của từng privilege kèm dấu [ĐÃ TƯỚC] khi có, cộng một dòng danh tính token (user/SID, loại elevation, mức integrity) và một dòng tiến trình cha — ở cả launcher lẫn module — để đối chiếu các đường khởi động trong cùng một file log.
- Cơ chế tự chữa của module Cài Đặt Win = WinPE: lúc khởi động trong WinPE, nếu phát hiện token có privilege DISM bị tước, module tự mở lại chính nó qua explorer.exe (tiến trình mới do shell tạo, nhận token của shell) rồi thoát; bản mở lại có token sạch thì cài bình thường. Tem chống lặp nằm ở thư mục tạm (120 giây; ramdisk tự sạch mỗi lần khởi động lại máy): nếu bản mở lại vẫn bị tước, module chạy tiếp bằng token hiện tại và để lỗi hiện rõ trong log thay vì lặp vô hạn. Mở trực tiếp trong thư mục modules không đổi hành vi (token đã sạch, không kích hoạt cơ chế này)."""

HEADER52 = """# Tài liệu cơ chế — Cài mới qua WinPE (v0.7.52)

> Đây là bản sao dạng file của nội dung tab "Tài liệu" trong wizard
> Cài Đặt Win Tự Động (hằng `TAI_LIEU_TEXT` trong
> `rust/cai_dat_win/src/main.rs`). Sửa nội dung thì sửa cả hai nơi
> cho khớp. So với v0.7.51, bản này thêm mục 32: kết quả đo
> token của bản .51 (privilege DISM bị đánh dấu đã-tước
> SE_PRIVILEGE_REMOVED trên đường mở qua launcher) và cơ chế
> module tự mở lại qua explorer.exe khi token bị tước, kèm
> kiểm toán token mở rộng (attrs thô, danh tính token, tiến
> trình cha). Các mục 1–31 giữ nguyên như v0.7.51.
> (Dòng tài liệu này: v0.7.30 có mục 1–22, v0.7.43 thêm mục
> 23, v0.7.44 thêm mục 24, v0.7.45 thêm mục 25, v0.7.46 thêm
> mục 26, v0.7.47 thêm mục 27, v0.7.48 thêm mục 28, v0.7.49
> thêm mục 29, v0.7.50 thêm mục 30, v0.7.51 thêm mục 31,
> v0.7.52 thêm mục 32; các bản v0.7.31–v0.7.42 không đổi nội
> dung tài liệu — thay đổi của chúng nằm ở BUILD_NOTES.md và
> HUONG-DAN.)

"""

src = open(RS, encoding="utf-8").read()
m = re.search(r'const TAI_LIEU_TEXT: &str = r#"(.*?)"#;', src, re.S)
assert m, "TAI_LIEU_TEXT not found"
body_old = m.group(1)
assert "31. FONT CHỮ" in body_old and "32. TOKEN" not in body_old
body_new = body_old + MUC32
src = src[: m.start(1)] + body_new + src[m.end(1):]
open(RS, "w", encoding="utf-8").write(src)
open(MD52, "w", encoding="utf-8").write(HEADER52 + body_new + "\n")

src2 = open(RS, encoding="utf-8").read()
m2 = re.search(r'const TAI_LIEU_TEXT: &str = r#"(.*?)"#;', src2, re.S)
md2 = open(MD52, encoding="utf-8").read()
idx2 = md2.index("TÀI LIỆU CƠ CHẾ")
assert md2[idx2:].rstrip("\n") == m2.group(1), "md .52 body != TAI_LIEU_TEXT .52"
print(f"OK: mục 32 = {len(MUC32)} ký tự; thân khớp wizard từng ký tự ({len(body_new)} ký tự)")
