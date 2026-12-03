---
name: gf-ui
description: Chỉnh giao diện/làm đẹp UI cho Golden Farm Windows Tools (UtilityRebuild) mà không đổi hành vi. Dùng khi người dùng nói "giao diện chưa đẹp", "làm đẹp UI", "đổi CSS", "restyle", "theme", "màu sắc/font/khoảng cách", hoặc muốn chỉnh launcher, module EXE, dashboard.html, màn hình tiến trình WinPE. Bao gồm quy trình lấy commit ổn định làm baseline, whitelist file giao diện, build và kiểm tra trực quan.
---

# Golden Farm UI — chỉ làm đẹp, không đổi hành vi

Mục tiêu: giao diện trông như **một sản phẩm** (đồng bộ, thoáng, dễ đọc) trong khi
hành vi, luồng nghiệp vụ, cổng an toàn và nội dung chức năng giữ nguyên 100%.

## 0. Quy tắc bất biến

1. **Chỉ đổi lớp hiển thị.** Không đổi logic, thứ tự nút, control ID, handler,
   đường dẫn, `stage.json`/`settings.json`, luồng cài Windows, xác nhận serial,
   text cảnh báo phá huỷ.
2. **Baseline = commit ổn định gần nhất.** Ghi lại hash trước khi làm
   (`git log --oneline -1`). Tạo nhánh riêng `ui/<mô tả>` hoặc worktree; không
   làm trên working tree đang bẩn. Commit nhỏ theo từng module để revert dễ.
3. **Không thêm dependency, không thêm webview/HTML vào EXE**, không đổi sang
   dark mode, không đổi công nghệ UI trừ khi người dùng yêu cầu rõ.
4. **Không sửa tài liệu chuẩn** `docs/chuan_giao_dien.md` trừ khi chuẩn thực sự
   đổi; khi đó cập nhật tài liệu cùng commit với mã.

## 1. Xác định đúng bề mặt giao diện (làm trước tiên)

| Bề mặt | File nguồn | Công nghệ | Cách chỉnh |
|---|---|---|---|
| Launcher | `rust/launcher/src/main.rs`, `icons.rs` | Win32 native qua NWG | token + toạ độ + icon |
| Token dùng chung | `rust/qsu_common/src/ui.rs` | NWG | font/màu/lề/header |
| Module EXE | `rust/<module>/src/main.rs` | Win32 native qua NWG | token + layout cục bộ |
| Màn hình tiến trình WinPE | `rust/winpe_install/src/progress.rs` | GDI tự vẽ | bảng màu, font, bố cục |
| Dashboard HTML | `ui/dashboard.html` | HTML + CSS thật | chỉ trong `<style>` |
| HTML xuất driver | `rust/backup_restore_driver/src/main.rs` (`export_html`) | HTML + CSS inline | chuỗi CSS trong hàm |

**Quan trọng:** các EXE **không có file CSS**. "Đổi giao diện" cho EXE = đổi
token/layout/icon trong Rust. Nếu người dùng nói "sửa CSS" mà đang nói về EXE,
giải thích ngắn điều này rồi đề xuất chỉnh token NWG — đừng đi tìm file `.css`
không tồn tại.

## 2. Quy trình 6 bước

1. **Chốt baseline:** `git status --short`, `git log --oneline -5`; ghi hash ổn
   định. Nếu có thay đổi chưa commit của người dùng, giữ nguyên, không overwrite.
2. **Chụp "trước":** mở từng cửa sổ bị ảnh hưởng, chụp ở 100% DPI (thêm 125% và
   150% nếu máy hỗ trợ). Với dashboard, mở trực tiếp file HTML.
3. **Lập bảng thay đổi:** mỗi dòng "thuộc tính: trước → sau" và lý do. Chỉ nằm
   trong whitelist mục 3.
4. **Sửa tối thiểu:** ưu tiên token chung trước, chỉnh cục bộ sau. Một module một
   lượt để dễ so sánh.
5. **Build + chạy + so ảnh:** kiểm tra checklist mục 6, bấm thử mọi nút bị ảnh
   hưởng (không chỉ nhìn).
6. **Audit diff:** `git diff --stat` và `git diff` — không được chạm file logic.
   Commit với mô tả "chỉ giao diện".

## 3. Whitelist được phép sửa

- `rust/qsu_common/src/ui.rs`: cỡ/độ đậm font, màu `ACCENT`/`GLYPH_INK`/`DANGER`,
  `MARGIN`/`GAP`/`HEADER_H`/`BUTTON_H`/`INPUT_H`, toạ độ header.
- `rust/<module>/src/main.rs`: `.position()`, `.size()`, chọn font từ `ui::font_*`,
  `.background_color()` cho Label, text trang trí (tiêu đề/phụ đề/chú thích).
  **Không** đổi text nhãn chức năng, text cảnh báo, thứ tự nút.
- `rust/launcher/src/icons.rs` + `packaging/draw-icons.py` + `rust/launcher/assets/*.bmp`.
- `rust/winpe_install/src/progress.rs`: bảng màu `col_*`, cỡ font, bố cục thẻ.
- `ui/dashboard.html`: CSS trong `<style>`, class trình bày, màu, spacing, bo góc,
  bóng đổ, breakpoint. **Không** đổi JS, ID, `data-*`, text nghiệp vụ.
- `rust/backup_restore_driver/src/main.rs`: chỉ chuỗi `<style>` trong `export_html`.

**Không được sửa:** handler sự kiện, `start_module`, đọc/ghi stage/settings,
`qsu_common/src/disk.rs`, `iso.rs`, `reentry.rs`, `post_install.rs`, BCD, danh sách
module, điều kiện xác nhận, nội dung hộp thoại an toàn.

## 4. Công cụ style thực tế của NWG 1.0.13

- **Font:** chỉ dùng 6 getter `ui::font_title/section/normal/small/button/mono`.
  Không khai báo `Font::builder` trong module.
- **Label:** hỗ trợ `.background_color(Some([r,g,b]))` (hook `WM_CTLCOLORSTATIC`).
  Dùng để tạo dải header/footer màu nhạt. Không có API đổi màu chữ — muốn chữ
  trắng trên nền đậm phải owner-draw/subclass, chỉ làm khi được duyệt.
- **Button / TextInput:** native, **không nhuộm màu được** nếu không vẽ tay. Giữ
  native; thể hiện nút chính bằng `ui::make_primary` (BS_DEFPUSHBUTTON).
- **Window:** NWG không có `background_color`; muốn nền màu phải xử lý
  `WM_ERASEBKGND`/subclass — rủi ro, chỉ làm khi thật cần và có kiểm thử.
- **Icon:** BMP 32×32, mực `GLYPH_INK` RGB(40,93,145), nền đen = màu trong suốt;
  sinh lại bằng `python packaging/draw-icons.py`. Không viết tay BMP.
- **DPI:** NWG tự co giãn; luôn kiểm tra 100/125/150%. Tránh toạ độ cứng đặt sát
  mép hoặc phụ thuộc đúng một cỡ chữ.

## 5. Hướng "đẹp hơn" an toàn (gợi ý, không bắt buộc)

Giữ tông sáng, control native, một màu nhấn:

- Accent `#0078D7`, mực icon `#285D91`, lỗi `#C42B1C`.
- Nền: hệ thống; nếu cần phân tầng, dùng `#F7F9FC` cho dải header và `#FFFFFF`
  cho nội dung, kẻ phân cách `#E3E8EF`.
- Typography: tiêu đề 22–24 bold, mục 16–17 semibold, thân 14–15, chú thích 12–13.
  Tối đa 3 cỡ trong một cửa sổ.
- Khoảng thở: `MARGIN` 20, `GAP` 10, `HEADER_H` 80, nút cao 34, ô nhập cao 30 —
  chỉ đổi nếu kiểm tra không cắt chữ ở 125%.
- Tương phản chữ/nền ≥ 4.5:1; không gradient trên control native; không quá 2
  màu chữ.
- Dashboard HTML: có thể dùng card bo 12–14px, bóng nhẹ, hover nâng 2–4px, grid
  3 cột → 2 → 1; giữ nguyên hành vi tìm kiếm/lọc.

## 6. Checklist kiểm tra trước khi báo xong

- [ ] Build qua; không phát sinh warning mới đáng kể.
- [ ] Mở từng cửa sổ: không cắt chữ, không chồng control, không lệch cột.
- [ ] 100% / 125% / 150% DPI (nếu có thể).
- [ ] Bấm thử: mọi nút đúng hành vi cũ; tìm kiếm/lọc; tab; hộp thoại; huỷ giữa chừng.
- [ ] Cửa sổ WinPE vẫn vừa 1024×768 (module WinPE 1000×760).
- [ ] Tiếng Việt hiển thị đúng, không lỗi font.
- [ ] Text cảnh báo phá huỷ / xác nhận serial / thông báo lỗi giữ nguyên.
- [ ] `git diff` chỉ chạm file trong whitelist; không có file build/ảnh nháp.

## 7. Build và xem trước

```bash
cd rust
cargo build --release --target x86_64-pc-windows-gnu   # hoặc --msvc nếu toolchain MSVC
```

- `rust/.cargo/config.toml` mặc định target GNU và linker Linux; trên Windows phải
  chỉ định target/linker thực tế, đừng chạy mù.
- Chạy EXE từ `rust/target/<triple>/release/` (đặt cạnh thư mục `modules/` nếu cần).
- Dashboard: mở thẳng `ui/dashboard.html` bằng trình duyệt, không cần server.
- Chỉ build module bị ảnh hưởng khi đang thử nhanh; build toàn workspace khi sửa
  `qsu_common` hoặc trước khi đóng gói.

## 8. Cấm kỵ

- Không "làm đẹp" bằng cách nhúng webview/HTML/Tailwind vào EXE.
- Không đổi bố cục luồng cài đặt, màn hình tiến trình đến mức mất tín hiệu "đang
  chạy" (số %, đồng hồ, cảnh báo không tắt máy).
- Không đổi màu/typography của màn hình lỗi khiến log/đường dẫn khó đọc.
- Không commit ảnh chụp, file nháp, `target/`, gói drop.
- Không tuyên bố "đã đẹp/đã kiểm tra" khi chưa mở cửa sổ thật ở ít nhất 100% DPI.

## 9. Dừng và hỏi khi

- Yêu cầu đổi màu nút native, dark mode, bỏ control native → cần quyết định kiến trúc.
- Thay đổi làm cửa sổ WinPE vượt 1024×768.
- Không rõ người dùng muốn dashboard HTML hay EXE.
- Phải sửa file ngoài whitelist để đạt hiệu ứng.

## 10. Mẫu báo cáo bàn giao (tiếng Việt)

```
Baseline: <hash> (<phiên bản>)
Bề mặt: <launcher / module X / dashboard / WinPE>
Đã đổi: <thuộc tính: trước → sau> ...
Không đổi: hành vi, luồng, text chức năng, cổng an toàn
Đã kiểm tra: build, mở cửa sổ, DPI ..., bấm thử ...
Chưa kiểm chứng: ...
```
