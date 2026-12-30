# BUILD NOTES — Trạng thái bản rebuild

Cập nhật theo từng giai đoạn. Quy ước trạng thái:

- **Built** — module đã viết xong, sẵn sàng test trên máy Windows.
- **Stub** — mới có khung/điểm vào, chưa có logic.
- **Pending source recovery** — chưa viết được vì source gốc chưa khôi phục
  được (31/32 module gốc bị bọc Enigma Protector — chỉ giải mã trong bộ nhớ
  khi chạy, không dịch ngược tĩnh được). Cần **memory dump** khi chạy module
  trong máy ảo Windows, hoặc **ảnh chụp giao diện (UI capture)** để dựng lại
  theo hành vi quan sát được.
- **Pending spec** — hành vi đã có bản đồ suy luận (INFERRED) đủ để viết,
  đang chờ xếp lịch/đối chiếu.

## Chuyển hướng sang Rust (2026-11-16)

Theo quyết định của người dùng, bản rebuild **chuyển từ PowerShell sang
Rust**: mỗi chương trình là một file .exe native duy nhất, không phụ thuộc
PowerShell trên máy đích. Đặc tả logic (đặc biệt
`docs/logic_cai_dat_win_online.md`) **không đổi** và vẫn là nguồn chuẩn —
chỉ thay ngôn ngữ triển khai.

**Đã có:**

- Toolchain trên máy build (Linux): rustup tại `~/.cargo`
  (cargo/rustc 1.100.0), target `x86_64-pc-windows-gnu`, linker
  mingw-w64 GCC 13 trích xuất cục bộ tại `~/mingw` (không cài hệ thống),
  cấu hình sẵn trong `rust/.cargo/config.toml` — chỉ cần
  `cargo build --release` trong thư mục `rust/`.
- Cargo workspace `rust/` với crate **`launcher`** đã build thành công:
  `rust/target/x86_64-pc-windows-gnu/release/launcher.exe`
  (PE32+ x86-64 GUI, ~2,3 MB). Launcher mô phỏng trung thực
  `launcher/Utility.ps1`: header (tiêu đề + OS/PC-Name/User),
  lưới 4x8 đủ 32 nút tiếng Việt, ô tìm kiếm lọc nút không phân biệt dấu,
  nút Xoá/Giới thiệu. (Bản đầu dùng giao diện tối vẽ bằng owner-draw +
  WM_ERASEBKGND/WM_CTLCOLORSTATIC vì NWG không hỗ trợ màu nền cho
  Button/Window — **đã bỏ ở v0.5**, xem mục "Giao diện chuẩn Windows"
  bên dưới.) Bấm nút sẽ chạy
  `modules\<TênModule>.exe` cạnh launcher bằng ShellExecute "runas";
  module chưa có file thì hiện thông báo "Chưa có module" như bản PS.
- Launcher Rust **chưa chạy thử trên máy Windows thật** — cần test đầu
  tiên trên máy test (kiểm tra hiển thị giao diện chuẩn + mở module
  bằng runas) giống như bản PS trước đây.

**Vai trò mới của các file PowerShell:** giữ nguyên không sửa, dùng làm
**tài liệu tham chiếu hành vi** khi port sang Rust — `launcher/Utility.ps1`
là chuẩn giao diện launcher, `modules/BackupRestoreDriver.ps1` là chuẩn
hành vi module driver. Không đóng gói PS2EXE nữa.

**Thứ tự port tiếp theo:**

1. **BackupRestoreDriver** — đã có bản PS hoàn chỉnh làm tham chiếu.
2. **Cài Đặt Win Tự Động** (`CaiDatWinTuDong`) — theo đặc tả
   `docs/logic_cai_dat_win_online.md`. **Đã build xong (2026-11-16):**
   wizard + engine WinPE là hai crate/binary riêng trong workspace
   `rust/`. Agent hậu cài (chạy lần đăng nhập đầu, cài ứng dụng âm thầm)
   **chủ đích KHÔNG xây dựng** — xem mục riêng bên dưới.
3. Các module còn lại theo bảng trạng thái bên dưới (cột "File module"
   đổi đuôi `.ps1` → `.exe` khi port).

## Giao diện chuẩn Windows (v0.5 — 2026-11-17)

Theo phản hồi của người dùng ("giao diện tối khó đọc — chuẩn GUI"),
**toàn bộ giao diện đã bỏ lớp sơn tối tự vẽ** và chuyển về giao diện
Windows chuẩn sáng:

- Xoá khỏi cả 9 crate GUI (launcher + 8 module): các hằng màu `COL_*`,
  hàm `rgb()`, `make_owner_draw()`, `raw_event_handler` chuyên sơn
  (WM_ERASEBKGND/WM_CTLCOLORSTATIC/WM_DRAWITEM), 4 brush HBRUSH +
  `label_colors` trong struct App, và các lời gọi
  `set_background_color`/`set_text_color` trên ListView. Mọi control
  nay render bằng màu hệ thống mặc định (nền sáng, chữ đen).
  (`WinPEInstall` là console — không có GUI nên không đổi.)
- Cỡ chữ chuẩn hoá (NWG size = chiều cao pixel ở 96 DPI): tiêu đề 21
  in đậm (~14pt), tiêu đề mục 17 in đậm (wizard), nội dung/danh sách
  15 (~11pt), nút 15 in đậm, chữ nhỏ/trạng thái 14, monospace
  (Consolas) 14. Trước đây nội dung chỉ 14 và chữ nhỏ 12 nên khó đọc.
- Nút bấm cao tối thiểu 32px (các nút 26/28/30px cũ đã nâng lên 32),
  `HEADER_H` 58→66 (launcher 78→86), cửa sổ mỗi module lớn hơn
  ~20×24px (wizard +20×30), nhãn tiêu đề/phụ đề/trạng thái cao hơn
  để không cắt chữ với font mới.
- **Chức năng không đổi**: giữ nguyên mọi control, nhãn tiếng Việt,
  handler, luồng worker thread, logic nghiệp vụ. Hai hệ quả trình
  bày cần biết: nhãn CẢNH BÁO của TatBitlocker và nhãn kết luận
  (verdict) của wizard CaiDatWin trước đây có màu riêng
  (vàng/xanh/đỏ) nay hiện màu chữ mặc định — nội dung chữ giữ
  nguyên; các nút chọn chế độ của wizard thể hiện trạng thái bằng
  ký hiệu ●/○ trong chữ như trước.
- Build release toàn workspace sạch (0 lỗi, 0 cảnh báo); đóng gói
  tại `drop_v0.5/` + `UtilityRebuild-v0.5.zip`. Chưa chạy trên
  Windows thật — cần chụp màn hình kiểm tra: font ở tỉ lệ phóng
  125%, nhãn dài có bị cắt (gợi ý ISO 3 dòng, thông tin edition
  4 dòng, ghi chú mật khẩu 2 dòng trong wizard), nút launcher có
  nhãn dài ("Quản Lý Update Windows", "Backup/Restore Driver").

## Bảng trạng thái 32 module

| # | Nút chức năng | File module | Trạng thái | Ghi chú |
|---|---|---|---|---|
| 0 | Kho Driver IRST | KhoDriverIRST.ps1 | Pending source recovery | Cần link kho driver của tác giả thay bằng nguồn Intel chính thức; chờ dump |
| 1 | Kho Windows | KhoWindows.ps1 | Pending source recovery | Danh mục ISO nằm trên hạ tầng tác giả; bản rebuild cần nguồn ISO riêng |
| 2 | Backup License MS | BackupLicenseMS.ps1 | Pending spec | Thao tác chuẩn: sao lưu tokens.dat/data.dat của sppsvc/ClipSvc |
| 3 | Backup/Restore Driver | BackupRestoreDriver.exe | **Built (Rust)** | Port từ bản PS tham chiếu (vốn port từ source dịch ngược CRC-valid); liệt kê bằng WMI COM gốc — KHÔNG phân tích `pnputil /enum-drivers` vì output bị bản địa hoá; backup/restore vẫn qua pnputil; xuất HTML; log DriverTool_Log.txt; chưa test Windows thật |
| 4 | Tắt Bitlocker | TatBitlocker.exe | **Built (Rust)** | Trạng thái qua `Get-BitLockerVolume` xuất JSON (helper PowerShell duy nhất, có chủ ý — output manage-bde bị bản địa hoá); `manage-bde -off` + poll 5 giây tới khi giải mã xong; hộp xác nhận kèm cảnh báo; log Bitlocker_Log.txt; chưa test Windows thật |
| 5 | Tạo Boot WinPE | TaoBootWinPE.ps1 | Pending source recovery | Cần biết WinPE payload lấy từ đâu (khả năng cao là image của tác giả) |
| 6 | Cài Đặt Win Tự Động | CaiDatWinTuDong.exe | **Built (Rust)** | Wizard Rust + engine WinPE `WinPEInstall.exe` (mục modules/install/) theo đặc tả `docs/logic_cai_dat_win_online.md` + Implementation notes v1.1; **v0.7: thêm chế độ "Cài mới hoàn toàn" (wipeDisk, §6b)** — chọn đích là cả đĩa vật lý theo serial, bắt buộc gõ serial đĩa + liệt kê mọi phân vùng sẽ bị xoá, stage.json ghi `partitionMode`/`targetDiskSerial`; đã chạy thật trên Windows (kiểm chứng 2026-11-17: tiền đề, quét/mount ISO, đọc edition, chặn build cài đè); đường wipeDisk chưa test máy thật |
| 7 | Cài Đặt Win=WinPE | CaiDatWinWinPE.exe | **Built (Rust)** | Mặt trước TƯƠNG TÁC chạy trong WinPE (crate `cai_dat_win_winpe`, mới ở v0.6): nhận diện WinPE qua MiniNT/PEBootType; liệt kê phân vùng bằng Win32 API (không WMI) + đối chiếu diskpart/vol; chọn ISO (mount PowerShell Mount-DiskImage, thiếu PowerShell thì báo chọn trực tiếp install.wim) hoặc WIM/ESD/SWM; đọc edition bằng DISM như wizard; loại trừ mặc định ổ chứa exe + ổ chứa nguồn (ô ghi đè riêng + thực thi kiểm tra lại), format phải nhập serial ổ đích, thực thi đối chiếu lại serial trước khi ghi; chuỗi format → DISM apply → inject driver → autounattend (cùng bản sinh của wizard) → copy `custom` → bcdboot như engine WinPEInstall; log vào `<ổ nguồn>:\QSU-Logs\winpe-manual-*.log`; nút Khởi động lại chỉ bật khi cài xong. Ở Windows thường chỉ hiện chế độ Chuẩn bị (chép exe + WinPEInstall.exe ra USB/ổ dữ liệu). Engine staging tự động `WinPEInstall.exe` vẫn giữ cho luồng wizard. **v0.7: danh sách đích có thêm dòng "Toàn bộ ổ đĩa" cho từng đĩa vật lý** — xoá & chia lại từ đầu qua `qsu_common::disk` (script diskpart dùng chung với engine), đĩa chứa ổ công cụ/nguồn bị CẤM tuyệt đối (không qua ô ghi đè), xác nhận bằng serial của ĐĨA, thực thi đối chiếu lại serial + số đĩa của các ổ cấm, copy WinRE vào phân vùng Recovery mới, bcdboot trỏ phân vùng boot mới. Chưa test Windows/WinPE thật |
| 8 | Cài Đặt Office Online | CaiDatOfficeOnline.ps1 | Pending spec | ODT + configuration.xml, tải từ Microsoft CDN |
| 9 | Cài Đặt Office OFFLINE | CaiDatOfficeOffline.ps1 | Pending spec | Module mỏng: mount ISO/thư mục rồi chạy setup.exe |
| 10 | Kích Hoạt Win/Office | KichHoatWinOffice.ps1 | Pending — chủ đích giới hạn | Bản rebuild CHỈ làm kích hoạt hợp lệ (key chính hãng + xem trạng thái); không làm KMS bên thứ ba |
| 11 | Cài Đặt Phần Mềm | CaiDatPhanMem.ps1 | Pending source recovery | Danh sách link tải do tác giả tuyển chọn; cần tuyển lại toàn bộ |
| 12 | Sao Lưu Dữ Liệu | SaoLuuDuLieu.ps1 | Pending spec | Copy thư mục hồ sơ người dùng sang ổ khác |
| 13 | Sao Lưu/Quản lý Wifi | SaoLuuWifi.exe | **Built (Rust)** | Liệt kê hồ sơ từ XML trong Wlansvc\Profiles\Interfaces (không phụ thuộc ngôn ngữ; dự phòng netsh); export/import bằng netsh key=clear; xem mật khẩu qua thẻ `<keyMaterial>` của bản export tạm (xoá sau khi đọc); log WifiTool_Log.txt; chưa test Windows thật |
| 14 | Sao Lưu Chrome-Edge | SaoLuuChromeEdge.ps1 | Pending spec | Copy thư mục User Data của Chrome/Edge (lưu ý DPAPI) |
| 15 | Backup/Restore Zalo | BackupRestoreZalo.ps1 | Pending spec | Đóng tiến trình Zalo, copy thư mục dữ liệu ZaloData |
| 16 | Check Cấu Hình Máy Tính | CheckCauHinh.ps1 | Pending spec | Truy vấn WMI phần cứng/OS, hiển thị báo cáo |
| 17 | Check / Test | CheckTest.ps1 | Pending source recovery | Danh sách bài test chính xác chưa rõ; cần UI capture |
| 18 | Phím Tắt BIOS | PhimTatBIOS.exe | **Built (Rust)** | Bảng tra tĩnh 16 hãng (thêm ASRock, Fujitsu, Intel NUC, LG so với danh sách tối thiểu), tìm kiếm bỏ dấu; module tham khảo thuần — không cần quyền admin |
| 19 | Phân Vùng Ổ Cứng | PhanVungOCung.ps1 | Pending source recovery | Chưa rõ engine bên trong; bản rebuild dự kiến dùng Storage cmdlets gốc |
| 20 | Tuỳ Chỉnh Windows | TuyChinhWindows.exe | **Built (Rust)** | Catalogue dữ liệu 49 tweak theo chuẩn Sophia Script (MIT, ghi công trong hộp Giới thiệu): Riêng tư & Telemetry 9, Giao diện & Explorer 11, Hiệu năng 9, Hệ thống 11, Menu ngữ cảnh & Tính năng 9 — mỗi tweak có áp dụng + hoàn tác về mặc định + dò trạng thái thật (registry/dịch vụ/tác vụ/gói nguồn); thêm nhóm động Gỡ ứng dụng rác (27 gói Appx tuyển chọn, chỉ gỡ cho người dùng hiện tại, KHÔNG gỡ provisioned; qua PowerShell — ngoại lệ có ghi chép trong appx.rs); đề nghị tạo điểm khôi phục trước lần áp dụng đầu tiên + nút tạo điểm khôi phục riêng; ngoại lệ công cụ ngoài ghi rõ trong engine.rs (schtasks, powercfg, Checkpoint-Computer); log TuyChinh_Log.txt; chưa test Windows thật. Danh sách tweak riêng của bản gốc vẫn chờ dump để đối chiếu bổ sung, không còn chặn module |
| 21 | Tuỳ Chỉnh Office | TuyChinhOffice.ps1 | Pending spec | Ghi registry HKCU\Software\Microsoft\Office theo checklist |
| 22 | Windows Security | WindowsSecurity.ps1 | Pending spec | Bật/tắt Defender, Firewall, UAC, SmartScreen |
| 23 | Quản Lý Update Windows | QuanLyUpdateWindows.exe | **Built (Rust)** | Trạng thái/thao tác dịch vụ qua SCM API gốc (qsu_common::svc); policy NoAutoUpdate bằng Registry API gốc; kiểm tra cập nhật = mở ms-settings:windowsupdate; đặt lại = regsvr32 danh sách DLL chuẩn + chạy lại dịch vụ; mọi hành động đảo ngược được; log UpdateTool_Log.txt; chưa test Windows thật |
| 24 | Dọn Rác Máy Tính | DonRacMayTinh.exe | **Built (Rust)** | Quét dung lượng từng mục trước + checkbox (mặc định chỉ tick mục an toàn); thùng rác qua SHEmptyRecycleBin; dừng wuauserv khi dọn cache Windows Update; cache Chrome/Edge theo từng profile; KHÔNG đụng Downloads/Documents; xác nhận trước khi xoá; log DonRac_Log.txt; chưa test Windows thật |
| 25 | Gỡ Bỏ Phần Mềm | GoBoPhanMem.ps1 | Pending spec | Đọc khóa Uninstall + Remove-AppxPackage cho Store app |
| 26 | Fix Lỗi Máy In | FixLoiMayIn.ps1 | Pending spec | Khởi động lại Spooler, xóa hàng đợi, fix 0x0000011b (RpcAuthnLevelPrivacyEnabled) |
| 27 | Quản Lý Máy In | QuanLyMayIn.ps1 | Pending spec | WMI Win32_Printer: mặc định/chia sẻ/đổi tên/test page |
| 28 | Fix Share Mạng LAN | FixShareMangLAN.ps1 | Pending source recovery | Blob lớn bất thường (~1 MB, gấp ~30 lần module thường) — chưa giải thích được; cần dump |
| 29 | Quản lý File/Folder | QuanLyFileFolder.ps1 | Pending spec | takeown/icacls, attrib, hiện file ẩn/đuôi file |
| 30 | Chuyển Windows OS | ChuyenWindowsOS.ps1 | Pending source recovery | Chưa rõ dùng tool ngoài nhúng sẵn hay pipeline DISM capture/apply |
| 31 | Multi Zalo PC | MultiZaloPC.ps1 | Pending spec | Chạy nhiều phiên Zalo PC bằng thư mục dữ liệu riêng |

Launcher (`launcher/Utility.ps1`): **Built** — lưới 32 nút, tìm kiếm không
dấu, chạy module với `-Verb RunAs`, báo rõ module chưa build.

## Còn bị chặn ở đâu

1. **Memory dump (máy ảo Windows):** các module ghi "Pending source recovery"
   ở trên chỉ khôi phục được source khi chạy bản gốc trong VM và dump bộ
   nhớ sau khi Enigma giải mã. Ưu tiên dump theo thứ tự người dùng quan
   tâm: **Cài Đặt Win Tự Động → Cài Đặt Win=WinPE →
   Fix Share Mạng LAN → Chuyển Windows OS → Tạo Boot WinPE → Kho Windows /
   Kho Driver IRST / Cài Đặt Phần Mềm** (ba module "Kho" cần dump chủ yếu
   để lấy cấu trúc danh mục, còn link tải phải thay bằng nguồn riêng).
   Riêng **Tuỳ Chỉnh Windows đã hết bị chặn**: bản Rust dùng catalogue
   chuẩn cộng đồng (Sophia Script, MIT) theo `docs/repo_nang_cap.md`;
   dump sau này chỉ để đối chiếu/bổ sung tweak đặc thù của bản gốc.
2. **UI capture:** với Check / Test và các module tweak, chụp toàn bộ màn
   hình/cây điều khiển của bản gốc cũng đủ để dựng lại checklist chức năng
   ngay cả trước khi có dump.
3. **Đối chiếu sau cùng:** mọi module "Pending spec" sau khi viết xong vẫn
   cần chạy song song với bản gốc trên máy test để xác nhận tương đương
   (đặc biệt: danh sách tweak của Tuỳ Chỉnh Windows/Office và danh sách fix
   của Fix Lỗi Máy In / Fix Share Mạng LAN).

## Module Cài Đặt Win Tự Động — bản Rust (2026-11-16)

Toàn bộ workspace `rust/` build release sạch (0 lỗi, 0 cảnh báo), cả ba
exe đều PE32+ x86-64:

- `launcher.exe` → đóng gói tên `UtilityRebuild.exe` (2.318.121 byte)
- `CaiDatWinTuDong.exe` — wizard cài đặt (2.659.510 byte): kiểm tra tiền
  đề §2, quét ISO song song + tải từ kho online kèm kiểm SHA-256 bắt buộc
  §3, đọc edition + chặn tương thích §4, cài đè bằng setup.exe + tail log
  Panther §5, cài mới từ xa qua WinPE staging + BCD một lần §6, sinh
  autounattend §7. Mọi thao tác dài chạy ở luồng nền, UI không bị khóa.
- `WinPEInstall.exe` — engine phía WinPE (1.456.851 byte): xác thực
  serial ổ trước khi format, apply image bằng DISM, inject driver
  offline, bcdboot UEFI/Legacy, tự reboot về Windows mới.

Ghi chú kỹ thuật:

- Thư viện `qsu_common` của phiên trước **chưa từng biên dịch thành
  công** (11 lỗi đường dẫn/feature winapi) — đã sửa tại chỗ, API không
  đổi; test unit của thư viện biên dịch cho target Windows nên chưa chạy
  được trên máy build Linux.
- **Agent hậu cài chủ đích không xây dựng** (chi tiết:
  `rust/post_install/README.md`): không cài ứng dụng âm thầm, không lưu
  mật khẩu UltraViewer; wizard loại các khoá `apps`,
  `ultraviewerPassword`, `adminPassword` khỏi stage.json đã ghi (mật
  khẩu admin chỉ nằm trong autounattend.xml). Thay thế: thư mục
  `custom` cạnh exe wizard được sao nguyên trạng vào
  `ProgramData\QSU\custom` của ảnh mới, công cụ không diễn giải/không
  thực thi nội dung đó. `WinPEInstall.exe` giữ móc nối tuỳ chọn: chỉ
  stage `PostInstall.exe` nếu người dùng tự đặt file đó vào staging.
- **Chưa có gì chạy trên Windows thật**: giao diện wizard, mount ISO +
  parse DISM, cả hai đường cài trọn vẹn đều chờ test đầu tiên trên máy
  thật (danh sách kiểm chứng ở cuối phần Implementation notes v1.1
  trong `docs/logic_cai_dat_win_online.md`).

## Module Tuỳ Chỉnh Windows — bản Rust (2026-11-16)

- `TuyChinhWindows.exe` (2.521.588 byte, PE32+ GUI x86-64) — crate
  `rust/tuy_chinh_windows/` gồm `tweaks.rs` (catalogue dữ liệu),
  `engine.rs` (thực thi + dò trạng thái), `reg.rs` (Registry API gốc),
  `appx.rs` (gỡ gói Store), `main.rs` (giao diện).
- **49 tweak tĩnh** theo 5 nhóm (Riêng tư & Telemetry 9, Giao diện &
  Explorer 11, Hiệu năng 9, Hệ thống 11, Menu ngữ cảnh & Tính năng 9),
  biên soạn theo catalogue **Sophia Script for Windows (farag2, MIT)**
  đối chiếu winutil — ghi công trong hộp Giới thiệu của module. Mỗi
  tweak: áp dụng + hoàn tác về mặc định Windows + trạng thái đọc thật
  (Đã áp dụng / Chưa áp dụng / Không rõ), áp dụng từng mục, nhấp đúp,
  hoặc hàng loạt theo ô tick; tìm kiếm không dấu; lọc theo nhóm.
- **Nhóm động thứ sáu — Gỡ ứng dụng rác:** liệt kê các gói Appx trong
  danh sách tuyển chọn 27 gói đang cài trên máy, gỡ cho **người dùng
  hiện tại** (không gỡ gói provisioned). Không mục nào được tick sẵn —
  gỡ phải tick tay và xác nhận lại danh sách gói trong hộp thoại.
- **An toàn:** trước lần áp dụng đầu tiên của mỗi phiên, hộp thoại đề
  nghị tạo điểm khôi phục (Có/Không/Huỷ); có nút "Tạo điểm khôi phục"
  riêng. Tạo điểm khôi phục dùng `Checkpoint-Computer` (PowerShell) —
  không có Win32 API công khai cho System Restore; tần suất 24 giờ
  được gỡ bằng Registry API gốc trước đó. Các ngoại lệ công cụ ngoài
  khác (schtasks cho tác vụ theo lịch, powercfg cho gói nguồn, Appx
  qua PowerShell) đều ghi lý do trong code. GUID gói Ultimate
  Performance do module tạo được lưu ở `TuyChinhWindows_state.txt`
  cạnh exe để dò trạng thái/hoàn tác chính xác (output powercfg bị bản
  địa hoá nên chỉ trích GUID theo mẫu hex).
- **Chưa chạy trên Windows thật** — cần test: dò trạng thái khớp thực
  tế (đặc biệt hai tweak tác vụ CEIP/Appraiser qua XML schtasks, gói
  Ultimate Performance, menu chuột phải cổ điển Win 11), áp dụng +
  hoàn tác một tweak an toàn (Hiện đuôi file), tạo điểm khôi phục,
  liệt kê/gỡ thử một gói Appx an toàn.

## Chế độ Cài mới hoàn toàn — wipeDisk (v0.7 — 2026-11-17)

Theo yêu cầu người dùng: đường "Cài mới" trước đây chỉ format phân
vùng Windows và giữ nguyên cấu trúc đĩa; nay có thêm chế độ đích là
**toàn bộ ổ đĩa vật lý** — xoá sạch mọi phân vùng, chia lại từ đầu.
Chế độ giữ phân vùng (`preserve`) vẫn là mặc định. Đặc tả đầy đủ:
`docs/logic_cai_dat_win_online.md` §6b.

Ba file build lại (toàn workspace vẫn 0 lỗi / 0 cảnh báo, PE32+ x86-64):

- `CaiDatWinTuDong.exe` — 2.733.141 byte (wizard: khối chọn chế độ
  phân vùng + chọn đĩa đích hiện ở chế độ Cài mới; chặn cứng đĩa chứa
  ổ Data, đĩa < 25GB, serial không đọc được, serial gõ tay sai; hộp
  xác nhận cuối ghi rõ chế độ + liệt kê mọi phân vùng sẽ bị xoá;
  cửa sổ cao thêm 174px cho khối chọn đĩa).
- `CaiDatWinWinPE.exe` — 2.649.351 byte (danh sách đích thêm dòng đĩa
  vật lý; xác nhận bằng serial của đĩa; thực thi đối chiếu lại).
- `WinPEInstall.exe` — 1.530.042 byte (engine đọc `partitionMode`/
  `targetDiskSerial` từ stage.json, thiếu khoá → `preserve`; mã thoát
  mới 10/11/12 cho các chốt an toàn wipe).

Mã dùng chung mới: **`qsu_common::disk`** — liệt kê đĩa vật lý thuần
IOCTL (không phụ thuộc ngôn ngữ output), khớp đĩa theo serial chuẩn
hoá (yêu cầu duy nhất), sinh + thực thi script diskpart chia lại
(GPT: EFI 260MB + MSR 16MB + Windows + Recovery 600MB có type GUID và
thuộc tính chuẩn; MBR: System Reserved 100MB active + Windows +
Recovery 600MB id=27), copy WinRE vào phân vùng Recovery mới. Bốn
chốt an toàn cứng (đĩa chứa staging/Data không bao giờ là đích; bắt
buộc gõ serial; nhận diện bằng serial; đối chiếu lần cuối ngay trước
diskpart) ghi chi tiết ở §6b của đặc tả. **Chưa test trên máy thật**
— checklist test ở HUONG-DAN.txt của bản đóng gói v0.7 (ưu tiên: máy
2 đĩa chạy trọn vòng; máy 1 đĩa phải bị từ chối ở cả 3 tầng; WinRE
sau cài).

## Sửa lỗi liệt kê đĩa wipeDisk (v0.7.1 — 2026-11-17)

Người dùng test v0.7 trên máy thật (một đĩa: C = Windows cũ, E =
Data/ISO): ô chọn đĩa đích wipe **trống hoàn toàn**, cạnh danh sách
phân vùng hiện "Chưa liệt kê được đĩa vật lý nào." Root cause trong
`qsu_common::disk::list_physical_disks` (bản v0.7):

1. **Gate tồn tại đĩa theo một IOCTL duy nhất** — đĩa chỉ được tính
   khi `IOCTL_DISK_GET_LENGTH_INFO` thành công (`query_disk_length
   != 0`); driver lưu trữ từ chối IOCTL đó (RAID/RST, đầu đọc thẻ,
   một số controller) là đĩa bị loại âm thầm. Vòng quét còn **dừng
   sớm sau 4 số đĩa lỗi liên tiếp** (từ số 4), nên một dãy thiết bị
   lỗi ở số thấp che mất đĩa thật ở số cao hơn.
2. **Mọi lỗi đều bị nuốt** — không một dòng log/mã lỗi nào, nên
   không thể chẩn đoán từ xa; giao diện cũng không phân biệt được
   "0 đĩa" với "có đĩa nhưng bị cấm" (combo chỉ hiện đĩa hợp lệ là
   đích đến của lỗi hiển thị này).
3. **Layout đọc lỗi = mất ký tự ổ trên phân vùng** (GET_DRIVE_LAYOUT_EX
   lỗi → phân vùng rỗng) — `contains_letter` khi đó luôn false, chốt
   "đĩa chứa ổ Data" ở phía wizard chỉ dựa vào đường này là chưa đủ
   cứng; nay đối chiếu thêm `volume_disk_number` (extents) độc lập.
4. `execute_wipe` đối chiếu serial tại thời điểm thực thi chỉ bằng
   IOCTL tại chỗ — đĩa định danh qua dự phòng sẽ không bao giờ khớp.

Đã sửa (toàn workspace vẫn 0 lỗi / 0 cảnh báo):

- `qsu_common::disk`: `enumerate_disks()` mới trả `DiskEnumeration
  { disks, diag }` (`list_physical_disks()` giữ chữ ký cũ, là
  wrapper). Tiêu chí tồn tại đĩa = **mở được handle** PhysicalDriveN;
  quét đủ 0..16 không dừng sớm; dung lượng IOCTL lỗi thì suy từ
  tổng phân vùng; mọi lỗi IOCTL ghi kèm GetLastError vào `diag`.
  Khi thiếu đĩa/serial/dung lượng: hợp nhất dự phòng **PowerShell
  Get-Disk (JSON)** rồi **diskpart** (`list disk` + `detail disk`,
  phân tích theo mẫu số/đơn vị/GUID — model lấy theo bố cục: dòng
  ngay trước dòng Disk ID; serial dự phòng = `DP-<Disk ID>`, trường
  mới `PhysicalDisk.from_fallback`). `execute_wipe` đối chiếu serial
  qua chính `enumerate_disks()` và ghi lại chẩn đoán vào log trước
  khi wipe.
- Wizard (`CaiDatWinTuDong.exe` — 2.799.998 byte): chẩn đoán liệt
  kê đẩy vào log panel lúc quét (dòng `[Đĩa] ...`) + chép vào file
  log khi bắt đầu cài; `refresh_disk_picker()` đổ MỌI đĩa vào combo
  kèm hậu tố lý do cấm (`disk_block_reason`: chứa ổ Data/staging —
  chốt cứng duy nhất, đối chiếu 2 đường; không đọc được serial;
  dung lượng 0; đĩa dự phòng không xác minh được phân vùng; đĩa <
  25GB) — đĩa chứa Windows đang chạy **không** bị cấm ở wizard
  (wipe chạy trong WinPE); đổ lại picker khi quét xong, khi đổi ổ
  Data, và mỗi lần vào chế độ wipe; 0 đĩa → dòng rõ ràng "Không
  liệt kê được ổ đĩa vật lý nào — xem log" trong combo + nhãn cảnh
  báo; nhãn gợi ý tĩnh dưới ô chọn đĩa (xoá theo đĩa vật lý, không
  theo ký tự ổ; C và Data chung đĩa thì giữ phân vùng hoặc boot
  WinPE từ USB); cổng `disk_block_reason` kiểm tra lại ở `on_start`;
  cửa sổ cao thêm 48px (1102) cho nhãn gợi ý. Combo ổ Data rỗng
  cũng hiện dòng giải thích thay vì để trống.
- Hai binary còn lại link cùng `qsu_common::disk` nên build lại
  đồng bộ: `CaiDatWinWinPE.exe` — 2.707.545 byte,
  `WinPEInstall.exe` — 1.587.511 byte. Gói:
  `UtilityRebuild-v0.7.1.zip` (drop_v0.7.1 = drop_v0.7 + 3 binary
  trên + HUONG-DAN cập nhật). **Chưa test trên máy thật** — ca test
  quyết định là chính máy đã gặp lỗi: combo phải hiện đĩa kèm dòng
  BỊ CẤM (chứa E:); nếu vẫn trống thì gửi log `[Đĩa]`.

## Mật khẩu admin tuỳ chọn + log quét bền (v0.7.2 — 2026-11-17)

Người dùng test v0.7.1 trên máy thật (máy WIN10 đang cài lại hàng
loạt) và nêu logic triển khai: **cài Windows không cần mật khẩu** —
tài khoản admin tạo ra để trống mật khẩu, người dùng cuối tự đặt
sau. Trước đây wizard chặn ngay ở validation ("Mật khẩu tài khoản
admin trống hoặc hai ô nhập không khớp") kể cả khi chủ đích để
trống. Đồng thời ca liệt kê đĩa ở v0.7.1 cho thấy chẩn đoán [Đĩa]
chỉ vào file log khi bắt đầu cài — mà lỗi liệt kê đĩa lại khiến
không bắt đầu cài được, bằng chứng bị kẹt trong log panel.

Đã sửa (toàn workspace vẫn 0 lỗi / 0 cảnh báo):

**Fix 1 — mật khẩu admin thành TUỲ CHỌN** (wizard + module WinPE,
logic đồng nhất):
- Validation cả hai nơi: chặn **chỉ khi** hai ô mật khẩu lệch nhau
  (một ô trống/một ô có, hoặc nhập lại sai) với thông báo mới "Hai
  ô mật khẩu không khớp — để trống cả hai ô nếu không muốn đặt mật
  khẩu...". Cả hai ô trống = hợp lệ; cả hai ô giống nhau = như cũ.
- `build_unattend` (cả hai crate dùng chung một bản sinh): mật
  khẩu trống → `LocalAccount` **không có** phần tử `<Password>` và
  `AutoLogon` **không có** phần tử `<Password>` — không sinh
  `<Value>` rỗng (đối chiếu cấu trúc Schneegans: AutoLogon không
  mật khẩu là cấu hình Setup hỗ trợ cho đăng nhập nội bộ). Có mật
  khẩu → khối `<Password>` như cũ, thụt lề giữ nguyên (đã mô phỏng
  kết xuất kiểm tra: XML hợp lệ cả hai trường hợp, trường hợp
  trống có đúng 0 phần tử Password).
- Hộp xác nhận cuối: wizard (cả tóm tắt wipeDisk lẫn tóm tắt
  thường, chỉ ở chế độ cài mới) và module WinPE (cả hai biến thể)
  đều thêm dòng "Tài khoản \<tên\>: KHÔNG mật khẩu — người dùng tự
  đặt mật khẩu sau khi cài" (hoặc "có đặt mật khẩu (không hiển
  thị)"). Module WinPE bỏ hộp hỏi riêng khi mật khẩu trống —
  trạng thái nay nằm ở hộp xác nhận cuối như wizard; `InstallPlan`
  thêm `admin_user` + `admin_passwordless` (chỉ trạng thái, plan
  không mang mật khẩu).
- Log: cả hai luồng ghi "Tài khoản admin: không đặt mật khẩu
  (theo lựa chọn)" khi để trống (wizard chỉ ở đường cài mới —
  đường cài đè không tạo tài khoản). Giá trị mật khẩu vẫn không
  bao giờ vào log; `stage.json` không đổi (vẫn strip khoá mật
  khẩu; không mật khẩu thì không có gì để strip).
- Nhãn ô mật khẩu ở cả hai giao diện: "Mật khẩu (để trống = không
  đặt mật khẩu):" — hàng nhập được bố cục lại (ô nhập 170/150px,
  nhãn hai 140px, ghi chú rút gọn còn "(Chỉ cài mới. Không ghi
  vào log.)" ở wizard và "(Không ghi vào log.)" ở module WinPE).

**Fix 2 — log quét ghi ra file ngay khi quét xong** (wizard):
- `persist_scan_log()` chạy ở cuối mỗi lần `on_preflight` (quét
  đầu + mọi lần Quét lại): nội dung = tóm tắt tiền đề (OS, boot
  mode, BitLocker, nguồn điện, OEM key, kết luận), danh sách ổ cố
  định + marker, ổ Data đang chọn, mọi đĩa vật lý (summary + phân
  vùng), và **toàn bộ** dòng chẩn đoán `[Đĩa]` của cả hai đường
  liệt kê (IOCTL + dự phòng).
- Đường ghi: `<ổ Data>:\QSU-Logs\wizard-scan-<yyyyMMdd-HHmm>.log`
  (theo `logsFolder` trong settings, tạo thư mục nếu cần); ổ Data
  chưa chọn được hoặc ghi lỗi → cạnh file exe wizard. Ghi ở luồng
  nền; đường dẫn file đẩy vào log panel khi ghi xong (ca 0 đĩa có
  câu chữ riêng yêu cầu gửi file để chẩn đoán). Bản chép chẩn đoán
  vào file log lúc bắt đầu cài (v0.7.1) vẫn giữ.

Sản phẩm: `CaiDatWinTuDong.exe` — **2.820.945 byte**,
`CaiDatWinWinPE.exe` — **2.708.447 byte** (cả hai PE32+ GUI
x86-64, kiểm bằng `file`). `WinPEInstall.exe` **không đổi**
(md5 trùng bản v0.7.1 — engine không đọc mật khẩu từ stage.json).
Gói: `UtilityRebuild-v0.7.2.zip` (drop_v0.7.2 = drop_v0.7.1 + 2
binary trên + HUONG-DAN cập nhật). **Chưa test trên máy thật** —
ca test quyết định: (1) cài mới để trống cả hai ô mật khẩu →
wizard qua validation, hộp xác nhận hiện dòng KHÔNG mật khẩu,
Windows mới đăng nhập thẳng bằng tài khoản không mật khẩu và
autounattend.xml trong staging không có phần tử Password; (2)
điền lệch một ô → vẫn bị chặn; (3) mở wizard trên máy lỗi liệt
kê đĩa → file `wizard-scan-*.log` xuất hiện trên ổ Data kèm đủ
dòng [Đĩa] dù không bắt đầu cài.

## Sửa lỗi "bấm Yes xong không có hành động gì" (v0.7.3 — 2026-11-17)

Người dùng test v0.7.2 trên máy thật: đi hết wizard tới hộp xác
nhận cuối của cài mới wipeDisk (đĩa 0 liệt kê qua đường dự phòng,
serial DP-759ED391 gõ khớp, hộp xác nhận đầy đủ/đúng, tài khoản
không mật khẩu) — **bấm "Yes" xong không thấy hành động gì và
wizard như thoát/đóng**, thay vì chạy chuỗi staging (copy WinPE +
sources + driver vào staging trên ổ Data, ghi stage.json +
autounattend, đăng ký BCD boot một lần, báo tiến độ, hỏi reboot).

**Truy vết toàn bộ đường sau xác nhận trong mã nguồn** (`on_start`
→ validation → `confirm_box` → tạo logger → `spawn_exec` →
`exec_clean`/`exec_inplace` → handler `exec_done` trong `refresh`):

- Mọi bước staging đều đã có xử lý lỗi qua `fail(...)` →
  `exec_done = Err` → hộp thoại lỗi + mở khoá giao diện. Các hàm
  phụ trên đường này (`Logger`, `cmd::run_*`, parse DISM
  `parse_kv`/`kv_get`/`extract_guid`, `register_bcd`, ghi
  stage.json) **không có lời gọi nào panic được** với dữ liệu của
  máy này; `stop_thread_dispatch()` chỉ gắn với nút Đóng; profile
  release **không** đặt `panic = "abort"` nên kể cả panic ở luồng
  nền cũng không thể làm tiến trình thoát (chỉ làm giao diện đứng
  im). **Kết luận: trong mã nguồn không tồn tại đường nào khiến
  wizard tự thoát im lặng sau Yes — lỗi không tái hiện được từ
  source.**
- Đối chiếu wipeDisk với dữ liệu máy này (đĩa dự phòng
  `from_fallback`, phân vùng size 0, serial DP-): định danh
  khớp nhau hai phía wizard↔engine (cùng `enumerate_disks`, hợp
  nhất theo số đĩa, serial DP- điền vào serial trống và set
  `from_fallback`); engine tìm đích theo SERIAL trước (không phụ
  thuộc số đĩa), chốt đĩa Data bằng extents fail-closed,
  `execute_wipe` đối chiếu lại serial ngay trước diskpart. Size
  phân vùng 0 chỉ ảnh hưởng danh sách hiển thị, không chạm thực
  thi. **Không có điểm nào engine từ chối oan đĩa dự phòng ở khâu
  thực thi.**
- Nguyên nhân khớp nhất với triệu chứng: **cửa sổ wizard cao
  1102px** (vùng tiến độ ở y=918–1048: thanh tiến độ, nhãn trạng
  thái, ô log, hai nút) trong khi cửa sổ session từ xa của người
  dùng thấp hơn hẳn — trong mọi ảnh chụp thực địa, đáy cửa sổ đều
  nằm ngoài vùng nhìn. Sau Yes, toàn bộ phản hồi (tiến độ
  3→10→18→22%…, dòng log) xuất hiện đúng ở vùng bị khuất đó:
  staging có thể đã chạy mà người dùng không thấy bất kỳ dấu hiệu
  nào, và kết luận "không có hành động gì, out".

Đã sửa/cứng hoá (chỉ wizard — `CaiDatWinTuDong.exe` **2.824.505
byte**; `WinPEInstall.exe` và `CaiDatWinWinPE.exe` **không đổi**,
md5 trùng v0.7.2):

1. **Phản hồi tức thì + cửa sổ tự vào khung hình:** ngay trong cú
   bấm Yes (luồng giao diện, trước mọi vòng lặp qua luồng nền):
   nhãn trạng thái đổi thành "Đã xác nhận — đang bắt đầu..." +
   thanh tiến độ nhảy 1%, và `shift_window_for_exec()` dịch cửa
   sổ lên để ĐÁY cửa sổ nằm trọn trong vùng làm việc của màn
   hình (vị trí gốc lưu vào `Model.saved_window_rect`; handler
   `exec_done` gọi `restore_window_pos()` đưa cửa sổ về chỗ cũ
   trước khi hiện hộp thoại kết quả).
2. **Nhịp tim đầu tiên của luồng staging:** `exec_main` mở đầu
   bằng `set_exec_progress(1, "Đã bắt đầu — đang chuẩn bị
   staging...")` trước mọi thao tác dài.
3. **Bọc `catch_unwind` toàn bộ thân luồng cài đặt** (refactor
   `spawn_exec` → wrapper + `exec_main`): mọi panic đều biến
   thành `exec_done = Err` với thông điệp đọc được → hộp thoại
   lỗi + log panel + file log trên ổ Data + giao diện mở khoá.
   Lời gọi `thread::spawn` trong `on_start` cũng được bọc
   `catch_unwind` (spawn lỗi → báo lỗi, khôi phục trạng thái).
4. **Khoá Shared chịu poison** (`lock_shared`): toàn bộ chốt
   tiến độ/hoàn tất/lỗi trên đường thực thi dùng khoá này — một
   panic từng xảy ra khi đang giữ khoá không còn làm các chốt
   sau panic dây chuyền và mất luôn thông báo lỗi.
5. **Hộp đen panic** (`install_panic_hook`, cài đầu `main()`):
   mọi panic ở mọi luồng được ghi kèm vị trí file:dòng vào
   `CaiDatWinTuDong-panic.log` cạnh file exe — bằng chứng để
   chẩn đoán nếu còn ca chết bất thường ngoài thực địa (app GUI
   không console nên mặc định panic không để lại dấu vết nào).

Gói: `UtilityRebuild-v0.7.3.zip` (drop_v0.7.3 = drop_v0.7.2 +
wizard build lại + HUONG-DAN cập nhật). Toàn workspace build
release sạch (0 lỗi, 0 cảnh báo). **Chưa test trên máy thật** —
ca test quyết định là chính máy đã gặp lỗi: bấm Yes → cửa sổ
dịch lên, tiến độ chạy 1% → 3% → 10% → 18% → 22%...; nếu còn
dừng/biến mất, gửi `CaiDatWinTuDong-panic.log` + ảnh chụp hộp
thoại/log tại điểm dừng.

## Sửa lỗi chết im lặng sau cú bấm Yes — GỐC LỖI THẬT (v0.7.4 — 2026-11-17)

Người dùng gửi bằng chứng cứng từ `E:\QSU-Logs`: **ba** file
`install-20261117-1048 / -1050 / -1106.log` (hai lần đầu v0.7.2,
lần 11:06 khả năng cao v0.7.3) — cả ba đều ~1KB và **dừng ở đúng
một dòng duy nhất**: `[2026-11-17 11:06:33] --- Chẩn đoán liệt
kê đĩa lúc quét tiền đề ---`. Không dòng `[Đĩa]` nào theo sau,
dòng "=== Bắt đầu quá trình cài đặt ===" của `spawn_exec` không
bao giờ xuất hiện. Chết tất định, cùng một điểm, qua hai phiên
bản — bác bỏ giả thuyết "cửa sổ khuất" của v0.7.3 (đó chỉ là vấn
đề hiển thị đi kèm, không phải nguyên nhân chết).

**Root cause — tái nhập đồng bộ qua NWG Notice + RefCell
double-borrow, chết trên luồng chính trong handler:**

1. Khối tạo logger trong `on_start` (main.rs:3293 bản v0.7.3)
   giữ `let mut m = app.model.borrow_mut()` trong SUỐT khối,
   và bên trong gọi `lg.line("--- Chẩn đoán liệt kê đĩa...")`
   (main.rs:3301) để chép chẩn đoán vào install log.
2. `Logger::line` (qsu_common/src/log.rs:60-70) ghi file TRƯỚC
   (nên dòng header vào được file — khớp bằng chứng tuyệt đối),
   rồi gọi sink. Sink của `make_logger` (main.rs:256-266) đẩy
   dòng vào `shared.log_lines` rồi gọi `snd.notice()`.
3. `NoticeSender::notice()` của **native-windows-gui 1.0.13**
   (src/controls/notice.rs:129-137) dùng `SendNotifyMessageW` —
   với cửa sổ do chính luồng hiện tại tạo ra, hàm này dispatch
   thông điệp ĐỒNG BỘ ngay tại chỗ (khác luồng mới là post bất
   đồng bộ). Hệ quả: `refresh()` chạy TÁI NHẬP ngay giữa
   `lg.line`, trên cùng luồng chính, trong lúc `borrow_mut` ở
   bước 1 vẫn còn sống.
4. `refresh` gọi `render_log` đầu tiên; render_log đọc
   `app.model.borrow().log_rendered` (main.rs:2226 bản v0.7.3)
   để so với tổng số dòng — mà sink vừa đẩy thêm một dòng nên
   điều kiện vẽ lại đúng, và cả `borrow()` lẫn `borrow_mut()`
   (main.rs:2228) đều **panic "already mutably borrowed"** khi
   đang có `RefMut` sống.
5. Panic unwind ngược qua `refresh` → wndproc của NWG là
   `extern "system"` (biên FFI không unwind được) → **abort
   tiến trình tức thì, im lặng**. Luồng worker chưa từng được
   spawn nên không có dòng nào thêm vào log. Lớp `catch_unwind`
   của v0.7.3 bọc worker thread và lời gọi spawn — cả hai đều
   nằm SAU điểm chết này nên không cứu được.

Vì sao các đường khác không chết: `push_log`/notice từ luồng
nền (preflight, quét ISO, tải) là post bất đồng bộ — refresh
chạy sau, khi không borrow nào sống; các `push_log` trên luồng
chính ở handler khác không giữ borrow ngang qua lời gọi. Chỉ
khối logger của `on_start` giữ `borrow_mut` ngang qua
`lg.line` — và dump chẩn đoán (thêm ở v0.7.1) là lời gọi
`lg.line` đầu tiên trong khối đó. Ở v0.7.1 người dùng chưa từng
bấm được tới Yes (kẹt ở validation/liệt kê đĩa) nên lỗi nằm im
tới v0.7.2.

**Ứng viên đã rà và LOẠI TRỪ** (đoạn sau xác nhận, trên dữ liệu
máy này): format/slice theo byte-index trên chuỗi tiếng Việt —
tóm tắt xác nhận và ExecPlan toàn dùng String nguyên khối,
`summary()`/`describe_partitions()` đã chạy thật khi hiện hộp
xác nhận; `data_letter.unwrap()` (main.rs:3229) đã được chặn
bởi các kiểm tra `is_none` phía trên; vòng dump tự thân chỉ là
`format!("[Đĩa] {}", line)` trên `Vec<String>` có sẵn — không
thể panic. **Tràn stack**: trong đoạn này không có đệ quy nào;
vector đệ quy duy nhất qua notice (refresh → push_log →
notice → refresh) bị chặn vì `refresh_inner` `.take()` mọi
trường shared TRƯỚC khi xử lý, lượt tái nhập chỉ thấy toàn None
và dừng ở render_log — độ sâu tối đa 2. Việc chưa thấy
`CaiDatWinTuDong-panic.log` được giải thích đơn giản: người
dùng tìm trong QSU-Logs trong khi hook của v0.7.3 ghi CẠNH FILE
EXE (đã hướng dẫn lại, chưa có trả lời) — hook luôn bắn trước
khi unwind với mọi panic thường, nên file đó khả năng cao đang
nằm ở thư mục modules ghi đúng dòng panic tại render_log.

**Đã sửa (chỉ wizard — `CaiDatWinTuDong.exe` 2.828.883 byte;
`WinPEInstall.exe` và `CaiDatWinWinPE.exe` không đổi, md5 trùng
v0.7.3):**

1. **Tái cấu trúc khối logger trong `on_start_inner`** — không
   giữ bất kỳ borrow nào của model trong lúc ghi log: đọc
   snapshot (`logger` sẵn có, `logs_folder`, `disk_diag` clone)
   trong một borrow ngắn → thả → tạo logger + ghi dump → cất
   logger bằng một `borrow_mut` ngắn khác.
2. **`render_log` mượn kiểu không-panic**: `try_borrow` /
   `try_borrow_mut` — model đang bận thì bỏ qua lượt vẽ (dòng
   được vẽ bù ở notice kế tiếp). Diệt cả lớp lỗi tái nhập cho
   mọi đường log khác. Khoá Shared trong render_log/refresh/
   push_log/sink đổi sang `lock_shared` chịu poison.
3. **`catch_unwind` bọc toàn thân `on_start`** (wrapper +
   `on_start_inner`): bắt được panic → ghi vào install log (nếu
   logger đã tạo), `running = false`, khôi phục vị trí cửa sổ,
   mở khoá nút Bắt đầu, hiện hộp thoại lỗi. **`refresh` cũng
   được bọc tương tự** (wrapper + `refresh_inner`; khi bắt
   panic chỉ ghi thẳng vào Shared, không bắn notice mới tránh
   đệ quy). Thêm lưới ngoài cùng: `catch_unwind` ngay tại
   closure bind sự kiện trong `finish_build` — không handler
   nào còn có thể đưa panic qua biên FFI.
4. **Step marker flush từng dòng trong install log** quanh
   đoạn sau xác nhận: `[step] logger ok (đã qua xác nhận)` →
   header dump → `[step] diag header ok` → dòng `[Đĩa]` đầu
   tiên → `[step] diag dong 1 ok` → hết dump → `[step] diag
   ok` → (worker) "=== Bắt đầu quá trình cài đặt ===" →
   `[step] spawn ok`. Logger vốn flush sau mỗi dòng nên dòng
   cuối của file chỉ đúng bước đã chết (marker mịn quanh hai
   dòng đầu của dump là để phân biệt sink-của-dòng-nào với các
   nguyên nhân không qua hook).
5. **Hộp đen panic ghi thêm bản sao vào ổ Data**: static
   `PANIC_LOG_DIR` đặt ở `on_preflight` (ngay khi biết ổ Data)
   và lúc tạo logger cài đặt; hook ghi cả cạnh exe lẫn
   `<ổ Data>:\QSU-Logs\CaiDatWinTuDong-panic.log`.

Gói: `UtilityRebuild-v0.7.4.zip` (drop_v0.7.4 = drop_v0.7.3 +
wizard build lại + HUONG-DAN cập nhật). Toàn workspace build
release sạch (0 lỗi, 0 cảnh báo). **Chưa test trên máy thật** —
ca test quyết định là chính kịch bản đã chết ba lần: Cài mới →
wipeDisk → Yes; kỳ vọng install log chạy qua đủ các [step] và
tiến độ staging chạy; nếu còn dừng, dòng [step] cuối + file
panic trên ổ Data sẽ chỉ đúng điểm chết mới.

## Chuỗi dự phòng boot.sdi cho ramdisk WinPE (v0.7.5 — 2026-11-17)

Người dùng test v0.7.4 trên máy thật (DESKTOP-J8LPB75): bản sửa
RefCell chạy đúng — wizard không còn chết ở Yes, staging chạy tới
~50% rồi dừng bằng **hộp thoại lỗi đọc được** (hành vi mới hoạt
động như thiết kế):

> "ISO thiếu sources\boot.sdi — không thể tạo ramdisk WinPE."

**Rà soát bước ramdisk trong `exec_clean`** (wizard
`cai_dat_win/src/main.rs`): bước này cần đúng hai file từ ISO đã
mount — `sources\boot.wim` (làm WinPE WIM, về sau) và
`sources\boot.sdi` (SDI cho BCD ramdisk; `register_bcd` trỏ
`ramdisksdipath` tới `\<staging>\boot.sdi` nên file phải nằm ở gốc
staging). boot.sdi được kiểm tra ngay sau khi copy xong toàn bộ
`sources` (22%→52% — khớp mốc ~50% thực địa) tại đúng MỘT vị trí
`src_dir.join("boot.sdi")` với `src_dir = <ký tự mount>:\sources`.
Loại trừ khả năng tìm nhầm chỗ: thư mục sources tồn tại và copy
thành công (tiến độ đã chạy hết đoạn copy) nên ký tự mount đúng;
file kiểm tra trên bản mount gốc (không phải bản đã copy) nên
không có lệch đường dẫn — kết luận ISO mod
`Windows11-Pro-HDD4G-26300.9457-x64.iso` (ảnh bên trong build
19041) **thật sự không có `sources\boot.sdi`** (bản mod thường
lược bỏ file này). Điểm yếu phụ phát hiện khi rà: bản cũ chép
boot.sdi bằng `let _ = std::fs::copy(...)` — nuốt lỗi copy, file
đích thiếu vẫn đi tiếp tới BCD.

**Đã sửa (chỉ wizard — `CaiDatWinTuDong.exe` 2.841.140 byte;
`WinPEInstall.exe` và `CaiDatWinWinPE.exe` không đổi):** hàm mới
`stage_boot_sdi` thử lần lượt, **ghi log mọi vị trí đã thử** và vị
trí cung cấp được file, chép xong kiểm chứng file đích tồn tại:

1. `<mount>:\sources\boot.sdi` (hành vi cũ);
2. `<mount>:\boot.sdi` (gốc đĩa ISO);
3. `%WINDIR%\Boot\DVD\PCAT\boot.sdi` của Windows đang chạy;
4. `%WINDIR%\Boot\DVD\EFI\boot.sdi` của Windows đang chạy — hai
   bản này có sẵn trong mọi Windows chuẩn, là chính SDI ramdisk
   dùng chung mà Microsoft dùng cho entry boot setup của mình,
   thay thế an toàn, không phụ thuộc build;
5. `<ổ OS>:\Recovery\WindowsRE\boot.sdi` (WinRE nếu sẵn có).

Lỗi copy ở một ứng viên → log lại và thử ứng viên kế. Không thấy
ở cả 5 vị trí: vẫn fail TRƯỚC mọi thao tác phá huỷ (bước này vẫn
thuần staging), thông điệp lỗi liệt kê toàn bộ vị trí đã thử kèm
ghi chú lỗi copy nếu có — báo cáo thực địa lần sau tự chẩn đoán
được. **boot.wim KHÔNG được thay thế** (bắt buộc từ ISO hoặc
`settings.winpeWimPath` như cũ; thiếu vẫn báo lỗi nêu đường dẫn
đã thử). Không đổi hành vi nào khác; mọi chốt an toàn giữ nguyên.

Gói: `UtilityRebuild-v0.7.5.zip` (9.614.842 byte, 16 file,
testzip sạch; drop_v0.7.5 = drop_v0.7.4 + wizard build lại +
HUONG-DAN cập nhật). Toàn workspace build release sạch (0 lỗi,
0 cảnh báo). **Chưa test trên máy thật** — ca test quyết định:
chạy lại kịch bản cũ trên DESKTOP-J8LPB75, kỳ vọng chạy qua mốc
50%, log có dòng "boot.sdi: dùng ..." (khả năng cao rơi vào ứng
viên 3/4 — bản trong Windows đang chạy) và đi tiếp hết staging
tới BCD + hỏi reboot.

## Sửa lỗi DISM mount WinPE 0xC1510111 — read-only chép từ ISO (v0.7.6 — 2026-11-17)

Người dùng test v0.7.5 trên máy thật: chuỗi dự phòng boot.sdi
chạy đúng (log: `boot.sdi: dùng C:\Windows\Boot\DVD\PCAT\boot.sdi
(3170304 byte) -> E:\QSU-Stage\boot.sdi`), staging đi tiếp tới
bước mount WinPE rồi dừng bằng hộp thoại:

> "DISM mount WinPE thất bại (Ok(Some(-1051655919)))"

**Bằng chứng quyết định từ install log** — lời của chính DISM:

```
$ dism /Mount-Wim /WimFile:E:\QSU-Stage\winpe.wim /Index:2 /MountDir:E:\QSU-Stage\mnt
Error: 0xc1510111
"You do not have permissions to mount and modify this image.
Verify that you have Read/Write permissions or mount the image
using the /ReadOnly option."
```

**Phỏng đoán ban đầu SAI**: không phải nén solid/LZMS hay ESD.
**Root cause thật**: `winpe.wim` trong staging được chép từ ISO
đang mount (F:) — mọi file trên đĩa quang đều mang thuộc tính
**read-only**, và `std::fs::copy` giữ nguyên thuộc tính ở file
đích. DISM /Mount-Wim là mount để SỬA (inject file) nên từ chối
file read-only với đúng lỗi quyền 0xC1510111. Mọi file khác chép
từ ISO (cây sources, boot.sdi khi lấy từ ISO) cũng mang thuộc
tính này.

**Đã sửa (chỉ wizard — `CaiDatWinTuDong.exe` 2.870.682 byte;
`WinPEInstall.exe` và `CaiDatWinWinPE.exe` không đổi, md5 trùng
v0.7.5):**

1. **Fix chính — chuẩn hoá thuộc tính sau khi chép từ ISO:**
   helper mới `clear_readonly_file` (metadata → set_readonly
   (false) → set_permissions) và `clear_readonly_tree` (đệ quy,
   trả số file đã đổi). Áp dụng tại: (a) toàn bộ cây
   `staging\sources` ngay sau copy (log số file đã chuẩn hoá);
   (b) `winpe.wim` ngay sau copy từ ISO (log rõ dòng 0xC1510111);
   (c) `boot.sdi` đích trong `stage_boot_sdi` (ghi chú trong
   dòng log sẵn có); (d) **kiểm lại ngay trong
   `mount_inject_winpe` trước mỗi lần mount** — chốt chặn cuối
   bao phủ cả file staging có sẵn từ lần chạy trước và bản WIM
   vừa export.
2. **Lỗi đọc được cho người dùng — diệt debug repr:** helper
   `fmt_exit_code` (mã thập phân + hex `0x{:08X}`),
   `last_error_line` (trích dòng lỗi tiêu biểu của chính công
   cụ: ưu tiên dòng cuối chứa mã 0x..., rồi dòng "Error"/"Lỗi",
   rồi dòng không rỗng cuối), `cmd_fail_msg` (ghép hai thứ
   trên). Áp dụng tại cả 6 điểm format kết quả lệnh ngoài vào
   thông điệp lỗi/hộp thoại trong wizard: DISM /Get-WimInfo
   (trước đây còn lấy stderr — nơi DISM gần như không bao giờ
   ghi lỗi; nay gộp stdout+stderr và trích từ đó), manage-bde
   suspend BitLocker, cảnh báo pnputil /export-driver, bcdedit
   trong register_bcd, DISM mount WinPE và DISM unmount
   /Commit (hai điểm thực địa). Output đầy đủ vẫn vào log như
   trước.
3. **Chẩn đoán trước mount:** hàm mới `probe_winpe_wim` thay
   closure chọn boot index cũ (vốn nuốt cả kết quả lẫn lỗi
   /Get-WimInfo): ghi vào log kích thước file WIM + **toàn bộ**
   output /Get-WimInfo + chi tiết của index được chọn, và lý
   do chọn index — giữ nguyên logic chọn cũ (ưu tiên "Boot
   Index" do DISM báo; không có thì index 2 nếu WIM có ≥2
   index, else index đầu tiên). /Get-WimInfo lỗi → log lỗi đọc
   được, tạm dùng index 1, mount/export kết luận sau.
4. **Mount qua hàm chung `mount_inject_winpe`** (mount →
   inject 4 file → unmount /Commit, output DISM vừa chảy vào
   log vừa được thu lại để trích dòng lỗi). Hai thay đổi kèm
   theo: các lệnh mount/unmount/export nay gọi kèm `/English`
   như mọi lệnh DISM khác của wizard (trước đây thiếu — dòng
   lỗi trích ra phụ thuộc ngôn ngữ Windows); và bước dọn
   /Unmount-Wim /Discard sau mount THẤT BẠI chuyển sang
   `run_capture` với một dòng log trung tính — mount hỏng thì
   lệnh dọn này trả mã 50 và trước đây in như một lỗi thứ hai
   gây nhiễu kết quả; nay nó không bao giờ thành lỗi được báo.
5. **Export fallback — chỉ còn là lưới an toàn cuối** (giữ
   theo chỉ đạo, sau khi fix thuộc tính đã xử lý nguyên nhân
   đã xác nhận): mount bản gốc lỗi → `DISM /Export-Image
   /SourceIndex:<boot index> /Compress:Max /Bootable` sang
   `winpe_export.wim` (xoá file đích sót trước vì DISM append
   vào file có sẵn; /Compress:Max là nén chuẩn không solid,
   KHÔNG dùng recovery/LZMS) → probe lại bản xuất → mount +
   inject bản xuất → **thay tên thành `winpe.wim`** (xoá bản
   gốc, rename bản xuất). BCD vẫn trỏ `\<staging>\winpe.wim`
   và stage.json/engine WinPE không hề biết có export xảy
   ra — tên file nhất quán từ đầu tới cuối. Export hoặc mount
   lần hai cũng lỗi → dừng (vẫn trước BCD, chưa phá huỷ gì)
   bằng thông điệp ghép cả hai lỗi, đều dạng đọc được.

Gói: `UtilityRebuild-v0.7.6.zip` (9.625.445 byte, 16 file,
testzip sạch; drop_v0.7.6 = drop_v0.7.5 + wizard build lại +
HUONG-DAN cập nhật). Toàn workspace build release sạch (0 lỗi,
0 cảnh báo). **Chưa test trên máy thật** — ca test quyết định:
chạy lại kịch bản cũ trên DESKTOP-J8LPB75, kỳ vọng log có dòng
xoá read-only của winpe.wim, mount qua được, staging chạy hết
tới BCD + hỏi reboot; nếu còn dừng, hộp thoại phải hiện mã
thoát + dòng lỗi của chính DISM.

## Sửa lỗi Boot Manager 0xc000000e — WIM mất cờ bootable + rà soát BCD/firmware (v0.7.7 — 2026-11-17)

Người dùng test v0.7.6 trên máy thật: **staging hoàn tất trọn vẹn
lần đầu tiên** (chép sources, xoá read-only, mount + inject
WinPE, đăng ký BCD, reboot vào entry một lần) — nhưng Windows
Boot Manager báo:

> Status: **0xc000000e** — "A required device isn't connected or
> can't be accessed."

WinPE không hề nạp; quá trình wipe KHÔNG chạy, đĩa đích nguyên
vẹn (mọi thao tác phá huỷ vẫn nằm trong WinPE như thiết kế).

**Bằng chứng quyết định — install log của chính lần chạy đó
(install-20261117-1335.log):** mọi lệnh bcdedit đều thành công
và các phần tử BCD đúng NGUYÊN VĂN công thức ramdisk chuẩn.
Nhưng chi tiết `DISM /Get-WimInfo` của index 2 trong boot.wim
của ISO mod báo **`WIM Bootable : No`** và bước dò của wizard đã
ghi "WIM không báo 'Boot Index'" — header WIM không mang boot
index nào. boot.wim của bản mod này là build **26100.9457** trong
khi install.wim là 19041 (mod trộn hai build); tác giả mod đóng
gói lại boot.wim và làm mất cờ bootable ở header. Boot Manager
mở được file ramdisk trên ổ Data nhưng không tìm thấy ảnh boot
bên trong để nạp winload → 0xc000000e. Mount + /Commit của bước
inject KHÔNG khôi phục cờ header này.

**Đã sửa (chỉ wizard — `CaiDatWinTuDong.exe` 2.905.595 byte,
md5 `1ef8974c…`; `WinPEInstall.exe` + `CaiDatWinWinPE.exe`
không đổi, md5 trùng v0.7.6):**

1. **Fix gốc rễ — chuẩn hoá cờ bootable của WIM sau inject**
   (hàm mới `check_wim_bootable` + `ensure_winpe_bootable`, gọi
   ở mốc 71% của exec_clean — sau khi cả hai đường mount hội tụ
   về winpe.wim đã inject, TRƯỚC driver/autounattend/BCD):
   kiểm chứng cờ bằng /Get-WimInfo (header có "Boot Index" > 0,
   hoặc chi tiết index báo "WIM Bootable : Yes") và ghi toàn bộ
   output + dòng kết luận vào log. Đã bootable → bỏ qua, log rõ.
   Chưa bootable (hoặc không kết luận được — thận trọng theo
   hướng an toàn) → xuất lại đúng index WinPE:
   `DISM /Export-Image /SourceImageFile:<staging>\winpe.wim
   /SourceIndex:<boot index>
   /DestinationImageFile:<staging>\winpe_bootable.wim /Bootable
   /Compress:Max` (xoá file đích sót trước vì DISM append) →
   xoá bản gốc, rename bản xuất thành `winpe.wim` (đúng mẫu thay
   tên của đường export dự phòng v0.7.6) → **kiểm chứng lại trên
   chính file winpe.wim** (bản xuất một index: header phải báo
   Boot Index / index 1 báo "WIM Bootable : Yes"). Export lỗi
   hoặc kiểm chứng lại không đạt → dừng bằng lỗi đọc được
   TRƯỚC đăng ký BCD và trước mọi lời mời reboot. BCD,
   stage.json và engine WinPE vẫn chỉ thấy tên `winpe.wim` —
   một WIM một-index bootable là đúng thứ chúng cần.
2. **Dò firmware hai API + log giá trị thô** (struct
   `FirmwareProbe` + `probe_firmware`, khai báo extern kernel32
   ngay tại wizard — không mở thêm feature winapi, không đụng
   qsu_common): (A) `GetFirmwareType` có tài liệu — 1=BIOS,
   2=UEFI, 0=Unknown; kết quả dứt khoát 1/2 thì phán quyết theo
   A. (B) trick cũ `GetFirmwareEnvironmentVariableW` (tên rỗng +
   GUID toàn 0; Legacy ⇔ lỗi ERROR_INVALID_FUNCTION) chỉ còn là
   đường dự phòng khi A không kết luận. Giá trị thô của cả hai
   API + phán quyết được: đẩy vào log panel lúc quét (dòng
   `[Firmware]`), ghi vào file log quét (dòng `Firmware raw:`),
   ghi vào log cài đặt ngay đầu quá trình (dòng `Firmware:` qua
   trường mới `ExecPlan.firmware_detail`), và ghi lại tại
   register_bcd kèm tín hiệu thứ ba — đối chiếu
   `bcdedit /enum {fwbootmgr}` (chỉ tồn tại trên máy UEFI):
   khớp thì log xác nhận, lệch thì log CẢNH BÁO (chỉ đối chiếu,
   phán quyết không đổi tại điểm đó). Bối cảnh: máy thực địa báo
   "UEFI (MBR)" nhưng đĩa mang tên thiết bị kiểu Hyper-V Gen-1
   "Virtual HD ATA Device" — từ nay mọi tín hiệu đều nằm trong
   log để phân xử mà không cần thêm vòng gửi/nhận.
3. **Chuỗi boot.sdi xoay theo firmware**: hai bản trong
   `%WINDIR%\Boot\DVD` nay thử theo phán quyết — UEFI: bản
   `EFI` trước, bản `PCAT` sau; Legacy: ngược lại. (Bản cũ luôn
   PCAT trước; lần chạy v0.7.6 trên máy UEFI đã nạp đúng bản
   PCAT vào staging — với WIM đã sửa, biến thể khớp firmware
   loại trừ nốt nghi phạm thứ hai này.) Hai vị trí ISO giữ
   nguyên ở đầu chuỗi, WinRE giữ cuối; mọi dòng log thử/dùng
   nay kèm nhãn biến thể ("bản EFI — biến thể UEFI" /
   "bản PCAT — biến thể BIOS" / ...), và một dòng log mở đầu
   nêu thứ tự thử theo firmware.
4. **Kiểm chứng BCD sau đăng ký — chế độ chẩn đoán log-only**
   (hàm mới `verify_bcd`, gọi ngay sau `/bootsequence`): dump
   `bcdedit /enum all` NGUYÊN VĂN vào log cài đặt (mọi lệnh enum
   chạy qua run_logged như các lệnh BCD khác), rồi đối chiếu
   từng phần tử trên output của loader / device options /
   {bootmgr} và ghi dòng khớp/KHÔNG KHỚP. Chỉ dựa trên giá trị
   không phụ thuộc ngôn ngữ (chuỗi ramdisk=..., winload path,
   partition=..., GUID); systemroot/winpe là kiểm mềm. KHÔNG
   chặn, KHÔNG gỡ entry — logic phần tử đã được log thực địa
   chứng minh đúng nguyên văn, cổng chặn thật nằm ở bước WIM
   (mục 1); dump này là bằng chứng để lần test sau đối chiếu
   mà không cần thêm vòng gửi log.

**Bảng đối chiếu phần tử BCD — bản cũ (≤ v0.7.6) vs v0.7.7:**

| Phần tử | Bản cũ (≤ v0.7.6) | v0.7.7 |
|---|---|---|
| Device options: tạo object | `bcdedit /create /d "QSU WinPE Ramdisk" /device` | Không đổi |
| `ramdisksdidevice` | `partition=<Data>:` | Không đổi; được đối chiếu lại trong dump chẩn đoán |
| `ramdisksdipath` | `\<stagingFolder>\boot.sdi` (chỉ path, không volume) | Không đổi; được đối chiếu lại trong dump chẩn đoán |
| Loader: tạo object | `bcdedit /create /d "QSU WinPE" /application osloader` | Không đổi |
| Loader `device` | `ramdisk=[<Data>:]\<stagingFolder>\winpe.wim,{ramdiskoptions-guid}` | Không đổi; đối chiếu: ≥2 dòng (device + osdevice) chứa đúng chuỗi này trong `/enum` của loader |
| Loader `osdevice` | Cùng chuỗi ramdisk như `device` | Không đổi (đếm chung với `device` ở trên) |
| Loader `path` | UEFI: `\windows\system32\boot\winload.efi`; Legacy: `\windows\system32\winload.exe` — chọn theo `plan.uefi` | Logic không đổi, NHƯNG nguồn phán quyết đổi: `plan.uefi` nay từ probe hai API (GetFirmwareType ưu tiên) thay cho trick một API; path được đối chiếu lại trong dump |
| Loader `systemroot` | `\windows` | Không đổi; kiểm mềm trong chẩn đoán |
| Loader `winpe` | `yes` | Không đổi; kiểm mềm trong chẩn đoán |
| Loader `detecthal` | `yes` | Không đổi |
| Kích hoạt một lần | `bcdedit /bootsequence <loader-guid>` — không hề đụng displayorder | Không đổi; chẩn đoán xác nhận GUID loader xuất hiện trong `/enum {bootmgr}` (chỉ có thể nằm ở bootsequence) |
| boot.sdi nạp vào staging | Chuỗi dự phòng thứ tự cố định: ISO sources → gốc ISO → **PCAT → EFI** → WinRE | ISO sources → gốc ISO → **theo firmware: UEFI thì EFI → PCAT, Legacy thì PCAT → EFI** → WinRE; log nêu biến thể đã nạp |
| Cờ bootable của winpe.wim | Không kiểm tra — WIM của ISO mod mất "Boot Index" vẫn được đăng ký BCD y nguyên → Boot Manager 0xc000000e | **Kiểm chứng sau inject; chưa bootable thì export lại `/Bootable` + thay tên + kiểm chứng lại; không đạt thì dừng trước BCD** |
| Đọc lại sau đăng ký | Không có — đăng ký xong ghi stage.json và mời reboot ngay | Dump `/enum all` nguyên văn + đối chiếu từng phần tử vào log (chẩn đoán, không chặn) |
| Bằng chứng firmware trong log | Chỉ một dòng verdict "UEFI (MBR)" ở header | Giá trị thô hai API ở log panel + log quét + log cài đặt; thêm đối chiếu {fwbootmgr} tại register_bcd |

Gói: `UtilityRebuild-v0.7.7.zip` (9.638.305 byte, 16 file,
testzip sạch; drop_v0.7.7 = drop_v0.7.6 + wizard build lại +
HUONG-DAN cập nhật). Toàn workspace build release sạch (0 lỗi,
0 cảnh báo). **Chưa test trên máy thật** — ca test quyết định:
chạy lại kịch bản cũ trên DESKTOP-J8LPB75, kỳ vọng log có dòng
"Kiểm chứng WIM: ... 'WIM Bootable : No'" → export /Bootable →
"Kiểm chứng đạt: winpe.wim sau chuẩn hoá BÁO BOOTABLE", boot.sdi
nạp bản EFI (máy UEFI), dump `/enum all` nằm trong log, và máy
reboot vào WinPE để engine cài thật.

## v0.7.8 — Sửa chọn nhầm index WinPE (2026-11-17, sau ca test v0.7.7)

- **Gốc rễ mới (đọc từ install-20261117-1335.log + ảnh lỗi v0.7.7):**
  boot.wim của ISO mod có index 1 = "Microsoft Windows PE (amd64)",
  index 2 = "Microsoft Windows Setup (amd64)". Quy ước cũ trong
  `probe_winpe_wim` ("index 2 là ảnh WinPE boot") là sai với cả
  boot.wim chuẩn (thường index 1 là WinPE, index 2 là Setup) lẫn
  ISO mod này — nên v0.7.6/0.7.7 đã mount/inject/xuất lại nhầm ảnh
  Setup, cờ /Bootable không bao giờ gắn đúng ảnh WinPE, kiểm chứng
  lại báo `Some(false)` và dừng trước BCD (chốt an toàn hoạt động
  đúng). Đây cũng là một phần nguyên nhân 0xc000000e của v0.7.6.
- **Sửa:** `probe_winpe_wim` chọn index theo TÊN ảnh (chứa
  "Windows PE", không chứa "Setup"); không phân biệt được bằng tên
  thì rơi về index 1, rồi index đầu tiên. Log ghi rõ tên ảnh đã
  chọn. Chốt chặn kiểm chứng sau xuất lại giữ nguyên.
- **Phụ:** HUONG-DAN v0.7.8 bổ sung lưu ý máy Gen 2: cài Windows 11
  chuẩn làm máy nền phải bật TPM ảo (Settings → Security → Enable
  Trusted Platform Module, kèm Secure Boot template Microsoft
  Windows), không bật sẽ bị chặn "This PC can't run Windows 11".
- Gói: `~/workspace/UtilityRebuild-v0.7.8.zip` (9.640.837 byte,
  16 file, testzip sạch; drop_v0.7.8 = drop_v0.7.7 + wizard
  `CaiDatWinTuDong.exe` build lại 2.911.183 byte + HUONG-DAN cập
  nhật). Build release sạch (0 lỗi, 0 cảnh báo), đã xác thực binary
  trong zip chứa chuỗi mới. **Chưa test trên máy thật; chỉ gửi khi
  anh nhắn "gửi" lúc đang ở máy** — ca test quyết định: chạy lại
  kịch bản cũ, kỳ vọng log chọn index 1 (WinPE thật), export
  /Bootable rồi "Kiểm chứng đạt: ... BÁO BOOTABLE".

## v0.7.9 — Cửa sổ wizard thích ứng kích thước màn hình (2026-11-17)

- **Bối cảnh:** thực địa trên PC thật màn hình nhỏ — cửa sổ wizard
  cố định (ngoài 1060x1102, khung WS_CAPTION | WS_SYSMENU không
  kéo giãn được) tràn khỏi màn hình, khối đáy (thanh tiến độ + ô
  log + nút TIẾN HÀNH) bị khuất; người dùng yêu cầu cửa sổ tự
  vừa/thu nhỏ được.
- **Phạm vi:** CHỈ crate `cai_dat_win`, CHỈ trình bày/bố cục.
  Không đụng logic cài đặt — sửa chọn index WinPE của v0.7.8 giữ
  nguyên; mọi crate khác không đổi (đối chứng: WinPEInstall.exe
  trong gói trùng md5 v0.7.8 `bc2f6fbf…`, mọi file khác trong zip
  ngoài wizard + HUONG-DAN đều trùng byte với v0.7.8).
- **Cách làm:**
  - `build_ui` ghi rect thiết kế của cả 52 control vào bảng
    `Model.layout` (đọc thẳng từ control vừa dựng qua
    position()/size(), không chép tay toạ độ) kèm vai trò bố cục,
    và mốc `Model.design_client` = kích thước client đo ngay khi
    cửa sổ tạo theo đúng thông số v0.7.8.
  - `adapt_window_frame` (gọi một lần trong build_ui): thêm
    WS_THICKFRAME | WS_MAXIMIZEBOX tại chỗ qua
    SetWindowLongPtrW + SWP_FRAMECHANGED, đo khung mới rồi đặt
    kích thước ngoài sao cho client = mốc thiết kế — màn hình đủ
    lớn thì bố cục trùng v0.7.8 từng pixel dù khung dày hơn; màn
    hình nhỏ thì chặn ở vùng làm việc (SPI_GETWORKAREA); cửa sổ
    được căn giữa vùng làm việc.
  - `apply_layout` (luỹ đẳng — hàm thuần của bảng thiết kế +
    kích thước client hiện tại, áp bằng DeferWindowPos một lượt):
    khối đáy bám đáy; 5 danh sách co giãn (ISO FLEX_ISO, danh mục
    FLEX_CAT, phiên bản FLEX_ED, phân vùng FLEX_PARTS, log
    FLEX_LOG) hấp thụ delta chiều cao — thừa chia theo trọng số
    [2,1,1,1,3] (log nở nhất), thiếu chia theo [3,2,2,2,1] (log
    co ít nhất) với sàn chiều cao [30,30,30,30,44] nên control
    không bao giờ chồng nhau (thiếu vượt khả năng co thì chỉ
    khuất đáy, không vỡ bố cục); ngang: cột phải bám lề phải
    (ShiftRight), danh sách/nhãn dài nở theo bề ngang (Grow).
    Chạy lúc khởi động (trong finish_build, vì WM_SIZE lúc adapt
    xảy ra trước khi handler được gắn) và mỗi
    OnResize/OnWindowMaximize — NWG tách maximize thành sự kiện
    riêng nên phải nghe cả hai, đối chiếu HWND cửa sổ chính để bỏ
    qua sự kiện của control con.
  - Kích thước tối thiểu 900x640 áp qua WM_GETMINMAXINFO bằng raw
    handler (bind_raw_event_handler của NWG, id 0x10001); handler
    rò có chủ đích (Box::leak) như fonts.
  - Tương tác với cơ chế cũ giữ nguyên: `shift_window_for_exec`
    chỉ dịch vị trí (SWP_NOSIZE — không phát sinh bố cục lại),
    `restore_window_pos` khôi phục cả kích thước thì WM_SIZE tự
    cân lại bố cục theo rect đã lưu.
- Gói: `~/workspace/UtilityRebuild-v0.7.9.zip` (9.654.306 byte,
  16 file, testzip sạch; drop_v0.7.9 = drop_v0.7.8 + wizard
  `CaiDatWinTuDong.exe` build lại 2.924.759 byte, md5
  `17f1160a…` + HUONG-DAN cập nhật mục v0.7.9). Build release
  sạch (0 lỗi, 0 cảnh báo). **Chưa test trên máy thật** — ca
  test: mở wizard trên màn hình nhỏ/session từ xa thấp (khối đáy
  phải thấy trọn), kéo giãn + phóng to (danh sách và ô log nở
  theo, cột phải bám lề), màn hình lớn (bố cục như v0.7.8), chạy
  một ca cài đặt để xác nhận shift/restore cửa sổ lúc thực thi
  vẫn như cũ.

## v0.7.10 — Wizard gom thành 2 tab, cửa sổ gọn hẳn (2026-11-17)

- **Bối cảnh:** thực địa tiếp theo của v0.7.9 trên PC thật — dù cửa
  sổ đã tự co theo vùng làm việc, biểu mẫu một cột vẫn quá cao:
  nút TIẾN HÀNH CÀI ĐẶT nằm dưới taskbar, kỹ thuật viên phải bật
  ẩn taskbar mới bấm được. Người dùng yêu cầu gom lại thành 2 tab
  và cân đối lại biểu mẫu.
- **Phạm vi:** CHỈ crate `cai_dat_win`, CHỈ trình bày/bố cục.
  Không đụng một dòng logic cài đặt nào (preflight, ISO/WIM,
  staging, BCD, đĩa, stage.json giữ nguyên hành vi từng byte);
  mọi crate khác không đổi — đối chứng: trong gói chỉ
  `CaiDatWinTuDong.exe` khác byte so với v0.7.9, kèm HUONG-DAN.
- **Cách làm:**
  - Dùng `nwg::TabsContainer` + `nwg::Tab` thật của NWG 1.0.13
    (không phải trang giả lập): NWG tự hiện trang được chọn / ẩn
    trang còn lại khi đổi tab (TCN_SELCHANGE) và tự khớp kích
    thước hai trang khi khung đổi kích thước (xử lý WM_SIZE nội
    bộ); handle của mọi control con giữ nguyên hiệu lực khi trang
    bị ẩn nên refresh/render log/cập nhật lập trình chạy y như cũ,
    kể cả trên trang đang ẩn. Không tự chuyển tab khi bắt đầu cài.
  - Tab 1 "Nguồn cài đặt": mục 1 tiền đề (5 dòng trạng thái + chọn
    ổ Data + Quét lại), mục 2 nguồn ISO (list ISO + Chọn ISO, kho
    online + Tải danh mục/Tải ISO, thanh tải + nhãn), mục 3 phiên
    bản (list edition + thông tin).
  - Tab 2 "Tuỳ chọn cài đặt": mục 4 (hai nút chế độ cài, hai nút
    chế độ phân vùng, khối đĩa đích: combo + hint + list phân
    vùng + cảnh báo + ô serial), tên máy/tài khoản/mật khẩu, nút
    Tuỳ Chỉnh Windows + dòng trạng thái staging.
  - Khối ghim ở SÂN CHÍNH dưới khung tab (luôn thấy ở cả hai tab):
    thanh tiến độ thực thi + nhãn, ô log, TIẾN HÀNH CÀI ĐẶT, Đóng.
    `main_window_hwnd` (GetParent của btn_close) và owner hộp chọn
    file trong `on_browse` không đổi vì btn_close vẫn là con trực
    tiếp của cửa sổ chính.
  - Kích thước thiết kế: ngoài 1036x748 (client ~1020x709, trang
    tab ~977x485) — trên màn hình 1366x768 (vùng làm việc ~728)
    toàn bộ cửa sổ nằm gọn trên taskbar ngay ở kích thước thiết
    kế, không cần co.
  - Bố cục thích ứng v0.7.9 mở rộng theo 3 sân toạ độ: LayoutItem
    thêm trường `group` (GROUP_MAIN/GROUP_TAB1/GROUP_TAB2),
    `apply_layout` tính riêng từng sân theo client của sân đó;
    `layout_window` áp sân chính trước (khung tab đổi kích thước
    → NWG khớp trang đồng bộ) rồi đo client trang và áp hai sân
    tab. Khung tab là phần tử co giãn mới FLEX_TABS (trọng số
    nở 2 / co 2, sàn 240) ở sân chính cùng FLEX_LOG;
    `flex_height_deltas` nâng lên 6 ô và CHỈ chia delta cho các ô
    có mặt trong sân (design_h > 0) — phần dư nở dồn vào ô có
    trọng số nở lớn nhất của sân (trước đây cứng vào FLEX_LOG,
    đúng khi cả 5 ô luôn có mặt). Kiểm tra biên bằng số: ở mức co
    tối đa của cửa sổ tối thiểu 900x640, sân tab 1 cần co 72 ≤
    khả năng 118, tab 2 cần 72 ≤ khả năng 74 của list phân vùng —
    không control nào bị cắt.
  - Mọi control giữ nguyên ID/handler/hành vi; `update_part_ui`
    (ShowWindow khối đĩa) chạy y như cũ trên trang 2 đang ẩn/hiện.
  - Hàm/đoạn đã sửa trong `cai_dat_win/src/main.rs`: hằng FLEX_*
    + GROUP_* (mở rộng), `LayoutItem` (thêm group), `Model` (thêm
    design_page), `App` (thêm tabs/tab_src/tab_opt),
    `build_ui` (dựng lại toàn bộ: cửa sổ 1036x748, khung tab +
    hai trang, mọi control gắn cha mới + toạ độ mới, bảng bố cục
    ghi thêm group, đo design_page), `flex_height_deltas`,
    `apply_layout`, `layout_window`. Xoá hằng HEADER_H (chỉ còn
    được dùng bởi toạ độ cũ). Không hàm nghiệp vụ nào bị đụng.
- Gói: `~/workspace/UtilityRebuild-v0.7.10.zip` (9.646.666 byte,
  16 file, testzip sạch; drop_v0.7.10 = drop_v0.7.9 + wizard
  `CaiDatWinTuDong.exe` build lại 2.923.469 byte, md5
  `59914d3a…` — đã đối chứng md5 của file trong zip — + HUONG-DAN
  cập nhật mục v0.7.10). Build release sạch (0 lỗi, 0 cảnh báo).
  **Chưa test trên máy thật** — ca test: mở wizard trên màn hình
  1366x768 (nút TIẾN HÀNH phải thấy và bấm được ngay, không cần
  ẩn taskbar), đổi qua lại 2 tab, chạy một ca cài ở cả hai chế độ
  (khối đĩa ở tab 2 hiện/ẩn đúng theo chế độ), kéo giãn + phóng
  to (ba sân co giãn đúng, khối ghim bám đáy), kiểm tra hộp chọn
  ISO mở từ tab 1.

## v0.7.11 — Gỡ cổng kiểm tra cờ bootable của WinPE (2026-11-17)

- **Chỉ thị người dùng (nguyên văn):** "Bỏ qua kiểm tra. Các tool
  khác cài được" — gỡ cổng kiểm chứng bootable, dùng WinPE nguyên
  trạng của ISO như các tool khác.
- **Lịch sử thực địa của cổng (v0.7.7 → v0.7.10):** cổng gồm
  `check_wim_bootable` (phân tích text output DISM /Get-WimInfo:
  tìm "Boot Index" ở header, "WIM Bootable : Yes/No" ở chi tiết
  index) + `ensure_winpe_bootable` (chưa bootable thì xuất lại
  /Bootable rồi kiểm chứng lại, không đạt thì dừng TRƯỚC đăng ký
  BCD). Kết quả thực địa: **chặn oan 4/4 lần chạy** —
  (1) v0.7.7 máy ảo Legacy + ISO mod: xuất lại vẫn Some(false);
  (2) v0.7.7 PC UEFI thật + ISO mod: y hệt; (3) v0.7.9 (đã có sửa
  chọn index theo tên của v0.7.8) PC UEFI thật + ISO mod: y hệt;
  (4) v0.7.9 PC UEFI thật + **ISO Microsoft gốc**: vẫn xuất lại
  và vẫn Some(false) — bằng chứng quyết định là cơ chế đọc text
  DISM tự nó phán sai, không phải ISO hỏng. Cả 4 lần chốt chặn
  đều dừng trước BCD nên không máy nào bị xoá hay hỏng boot.
- **Thay đổi (CHỈ crate `cai_dat_win`, đúng một điểm):**
  - Xoá hẳn hai hàm `check_wim_bootable` và
    `ensure_winpe_bootable` cùng toàn bộ doc-comment của chúng
    (190 dòng). Mọi helper chúng dùng (`dism_wim_info`,
    `log_dism_output`, `parse_kv`, `kv_get`,
    `clear_readonly_file`, `cmd_fail_msg`) đều còn được
    probe/mount dùng chung nên không phát sinh dead code.
  - Tại `exec_clean`, bước 71% cũ ("Chuẩn hoá WinPE (cờ
    bootable)..." + gọi cổng, lỗi thì `fail` + dừng) thay bằng:
    nhãn tiến độ "Hoàn tất chuẩn bị WinPE..." + một dòng log
    "Bỏ qua kiểm tra cờ bootable (theo yêu cầu) — dùng WinPE
    nguyên trạng của ISO." rồi flow đi thẳng sang bước driver
    74% → unattend → đăng ký BCD. Comment tại `register_bcd`
    (nơi mô tả cổng là "cổng chặn thật") cũng sửa cho khớp.
  - **KHÔNG đụng:** `probe_winpe_wim` (chọn index) giữ nguyên;
    đường export dự phòng khi MOUNT lỗi trong luồng mount
    (`DISM /Export-Image /Compress:Max /Bootable` — đường khôi
    phục mount của v0.7.6, không phải cổng) giữ nguyên từng byte;
    giao diện 2 tab v0.7.10, staging, BCD, đĩa, stage.json và
    mọi crate khác giữ nguyên.
- **Ghi chú an toàn (đứng vững sau khi gỡ cổng):** mục boot WinPE
  vẫn là boot MỘT LẦN (`/bootsequence`) — WinPE không lên được
  thì lần khởi động kế tiếp máy tự về Windows cũ, chưa có gì bị
  xoá; việc xoá/chia ổ chỉ xảy ra trong WinPE sau khi engine đối
  chiếu lại serial ổ đích. Cái mất đi chỉ là một lớp phán quyết
  bằng text đã chứng minh là phán sai 4/4.
- Gói: `~/workspace/UtilityRebuild-v0.7.11.zip` (9.642.196 byte,
  16 file, testzip sạch; drop_v0.7.11 = drop_v0.7.10 + wizard
  `CaiDatWinTuDong.exe` build lại 2.910.664 byte, md5
  `c9f70ceb…` — đã đối chứng md5 của file trong zip). Build
  release sạch (0 lỗi, 0 cảnh báo, đã ép biên dịch lại toàn bộ
  crate để xác nhận). **Chưa test trên máy thật** — ca test quyết
  định: chạy lại kịch bản cũ trên PC UEFI thật với ISO mod: kỳ
  vọng log có dòng "Bỏ qua kiểm tra cờ bootable…", staging chạy
  một mạch tới đăng ký BCD, máy reboot vào WinPE và engine bắt
  đầu cài thật.

## v0.7.12 — Wizard thêm tab Hướng dẫn + Tài liệu, log có dòng [Cơ chế] (2026-11-17)

- **Phạm vi: CHỈ tài liệu + giao diện, trên đúng cơ chế v0.7.11.**
  Không một dòng logic cài đặt nào thay đổi: staging, chọn index,
  mount/inject, boot.sdi, BCD, đĩa, stage.json, engine — tất cả
  giữ nguyên từng byte hành vi. File nguồn duy nhất bị đụng là
  `rust/cai_dat_win/src/main.rs`; trong gói, chỉ
  `modules/CaiDatWinTuDong.exe` khác v0.7.11 (đối chứng diff
  toàn bộ drop: mọi binary còn lại trùng byte).
- **Hai tab mới (3 "Hướng dẫn", 4 "Tài liệu"):** khung
  TabsContainer của v0.7.10 mở rộng từ 2 lên 4 trang, đúng cách
  làm cũ — NWG tự hiện/ẩn trang và khớp kích thước MỌI trang con
  khi khung đổi kích thước (EnumChildWindows trong WM_SIZE của
  TabsContainer), handle control con giữ nguyên hiệu lực khi
  trang ẩn nên các luồng cập nhật lập trình không bị ảnh hưởng.
  Mỗi trang mới chứa đúng MỘT `nwg::TextBox` chỉ-đọc phủ toàn
  trang (8,6 / 961×466 ở mốc thiết kế): TextBox của NWG mặc định
  đã nhiều dòng + WS_VSCROLL, thêm ES_READONLY bằng cùng helper
  `set_edit_style` như ô log; nội dung lấy từ hai hằng
  `HUONG_DAN_TEXT` / `TAI_LIEU_TEXT` trong main.rs, đổi
  `\n` → `\r\n` lúc dựng (ô EDIT nhiều dòng cần CRLF), giới hạn
  ký tự nới lên 1.000.000.
  - Tab "Hướng dẫn": 8 bước cho người dùng cuối (chuẩn bị ISO
    trên ổ Data + cắm sạc → quét máy → chọn ISO/phiên bản → chọn
    chế độ cài → phân vùng + ổ đích + gõ serial → tên
    máy/tài khoản, mật khẩu để trống được → bấm TIẾN HÀNH →
    máy tự reboot và tự cài) + mục "Nếu WinPE không lên được"
    (boot một lần nên tự về Windows cũ).
  - Tab "Tài liệu": tài liệu cơ chế của CHÍNH bản build này
    (10 mục: staging + marker/stage.json; chọn ảnh WinPE theo
    Boot Index/tên; boot.sdi theo firmware; driver offline;
    /bootsequence một lần; nhận diện serial; preserve/wipeDisk
    + layout GPT/MBR + WinRE; custom chép nguyên trạng; lý do
    gỡ cổng bootable ở v0.7.11; log). Bản sao file:
    `docs/co_che_v0.7.12.md` — sửa nội dung phải sửa cả hai nơi.
- **Bố cục:** thêm hai sân GROUP_TAB3/GROUP_TAB4. Ô text của mỗi
  trang đăng ký flex với chỉ số FLEX_TABS: trong lần gọi
  `apply_layout` cho sân của nó, nó là phần tử co giãn DUY NHẤT
  nên hấp thụ trọn delta chiều cao của trang — không cần thêm
  chỉ số flex mới, không đụng `flex_height_deltas`. Khối ghim
  dưới khung tab, kích thước thiết kế 1036×748, chặn vùng làm
  việc và min 900×640 giữ nguyên.
- **Dòng [Cơ chế] trong log:** 9 lệnh `log.line("[Cơ chế] …")`
  cộng vào `exec_clean` tại các bước chính — Logger ghi đồng
  thời ra file install-*.log và ô log panel như mọi dòng khác:
  (a) staging trên ổ Data + marker/stage.json (đầu exec_clean);
  (b1) chọn ảnh WinPE theo Boot Index/tên (sau probe); (b2) vì
  sao không kiểm tra cờ bootable (bước 71%, cạnh dòng cũ của
  v0.7.11); (c) boot.sdi theo firmware (sau khi stage xong
  boot.sdi); (d) inject driver offline (bước 74%); (e) mục boot
  một lần /bootsequence (bước 84%, trước register_bcd); (f)
  nhận diện ổ đích bằng serial + (g) chế độ phân vùng đang dùng
  — preserve một dòng riêng, wipeDisk một dòng riêng ghi layout
  GPT/MBR (bước 92%, trước khi ghi stage.json). Thuần chuỗi
  log: không điều kiện, không nhánh, không đổi thứ tự các bước.
- Gói: `~/workspace/UtilityRebuild-v0.7.12.zip` (9.649.797 byte,
  16 file, testzip sạch; drop_v0.7.12 = drop_v0.7.11 + wizard
  `CaiDatWinTuDong.exe` build lại 2.929.925 byte, md5
  `e975fd2e…` — đã đối chứng md5 của file trong zip). Build
  release sạch (0 lỗi, 0 cảnh báo, đã ép biên dịch lại toàn bộ
  crate để xác nhận). **Chưa test trên máy thật** — ca test:
  mở wizard, qua lại đủ 4 tab (hai tab tài liệu đọc được, cuộn
  được, không tab nào che khối ghim), chạy một ca cài mới và
  đối chiếu log có đủ các dòng [Cơ chế] theo đúng thứ tự bước.

## v0.7.13 — Chế độ phân vùng "rebuild": cài lại phân vùng hệ thống, giữ phân vùng data (2026-11-17)

- **Nhu cầu (người dùng, 2026-11-17):** tối ưu phần đĩa cho máy
  CHỈ CÓ 1 ĐĨA — chọn các phân vùng EFI, MSR, Windows cũ trên
  chính đĩa đó, xoá và cài lên đúng các phân vùng này, phân vùng
  data trên cùng đĩa giữ lại. Hai chế độ cũ không đáp ứng được:
  preserve chỉ format phân vùng OS (không chia lại được khi
  layout cũ lệch chuẩn), wipeDisk cấm tuyệt đối đĩa chứa
  staging/data (máy 1 đĩa = staging nằm trên chính đĩa đích).
- **stage.json:** `partitionMode` nhận thêm giá trị `"rebuild"`;
  mảng mới `"rebuildPartitions"`: mỗi mục `{kind, sizeBytes,
  gptGuid, offsetBytes}` cho từng phân vùng sẽ xoá, chụp từ liệt
  kê đĩa lúc staging. `qsu_common::stage::RebuildPart` +
  `StageConfig.rebuild_partitions` (from_json mặc định vec rỗng
  → stage.json cũ hành vi y nguyên v0.7.12). `targetDiskSerial`
  nay dùng cho cả wipeDisk và rebuild.
- **qsu_common::disk:** `DiskPartition` có thêm `part_guid` (GUID
  DUY NHẤT của phân vùng GPT — PartitionId từ
  IOCTL_DISK_GET_DRIVE_LAYOUT_EX; rỗng với MBR và đường dự phòng)
  + RawPart tương ứng. Thêm `volume_disk_extent(letter)` (extent
  vật lý của một volume theo ký tự ổ). Thêm khối REBUILD:
  `rebuild_layout(region, uefi)` (None nếu vùng < boot+MSR+
  Recovery+Windows 10GB), `rebuild_script` (xoá theo số phân
  vùng LIVE, offset giảm dần; tạo mới GHIM offset bằng KB vào
  đúng vùng trống; GPT EFI 260/MSR 16/Windows/Recovery 600 +
  GUID WinRE + attributes; MBR SysRes 100 active/Windows/
  Recovery 600 id 27; KHÔNG clean/convert), và
  `execute_rebuild(...)` theo đúng khuôn execute_wipe: liệt kê
  lại + đối chiếu serial → đối chiếu từng mục spec (GPT theo
  GUID, MBR theo offset+size ±1MB, đúng 1 khớp, không khớp
  trùng) → chứng minh extent staging không giao danh sách xoá
  → kiểm tra liên tục (kề nhau ±1MB) → kiểm tra đủ chỗ — TẤT CẢ
  trước khi xoá → chạy diskpart → xác minh phân vùng mới trong
  vùng + mọi phân vùng giữ lại còn nguyên offset/size.
- **Wizard:** `partition_wipe: bool` thay bằng enum `PartMode`
  {Preserve, WipeDisk, Rebuild} (Model + ExecPlan;
  `stage_str()`). Radio thứ ba "Cài lại phân vùng hệ thống (giữ
  data)" (hàng radio co còn 312px/nút). `lst_disk_parts` đổi từ
  ListBox sang **ListView** 4 cột (Phân vùng/Loại/Dung lượng/Ghi
  chú) + helper checkbox Win32 thô (cùng khuôn Tuỳ Chỉnh/Dọn
  Rác, NHƯNG hằng số `LVS_EX_CHECKBOXES` ở đây là **0x4** — giá
  trị đúng theo winapi/commctrl; hai module cũ đang dùng 0x400
  = LVS_EX_INFOTIP, lỗi tiềm ẩn ghi nhận riêng, ngoài phạm vi
  bản này). Phân loại phân vùng (`classify_partition`, theo ký
  tự ổ + serial volume, staging xét trước Windows): Windows cũ
  = tick + khoá; EFI/MSR/Recovery/System = tick sẵn, bỏ được;
  staging = khoá không-tick ("được bảo vệ"); data = khoá
  không-tick ("giữ nguyên"). Ép hợp lệ qua handler
  OnListViewItemChanged (`enforce_rebuild_checks`); trạng thái
  tick được chụp lại khi vẽ lại (`snapshot_rebuild_checks` +
  `Model.rebuild_checks/parts_disk`). `disk_block_reason` nhận
  thêm PartMode: rebuild cho phép đĩa chứa Data, cấm đĩa
  from_fallback, không áp ngưỡng 25GB của wipe. Xác nhận mức
  wipe: tóm tắt liệt kê từng phân vùng sẽ xoá + các phân vùng
  giữ nguyên + bắt buộc gõ serial đĩa; wizard kiểm lại độc lập
  (phân vùng bảo vệ/data không bao giờ vào danh sách xoá; vùng
  đã chọn ≥ (876|700)MB + 10GB). Log cài đặt thêm dòng [Cơ chế]
  riêng cho rebuild (cạnh dòng wipe/preserve ở bước 92%).
- **Engine (winpe_install):** nhánh rebuild mới — thiếu serial
  hoặc rebuildPartitions rỗng → **exit 13**; không tìm thấy đĩa
  theo serial → 13; đĩa Data trùng đĩa đích thì BẮT BUỘC đọc
  được extent của nó (không đọc được → 13), khác đĩa thì thôi;
  `execute_rebuild` Err → 13. Exit 13 = "rebuild bị chặn ở khâu
  đối chiếu/kiểm tra — đĩa chưa bị đụng vào ở các lỗi đối
  chiếu" (phân biệt với 10/11/12 của wipe). Sau khi chia: format
  riêng được bỏ qua như wipe, WinRE chạy theo recovery letter
  mới, bcdboot /f tường minh trỏ vào EFI MỚI (hai biến
  wipe_boot/recovery_letter đổi tên thành layout_* dùng chung
  cho wipe + rebuild). preserve/wipeDisk không đổi hành vi.
- **Tài liệu:** tab "Tài liệu" §6 (câu bảo vệ staging theo từng
  chế độ) + §7 đổi thành "BA CHẾ ĐỘ PHÂN VÙNG" với đoạn REBUILD
  đầy đủ; tab "Hướng dẫn" BƯỚC 5 thêm mục rebuild; bản sao
  `docs/co_che_v0.7.13.md` (đã đối chiếu khớp từng chữ với
  TAI_LIEU_TEXT); HUONG-DAN.txt có mục v0.7.13 + 4 ca test ưu
  tiên (đầu bảng: máy 1 đĩa EFI+MSR+C+D data → rebuild → D
  nguyên vẹn, Windows mới boot được).
- Gói: `~/workspace/UtilityRebuild-v0.7.13.zip` (9.706.517
  byte, 16 file, testzip sạch; drop_v0.7.13 = drop_v0.7.12 +
  wizard `CaiDatWinTuDong.exe` build lại 3.010.817 byte, md5
  `f5797b64…` + engine `modules/install/WinPEInstall.exe`
  build lại 1.650.242 byte, md5 `42edf8b0…` — đã đối chứng md5
  của hai file trong zip khớp bản trong drop). Build release
  sạch (0 lỗi, 0 cảnh báo, ép biên dịch lại các crate đã đụng).
  **Chưa test trên máy thật** — ca test quyết định: máy test
  demo 1 đĩa theo mục HUONG-DAN ở trên.

## v0.7.15 — Đóng gói lại WinPE thành WIM một ảnh bootable (2026-11-18)

- **Chẩn đoán từ log thực địa** `install-20261117-1746.log`
  (chạy v0.7.14 trên DESKTOP-704R89L, ISO mod
  Windows11-Pro-HDD4G, chế độ wipeDisk): wizard làm đúng mọi
  bước — 17:48:47 probe `/Get-WimInfo` thấy boot.wim KHÔNG có
  "Boot Index", index 1 = "Microsoft Windows PE (amd64)" (chi
  tiết: "WIM Bootable: No"), index 2 = "Microsoft Windows
  Setup", chọn index 1 theo tên; 17:48:59 mount + inject
  qsu_start.cmd/startnet.cmd/winpeshl.ini/WinPEInstall.exe +
  unmount /Commit thành công; 17:49:19 đăng ký BCD ramdisk
  một lần đúng công thức. Nhưng khi reboot, winload nạp ảnh
  **Windows Setup** thay vì ảnh PE đã inject — máy lên thẳng
  Windows Setup đòi media driver. Gốc lỗi: winpe.wim staging
  vẫn mang CẢ HAI ảnh và header không chỉ định ảnh PE đã
  inject là ảnh boot.
- **Bản sửa (chỉ crate cai_dat_win):** hàm mới
  `repack_winpe_single_image()` chạy ở mốc 69% của
  `exec_clean`, NGAY SAU mount/inject thành công (cả hai
  đường: mount thẳng — index = boot_index; export dự phòng —
  index = export_index, theo dõi bằng biến `injected_index`)
  và TRƯỚC đăng ký BCD:
  `dism /English /Export-Image /SourceImageFile:<staging>\winpe.wim /SourceIndex:<index đã inject> /DestinationImageFile:<staging>\winpe_single.wim /Bootable /Compress:Max`
  (xoá file đích sót trước vì DISM append vào file có sẵn),
  log nguyên văn lệnh + output như mọi lệnh DISM khác; export
  trả mã khác 0 hoặc file đích thiếu/rỗng → dừng bằng thông
  báo đọc được TRƯỚC BCD (winpe.wim gốc còn nguyên). Thành
  công: xoá bản hai-ảnh, đổi tên winpe_single.wim →
  winpe.wim, gỡ read-only, log kích thước mới. Áp dụng VÔ
  ĐIỀU KIỆN cho mọi ca cài mới (ISO mod hay gốc, mọi index).
- **Không phải cổng kiểm chứng quay lại:** hàm không hề đọc
  /Get-WimInfo hay phán "WIM Bootable: Yes/No" — cổng phán
  quyết của v0.7.7 vẫn gỡ hẳn như v0.7.11. Đây là bước đóng
  gói cơ học theo đúng nguyên tắc của tool gốc (nó trích ảnh
  PE ra WIM riêng một ảnh). Vì thế dòng log mốc 71% cũng đổi
  chữ: không còn "dùng WinPE nguyên trạng của ISO" mà ghi rõ
  WinPE đã inject được đóng gói lại thành WIM một ảnh
  bootable ở bước trên. Cộng 1 dòng [Cơ chế] mới ở mốc 69%
  giải thích cơ chế này.
- **Vì sao lần xuất lại của v0.7.7 không cứu được:** bản đó
  export theo quy ước vị trí "index 2 là WinPE" — tức xuất
  nhầm ẢNH SETUP (sau này v0.7.8 mới phát hiện index 1 mới là
  PE và sửa chọn index theo tên), và /Bootable theo tài liệu
  DISM chỉ có tác dụng trên ảnh WinPE thật; cộng thêm cổng
  kiểm chứng đọc chữ DISM phán sai. Lần này export đúng index
  PE ĐÃ INJECT (theo probe) và không phán quyết gì thêm.
- **Tài liệu:** tab "Tài liệu" mục 2 (thêm đoạn đóng gói lại)
  + mục 9 (bỏ câu "nguyên trạng", ghi rõ đóng gói cơ học từ
  v0.7.15); `docs/co_che_v0.7.15.md` = bản sao của
  co_che_v0.7.13.md + các thay đổi trên (đã đối chiếu thân
  tài liệu khớp từng chữ với TAI_LIEU_TEXT; tiện thể đồng bộ
  mục 4 của file này với thay đổi inject QSU-DriverBackup
  của v0.7.14 mà bản v0.7.13 còn thiếu); README_FULL §4.5
  (thêm mốc 69%, sửa dòng 71%), §4.7 (thêm đoạn "Đóng gói
  lại một ảnh") và bảng lịch sử phiên bản; HUONG-DAN.txt có
  mục v0.7.15 + 2 ca test ưu tiên (đầu bảng: lặp lại đúng
  kịch bản log 17:46 — DESKTOP-704R89L, ISO mod, wipe →
  reboot phải vào engine của tool, KHÔNG được lên Windows
  Setup; ca 2: ISO Client gốc).
- Gói: `~/workspace/UtilityRebuild-v0.7.15.zip` (9.980.182
  byte, 16 file, testzip sạch; drop_v0.7.15 = drop_v0.7.14 +
  wizard `CaiDatWinTuDong.exe` build lại 3.028.061 byte, md5
  `4d7a21c7…` + HUONG-DAN.txt cập nhật — 12 file còn lại,
  gồm engine WinPEInstall.exe, byte-identical với v0.7.14,
  đã đối chứng md5 từng file trong zip khớp bản trong drop).
  Build release sạch (0 lỗi, 0 cảnh báo). **Chưa test trên
  máy thật** — ca test quyết định là ca 1 trong HUONG-DAN.

## v0.7.16 — Engine tự gán ký tự ổ cho phân vùng boot sau khi chia (2026-11-18)

- **Chẩn đoán từ log thực địa** `winpe-20261117-1811.log`
  (chạy v0.7.15 trên DESKTOP-704R89L, ISO mod, chế độ
  wipeDisk, đích = SSD Gigabyte serial SN192808960256): bản
  repack WIM một ảnh của v0.7.15 ĐÃ CÓ TÁC DỤNG — WinPE boot
  đúng engine, engine tìm thấy staging theo marker + serial,
  đối chiếu lại serial đĩa đích, chạy script wipe (select
  disk 1, clean, convert gpt, EFI 260MB assign letter=S,
  MSR 16MB, Windows 61559MB assign W, Recovery 600MB
  assign R, set id + gpt attributes) — DiskPart báo thành
  công MỌI bước kể cả "successfully assigned the drive
  letter", exit 0. Nhưng liệt kê sau wipe (dòng 65–69 của
  log) thấy đủ 4 phân vùng đúng loại/nhãn/dung lượng, W: và
  R: có ký tự, còn phân vùng EFI "SYSTEM" thì **không có ký
  tự ổ**. Bước xác minh sau wipe đòi phân vùng boot phải có
  ký tự nên huỷ toàn bộ ca cài (dòng 70) — NGAY SAU bước phá
  huỷ và TRƯỚC khi bung ảnh. Hiện trạng máy khớp log: SSD có
  layout mới, phân vùng Windows trống rỗng, không gì boot
  được.
- **Bản sửa (crate qsu_common — `disk.rs`):** helper mới
  `ensure_boot_letter()` dùng chung cho cả `execute_wipe()`
  và `execute_rebuild()` (rebuild có bản sao cùng lỗi ở khối
  xác minh sau chia — sửa luôn cả hai, cùng một helper nên
  hành vi thống nhất):
  1. Phân vùng boot được khớp từ liệt kê IOCTL theo số đĩa +
     loại phân vùng (GPT: EFI System; MBR: System Reserved/
     cờ boot) — chính dữ kiện liệt kê đã nhận diện đúng trong
     log 1811.
  2. Có ký tự sẵn và probe đạt → dùng luôn. Thiếu ký tự (hoặc
     liệt kê báo có mà probe không truy cập được) → TỰ GÁN:
     ký tự ưu tiên 'S' như script chia đĩa đã định (loại trừ
     ký tự đã chốt cho Windows/Recovery và mọi ký tự đang
     bận theo GetLogicalDrives + probe); cơ chế 1 = script
     diskpart phụ (`select disk N` / `select partition
     <PartitionNumber>` / `assign letter=X`, ghi log nguyên
     văn như các script khác); cơ chế 2 dự phòng =
     `SetVolumeMountPointW` với tên volume tìm bằng quét
     FindFirstVolumeW + extent khớp (đĩa, offset).
  3. Tiêu chí thành công DUY NHẤT là probe thật:
     `GetFileAttributesW("X:\")` truy cập được — ký tự hiện
     hay không trong liệt kê volume không tính. Mỗi lần gán
     đều probe lại; thất bại thì thử lại 1 lần nữa.
  4. Chỉ Err khi: phân vùng boot vắng mặt hẳn trong layout
     sau chia, hết ký tự trống, hoặc cả 2 lần gán + probe
     đều thất bại. Mọi bước đều ghi log: phân vùng khớp (đĩa,
     số thứ tự, loại, dung lượng), ký tự trước/sau, cơ chế
     nào chạy, kết quả probe từng lần.
  Mọi thứ còn lại giữ nguyên hành vi: đối chiếu serial, nội
  dung script wipe/rebuild, ký tự định hướng S/W/R, các bước
  sau (bung ảnh, inject driver, bcdboot `/s <boot>`, chép
  WinRE) dùng ký tự boot đã chốt như trước. Module
  CaiDatWinWinPE (cài tương tác trong WinPE) cũng gọi
  `execute_wipe()` nên hưởng cùng bản sửa.
- **Bài học thiết kế (ghi để các bản sau noi theo):** một
  bước kiểm tra nằm SAU thao tác phá huỷ (xoá đĩa) thì phải
  TỰ CHỮA được lỗi nó phát hiện — hoặc ít nhất không được
  biến một lỗi sửa được (thiếu ký tự ổ) thành huỷ toàn bộ
  ca cài khi đĩa đã trắng. Kiểm tra "cứng" chỉ dành cho các
  điều kiện nằm TRƯỚC điểm phá huỷ (serial, đối chiếu phân
  vùng, đủ chỗ...) — những kiểm tra đó giữ nguyên.
- **Tài liệu:** tab "Tài liệu" mục 7 thêm gạch đầu dòng "Tự
  gán ký tự ổ cho phân vùng boot sau khi chia";
  `docs/co_che_v0.7.16.md` = bản sao của co_che_v0.7.15.md
  + thay đổi trên (đã đối chiếu thân tài liệu khớp từng chữ
  với TAI_LIEU_TEXT); README_FULL §4.11 thêm đoạn mô tả
  `ensure_boot_letter()` + dòng lịch sử v0.7.16;
  HUONG-DAN.txt có mục v0.7.16 + ca test ưu tiên (lặp lại
  đúng kịch bản wipe trên DESKTOP-704R89L → engine phải qua
  được bước phân vùng boot, bung ảnh, đăng ký boot và
  reboot vào OOBE của Windows mới).
- Gói: `~/workspace/UtilityRebuild-v0.7.16.zip` (10.037.752
  byte, 16 file, testzip sạch; drop_v0.7.16 = drop_v0.7.15
  + engine `WinPEInstall.exe` build lại (1.688.742 byte,
  md5 `1fd87006…`), wizard `CaiDatWinTuDong.exe` (3.048.053
  byte, md5 `94f62196…` — chỉ đổi chữ tab Tài liệu) và
  `CaiDatWinWinPE.exe` (2.795.696 byte, md5 `4679cded…` —
  cùng gọi execute_wipe) + HUONG-DAN.txt cập nhật — 10
  file còn lại byte-identical với v0.7.15, đã đối chứng md5
  từng file trong zip khớp bản trong drop). Build release
  sạch (0 lỗi, 0 cảnh báo). **Chưa test trên máy thật** —
  ca test quyết định là ca ưu tiên trong HUONG-DAN.

## v0.7.17 — Mount ISO ba lớp + UX xác nhận serial (2026-11-18)

- **Triệu chứng thực địa 1 (mount ISO):** trên DESKTOP-704R89L
  đang chạy Windows lite, chọn ISO gốc
  `E:\ISO\Win11_25H2_English_x64_v2.iso` rồi bấm "Đọc ISO" →
  hộp thoại "Mount-DiskImage không trả ký tự ổ đĩa (output: )"
  — output rỗng cả stdout lẫn stderr, đọc ISO bị huỷ. Đường
  mount cũ chỉ dựa vào MỘT lệnh PowerShell
  `Mount-DiskImage ... | Get-Volume` và chỉ nhìn stdout: lỗi
  của cmdlet (không thành terminating) bị nuốt — mã thoát vẫn
  0, không chữ nào lọt ra, người dùng không có cách biết lý do.
- **Bản sửa 1 (crate cai_dat_win — đường mount ISO viết lại
  thành BA LỚP, `mount_iso()`/`dismount_iso()`):**
  1. **Dùng lại mount có sẵn:** `Get-DiskImage` báo Attached
     thì lấy ký tự qua `Get-Volume` và dùng luôn (ISO mount
     bởi lần đọc trước / Explorer / tool khác khỏi mount lại).
     Sổ đăng ký mount trong tiến trình (OnceLock<Mutex<...>>)
     cũng giữ mount của chính wizard: đọc lại cùng ISO thì
     trả ngay ký tự đã ghi (kèm kiểm tra gốc ổ còn sống).
  2. **PowerShell với lỗi đầy đủ:** script đặt
     `$ErrorActionPreference = 'Stop'` và `throw` tường minh
     khi không có ký tự — lỗi cmdlet thành terminating, mã
     thoát ≠ 0, stderr mang nguyên văn lỗi. Mọi lệnh PowerShell
     trong đường này chạy qua `run_powershell()` thu cả hai
     luồng; thất bại được gộp bằng `ps_failure_text()` (mã
     thoát thập phân + hex + stderr/stdout, cắt theo biên ký
     tự) — KHÔNG còn "(output: )" rỗng. Lệnh mount thành công
     vẫn trích ký tự theo heuristic cũ (ký tự chữ cái đầu tiên).
  3. **VirtDisk API gốc (dự phòng cuối):** module FFI khai báo
     tay trong `main.rs` (winapi 0.3 không có virtdisk;
     `#[link(name = "virtdisk")]`, đã kiểm tra import table
     của exe có OpenVirtualDisk/AttachVirtualDisk từ
     VirtDisk.dll): `OpenVirtualDisk` với VIRTUAL_STORAGE_TYPE
     device ISO + vendor GUID Microsoft, access
     ATTACH_RO|DETACH; `AttachVirtualDisk` cờ READ_ONLY |
     PERMANENT_LIFETIME. Ký tự ổ dò bằng HIỆU TẬP VOLUME: chụp
     `GetLogicalDrives` trước attach, thăm dò tối đa ~10 giây
     tìm ký tự MỚI thuộc loại DRIVE_CDROM — ưu tiên ký tự có
     `sources\install.*`. Lỗi Open/Attach trả mã lỗi Windows
     (thập phân + hex) trong thông báo.
  - **Gỡ mount đối xứng:** sổ đăng ký ghi cơ chế + ký tự +
    HANDLE (dạng usize) theo từng ISO. `dismount_iso()` tra
    sổ: VirtDisk → `DetachVirtualDisk` + `CloseHandle` (kèm
    `Dismount-DiskImage` dọn dẹp vô hại); PowerShell/không có
    trong sổ → `Dismount-DiskImage` như cũ. Mọi điểm gọi
    dismount giữ nguyên vị trí (đổi ISO, đọc lỗi, cuối ca cài).
  - Nếu cả ba lớp đều hỏng, hộp thoại liệt kê lỗi của TỪNG cơ
    chế (PowerShell: ... / VirtDisk: ...) — ISO hỏng/không đọc
    được từ nay luôn kết thúc bằng lỗi thật của hệ điều hành.
  - Phần sau mount giữ nguyên byte-for-byte về hành vi: liệt
    kê edition từ ký tự ổ, chép sources, dò WIM, inject,
    repack một ảnh (v0.7.15), BCD.
- **Triệu chứng thực địa 2 (xác nhận serial — yêu cầu bổ sung
  của người dùng khi test rebuild):** vùng xác nhận serial
  "không dùng được": dòng định danh đĩa trong ô chọn bị cắt
  mất phần serial (ô chọn rộng 366px trong khi `summary()` gồm
  số đĩa — model — dung lượng — serial — kiểu đĩa — số phân
  vùng), kỹ thuật viên không thấy serial đĩa đích để gõ, gõ
  xong cũng không biết khớp chưa cho tới khi bấm TIẾN HÀNH.
- **Bản sửa 2 (xác nhận serial — cả wipeDisk lẫn rebuild):**
  1. **Dòng định danh đầy đủ** (`lbl_disk_id`, mới): ngay trên
     ô nhập serial, rộng hết trang: "Đĩa đích: Đĩa 1 —
     GIGABYTE GP-GSTFS31120GNTD — 60.4 GB — serial
     SN192808960256". `update_serial_ui()` đổ lại mỗi lần đĩa
     chọn thay đổi (gọi ở đầu `update_disk_parts()` — bao phủ
     mọi đường đổi đĩa/quét lại/đổi chế độ).
  2. **Phản hồi trực tiếp** (`lbl_serial_fb`, mới): nhãn ngay
     cạnh ô nhập; sự kiện `OnTextInput` (EN_CHANGE) gọi
     `update_serial_feedback()` theo từng ký tự: "✓ Đã khớp
     serial đĩa đích" / "✗ Chưa khớp serial đĩa đích" (ô trống
     thì không hiện). So khớp dùng ĐÚNG
     `disk::normalize_disk_serial` như chốt kiểm tra lúc bấm
     TIẾN HÀNH — phản hồi và chốt chặn không lệch nhau; chốt
     chặn cũ (hộp thoại khi bấm nút + `update_start_enabled`)
     giữ nguyên không đổi.
  3. **Ô nhập hiện chữ thật:** `inp_disk_serial` vốn không hề
     đặt ES_PASSWORD (chỉ hai ô mật khẩu có) — ghi rõ thành
     chú thích trong code để không ai "sửa" nhầm về sau.
  4. **Ô chọn đĩa:** nội dung dòng chọn giữ nguyên `summary()`
     (đã có đủ số đĩa + model + dung lượng + serial); thêm
     `CB_SETDROPPEDWIDTH = 780` để danh sách xổ xuống không
     cắt chữ. Bố cục tab 2 dịch xuống 26px từ dòng định danh
     trở đi (trang còn dư chiều cao), đăng ký đủ vào bảng bố
     cục thích ứng (lbl_disk_id: Fixed/Grow; lbl_serial_fb:
     ShiftRight/Fixed) và vào `update_part_ui` (ẩn/hiện cùng
     khối đĩa).
- **Tài liệu:** tab "Tài liệu" mục 1 thêm gạch đầu dòng mô
  tả mount ISO ba lớp; `docs/co_che_v0.7.17.md` = bản sao của
  co_che_v0.7.16.md + thay đổi trên (đã đối chiếu thân tài
  liệu khớp từng chữ với TAI_LIEU_TEXT bằng script);
  README_FULL §"Gắn ISO" viết lại theo cơ chế ba lớp + dòng
  lịch sử v0.7.17; HUONG-DAN.txt có mục v0.7.17 + ca test ưu
  tiên (đọc lại đúng ISO `Win11_25H2_English_x64_v2.iso` trên
  DESKTOP-704R89L → phải liệt kê được edition; hồi quy: ISO
  mod đọc vẫn tốt; kiểm tra vùng xác nhận serial ở cả hai
  chế độ wipe/rebuild).
- Gói: `~/workspace/UtilityRebuild-v0.7.17.zip` (10.045.568
  byte, 16 file, testzip sạch; drop_v0.7.17 = drop_v0.7.16 + wizard
  `CaiDatWinTuDong.exe` build lại 3.065.406 byte, md5
  `868d5d04…` + HUONG-DAN.txt cập nhật — 12 file còn lại,
  gồm engine WinPEInstall.exe, byte-identical với v0.7.16,
  đã đối chứng md5 từng file trong zip khớp bản trong drop).
  Build release sạch (0 lỗi, 0 cảnh báo). **Chưa test trên
  máy thật** — ca test quyết định là ca ưu tiên trong
  HUONG-DAN.

## v0.7.18 — Hiển thị tiến trình trong WinPE: console là bề mặt chính + màn hình toàn màn hình tông xanh (2026-11-18)

- **Bằng chứng thực địa (winpe-20261117-1852.log):** ca chạy
  bị tưởng là "treo chết" thực ra engine chạy KHOẺ suốt buổi:
  bản sửa `ensure_boot_letter` của v0.7.16 thành công (phân
  vùng EFI thiếu ký tự → engine tự gán — S: bận nên lấy T: —
  probe truy cập thật đạt), rồi DISM bung ảnh stream tới
  **82%** thì người vận hành tắt nguồn vì tưởng máy treo.
  Khuyết điểm DUY NHẤT là tính hiển thị: engine không có bề
  mặt tiến trình nào cả — cửa sổ tiến trình không hề xuất
  hiện trong WinPE của ISO mod (thu nhỏ console launcher thì
  desktop trống trơn), còn console của qsu_start — vốn HIỆN
  rõ suốt buổi — lại trống vì engine chỉ ghi tiến trình vào
  file log, không in một chữ nào ra console. Người dùng xác
  nhận chẩn đoán: phải chờ thì được, nhưng màn hình đen khiến
  anh tưởng không có gì đang chạy; và yêu cầu màn hình tiến
  trình trong PE phải giống màn hình mẫu của tool gốc (toàn
  màn hình, có màu, không thể không nhìn thấy).
- **Bản sửa 1 (console = bề mặt tiến trình CHÍNH — module
  mới `progress.rs` trong crate winpe_install):**
  1. `progress::ensure_console()` chạy đầu tiên trong
     `main()`: engine là tiến trình console do qsu_start.cmd
     chạy trực tiếp nên stdout vốn đã bám console của
     launcher (đã kiểm chứng cơ chế: script chạy exe trực
     tiếp, không `start`, không ẩn) — chỉ khi handle stdout
     không hợp lệ mới `AttachConsole(ATTACH_PARENT_PROCESS)`,
     bất đắc dĩ mới `AllocConsole` (mở cửa sổ thứ hai nên là
     lựa chọn cuối). **qsu_start.cmd giữ nguyên từng byte** —
     không cần thay đổi launcher.
  2. Logger của engine nay mang sink: MỌI dòng log đồng thời
     in thẳng ra console (`mirror_line`, có chốt dòng `\r`
     đang mở), và dòng `LỖI...` gần nhất được giữ lại cho
     trạng thái kết thúc. Mỗi giai đoạn in thêm một dòng
     `>> <giai đoạn>` khi bắt đầu.
  3. **Phần trăm bung ảnh trực tiếp:** DISM xả tiến độ bằng
     ký tự `\r` không kèm `\n`, nên hàm mới
     `cmd::run_streaming_progress()` (qsu_common) đọc pipe
     theo từng khúc byte và cắt segment ở CẢ `\r` lẫn `\n` —
     bộ đọc theo dòng cũ (`run_streaming` + `BufRead::lines`)
     giữ toàn bộ % trong buffer tới khi DISM kết thúc.
     Callback của engine trích % (`parse_dism_percent`), cập
     nhật console tại chỗ bằng dòng `\r` "Đang bung ảnh:
     <edition> — NN%" mỗi khi % đổi, đồng thời cập nhật màn
     hình tiến trình; file log chỉ ghi mốc 10% để khỏi ngập.
     `run_streaming` cũ giữ nguyên cho các caller khác
     (mount/unmount/export của wizard, apply của module
     CaiDatWinWinPE).
- **Bản sửa 2 (màn hình tiến trình toàn màn hình = bề mặt
  PHỤ):** cửa sổ WS_POPUP phủ kín màn hình, tự vẽ toàn bộ
  bằng GDI (không phụ thuộc comctl32), mở TRƯỚC mọi công
  việc — trước cả quét stage — trên luồng riêng chỉ đọc
  trạng thái dùng chung; lỗi GUI bị nuốt trong luồng đó,
  không chạm được vào luồng cài đặt hay dòng console. Thiết
  kế theo màn hình mẫu do người dùng cung cấp (màn hình tiến
  trình trong WinPE của tool gốc) nhưng thương hiệu riêng
  của bản rebuild — KHÔNG dùng logo BH, KHÔNG tên tác giả
  tool gốc: nền gradient xanh dương, tiêu đề lớn "CÀI ĐẶT
  WINDOWS TỰ ĐỘNG", dòng cảnh báo "Hệ thống đang được cài
  đặt tự động — Vui lòng KHÔNG tắt máy", credit nhỏ "Utility
  Rebuild"; thẻ giữa chứa bước hiện tại, số % RẤT LỚN, thanh
  tiến trình tự vẽ, và đồng hồ "Thời gian: mm:ss" chạy từng
  giây (vẽ lại theo timer 200ms, chốt theo giây đã trôi) —
  tín hiệu còn sống ngay cả khi DISM lâu không nhả % mới.
  Quy ước %: ngoài bước bung ảnh là tiến độ tổng thể theo
  giai đoạn (mốc 0/2/5/8/15 khởi đầu → 78 driver → 84
  unattend → 88 WinRE → 93 bcdboot → 100 hoàn tất); trong
  bước bung ảnh số % và thanh là % TRỰC TIẾP của DISM. Giao
  diện màu toàn màn hình này CHỈ dành cho engine trong
  WinPE theo yêu cầu riêng của người dùng — wizard phía
  Windows giữ nguyên GUI sáng tiêu chuẩn.
- **Bản sửa 3 (lỗi thì Ở LẠI trên màn hình):** toàn bộ
  `std::process::exit(N)` trong luồng cài được đổi thành
  `return N` về `main()` (luồng chạy trong `run()`; thứ tự
  và logic từng bước không đổi một dòng). Mã khác 0 →
  `main` chốt trạng thái ĐÃ DỪNG (bước đang dừng + lỗi gần
  nhất + đường dẫn log) trên cả màn hình lẫn console rồi
  NEO tiến trình bằng `thread::park()` vô hạn: qsu_start
  không chạy tiếp tới `wpeutil reboot`, máy đứng nguyên
  trong WinPE cho kỹ thuật viên đọc/chụp. Đường thành công
  giữ nguyên: engine tự `wpeutil reboot` vào Windows mới.
- **Tài liệu:** tab "Tài liệu" của wizard thêm mục 11 "Hiển
  thị tiến trình trong WinPE"; `docs/co_che_v0.7.18.md` =
  bản sao của co_che_v0.7.17.md + mục 11 (đã đối chiếu thân
  tài liệu khớp từng chữ với TAI_LIEU_TEXT bằng script);
  README_FULL §3.3 bổ sung đoạn hiển thị tiến trình + dòng
  lịch sử v0.7.18; HUONG-DAN.txt có mục v0.7.18 + ca test
  ưu tiên (lặp lại ca wipe trên DESKTOP-704R89L: từ lúc PE
  lên phải có màn hình tiến trình suốt ca, % bung ảnh phải
  leo trực tiếp, đồng hồ phải chạy từng giây; nếu dừng thì
  chụp màn hình — nó ghi đúng bước đang dừng).
- Gói: `~/workspace/UtilityRebuild-v0.7.18.zip` (10.065.338
  byte, 16 entry, testzip sạch; drop_v0.7.18 = drop_v0.7.17
  + engine `WinPEInstall.exe` build lại (1.742.119 byte,
  md5 `50cfa224…`) + wizard `CaiDatWinTuDong.exe` build lại
  (3.068.081 byte, md5 `4b575860…` — chỉ đổi nội dung tab
  Tài liệu) + HUONG-DAN.txt cập nhật; 11 file còn lại
  byte-identical với v0.7.17, đã đối chứng md5 từng file
  trong zip khớp bản trong drop).
  Build release sạch (0 lỗi, 0 cảnh báo). **Chưa test trên
  máy thật** — ca test quyết định là ca ưu tiên trong
  HUONG-DAN.

## v0.7.19 — Chốt boot cùng đĩa cho đường preserve + module WinPE tự mount ISO / trình duyệt file tích hợp / chống kẹt nút + dọn cờ đổi mật khẩu trong autounattend (2026-11-18)

- **Bằng chứng thực địa (buổi test 2026-11-18, DESKTOP-704R89L,
  WinPE USB BHT/Anhdv):** v0.7.18 chạy ca wipe trọn vẹn (màn hình
  tiến trình hoạt động, bung ảnh xong, boot vào Windows mới) —
  nhưng Windows MỚI (bản mod) xanh màn hình CRITICAL_PROCESS_DIED;
  ca đối chứng bằng ISO gốc qua module `CaiDatWinWinPE` (cài theo
  phân vùng lên C:) phơi ra 4 lỗi của chính module/đường preserve:
  (1) DISM bung ảnh 100% nhưng bước **bcdboot thất bại** với thông
  báo chung chung — kỹ thuật viên phải tự gán ký tự S: cho phân
  vùng EFI của SSD rồi chạy `bcdboot C:\Windows /s S: /f UEFI`
  bằng tay mới boot được ("Boot files successfully created" →
  Windows vào "Getting ready"); (2) chọn file ISO bị ngõ cụt
  "WinPE này không có PowerShell/cmdlet Storage nên không mount
  được ISO"; (3) nút "Chọn file..." không mở được cửa sổ nào (hộp
  thoại file của Windows chết lặng trong WinPE này) và sau một
  lần nạp nguồn lỗi, nút "Nạp nguồn" **kẹt khoá cứng** ("Không
  cho bấm nạp") phải đóng mở lại module; (4) ca ISO gốc cài xong
  thì lần boot đầu dừng ở **màn hình bắt đổi mật khẩu** thay vì
  AutoLogon vào desktop.
- **Bản sửa 1 (chốt boot):** thêm `disk::finalize_boot()` vào
  `qsu_common::disk` và nối vào CẢ HAI đường preserve
  (CaiDatWinWinPE theo phân vùng + engine WinPEInstall
  preserve); hai bản sao `find_efi_letter()` bị xoá. Gốc lỗi:
  hàm cũ chỉ quét các ổ ĐÃ CÓ ký tự tìm thư mục `\EFI` ở gốc rồi
  dự phòng `mountvol /s` — EFI của SSD hôm đó không có ký tự
  (vô hình), mountvol /s không phân biệt đĩa (máy có 2 EFI, mỗi
  đĩa một cái — cũng là rủi ro R1 của rà soát UEFI), đường tự
  gán ký tự `ensure_boot_letter` của v0.7.16 chỉ nối vào
  wipe/rebuild, và lỗi hiện ra là chuỗi cố định không kèm
  output của bcdboot. Helper mới: `volume_disk_number` → liệt
  kê IOCTL của crate → phân vùng boot TRÊN CÙNG ĐĨA (GPT:
  `PartKind::Efi`; MBR: `PartKind::System`, không có thì chính
  phân vùng Windows) → `ensure_boot_letter` (ưu tiên S, loại
  trừ ký tự ổ Windows) → `bcdboot /f UEFI|BIOS` thu trọn
  output → **kiểm chứng file thật** (`EFI\Microsoft\Boot\
  bootmgfw.efi` + `BCD`, hoặc `bootmgr` + `Boot\BCD`) →
  thử lại 1 lần → Err mang theo output của bcdboot vào hộp
  thoại. Wipe/rebuild giữ nguyên đường riêng (đã đúng ở
  thực địa v0.7.18). Dòng `[Cơ chế]` mô tả cơ chế mới ghi ở
  đầu helper.
- **Bản sửa 2 (mount ISO):** module mới `qsu_common::iso` —
  port VirtDisk FFI của lớp 3 wizard (v0.7.17) thành đường
  mount DÙNG CHUNG: sổ đăng ký mount trong tiến trình,
  OpenVirtualDisk + AttachVirtualDisk READ_ONLY|
  PERMANENT_LIFETIME, dò ký tự bằng hiệu tập volume (ưu
  tiên ổ CDROM có `sources\install.*`), gỡ đối xứng bằng
  DetachVirtualDisk khi đổi nguồn/đóng module. Module
  WinPE bỏ hẳn `powershell_available()`/`Mount-DiskImage`;
  lỗi attach trả thông điệp dự phòng rõ ràng (mount sẵn
  bằng công cụ của WinPE rồi chọn/gõ thẳng
  `F:\sources\install.wim` — đường đã cứu ca thực địa).
  Wizard giữ nguyên bộ ba lớp của nó.
- **Bản sửa 3 (chọn file + kẹt nút):** trình duyệt file
  TÍCH HỢP trong CaiDatWinWinPE — cửa sổ Win32 thứ hai của
  module (full_bind_event_handler riêng): danh sách mọi ổ
  đĩa (GetLogicalDriveStringsW + nhãn + loại), duyệt thư
  mục bằng read_dir, lọc *.iso/*.wim/*.esd/*.swm, hiện tên
  file ĐẦY ĐỦ, nhấp đúp/nút Chọn trả đường dẫn nguyên văn
  vào ô nguồn rồi nạp luôn; chế độ thứ hai chọn thư mục
  cho nút "Duyệt..." driver. Cả hai call site
  `nwg::FileDialog` bị gỡ. Ô gõ đường dẫn giữ nguyên.
  Chống kẹt nút: `spawn_load_source`/`spawn_enumerate`
  bọc `catch_unwind` — panic cũng thành kết quả Err,
  `busy` luôn được nhả + notice luôn được gửi; `refresh()`
  trì hoãn mọi hộp thoại modal xuống SAU `set_busy_ui()`
  (và đồng bộ lại sau khi hộp thoại đóng) — nút chỉ khoá
  khi thao tác thật sự đang chạy.
- **Bản sửa 4 (cờ đổi mật khẩu):** `build_unattend()` ở CẢ
  wizard và module WinPE (hai bản sao độc lập — qsu_common
  không có bản chung) nay sinh `<FirstLogonCommands>` với
  hai SynchronousCommand: `net user <Admin> /logonpasswordchg:no`
  (Order 1) và PowerShell `Set-LocalUser -PasswordNeverExpires
  $true` (Order 2) — dọn cờ pwdLastSet=0 mà Setup gắn cho
  tài khoản tạo từ unattend. Áp dụng cả khi mật khẩu trống
  lẫn có đặt. Mỗi nơi sinh đều ghi dòng `[Cơ chế]` (wizard
  ở bước staging 78%, module ở Bước 4 của spawn_install).
  Đây là lệnh dọn cờ cho chính tài khoản vừa tạo — KHÔNG
  phải lệnh cài ứng dụng hậu cài.
- **Tài liệu:** tab "Tài liệu" của wizard thêm mục 12;
  `docs/co_che_v0.7.19.md` = header của bản v0.7.18 + đoạn
  delta v0.7.19 + thân TAI_LIEU_TEXT mới (đã đối chiếu
  khớp từng chữ bằng script); README_FULL §3.4 (công nghệ,
  cơ chế, hàm chính, checklist, trạng thái thực địa), §4.11
  bước 10, §5.5 (R1 ĐÃ ĐÓNG) + dòng lịch sử v0.7.19;
  HUONG-DAN.txt có mục v0.7.19 + 4 ca test ưu tiên (lặp
  lại đúng buổi test: chọn ISO bằng trình duyệt tích hợp
  → tự mount → cài theo phân vùng → bcdboot tự qua → vào
  thẳng desktop không hỏi đổi mật khẩu).
- Gói: `~/workspace/UtilityRebuild-v0.7.19.zip`;
  drop_v0.7.19 = drop_v0.7.18 + 3 exe build lại
  (`CaiDatWinWinPE.exe`, `WinPEInstall.exe`,
  `CaiDatWinTuDong.exe`) + HUONG-DAN.txt cập nhật; 8 file
  còn lại byte-identical với v0.7.18 (nguồn của chúng
  không đổi; build toàn workspace cho md5 khác chỉ vì
  thư viện dùng chung thay đổi — gói giữ binary v0.7.18
  cho các module không đổi theo đúng quy ước các bản
  trước). Build release sạch (0 lỗi, 0 cảnh báo).
  **Chưa test trên máy thật** — ca test quyết định là 4
  ca ưu tiên trong HUONG-DAN.

## v0.7.20 — Chuẩn hoá giao diện toàn bộ: một design system trong qsu_common::ui, icon đủ 32/32 (2026-11-18)

Bản **chỉ đổi lớp giao diện** theo yêu cầu "chuẩn — từ launcher
cho đến module, icon — phù hợp, tối ưu, đẹp": hành vi, luồng
công việc, cổng an toàn, nội dung chữ và cơ chế hậu cài/Telegram
của 114c02e giữ nguyên 100%. Chuẩn đầy đủ + tổng kết rà soát
từng cửa sổ nằm ở `docs/chuan_giao_dien.md`.

- **Design system mới `qsu_common::ui`** (crate qsu_common thêm
  phụ thuộc native-windows-gui): sáu font chuẩn dạng getter
  (Segoe UI 21/700 title, 17/700 section, 15 normal, 14 small,
  15/700 button, Consolas 14 mono — đúng bộ số thực địa từ
  v0.5, nay một nguồn duy nhất thay cho 10 bản sao chép tay);
  token bố cục (MARGIN 16, GAP 8, HEADER_H 72, BUTTON_H 32,
  INPUT_H 28); `add_header()` (tiêu đề (16,8) + phụ đề (16,40)
  font_normal); `set_window_icon()` (icon chung `qsu.ico`
  16/24/32/48 nhúng trong qsu_common — nền bo góc thép xanh +
  cửa sổ 4 ô trắng); `make_primary()` (viền nút mặc định
  BS_DEFPUSHBUTTON cho đúng một nút chính mỗi cửa sổ); hộp
  thoại chuẩn info/error/confirm gom về một nơi.
- **Icon launcher đủ 32/32:** 9 glyph của 114c02e giữ nguyên
  toạ độ; 23 glyph mới vẽ cùng ngôn ngữ (nét 2px, mực thép
  xanh RGB(40,93,145), nền đen-khoá-trong-suốt, 32×32, không
  chữ). Nguồn sinh mới `packaging/draw-icons.py` (Pillow)
  tái sinh cả 32 BMP (đúng định dạng 4150 byte) + qsu.ico;
  `icons.rs` ánh xạ đủ 32 file module.
- **Launcher:** font/header theo chuẩn; lưới nút dùng một
  công thức chung cho lúc dựng và lúc lọc tìm kiếm (trước
  lệch nhau ~9px); ô tìm kiếm cao 28; nút danh mục cao 32;
  icon cửa sổ; hộp thoại lấy từ `ui`.
- **Từng module:** font + header chuẩn + icon cửa sổ ở
  Backup/Restore Driver, Tắt BitLocker, Sao Lưu Wifi, Dọn
  Rác, Quản Lý Update, Phím Tắt BIOS (thêm phụ thuộc
  qsu_common), Tuỳ Chỉnh Windows, module WinPE (cả cửa sổ
  trình duyệt file; nhãn mode dời (16,58)→(16,64) tránh
  chồng phụ đề chuẩn); wizard chỉ gom font + icon (header/
  hình học do engine bố cục riêng sở hữu — ngoại lệ ghi
  trong chuẩn). Ô log kỹ thuật về Consolas ở Dọn Rác (các
  module khác đã mono sẵn). Hàng nút hành động đồng đều
  cao 32 ở Quản Lý Update, Backup Driver, Tuỳ Chỉnh
  Windows. Mỗi cửa sổ một nút chính: Backup, Tắt BitLocker,
  Xuất hồ sơ (Wifi), Dọn rác, Bật cập nhật tự động, Áp dụng
  mục đã tick, BẮT ĐẦU CÀI ĐẶT — tất cả đều đã qua hộp xác
  nhận/phân quyền sẵn có trước khi thực thi.
- **Không đổi:** engine WinPEInstall (không sửa mã nguồn —
  màn tiến trình toàn màn hình v0.7.18 giữ nguyên thiết kế;
  binary build lại vì thư viện chung mở rộng nên md5 khác
  và kích thước tăng do liên kết thêm NWG qua qsu_common),
  mọi logic cài đặt/đĩa/ISO/unattend, tab Tài liệu/Hướng
  dẫn của wizard (đã rà: hai văn bản chỉ mô tả cơ chế/quy
  trình, không mô tả diện mạo wizard — không cần sửa, giữ
  nguyên quy tắc khớp từng chữ với docs/co_che_v0.7.19.md).
- Gói: `~/workspace/UtilityRebuild-v0.7.20.zip`; drop_v0.7.20
  build mới **cả 11 exe** (bản giao diện nên mọi exe đều
  đổi). Build release sạch (0 lỗi, 0 cảnh báo). **Chưa test
  trên máy thật** — ca test là mở launcher + từng module
  kiểm mắt: header/icon/nút chính/ô log đúng chuẩn, lưới
  launcher đủ 32 icon, và chạy thử một luồng quen thuộc
  (ví dụ ca cài theo phân vùng của v0.7.19) để chắc chắn
  hành vi không đổi.

## v0.7.30 (2026-11-30) — Đường vào sau cài: Remote Desktop + Tailscale cho ca cài mới từ xa — BRANCH final

- **Bối cảnh:** ca cài từ xa trên máy khách (kỹ thuật viên điều khiển qua UltraViewer) — cài mới xong là mất đường vào, phải có người tại chỗ đăng nhập lần đầu. Bản này mở sẵn đường vào NGAY trong quá trình cài: Windows mới tự bật RDP và/hoặc tự join tailnet của kỹ thuật viên ở cuối giai đoạn setup. Kế hoạch đã duyệt: `~/workspace/goals/quick-system-utility-rebuild/files/plan-duong-vao-sau-cai.md`. Không đụng cơ chế hậu cài 114c02e (UltraViewer/Chrome/7-Zip giữ nguyên); không thu thập/gửi bất kỳ thông tin đăng nhập nào.
- **Wizard (`cai_dat_win`):** tab "Tuỳ chọn cài đặt" thêm mục 5 "ĐƯỜNG VÀO SAU CÀI (CHỈ KHI CÀI MỚI)" — ô tick (mặc định BẬT, trạng thái ghi nhớ qua khoá settings `defaultReentryEnabled`, hàm `settings::persist_reentry_default`; auth key KHÔNG lưu), ô auth key Tailscale che ký tự, nhãn cảnh báo trực tiếp theo ngữ cảnh (họ Home / mật khẩu admin trống / chưa có key). Mục chỉ hiện ở chế độ Cài mới. Cửa sổ chính cao thêm 64px (748 → 812) để chứa mục mới; hai nút Tuỳ chỉnh/Core về cùng một hàng. `on_start_inner` tính sẵn: `reentry_rdp = bật && bản đích hỗ trợ RDP host (không họ Home — phán quyết `edition_supports_rdp` theo tên + Edition DISM) && mật khẩu admin không trống`; auth key sai định dạng (ngoài chữ/số + `- _ . :`) bị chặn bằng hộp lỗi trước khi staging; hộp xác nhận cuối có dòng trạng thái đường vào sau cài nói rõ BẬT/BỎ QUA kèm lý do.
- **Hợp đồng (`qsu_common::stage`):** stage.json thêm đúng ba cờ `reentryEnabled` / `reentryRdp` / `reentryTailscale` (stage.json cũ thiếu → false). Auth key đi qua file riêng `reentry.key` trong staging — wizard ghi ở bước 92% sau stage.json, engine đọc một lần rồi ghi đè rỗng + xoá. Key không vào stage.json, log hay báo cáo ở bất kỳ tầng nào.
- **Engine (`winpe_install`, banner → v0.7.30) + module chung mới `qsu_common::reentry`:** sau bước chép `custom`, engine sinh `Reentry.cmd` vào `ProgramData\QSU` của Windows mới (ACL chỉ SYSTEM + Administrators, cùng mẫu file Telegram) và nối dòng `call` vào `SetupComplete.cmd` bằng chính helper của khối Wi-Fi — áp dụng cả STANDARD lẫn CORE, hợp nhất với SetupComplete tối thiểu của Core chứ không thay thế. Mọi lỗi chỉ cảnh báo trong log, không chặn ca cài. Script (SYSTEM, cuối setup): bật RDP (`fDenyTSConnections=0`, giữ NLA `UserAuthentication=1`, TermService auto, mở nhóm tường lửa bằng `Enable-NetFirewallRule -Name 'RemoteDesktop*'`); cài Tailscale im lặng từ `*tailscale*.msi/.exe` trong `ProgramData\QSU\custom` rồi `tailscale up --authkey <key> --hostname <tên máy> --unattended` (thử lại 10 lần, chờ mạng bằng ping); ghi trạng thái 2 dòng (RDP/Tailscale) vào `ReentryReport.txt` trên ổ Data (marker `.qsu_data_drive`) + bản trong ProgramData\QSU; cuối cùng tự xoá chính nó dù thành công hay thất bại. Mọi output bị nuốt — key không lộ qua log/báo cáo. Có unit test cho `valid_auth_key` / `sanitize_hostname` / nội dung script (biên dịch dưới target Windows; VM build không chạy được test exe Windows).
- **Tài liệu:** `docs/co_che_v0.7.30.md` (mục 22 mới), `TAI_LIEU_TEXT` đồng bộ từng chữ (script trích xuất–so sánh: khớp).
- **Build:** release `x86_64-pc-windows-gnu` sạch (0 lỗi, 0 cảnh báo). **Chưa test thực địa** — ma trận T1–T6 trong file kế hoạch (cài preserve/Core, mật khẩu trống, tắt tuỳ chọn, key sai/hết hạn, rà soát rò rỉ bí mật) chờ chạy trên máy test thật.

## v0.7.29 (2026-11-30) — Tự động ghi nhớ mạng Wi-Fi cũ + Quét mã QR liên kết Telegram/Zalo/README + Hậu cài tự bật UltraViewer — BRANCH final

- **Phần A — Tự động ghi nhớ & khôi phục mạng Wi-Fi cũ (`qsu_common::wifi`):**
  - Lúc staging (`CaiDatWinTuDong`): đọc danh sách hồ sơ Wi-Fi từ `C:\ProgramData\Microsoft\Wlansvc\Profiles\Interfaces` (dự phòng `netsh wlan show profiles`), xuất toàn bộ hồ sơ ra `staging\WifiProfiles\*.xml` (`key=clear`) và dò mạng Wi-Fi đang kết nối (active SSID, đối chiếu không phụ thuộc ngôn ngữ) ghi vào `active_ssid.txt`. Mật khẩu Wi-Fi không bao giờ ghi vào log hay `stage.json`.
  - Trong WinPE (`WinPEInstall.exe`, banner → v0.7.29): chuyển `WifiProfiles` vào `ProgramData\QSU\WifiProfiles` của Windows mới, khoá ACL bằng `icacls.exe` chỉ cho `SYSTEM` và `Administrators`, đồng thời ghi đè rỗng + xoá ngay bản tạm trong `QSU-Stage` trên ổ Data.
  - Khôi phục tự động (cả `CORE` lẫn `STANDARD`): gắn khối lệnh vào `Windows\Setup\Scripts\SetupComplete.cmd` để khởi động `wlansvc`, nạp từng file `.xml` bằng `netsh wlan add profile user=all`, kết nối lại `active_ssid.txt` và xoá sạch các file XML chứa mật khẩu ngay sau khi nạp. Ở hồ sơ `STANDARD`, `PostInstall.ps1` có thêm bước `Restore-StagedWifiProfiles` nạp vét (phòng card Wi-Fi nhận driver muộn) và xoá sạch 100% thư mục `WifiProfiles` trong khối `finally`.
- **Phần B — Bộ tạo & hiển thị mã QR thuần Rust + Win32 GDI (`qsu_common::qr` & `qsu_common::notify`):**
  - Mã hoá QR Code chuẩn ISO/IEC 18004 (Byte mode, ECC Level L, Version 1–10) thuần Rust 100%, vẽ trực tiếp bằng Win32 GDI trên cửa sổ popup chuẩn `qsu_common::ui`.
  - Tab "Thông báo" của wizard thêm 4 nút: **"QR Đọc README"** (mở QR dẫn tới README/hướng dẫn trên GitHub), **"Hiện QR Telegram"** (gọi `getMe` lấy `@username`, sinh mã phiên `QSU_xxxxxx` và hiện QR `https://t.me/<bot>?start=<mã_phiên>`; nút "Lấy Chat ID" ưu tiên khớp tin nhắn mang mã phiên này), **"QR Liên kết / Nạp từ ĐT"** và **"Nhận cấu hình QR"** (nhận cấu hình hoặc `once_token` từ điện thoại vào RAM cho ca cài trên PC khách từ xa mà không cần lưu `settings.json` lên máy khách).
- **Phần C — Hậu cài tự động mở UltraViewer & thông báo hoàn tất (`post_install.ps1`, `telegram.ps1`, `post_install.rs`):**
  - `Install-App` kiểm tra và tái sử dụng bộ cài offline hợp lệ (đã xác thực chữ ký số / SHA-256) trong `ProgramData\QSU\Installers` hoặc `ProgramData\QSU\custom` trước khi tải mạng.
  - Thêm `Start-UltraViewerDesktop`: sau khi cài xong UltraViewer, đảm bảo dịch vụ `UltraViewService` chạy và tự bật cửa sổ `UltraViewer_Desktop.exe` trên Desktop để sẵn sàng kết nối từ xa.
  - Thêm `write_relay_notify_config` + `Send-RelaySetupNotification`: ghi `RelayNotify.json` (chỉ chứa `relay_url` + `once_token` dùng một lần) để `PostInstall.ps1` gửi thông báo thứ 3 ("ĐÃ LÊN DESKTOP & CÀI XONG ULTRAVIEWER") qua Zalo Relay ngay khi hoàn tất hậu cài.
- **Tài liệu:** `docs/co_che_v0.7.29.md` (mục 21 mới), `TAI_LIEU_TEXT` đồng bộ từng chữ, `README_FULL.md` bảng phiên bản, `README.md` phiên bản hiện tại.

## v0.7.28 (2026-11-26) — Tiền kiểm EFI cho đường preserve + làm lại bố cục cửa sổ module WinPE — BRANCH final

- **Bối cảnh:** ca thực địa 2026-11-26 — anh cài bằng module Cài Đặt Win = WinPE trên WinPE USB (Anhdv) vào phân vùng C: có sẵn của đĩa GPT Toshiba 465.8 GB (chỉ 1 phân vùng thường, KHÔNG có phân vùng EFI System): apply image xong mới thất bại ở bước bcdboot với lỗi của `finalize_boot` "không tìm thấy phân vùng EFI System (GUID loại C12A7328-…) trên đĩa 0". Cùng lúc anh nhận xét giao diện module "không rõ ràng": cửa sổ 1060×940 tràn mép phải màn hình PE, các trường Thông tin (Tên máy, tài khoản, mật khẩu) xếp lệch, không nhãn rõ, nút rải rác — yêu cầu fix UI lại, bố cục chuẩn đẹp.
- **Phần A — tiền kiểm EFI:** thêm `PhysicalDisk::has_efi_partition()` trong `qsu_common::disk` (phán quyết theo PartKind::Efi — ĐÚNG liệt kê mà `finalize_boot` dùng, không bản sao cục bộ). Module WinPE: trong `build_plan`, nhánh đích PHÂN VÙNG — nếu firmware UEFI + đĩa chứa phân vùng đích (tìm trong cùng liệt kê đã nạp lên danh sách) là GPT + không có phân vùng EFI System + liệt kê không phải đường dự phòng (from_fallback) → dừng NGAY bằng hộp thoại (trước format/apply): nói rõ đĩa chưa có EFI nên không tạo được boot UEFI, gợi ý chọn dòng TOÀN BỘ Ổ ĐĨA (XOÁ & CHIA LẠI TỪ ĐẦU) hoặc đĩa đã có EFI. Wizard: cùng tiền kiểm ở bước kiểm tra trước staging cho chế độ preserve + UEFI (đĩa chứa phân vùng OS), hộp thoại gợi ý chuyển wipeDisk/rebuild. Không đổi hành vi nào khác: 3 chế độ preserve/wipeDisk/rebuild, định danh bằng serial, xác nhận gõ serial, engine WinPEInstall giữ nguyên.
- **Phần B — bố cục module WinPE:** cửa sổ 1060×940 (110,40) → **1000×760 (10,4)**, vừa màn hình 1024×768 của WinPE. Năm khung nhóm NWG Frame có tiêu đề font_section: "1 — Nguồn cài đặt" / "2 — Phiên bản" / "3 — Ổ đĩa đích" / "4 — Thông tin thiết lập" / "5 — Tiến trình và nhật ký" (Frame giữ sống trong App struct vì Drop của Frame huỷ cửa sổ; trạng thái thư mục custom dời lên hàng tiêu đề nhóm 4). Lưới Thông tin thiết lập: nhãn căn trái thẳng cột x=28 (cột nhãn 262 cho vừa câu chú thích mật khẩu) và x=510, ô nhập thẳng hàng x=298/x=668, mọi ô nhập cao 28 (INPUT_H), mọi nút cao 32 (BUTTON_H). Hàng nút dưới cùng trong nhóm 5 căn phải: BẮT ĐẦU CÀI ĐẶT (nút chính duy nhất, make_primary như cũ) + Khởi động lại + Đóng. Chế độ Chuẩn bị: các nhãn/combo thu về bề rộng 952, nút Chuẩn bị thành nút chính của chế độ, trạng thái + log dời xuống dưới cụm chuẩn bị. GIỮ NGUYÊN toàn bộ control ID, logic sự kiện, luồng chạy, hộp xác nhận và nội dung chữ (chỉ rút gọn ghi chú "(Không ghi vào log.)" → "(Không vào log.)" cho vừa cột).
- **Rà soát ưu tiên 2+3:** launcher và wizard đã theo token `qsu_common::ui` từ v0.7.20 (không còn Font::builder tự khai báo ở bất kỳ module nào — đã kiểm bằng grep toàn cây); wizard giữ ngoại lệ bố cục riêng đã ghi trong chuẩn (header (16,6)/(16,36), engine bố cục thích ứng sở hữu hình học) — không đổi. Các module còn lại (BackupRestoreDriver, TatBitlocker, SaoLuuWifi, DonRac, QuanLyUpdate, PhimTatBIOS, TuyChinhWindows) đã chuẩn hoá ở v0.7.20, không thấy lệch chuẩn rõ — không đổi ở bản này.
- **Tài liệu:** docs/co_che_v0.7.28.md (mục 20 mới), TAI_LIEU_TEXT đồng bộ từng chữ (kiểm chứng bằng script trích xuất–so sánh: KHỚP, 28876 ký tự), README_FULL bảng phiên bản, README.md phiên bản hiện tại.
- Gói: `~/workspace/UtilityRebuild-v0.7.28.zip`; drop_v0.7.28 build mới cả 11 exe (qsu_common đổi nên mọi exe liên kết lại; banner engine → v0.7.28). Build release sạch (0 lỗi, 0 cảnh báo). **Chưa test trên máy thật** — ca test ưu tiên: (1) module WinPE cài vào phân vùng trên đĩa GPT KHÔNG có EFI → kỳ vọng bị chặn NGAY ở hộp thoại tiền kiểm, chưa format/chưa bung ảnh; (2) mở module WinPE trên màn hình 1024×768 → cửa sổ nằm trọn trong màn hình, năm nhóm rõ ràng; (3) ca Core + WIPE + thông báo của v0.7.27 vẫn đang chờ test thực địa như cũ.

## v0.7.27 (2026-11-21) — Thông báo trạng thái cài đặt qua Telegram + Zalo relay — BRANCH final

- **Bối cảnh:** anh yêu cầu nâng cấp module cài win theo hộp thoại "kết nối nhận thông báo Zalo/Telegram" của tool gốc và đã chốt: kênh Zalo đi qua Zalo bot sẵn có trên hệ thống Golden Farm (relay trên server on-prem của anh), kênh Telegram dùng bot của chính kỹ thuật viên; nội dung tin theo đúng mẫu thông báo được phép của quy trình (chỉ trạng thái cài đặt: bắt đầu/xong/lỗi + tên máy, không thông tin đăng nhập). Bản này làm trên branch `final`.
- **qsu_common:** thêm `http::post_json(url, body, timeout_ms)` — WinHTTP POST JSON, timeout cấu hình được cả bốn pha, không đổi hành vi các hàm hiện có. Module mới `notify`: `telegram_send` (Bot API sendMessage; mọi lỗi đều lọc bỏ Bot Token trước khi trả — token không bao giờ vào log), `telegram_fetch_chat_id` (getUpdates → chat id + tên từ tin gần nhất), `relay_send` (POST /notify bằng secret dài hạn), `relay_register` (POST /notify-register → token dùng một lần), `relay_send_once` (POST /notify-once), các hàm soạn tin `text_start`/`text_done`/`text_error`/`text_test`. `Settings` thêm 5 khoá `notifyEnabled`/`telegramBotToken`/`telegramChatId`/`zaloRelayUrl`/`zaloRelaySecret` (mặc định tắt/rỗng) và hàm `persist_notify_keys()` trong settings.rs — ghi lại đúng 5 khoá vào settings.json theo phong cách sửa-tại-vị-trí của `persist_core_default`. `StageConfig` thêm `notifyRelayUrl`/`notifyOnceToken` (mặc định rỗng → stage.json cũ tương thích) và ghi chú bảo mật đầu stage.rs: token dùng một lần (≤12h, tối đa 3 tin) là ngoại lệ có chủ đích duy nhất; secret dài hạn + Bot Token TUYỆT ĐỐI không vào stage.json.
- **Wizard:** tab "Thông báo" MỚI (trang thứ năm, sân bố cục GROUP_TAB5, append sau tab Tài liệu — layout tab 1/2 không đổi): ô tick bật thông báo; nhóm Telegram (ô Bot Token + Chat ID che ký tự, nút "Lấy Chat ID", nút "Gửi thử Telegram"); nhóm Zalo relay (ô Relay URL + Relay Secret che ký tự, nút "Gửi thử Zalo"); nút "Lưu cấu hình thông báo" (ghi settings.json + cập nhật settings trong bộ nhớ để ca staging ngay sau dùng đúng giá trị). Mọi thao tác mạng chạy luồng nền bọc catch_unwind, khoá cả bốn nút khi chạy và LUÔN nhả khoá qua `Shared::notify_done` xử lý ở `refresh`. Luồng staging (exec_clean): nếu bật thông báo + đã cấu hình relay → `relay_register` xin token dùng một lần TRƯỚC khi ghi stage.json (lỗi chỉ log cảnh báo, token rỗng, không chặn cài); sau dòng "Staging cài mới hoàn tất" → gửi tin BẮT ĐẦU qua Telegram trực tiếp (nếu có token + chat id) và qua `relay_send` (nếu có relay) trên chính luồng staging, lỗi chỉ cảnh báo.
- **Engine WinPEInstall:** banner → v0.7.27. Sau khi đọc stage.json + tạo logger: nếu có notifyRelayUrl + notifyOnceToken thì nạp ngữ cảnh vào static `NOTIFY_CTX`. Tin CÀI XONG gửi ngay trước lệnh `wpeutil reboot` (sau reboot không gửi kịp). Mọi lối ra lỗi của run() dồn về main() → main() gửi tin LỖI (bước dừng = pha hiện tại của màn hình tiến trình) bằng một Logger phụ mở nối tiếp cùng file log, trước khi neo màn hình như cũ. Gửi tin timeout 8s, best-effort tuyệt đối: không đổi mã thoát, không chặn reboot/màn hình giữ lỗi, token không vào log.
- **Không đụng:** cơ chế post-install/Telegram của commit 114c02e (qsu_common::post_install, telegram.ps1, post_install.ps1) giữ nguyên hành vi — tính năng này là đường riêng trong `qsu_common::notify`. Hồ sơ CORE/STANDARD, unattend, layout phân vùng, chuẩn hoá entry boot giữ nguyên.
- **Tài liệu:** docs/co_che_v0.7.27.md (mục 19 mới), TAI_LIEU_TEXT đồng bộ từng chữ (kiểm chứng bằng script trích xuất–so sánh), README_FULL bảng phiên bản, README.md phiên bản hiện tại, settings.example.json bổ sung 5 khoá notify.
- Gói: `~/workspace/UtilityRebuild-v0.7.27.zip`; drop_v0.7.27 build mới cả 11 exe (qsu_common đổi nên mọi exe liên kết lại). Build release sạch (0 lỗi, 0 cảnh báo). **Chưa test trên máy thật** — ca test ưu tiên: (1) tab Thông báo → cấu hình relay (URL + secret lấy từ file bàn giao riêng của relay) → "Gửi thử Zalo" → kỳ vọng nhận tin thử trong Zalo; (2) cấu hình Telegram bằng bot của anh → nhắn 1 tin cho bot → "Lấy Chat ID" → "Gửi thử Telegram"; (3) chạy 1 ca cài thật với thông báo BẬT → kỳ vọng tin BẮT ĐẦU ở cả hai kênh lúc staging xong và tin CÀI XONG qua Zalo relay sau khi engine chạy xong (máy cài phải với tới được địa chỉ relay). Tin xong/lỗi CHỈ đi qua relay — kênh Telegram chỉ nhận tin bắt đầu và tin thử.

## v0.7.26 (2026-11-20) — CORE vào thẳng desktop: khôi phục SetupComplete.cmd dọn cờ mật khẩu — BRANCH final

- **Bối cảnh:** ca test thực địa v0.7.25 (2026-11-20 14:17) THÀNH CÔNG — máy boot qua điểm chết 0xEF vào pha setup bằng ca cài hoàn toàn tự động (wizard + Core BẬT + WIPE DISK, ảnh Tiny11 Core) — nhưng 14:19 dừng ở màn hình "The user's password must be changed before signing in" ở lần đăng nhập đầu: đúng đánh đổi của hồ sơ CORE từ v0.7.23 (unattend chỉ pha oobeSystem, không có lệnh dọn cờ pwdLastSet=0). Anh duyệt làm v0.7.26 để CORE vào thẳng desktop; bản này làm trên branch `final`.
- **Thay đổi (CHỈ hồ sơ CORE):** khôi phục đúng cơ chế v0.7.21 đã bị v0.7.22 bỏ — sau khi bung ảnh, engine WinPEInstall (nhánh core_profile, sau khi chép unattend) và module CaiDatWinWinPE (Bước 4, nhánh core_profile) ghi `Windows\\Setup\\Scripts\\SetupComplete.cmd` tối thiểu: một dòng `net user <admin> /logonpasswordchg:no` (tên tài khoản lấy từ stage.json / InstallPlan); ảnh có sẵn SetupComplete.cmd thì nối thêm dòng, không ghi đè; ghi lỗi thì dừng ca (engine trả mã 12 / module fail bước "Ghi SetupComplete.cmd") như v0.7.21. Cả hai nơi đều log dòng `[Cơ chế] Hồ sơ CORE (v0.7.26): đã ghi SetupComplete.cmd tối thiểu ...`. Windows chạy file này bằng quyền SYSTEM ở cuối pha setup, TRƯỚC lần đăng nhập đầu — cờ được dọn kịp, AutoLogon vào thẳng desktop.
- **Vì sao an toàn:** chẩn đoán 2026-11-20 đã chốt 0xEF do entry boot mà bcdboot dựng theo BCD-Template bị sửa trong ảnh (đã sửa ở v0.7.25) — SetupComplete, unattend và agent đều vô tội; cơ chế này bị bỏ oan ở v0.7.22 trong quá trình loại trừ.
- **Không đổi:** hồ sơ STANDARD giữ nguyên từng byte (dọn cờ bằng FirstLogonCommands trong unattend đầy đủ); CORE vẫn không inject driver, không chép WinRE, không agent hậu cài, không FirstLogonCommands. Chuẩn hoá entry boot (v0.7.25) giữ nguyên. Banner engine → v0.7.26. Đính chính văn bản (chỉ chữ, không đổi hành vi): dòng log staging CORE của wizard, comment đầu nhánh CORE của engine/module và comment build_unattend (cả hai bản sao) cập nhật theo v0.7.26.
- **Tài liệu:** docs/co_che_v0.7.26.md (mục 18 mới — ghi rõ đánh đổi "màn hình đổi mật khẩu" ở mục 15 đã hết), TAI_LIEU_TEXT đồng bộ từng chữ (kiểm chứng bằng script trích xuất–so sánh), README_FULL bảng phiên bản, README.md phiên bản hiện tại.
- Gói: `~/workspace/UtilityRebuild-v0.7.26.zip`; drop_v0.7.26 build mới cả 11 exe. Build release sạch. **Chưa test trên máy thật** — ca test: wizard + Core BẬT + WIPE DISK với ảnh Tiny11 Core — kỳ vọng: log engine có dòng "[Cơ chế] Hồ sơ CORE (v0.7.26): đã ghi SetupComplete.cmd tối thiểu ..."; máy boot qua OOBE và vào THẲNG desktop bằng tài khoản đã đặt, KHÔNG dừng ở màn hình đổi mật khẩu.

## v0.7.25 (2026-11-20) — Chuẩn hoá entry boot sau bcdboot: sửa lỗi 0xEF của ảnh rút gọn — BRANCH tiny11-core-profile

- **Chẩn đoán khép lại (thực địa 2026-11-20, DESKTOP-704R89L):** ca CORE chạy thật đầu tiên (v0.7.24, log winpe-20261119-2208 ghi imageProfile='core') vẫn 0xEF. Loại trừ tiếp bằng test tại chỗ: xoá unattend khỏi Panther → vẫn 0xEF; đổi type phân vùng Recovery WinRE → basic-data + attributes 0 → vẫn 0xEF; Panther chỉ có setup.etl, setupact/setuperr chưa từng được tạo (chết trước khi Windows Setup ghi log); MEMORY.DMP có tồn tại trên bản lỗi. A/B quyết định: WinNTSetup bung cùng ảnh lên đúng layout tool vừa tạo (boot = EFI 260MB có sẵn, install = phân vùng 110GB có format, unattend/driver trống) → boot qua "Getting ready" vào OOBE, lên desktop (user ITDEMO). Test tách: trên chính bản Windows đang chạy tốt đó, chọn lại entry cũ "Windows 11" do bcdboot của engine tạo → 0xEF ngay. **Thủ phạm: entry boot do bcdboot tạo.** Diff `bcdedit /enum all`: entry lỗi có path `\\Windows\system32\winload.efi` + systemroot `\\Windows` (hai gạch chéo ở đầu — BCD-Template trong ảnh rút gọn đã bị sửa, bcdboot dựng entry theo template này), entry WinNTSetup chuẩn `\Windows\...` + `\Windows`; các phần tử còn lại giống hệt. DISM apply, layout phân vùng, unattend, driver, WinRE — tất cả vô tội.
- **Fix:** hàm dùng chung `qsu_common::disk::normalize_boot_entry(log, boot_letter, uefi)` — đọc entry {default} trong BCD store trên phân vùng boot, log nguyên trạng path/systemroot TRƯỚC khi sửa, rồi `bcdedit /store ... /set {default}` đặt lại path (winload.efi UEFI / winload.exe BIOS) và systemroot `\Windows`; lỗi bcdedit chỉ ghi CẢNH BÁO, không đổi kết quả bcdboot. Gắn ở cả ba điểm: engine đường wipeDisk/rebuild (sau bcdboot trực tiếp), trong `finalize_boot` sau khi kiểm chứng file boot (phủ engine preserve + module theo phân vùng), module đường wipeDisk.
- **Không đổi:** hồ sơ CORE/STANDARD, unattend, layout, cơ chế staging. Banner engine → v0.7.25.
- **Tài liệu:** docs/co_che_v0.7.25.md (mục 17 mới), TAI_LIEU_TEXT đồng bộ từng chữ (kiểm chứng bằng script trích xuất–so sánh), README_FULL bảng phiên bản (+ đính chính dòng v0.7.23 về ca test v0.7.22 theo log).
- Gói: `~/workspace/UtilityRebuild-v0.7.25.zip`; drop_v0.7.25 build mới cả 11 exe. Build release sạch. **KẾT QUẢ TEST THỰC ĐỊA 2026-11-20 14:17: THÀNH CÔNG** — anh báo "Đã thành công" kèm ảnh lần boot đầu đang ở pha "Starting services" (đã qua điểm chết 0xEF), ca cài hoàn toàn tự động bằng chính tool (wizard + Core BẬT + WIPE DISK, ảnh Tiny11 Core). Lỗi 0xEF của ảnh rút gọn chính thức khép lại sau chuỗi chẩn đoán: loại trừ unattend/driver/WinRE/layout/DISM apply → A/B WinNTSetup → test tách entry → diff bcdedit → chuẩn hoá entry boot. Cùng ngày, theo yêu cầu của anh, toàn bộ commit chốt (v0.7.21 → v0.7.25) được hợp nhất lên branch `final` để maintain về sau; `main` giữ nguyên v0.7.20 làm đường lui.

## v0.7.24 (2026-11-20) — Chống chạy nhầm hồ sơ: nút Core LƯU trạng thái + log ghi rõ HỒ SƠ TRIỂN KHAI — BRANCH tiny11-core-profile

- **Bối cảnh (log thực địa anh gửi 2026-11-20 11:09–11:10):** hai ca test v0.7.21 và v0.7.22 đều chạy nhầm hồ sơ STANDARD — engine log của ca bản 22 (winpe-20261119-2003, giờ máy test) có đủ dấu vết chuẩn (autounattend vào Panther, agent hậu cài, inject driver sao lưu lỗi 0x80004002) và không có dòng CORE nào. Truy vết code: đường dây nút Core → Model → ExecPlan → stage.json → engine ĐỨNG ĐÚNG toàn bộ (đã đọc lại từng đoạn); điểm gãy là con người–giao diện: nút ở tab Tuỳ chọn, mặc định TẮT, không lưu trạng thái, không có dòng xác nhận hồ sơ nào trước khi máy reboot. Phía build cũng đã đọc sai hai ảnh OOBE (của ca cài tay) thành bằng chứng boot — đã sửa trong ghi chú v0.7.22/v0.7.23 ở trên.
- **Wizard:** Settings thêm khoá `defaultCoreProfile` (qsu_common::settings, mặc định false, settings.example.json đã bổ sung); Model.core_profile khởi tạo từ khoá này, nút Core hiện đúng BẬT/TẮT lúc mở; handler của nút gọi `persist_core_default()` — sửa settings.json tại đúng vị trí khoá (giữ nguyên các khoá/định dạng khác, chưa có khoá thì chèn sau `{` đầu tiên, chưa có file thì tạo tối thiểu; lỗi ghi thì bỏ qua). Đầu ca staging (exec_clean) log dòng "[Cơ chế] HỒ SƠ TRIỂN KHAI: CORE/STANDARD ..." — bản STANDARD còn kèm câu cảnh báo nếu đang cài ảnh rút gọn.
- **Engine + module:** engine log dòng HỒ SƠ TRIỂN KHAI kèm giá trị imageProfile đọc từ stage.json ngay khi tính core_profile; module WinPE log dòng tương tự ngay đầu worker. Từ nay ca nào chạy hồ sơ nào, mở log là thấy ngay.
- **Tài liệu:** docs/co_che_v0.7.24.md (mục 16 mới), TAI_LIEU_TEXT đồng bộ từng chữ, README_FULL bảng phiên bản, banner engine → v0.7.24. Nội dung hồ sơ CORE (mục 15) và layout (mục 5) không đổi so với v0.7.23.
- Gói: `~/workspace/UtilityRebuild-v0.7.24.zip`; drop_v0.7.24 build mới cả 11 exe. Build release sạch (0 lỗi, 0 cảnh báo). **Ca test quyết định:** mở wizard → tab Tuỳ chọn → kiểm tra nút Core (bật BẬT nếu chưa; từ nay nó tự nhớ) → cài WIPE DISK như thường → kỳ vọng log staging có dòng HỒ SƠ TRIỂN KHAI: CORE, máy qua 0xEF và tự vào desktop bằng tài khoản đã đặt; gửi lại cả hai file log (install-*.log + winpe-*.log) để đối chiếu.

## v0.7.23 (2026-11-20) — Hồ sơ CORE lấy lại tự động hoá: unattend CHỈ pha oobeSystem — BRANCH tiny11-core-profile

- **Bối cảnh (thực địa 2026-11-20, ĐÃ SỬA THEO LOG):** lúc build bản này, hai ảnh OOBE ("Just a moment…", màn hình nhập tên) được hiểu là ca v0.7.22 boot qua 0xEF; log anh gửi lúc 11:09 chứng minh điều ngược lại — ca bản 22 chạy hồ sơ STANDARD (nút Core chưa BẬT) và vẫn 0xEF, hai ảnh OOBE là của ca cài tay WinNTSetup sau đó. Thiết kế của v0.7.23 (hồ sơ CORE của v0.7.22 + đúng một biến số: unattend chỉ-pha-OOBE để giữ tiêu chí "cài auto" anh chốt) vẫn giữ nguyên, nhưng hồ sơ CORE tới thời điểm này CHƯA được test thật lần nào; v0.7.24 lo phần chống chạy nhầm hồ sơ trước khi test tiếp.
- **build_unattend (cả hai bản sao, đồng bộ):** pha specialize tách thành `spec_block`; hồ sơ CORE → spec_block rỗng (unattend chỉ còn oobeSystem, vốn đã không có FirstLogonCommands ở CORE). Đầu ra của hồ sơ STANDARD giữ nguyên từng byte (spec_block chép nguyên văn khối specialize cũ).
- **Wizard:** CORE sinh lại autounattend.xml vào staging (nội dung chỉ-OOBE) + dòng [Cơ chế] v0.7.23. **Engine:** CORE chép autounattend của staging vào Panther (cả hai tên file như hồ sơ chuẩn) nhưng vẫn không agent/SetupComplete/driver/WinRE/PostInstall; staging v0.7.22 (không có unattend) vẫn tương thích — engine log rõ và cài thuần WinNTSetup. **Module:** tick CORE tự sinh unattend chỉ-OOBE từ các ô tài khoản (không cần tick "Tự thiết lập Windows"); Bước 4 CORE ghi xml vào Panther, không agent/SetupComplete; hộp xác nhận hiện lại dòng tài khoản cho CORE và nói đúng nội dung hồ sơ.
- **Đánh đổi (đã ghi trong tài liệu):** không đặt tên máy/múi giờ (chỉ ở specialize); có thể gặp màn hình đổi mật khẩu ở lần đăng nhập đầu như ca v0.7.18 vì không còn lệnh dọn cờ — nếu ca test vướng đúng điểm này, bước kế tiếp là thêm lại riêng SetupComplete.cmd dọn cờ (biến số duy nhất tiếp theo).
- **Tài liệu:** docs/co_che_v0.7.23.md (mục 15 thay mục 14), TAI_LIEU_TEXT đồng bộ từng chữ, README_FULL §4.9 + bảng phiên bản, banner engine → v0.7.23.
- Gói: `~/workspace/UtilityRebuild-v0.7.23.zip`; drop_v0.7.23 build mới cả 11 exe. Build release sạch (0 lỗi, 0 cảnh báo). **Chưa test trên máy thật** — ca test: wizard + nút Core BẬT + WIPE DISK — kỳ vọng: qua 0xEF VÀ tự chạy thẳng qua OOBE vào desktop bằng tài khoản đã đặt (không phải nhập tên); nếu dừng ở màn hình đổi mật khẩu thì để trống ba ô + Enter và báo lại.

## v0.7.22 (2026-11-20) — Định nghĩa lại hồ sơ CORE (bản sao công thức WinNTSetup) + layout chia đĩa theo công thức tay — BRANCH tiny11-core-profile

- **Bối cảnh (thực địa 2026-11-20):** v0.7.21 test trên DESKTOP-704R89L — VẪN CRITICAL_PROCESS_DIED (0xEF) ở lần boot đầu. Anh cung cấp đủ công thức cài tay chạy được: MiniTool chia EFI 259MB / MSR 500MB / Recovery 1024MB (trước C:) / C: 'WIN'; WinNTSetup 5.4.1 bung install.esd (index 1 'Dev - Windows 11 Pro', build 26300.9457) — Unattend trống, Add Drivers trống, không tweaks. Log engine ca 2026-11-19 (winpe-20261119-1909, hồ sơ chuẩn) cho thêm hai sự thật: DISM /Add-Driver của QSU-DriverBackup lỗi ngay 0x80004002 'No such interface supported' (không driver nào được nạp, engine nuốt lỗi bằng `let _ =`), và chép Winre.wim thất bại 'not enough space on the disk' (os error 112) vì Recovery 600MB quá chật. Log của ca v0.7.21 không lấy được (máy đã cài lại tay) — quyết định làm theo hướng loại trừ toàn bộ: hồ sơ CORE = bản sao nguyên công thức tay.
- **Hồ sơ CORE v0.7.22:** wizard KHÔNG sinh autounattend.xml khi Core (trước vẫn sinh bản rút gọn); engine + module: Core → không chép unattend vào Panther, không SetupComplete (bỏ cơ chế v0.7.21), không agent hậu cài, bỏ qua cả PostInstall.exe trong staging, không inject driver (staging + backup — commit 4bdcf87), không chép WinRE/reagentc. Module: ô tick CORE đọc độc lập với ô unattend (v0.7.21 phải tick unattend mới có Core); hộp xác nhận nói đúng trạng thái thật (has_unattend = unattend && !core; driver hiện 'Không (hồ sơ CORE bỏ qua)'; dòng Recovery ghi '(để trống — hồ sơ CORE)' khi Core).
- **Layout (mọi hồ sơ):** `disk::wipe_layout`/`rebuild_layout` GPT: MSR 16→500MB, Recovery 600→1024MB; script GPT (wipe + rebuild) tạo Recovery TRƯỚC phân vùng Windows (rebuild ghim offset tương ứng: EFI→MSR→Recovery→Windows); MBR giữ thứ tự, Recovery 600→1024MB. Ngưỡng vùng rebuild tối thiểu đổi 876/700 → 1784/1124MB (cả disk.rs lẫn wizard). Mọi dòng mô tả layout trong wizard/module ([Cơ chế], hộp xác nhận wipe/rebuild, lỗi vùng nhỏ) cập nhật theo.
- **Tài liệu:** docs/co_che_v0.7.22.md (mục 14 thay mục 13 + đoạn WIPE DISK mới), TAI_LIEU_TEXT đồng bộ từng chữ (script trích xuất–so sánh), README_FULL §4.9 + hằng số layout + bảng phiên bản, banner engine → v0.7.22.
- Gói: `~/workspace/UtilityRebuild-v0.7.22.zip`; drop_v0.7.22 build mới cả 11 exe. Build release sạch (0 lỗi, 0 cảnh báo). **KẾT QUẢ TEST THỰC ĐỊA 2026-11-20 — SỬA LẠI THEO LOG (anh gửi 11:09): ca chạy ĐI HỒ SƠ STANDARD, KHÔNG phải CORE.** Engine log winpe-20261119-2003 (giờ máy) cho thấy: chép autounattend vào Panther (dòng 120), chuẩn bị agent hậu cài UltraViewer/Chrome/7-Zip (dòng 119), thử inject driver từ C:\QSU-DriverBackup (dòng 111–118) — toàn dấu vết hồ sơ chuẩn, không một dòng [Cơ chế] CORE. Nút Core chưa BẬT trong ca đó (mặc định TẮT, không lưu trạng thái) → máy vẫn 0xEF như mọi ca chuẩn. Kết luận "boot qua 0xEF" rút ra vội từ hai ảnh OOBE là SAI — hai ảnh đó là của ca cài tay WinNTSetup anh làm sau khi ca tool lỗi. Như vậy hồ sơ CORE (cả v0.7.21 lẫn v0.7.22) CHƯA TỪNG chạy thật trên máy test; v0.7.24 xử lý gốc rễ: nút Core lưu trạng thái + log ghi rõ hồ sơ ở cả ba tầng.

## v0.7.21 (2026-11-20) — Hồ sơ CORE cho ảnh rút gọn (Tiny11 Core) — BRANCH tiny11-core-profile

- **Bối cảnh (thực địa 2026-11-20):** ảnh Windows rút gọn kiểu Tiny11 Core (chế từ ISO gốc Microsoft) cài bằng tool tự boot vòng CRITICAL_PROCESS_DIED (0xEF) ở lần khởi động đầu; cài tay bằng MiniTool Partition Wizard + WinNTSetup (EFI/MSR/Recovery/C + bung ảnh + bcdboot) thì lên bình thường, rất nhanh. Phần khác biệt chính của pipeline chuẩn so với đường cài tối thiểu: unattend đầy đủ (FirstLogonCommands) + bước chuẩn bị agent hậu cài trong bản Windows mới. Bản này thêm hồ sơ triển khai tối thiểu để kiểm chứng giả thuyết đó trên máy test. Toàn bộ thay đổi nằm trên branch `tiny11-core-profile` tạo từ đúng commit v0.7.20 (1051878) và đã push; `main` không đổi — đường lui an toàn.
- **Wizard:** nút "Ảnh rút gọn (Tiny11 Core): TẮT/BẬT" ở tab Tuỳ chọn cài đặt (dưới nút Tuỳ chỉnh Windows sau cài), trạng thái ở Model.core_profile → ExecPlan → stage.json `imageProfile` ("core"/"standard"; StageConfig thêm trường, stage.json cũ thiếu trường hiểu là standard).
- **Module WinPE:** ô tick "Ảnh rút gọn (Tiny11 Core)..." ở cụm cài đặt (chỉ có nghĩa khi tick Tự thiết lập Windows); trạng thái vào InstallPlan.core_profile; hộp xác nhận cuối ghi rõ hồ sơ CORE không tự cài ứng dụng sau đăng nhập.
- **build_unattend (cả hai bản sao, đồng bộ):** thêm tham số `core_profile`. Hồ sơ chuẩn: khối `<FirstLogonCommands>` cho ra XML giữ nguyên từng byte như v0.7.20 (chỉ tái cấu trúc cách dựng chuỗi trong mã nguồn). Hồ sơ CORE: unattend không có khối FirstLogonCommands; locale/tên máy/OOBE/LocalAccount/AutoLogon giữ nguyên.
- **Thực thi sau bung ảnh:** engine WinPEInstall đọc `imageProfile` từ stage.json; module WinPE theo InstallPlan. Hồ sơ CORE: bỏ qua `post_install::write_to_windows` + chép cấu hình Telegram, thay bằng ghi `Windows\Setup\Scripts\SetupComplete.cmd` = một lệnh `net user <admin> /logonpasswordchg:no` (Windows chạy bằng SYSTEM ở cuối pha setup, TRƯỚC lần đăng nhập đầu — cờ "phải đổi mật khẩu" vẫn được dọn, AutoLogon vào thẳng desktop); ảnh có sẵn SetupComplete.cmd thì nối thêm dòng, không ghi đè. Mã nguồn `qsu_common::post_install` không sửa; hồ sơ chuẩn chạy y như cũ.
- **Đánh đổi hồ sơ CORE (đã ghi trong tài liệu + log):** không đặt PasswordNeverExpires, không tự cài ứng dụng sau đăng nhập.
- **Tài liệu:** docs/co_che_v0.7.21.md (mục 13 mới), TAI_LIEU_TEXT của wizard đồng bộ từng chữ (kiểm chứng bằng script trích xuất–so sánh), README_FULL §4.9 + bảng phiên bản, banner engine → v0.7.21.
- Gói: `~/workspace/UtilityRebuild-v0.7.21.zip`; drop_v0.7.21 build mới **cả 11 exe** (qsu_common đổi nên mọi exe liên kết lại). Build release sạch (0 lỗi, 0 cảnh báo). **KẾT QUẢ TEST THỰC ĐỊA 2026-11-20: VẪN 0xEF ở lần boot đầu** (chưa xác nhận được nút Core có bật trong ca đó không — log ca test không lấy lại được vì máy đã cài lại tay). Hồ sơ CORE kiểu unattend rút gọn bị thay thế ở v0.7.22.

## v0.7.31 (2026-12-02) — Đóng gói kèm bộ cài Tailscale chính hãng: đường vào sau cài không cần chuẩn bị tay — BRANCH final

- **Chỉ đóng gói** (binary vẫn là commit v0.7.30): drop thêm `modules\custom\tailscale-setup-1.104.7.exe` — bản chính hãng tải từ pkgs.tailscale.com (MD5 `d227288c5475eaa7a7a36c4d7dd8bc76`). Chuỗi wizard staging → engine chép `custom` vào Windows mới → Reentry.cmd cài lặng đã có sẵn từ v0.7.30; từ bản này người vận hành không phải tự thả bộ cài vào thư mục custom nữa — ca cài client cần **0 thao tác chuẩn bị**.
- **HUONG-DAN:** bỏ bước chuẩn bị custom thủ công; sửa vị trí báo cáo trạng thái (bản chắc chắn có là `C:\ProgramData\QSU\ReentryReport.txt`).
- **KẾT QUẢ TEST THỰC ĐỊA 2026-12-02 (cùng máy Toshiba):** ca 1 (bản .30, DESKTOP-3LC4JG7): cài không người trông ĐẠT, RDP ĐẠT; Tailscale bị bỏ qua vì chưa có bộ cài trong custom — khôi phục bằng cách thả bộ cài vào `ProgramData\QSU\custom` rồi chạy lại Reentry.cmd → join `desktop-3lc4jg7` 100.81.59.29, RDP 3389 mở qua Tailscale (kiểm chứng từ VPS). Ca 2 (bản .31, DESKTOP-VNI23Q8): **ZERO chuẩn bị tay** — máy tự join `desktop-vni23q8` 100.117.46.122, RDP mở, ~18 phút sau reboot WinPE; cùng một auth key dùng lại thành công lần 2 → **key reusable, xác nhận thực địa**. Vòng lặp đường-vào-sau-cài khép kín trọn vẹn.

## v0.7.32 (2026-12-02) — Tự cài ứng dụng cơ bản cho cả hồ sơ CORE + danh mục 7 ứng dụng — BRANCH final

- **Nguyên nhân gốc của việc thiếu Chrome/7-Zip/UltraViewer ở cả hai ca thực địa:** cả hai ca đều chạy **hồ sơ CORE** — theo thiết kế từ v0.7.23, CORE không có bước hậu cài (engine không gọi `post_install::write_to_windows`; unattend CORE không có `FirstLogonCommands`). Đường STANDARD không hỏng; các bản trước ghi nhận "bug im lặng" là chưa chính xác.
- **Wizard (`cai_dat_win` + `cai_dat_win_winpe`, cả hai bản `build_unattend`):** unattend CORE thêm khối `FirstLogonCommands` chỉ chứa đúng lệnh chạy PostInstall ở lần đăng nhập đầu. **Engine + module:** nhánh CORE nay gọi `write_to_windows` + chép cấu hình Telegram + ghi cấu hình relay notify như STANDARD, kèm dòng log riêng; nhánh STANDARD thêm log CẢNH BÁO khi thiếu autounattend.xml — từ nay bước hậu cài không bao giờ im lặng nữa.
- **`post_install.ps1`:** danh mục 7 ứng dụng cơ bản, mọi bản tải đều ghim SHA256 (đo từ chính file tải về ngày 2026-12-02): UltraViewer, Chrome, 7-Zip, Notepad++ 8.9.9.1, VLC 3.0.21, SumatraPDF 3.5.2 (cài lặng); **UniKey 4.6 RC2** theo chế độ **Manual** mới (`Install-ManualApp`): script tải + kiểm hash + giải nén sẵn vào `ProgramData\QSU\Manual\<tên>` kèm `CAN-CAI-TAY.txt` cho ứng dụng không có bản cài lặng. `telegram.ps1` hiển thị kết quả theo danh mục động; trạng thái `manual` tính là hoàn thành.
- **Giữ nguyên** quy tắc an toàn của CORE: không inject driver offline, không chép WinRE (bài học 0xEF). Build release sạch; gói `UtilityRebuild-v0.7.32.zip` đã đóng gói + kiểm chứng (testzip/MD5) nhưng **bị v0.7.33 thay thế ngay trong ngày, chưa test thực địa**.

## v0.7.33 (2026-12-02) — Lính canh Tailscale tự chữa: máy tự vào lại mạng, 0 thao tác tại chỗ — BRANCH final

- **Bối cảnh thực địa:** DESKTOP-VNI23Q8 join tailnet ~11:00 (RDP mở), ~11:07 backend Tailscale tự văng về trạng thái NeedsLogin ("Please log in") — dịch vụ vẫn RUNNING, key không phải loại dùng-một-lần, nguyên nhân gốc chưa xác định được. Máy nằm offline tới ~11:30, khi có người tại chỗ chạy lại Reentry.cmd. Người dùng chốt logic: **user ở máy client không thạo máy tính — khôi phục phải bằng 0 thao tác**; cơ chế lính canh được duyệt và làm ngay trong ngày.
- **`qsu_common::reentry`:** thêm `build_guard_script` (sinh `TailscaleGuard.cmd`: kiểm tra dịch vụ + `tailscale ip -4`; chưa có IP tailnet thì đọc key từ `tskey.dat` và `tailscale up --authkey … --hostname … --unattended`; chỉ ghi `TailscaleGuard.log` khi phải xử lý hoặc cảnh báo, xoay vòng log ở 256 KB; script KHÔNG chứa key) và `write_guard_to_windows` (ghi `TailscaleGuard.cmd` + `tskey.dat` vào `ProgramData\QSU` của Windows mới, siết ACL chỉ SYSTEM + Administrators cho cả hai file). Engine `winpe_install` gọi bước này khi có auth key hợp lệ; lỗi chỉ cảnh báo, không chặn ca cài.
- **Reentry.cmd:** đăng ký 2 scheduled task SYSTEM — `QSU-TailscaleGuard` (mỗi 5 phút) và `QSU-TailscaleGuard-Boot` (lúc khởi động) — **bất kể** join lần đầu thành công hay thất bại (join hỏng chính là lúc cần lính canh). Vòng lặp join nay xác minh thêm bằng `tailscale ip -4` sau `tailscale up`, không chỉ dựa vào exit code.
- **Đánh đổi có chủ đích (đã được người dùng duyệt):** auth key **được giữ lại** trên máy client trong `tskey.dat` (ACL chặt) thay vì xoá hẳn theo kỷ luật v0.7.30 — đó là điều kiện để tự chữa. Dòng tự xoá trong Reentry.cmd giữ nguyên; ghi nhận thực địa: sau cả hai ca test .30/.31 script vẫn còn nguyên trong `ProgramData\QSU` (chưa rõ vì sao) — cũng chính nhờ vậy ca 11:07 mới chạy lại được.
- **Kiểm chứng:** unit test mới (guard script không chứa key cụ thể; chỉ đăng ký task khi có key) biên dịch dưới target Windows; build release sạch (0 lỗi, 0 cảnh báo); chuỗi lính canh có mặt trong `WinPEInstall.exe`; gói `UtilityRebuild-v0.7.33.zip` kiểm chứng testzip/MD5 và **đã bàn giao 2026-12-02**. **Chưa test thực địa** — ca test: cài mới bằng bản .33, kỳ vọng máy tự join; nếu Tailscale lại rớt, máy tự hồi trong ~5 phút và `TailscaleGuard.log` có dòng ghi nhận.

## v0.7.34 (2026-12-03) — Sửa danh mục ứng dụng hậu cài: 2 hash ghim sai + SumatraPDF cài theo người dùng — BRANCH final

- **Bằng chứng thực địa (ca client3 "khoa", 2026-12-03):** bước hậu cài chạy thật trên máy mới — UltraViewer, Chrome, 7-Zip, Notepad++ cài xong; Telegram chưa về vì còn ứng dụng lỗi nên thông báo hoàn tất chưa tới lượt gửi cuối. Ba ứng dụng bị chặn oan dù tải đúng file chính hãng:
  - **VLC — hash ghim sai 1 ký tự khi gõ:** mã trong `post_install.ps1` là `…A2BEFFD617…`, mã thật của `vlc-3.0.21-win64.exe` (44.943.296 byte, tải từ download.videolan.org và băm lại ngày 2026-12-03) là `…A2BEEFD617…`. Đã thay bằng mã đúng `9742689A50E96DDC04D80CEFF046B28DA2BEEFD617BE18166F8C5E715EC60C59`.
  - **UniKey — hash ghim thiếu 1 ký tự:** mã cũ chỉ 63 ký tự (không bao giờ khớp được SHA256 nào). Mã đúng của `unikey46RC2-230919-win64.zip` (721.044 byte, tải từ unikey.org và băm lại ngày 2026-12-03) là `667B8D31B0D85FDC2CA17D54C4EAB870BA7269063C1DD53ACEC7897A97AF04E3` (64 ký tự). Đã thay.
  - **SumatraPDF — kiểm tra thiếu thư mục người dùng:** hash ghim khớp, bộ cài thoát thành công, nhưng Sumatra cài vào `LOCALAPPDATA` trong khi `Find-InstalledApp` chỉ quét các gốc Program Files → báo "installer returned success but application executable is missing". Nay `Find-InstalledApp` quét thêm `$env:LOCALAPPDATA` (giữ nguyên các gốc cũ và hành vi còn lại).
- **Canh giữ hồi quy:** thêm unit test `catalogue_hashes_are_full_sha256_or_empty` trong `post_install.rs` — mọi `Hash='…'` trong danh mục phải rỗng (kiểm bằng chữ ký số) hoặc đúng 64 ký tự hex; test biên dịch dưới target Windows và nội dung khẳng định đã đối chiếu trực tiếp trên file ps1 (cả 5 hash ghim đều 64 hex, VLC/UniKey khớp đúng mã vừa băm lại).
- **Không đổi gì khác:** lính canh Tailscale, đường vào sau cài, wizard, engine giữ nguyên hành vi của v0.7.33.
- **Kiểm chứng:** build release sạch (0 lỗi, 0 cảnh báo); cả 4 binary nhúng `PostInstall.ps1` (launcher, wizard, module WinPE, engine) đều chứa 2 hash đã sửa và không còn mảnh hash sai cũ; kiểm tra PE32+ x86-64 từng EXE; gói `UtilityRebuild-v0.7.34.zip` kiểm chứng testzip + MD5 từng entry khớp thư mục `drop_v0.7.34`. **Chưa test thực địa** — ca test ưu tiên: cài mới bằng bản .34, kỳ vọng 7/7 ứng dụng xong và tin Telegram hoàn tất về điện thoại.

## v0.7.35 (2026-12-03) — Gộp hai nhánh .34 + nạp cấu hình QR chạy đầu-cuối phía relay — BRANCH final

- **Gộp nhánh (merge `0d7161c`):** hai line cùng mang nhãn v0.7.34 hợp nhất **không xung đột** (chạm các file rời nhau): line PC (commit `8bb1a54` "Improve QR popup and add UI skill" — `qsu_common::qr` viết lại phần popup: vẽ theo tỉ lệ kích thước client thật, tương thích mọi mức DPI, quản lý vòng đời cửa sổ QR chặt hơn; thêm `.agents/skills/gf-ui/`) + line máy chủ (`bd2dc3e`/`b23ae17` — sửa danh mục ứng dụng hậu cài của .34). Từ bản này chỉ còn MỘT line duy nhất: v0.7.35 chứa cả hai.
- **Hợp đồng QR phía wizard (có từ v0.7.29, nay mới có đầu relay):** mã QR mã hoá URL `{relay}/pair?code=QSU-XXXXXX&machine=<tên máy>` (mã phiên = `QSU_` + 6 ký tự, sinh một lần cho mỗi phiên wizard, chỉ giữ trong RAM); wizard lấy cấu hình bằng `POST {relay}/pair-poll` thân `{"code": ...}` và đọc các trường `telegramBotToken`, `telegramChatId`, `zaloRelaySecret`, `onceToken` — mọi trường rỗng nghĩa là điện thoại chưa gửi.
- **Relay (ngoài repo — `src/notify/notify-server.js` của zalo-personal-bot trên server nội bộ, đã triển khai 2026-12-03):** bổ sung `GET /pair` (trang điện thoại nạp cấu hình, tự chứa hoàn toàn, không tài nguyên ngoài), `POST /pair` (nhận cấu hình theo mã phiên; nếu `zaloRelaySecret` gửi lên khớp secret của relay thì relay **tự cấp one-time token** bằng đúng cơ chế `/notify-register` để wizard nhận đủ bộ), `POST /pair-poll` (chưa có cấu hình → `ok:true` + mọi trường rỗng; đã có → giao **đúng một lần** rồi xoá phiên). Phiên sống 15 phút, chỉ nằm trong RAM; log không ghi bất kỳ giá trị bí mật nào. Trước khi thay đã sao lưu `notify-server.js.bak-20261203-143633` cạnh file gốc; `node --check` đạt; đã restart `zalo-personal-bot.service`.
- **Kiểm chứng relay (2026-12-03, chạy thật trên server):** service `active`; `GET /health` trả ok; vòng tròn đầy đủ: mở trang `/pair` → poll khi chưa gửi (trường rỗng) → `POST /pair` → poll nhận đủ các trường → poll lần hai rỗng (giao một lần); ca secret đúng → `onceToken` tự cấp dài 48 ký tự hex; mã sai định dạng → HTTP 400.
- **Kiểm chứng gói:** build release sạch; 11 EXE đều PE32+ x86-64; cả 4 binary nhúng `PostInstall.ps1` vẫn chứa 2 hash đúng của .34 và không còn mảnh hash sai cũ; gói `UtilityRebuild-v0.7.35.zip` (12.314.928 byte) kiểm chứng testzip + MD5 từng entry khớp thư mục `drop_v0.7.35`, tập entry giống hệt gói .34. **Chưa test thực địa** — ca test ưu tiên: (1) cài mới bằng bản .35, kỳ vọng 7/7 ứng dụng xong + tin Telegram hoàn tất (ca còn treo từ .34); (2) quét QR nạp cấu hình bằng điện thoại thật: tab Thông báo → "QR Liên kết / Nạp từ ĐT" → điện thoại gửi cấu hình → "Nhận cấu hình QR" tự điền đúng các ô.

## v0.7.36 (2026-12-03) — Sửa 2 lỗi thực địa khi cài từ USB boot: chuỗi tìm boot.sdi hụt trên WinPE ngoại + tên tài khoản SYSTEM — BRANCH final

- **Bằng chứng thực địa (ca cài từ USB Anhdv Boot trên máy Toshiba hai đĩa — HDD TOSHIBA DT01ACA050 + SSD GIGABYTE 111,8 GB, 2026-12-03):**
  - **boot.sdi:** hai lượt staging liên tiếp nổ lỗi "Không tìm thấy boot.sdi — Đã thử 5 vị trí". ISO tiny bị lược `sources\boot.sdi`; wizard chạy trong WinPE ngoại nên ổ X: không có `\Windows\Boot\DVD` như Windows thật và cũng không có `Recovery\WindowsRE` — cả 5 vị trí cũ đều hụt. Lỗi nổ TRƯỚC mọi thao tác phá huỷ (đúng thiết kế), nhưng ca cài chỉ đi tiếp được nếu chép tay `boot.sdi` từ một ISO gốc vào `X:\Windows\Boot\DVD\EFI` — đúng kiểu thao tác tay mà bộ công cụ phải loại bỏ.
  - **Tên tài khoản SYSTEM:** ô "Tài khoản quản trị" được nạp sẵn từ `%USERNAME%` — trong WinPE giá trị đó là `SYSTEM`. Tên này Windows cấm đặt cho tài khoản cục bộ: nếu staging lọt, autounattend sẽ cố tạo LocalAccount `SYSTEM` và bản Windows mới không có admin nào để đăng nhập (AutoLogon cũng trượt). Lỗi được bắt ngay trong buổi test từ ảnh chụp màn hình anh Khoa gửi — lượt staging đó bị dừng và làm lại trước khi máy reboot.
- **Sửa 1 — chuỗi tìm boot.sdi (`stage_boot_sdi`, `cai_dat_win`):** chèn một bậc mới NGAY SAU hai vị trí trong ISO và TRƯỚC các vị trí của Windows đang chạy: quét mọi ổ cố định còn lại bằng `sys::list_fixed_drives()` (cùng đường liệt kê của bước tiền đề), bỏ qua ký tự ổ OS đang chạy (đã có bậc riêng), với mỗi ổ thử `<ổ>:\Windows\Boot\DVD\EFI\boot.sdi` và `<ổ>:\Windows\Boot\DVD\PCAT\boot.sdi` — biến thể theo firmware trước, nhất quán với logic thứ tự sẵn có. Một bản Windows đã cài trên đĩa khác (ví dụ bản vừa cài xong ở đĩa thứ hai trong ca test hai lượt) luôn mang các file này. Nhãn log dạng "Windows trên ổ E: — biến thể UEFI"; mọi vị trí đã thử vẫn được ghi log và liệt kê đầy đủ trong thông báo lỗi (số vị trí tự tăng theo số ổ); kiểm chứng sau copy giữ nguyên; `register_bcd` và mọi bước phía sau không đổi. Thứ tự cuối: (1) `sources\boot.sdi` trong ISO → (2) `\boot.sdi` gốc ISO → (3) `Boot\DVD` trên từng ổ cố định khác → (4) `Boot\DVD` của Windows đang chạy (2 biến thể) → (5) WinRE của Windows đang chạy. Dòng thuyết minh `[Cơ chế]` trong log cài đặt đã cập nhật theo chuỗi mới.
- **Sửa 2 — tên tài khoản admin (`cai_dat_win`):** helper mới `valid_admin_user()`: trim hai đầu; rỗng hoặc dài quá 20 ký tự = không hợp lệ; trùng (không phân biệt hoa/thường) một trong `SYSTEM`, `LOCAL SERVICE`, `NETWORK SERVICE`, `ANONYMOUS LOGON`, `EVERYONE`, `CREATOR OWNER`, `NT AUTHORITY` = không hợp lệ; chứa ký tự cấm `/\[]:;|=,+*?<>` = không hợp lệ. `Administrator` vẫn HỢP LỆ (nhắm tài khoản built-in) nên không bị chặn. Áp dụng ở hai nơi: (a) nạp sẵn ô tài khoản — `%USERNAME%` chỉ được dùng khi qua `valid_admin_user()`, không hợp lệ thì rơi về `Admin`; (b) staging — ngay sau kiểm tra rỗng sẵn có, tên không hợp lệ bị chặn bằng `error_box` tiếng Việt nêu rõ lý do và gợi ý tên khác. Kèm 3 unit test trong `cai_dat_win` (tên hệ thống bị chặn kể cả khác hoa/thường và có khoảng trắng hai đầu; tên thường + `Administrator` + đúng 20 ký tự qua; ký tự cấm + 21 ký tự bị chặn).
- **Kiểm chứng:** build release sạch (0 lỗi, 0 cảnh báo do mình tạo); test target `cai_dat_win` và `qsu_common` biên dịch đạt dưới target Windows — binary test là PE Windows nên không chạy trên VM Linux (cùng giới hạn như .33/.34), các khẳng định của `valid_admin_user` đã đối chiếu bằng bản sao logic trực tiếp và đạt toàn bộ; 11 EXE đều PE32+ x86-64; cả 4 binary nhúng `PostInstall.ps1` vẫn chứa 2 hash đúng của .34 và không còn mảnh hash sai cũ; chuỗi nhãn boot.sdi mới + nội dung thông báo chặn tài khoản xác nhận có mặt trong `CaiDatWinTuDong.exe`; gói `UtilityRebuild-v0.7.36.zip` (12.266.352 byte) kiểm chứng testzip + MD5 từng entry khớp thư mục `drop_v0.7.36`, tập entry giống hệt gói .35. **Chưa test thực địa** — ca test ưu tiên: (1) cài từ USB Anhdv bằng ISO tiny trên máy hai đĩa, kỳ vọng qua bước boot.sdi mà không chép tay; (2) cài mới kỳ vọng 7/7 ứng dụng hậu cài + tin Telegram hoàn tất (ca còn treo từ .34/.35); (3) để ô tài khoản là `SYSTEM` — wizard phải chặn ngay tại staging.

## v0.7.37 (2026-12-03) — Cài từ USB boot: đăng ký BCD bằng /store vào ESP của đĩa trong + chặn QR khi thiếu cấu hình — BRANCH final

- **Bằng chứng thực địa (nối tiếp ca cài từ USB Anhdv Boot trên máy Toshiba hai đĩa, 2026-12-03):**
  - **Đăng ký BCD:** lượt staging chạy wizard từ WinPE của USB đi qua được bước boot.sdi (nhờ chuỗi tìm mở rộng của v0.7.36) nhưng nổ ở bước "Đăng ký BCD boot vào WinPE...": `bcdedit /create /d QSU WinPE Ramdisk /device` thất bại mã 1 — "The system cannot find the file specified". Nguyên nhân: `register_bcd` chạy `bcdedit` trần, tức ghi vào store của HỆ ĐANG CHẠY; khi wizard chạy trên Windows thật của máy đích thì đó là store đúng (ESP của đĩa trong), nhưng trong WinPE ngoại thì store hệ thống thuộc chuỗi boot của USB — bcdedit không mở được, và dù mở được thì entry cũng rơi vào nhầm store (rút USB là mất đường vào WinPE đã stage). Cùng họ "giả định máy chủ" với lỗi boot.sdi của .36: cơ chế staging được thiết kế cho wizard chạy trên Windows thật, các ca chạy từ WinPE ngoại lần lượt vấp từng giả định.
  - **QR thiếu cấu hình:** ở tab Thông báo, bấm "Hiện QR Telegram" khi ô Bot Token đang trống → `telegram_get_bot_username` rơi về bot mặc định `@gfwin_bot`, kỹ thuật viên quét vào nhầm bot, bấm Start ở đó rồi quay lại "Lấy Chat ID" bằng token của bot mình thì không bao giờ khớp — không lưu được gì. Bấm QR Zalo khi ô Relay URL đang trống → `relay_pair_qr_url` rơi về link `zalo.me` chung chung, quét chỉ mở thẳng Zalo trên điện thoại, không chạm được trang `/pair` của relay. Cả hai đều là lỗi cấu hình đầu vào nhưng wizard lặng lẽ sinh mã vô dụng thay vì báo.
- **Sửa 1 — store BCD tường minh khi chạy trong WinPE (`qsu_common::sys` + `register_bcd` trong `cai_dat_win`):**
  - Nhận diện WinPE bằng helper mới `sys::running_in_winpe()`: kiểm tra khoá registry `HKLM\SYSTEM\CurrentControlSet\Control\MiniNT` (khoá do nhân WinPE tự tạo, không tồn tại trên Windows đã cài) — chọn tín hiệu này thay vì heuristic ký tự ổ X: vì cả hai chiều của heuristic đều có thể sai (ổ WinPE có thể ánh xạ khác X:, Windows thật vẫn có thể nằm trên X:).
  - Hàm mới `winpe_bcd_store` (cạnh `register_bcd`): không ở trong WinPE → `None`, `register_bcd` giữ NGUYÊN hành vi cũ (bcdedit trần, store hệ thống) cho luồng cài từ xa đã kiểm chứng thực địa. Ở trong WinPE → quét các ổ cố định (cùng đường liệt kê của tiền đề; bỏ qua ổ OS đang chạy và ổ Data), ổ có `\Windows\System32\winload.efi`/`winload.exe` được coi là volume Windows thật; lấy số đĩa vật lý chứa volume qua IOCTL extents; trên CHÍNH đĩa đó tìm phân vùng EFI System, thiếu ký tự ổ thì tự gán bằng `disk::ensure_boot_letter` (cùng cơ chế chốt boot của engine, ưu tiên S:); chỉ nhận khi file `<ESP>:\EFI\Microsoft\Boot\BCD` tồn tại thật, và ghi log rõ store đã chọn + lý do. Đĩa đến từ liệt kê dự phòng (`from_fallback`) bị bỏ qua vì danh sách phân vùng của nó có thể thiếu đúng phân vùng EFI. Nhánh Legacy/MBR: store ở `\Boot\BCD` trên phân vùng System của cùng đĩa, không có thì trên chính volume Windows.
  - MỌI lệnh `bcdedit` trong `register_bcd` đều đi qua tiền tố `/store <path>` khi có store đích: các lệnh `/create`, `/set`, `/bootsequence` và dump `/enum all` kiểm chứng (qua closure `run` dùng chung với `verify_bcd`), kể cả lệnh enum đối chiếu `{fwbootmgr}` vốn gọi `run_capture` trực tiếp — đã nối lại qua cùng tiền tố. Không xác định được store an toàn → `Err` chặn staging ngay tại bước đăng ký BCD (84%), trước mọi thao tác phá huỷ. `stage.json` vẫn ghi loader GUID như cũ: post-install dọn entry trong Windows mới đối chiếu với store hệ thống của chính nó — cùng một ESP store vừa ghi.
- **Sửa 2 — chặn QR khi thiếu cấu hình (tầng UI của wizard, không đổi ngữ nghĩa `notify.rs`):** `on_notify_tg_qr`: ô Bot Token trống → `error_box` giải thích mã QR sẽ trỏ tới bot mặc định `@gfwin_bot` thay vì bot của mình (tên bot lấy từ hằng `DEFAULT_TELEGRAM_BOT_USERNAME`, không chép cứng) + dòng trạng thái nhắc nhập token, và KHÔNG sinh QR. `on_notify_zalo_qr`: ô Relay URL trống → `error_box` giải thích bắt buộc phải có Relay URL (mã sẽ rơi về link `zalo.me` vô dụng) + dòng trạng thái, và KHÔNG sinh QR.
- **Kiểm chứng:** build release sạch (0 lỗi, không cảnh báo mới); test target `cai_dat_win` + `qsu_common` biên dịch đạt dưới target Windows (binary test là PE Windows nên không chạy trên VM Linux — cùng giới hạn như .33/.34/.36); 11 EXE đều PE32+ x86-64; cả 4 binary nhúng `PostInstall.ps1` vẫn chứa 2 hash đúng của .34 (mỗi hash 1 hit) và 0 hit mảnh hash sai cũ; chuỗi `MiniNT` + nội dung chặn QR xác nhận có mặt trong `CaiDatWinTuDong.exe`; gói `UtilityRebuild-v0.7.37.zip` (12.331.946 byte) kiểm chứng testzip + tập entry giống hệt gói .36 (18 entry) + MD5 từng entry khớp thư mục `drop_v0.7.37`. **Chưa test thực địa** — ca test ưu tiên: (1) chạy wizard từ USB Anhdv trên máy hai đĩa có sẵn một bản Windows trên đĩa trong — kỳ vọng qua bước đăng ký BCD, log ghi rõ store đã chọn trên ESP của đĩa trong, lần khởi động kế tiếp boot vào WinPE đã stage; (2) cài mới kỳ vọng 7/7 ứng dụng hậu cài + tin Telegram hoàn tất (ca còn treo từ .34/.35); (3) tab Thông báo: để trống Bot Token / Relay URL rồi bấm hai nút QR — wizard phải báo lỗi và không hiện QR.

## v0.7.38 (2026-12-03) — Module Cài Đặt Win=WinPE mở lên mà không bấm được gì: diskpart treo trong lượt liệt kê mở đầu — BRANCH final

- **Báo cáo thực địa (2026-12-03, ngay sau khi đóng gói .37):** trong WinPE của USB Anhdv, module "Cài Windows trong WinPE" (`CaiDatWinWinPE`) mở lên bình thường nhưng KHÔNG nút nào bấm được — anh báo "chưa bấm gì được" và yêu cầu sửa.
- **Nguyên nhân gốc (đọc từ code, chuỗi chứng cứ khép kín):**
  - `main()` của module gọi `spawn_enumerate` ngay khi khởi động; hàm này đặt `shared.busy = true` TRƯỚC khi chạy luồng nền, và `set_busy_ui` khoá CẢ 8 nút hành động (Chọn file, Nạp nguồn, Quét lại ổ đĩa, Duyệt driver, Bắt đầu cài, Xác nhận format, Chuẩn bị, Quét lại ở khung Chuẩn bị) theo `!busy` — nút chỉ mở khi luồng liệt kê kết thúc, nhả `busy` và gửi Notice cho `refresh()`. Ngay cả nút "Quét lại ổ đĩa" cũng nằm trong nhóm bị khoá, nên kẹt là kẹt hẳn, không có đường tự cứu trong giao diện.
  - Luồng liệt kê chạy: `enumerate_volumes()` (Win32 thuần — nhanh, không phụ thuộc dịch vụ) → `cross_check()` → `disk::list_physical_disks()`. Bước ĐẦU TIÊN của `cross_check` là `diskpart_list_volume()` gọi `cmd::run_capture("diskpart", ...)` — mà `run_capture` là `Command::output()` chờ KHÔNG GIỚI HẠN tới khi tiến trình con tự thoát.
  - `diskpart` phụ thuộc dịch vụ Virtual Disk (VDS); trên các ảnh WinPE rút gọn/mod (họ Anhdv/BHT) dịch vụ này bị tắt hoặc không khởi động nổi, diskpart chờ vô hạn ở lần chạy đầu. Bước đối chiếu này vốn được thiết kế THUẦN PHỤ TRỢ (chú thích trong chính code: "Không phân tích được thì bỏ qua — số liệu Win32 vẫn là chuẩn") nhưng lại nằm trên đường tới hạn của lượt liệt kê mở đầu với một lệnh chờ không giới hạn — liệt kê không bao giờ kết thúc → `busy` không bao giờ nhả → cửa sổ mở với mọi control chết, dòng trạng thái dừng ở "Đang liệt kê phân vùng (Win32 + đối chiếu diskpart/vol)...".
  - Chứng cứ phân biệt với các nghi phạm khác: cùng phiên WinPE đó, wizard liệt kê ổ/đĩa bình thường (ảnh chụp của anh: cả hai đĩa kèm serial hiện đủ) — đường liệt kê của wizard (Win32 + IOCTL, serial đọc được qua IOCTL nên đường dự phòng không kích hoạt) KHÔNG chạy diskpart trên đường tới hạn; điểm khác biệt duy nhất của module là lệnh diskpart đối chiếu vô điều kiện ngay đầu lượt liệt kê. Cùng họ lỗi còn hai điểm chờ không giới hạn nữa trong `enumerate_disks`: hai đường dự phòng `merge_powershell_disks` / `merge_diskpart_disks` (chỉ kích hoạt khi IOCTL thiếu đĩa/serial — PowerShell trong WinPE không tồn tại nên thoát lỗi ngay, nhưng diskpart dự phòng sẽ treo y hệt nếu được gọi).
- **Sửa (tối thiểu, đúng điểm gốc — không thiết kế lại module):**
  - `qsu_common::cmd`: thêm `run_capture_timeout(program, args, timeout)` — spawn với stdout/stderr pipe, hai luồng hút output riêng (tránh deadlock khi pipe đầy như `run_streaming`), thăm `try_wait` mỗi 50 ms; quá hạn thì `kill()` + thu dọn và trả `Err` loại `TimedOut` kèm thông điệp tiếng Việt. `run_capture`/`run_logged`/`run_streaming` giữ nguyên cho mọi lệnh nghiệp vụ khác.
  - Đổi 4 điểm gọi trên đường liệt kê sang bản có giới hạn: `diskpart_list_volume` của module (20 giây — quá hạn coi như không đối chiếu được, đúng ngữ nghĩa bỏ-qua sẵn có), `vol_serial_of` của module (5 giây), `merge_powershell_disks` trong `disk.rs` (30 giây), `run_diskpart_script` trong `disk.rs` (20 giây — hàm này CHỈ phục vụ `merge_diskpart_disks` của bước liệt kê, đã kiểm tra toàn bộ caller). Nhờ nằm ở `qsu_common`, giới hạn này bảo vệ luôn lượt liệt kê của wizard và của engine `WinPEInstall` (engine cũng liệt kê đĩa trong WinPE bằng cùng hàm).
  - Không đổi: cơ chế khoá nút theo `busy` (đúng thiết kế — vấn đề là luồng nền không kết thúc, không phải cơ chế khoá), mọi bước cài đặt, và mọi lệnh diskpart ở các bước phá huỷ (vẫn qua `run_logged` không giới hạn như trước — các bước đó chạy khi dịch vụ đã được chính thao tác trước đánh thức và có log trực tiếp giám sát).
- **Kiểm chứng:** build release sạch; test target `cai_dat_win_winpe` + `qsu_common` biên dịch đạt (binary test là PE Windows, không chạy trên VM Linux — cùng giới hạn các bản trước); 11 EXE đều PE32+ x86-64; hash đúng của danh mục .34 vẫn nhúng trong binary (kiểm tại `CaiDatWinWinPE.exe`: 1 hit; mảnh hash sai cũ: 0 hit toàn gói); gói `UtilityRebuild-v0.7.38.zip` (12.394.303 byte) kiểm chứng testzip + tập entry giống hệt gói .37 (18 entry) + MD5 từng entry khớp thư mục `drop_v0.7.38`. **Chưa test thực địa** — ca test quyết định: mở lại module ngay trong WinPE của USB Anhdv đã lỗi — kỳ vọng danh sách phân vùng/đĩa hiện ra và mọi nút bấm được (xấu nhất chờ thêm tối đa ~20 giây nếu diskpart của WinPE đó vẫn treo; log/trạng thái sẽ ghi đối chiếu bị bỏ qua); qua được thì chạy thử một lượt cài tương tác (chọn ISO + phân vùng đích) tới nút Khởi động lại. Các ca còn treo của .36/.37 giữ nguyên (staging USB qua bước BCD; cài mới 7/7 ứng dụng + Telegram; hai nút QR khi trống cấu hình).

## v0.7.39 (2026-12-04) — Wizard tự sinh Telegram.json + trình tự hoàn tất hậu cài: xoá cache → log chốt → gửi báo hoàn tất — BRANCH final

- **Bằng chứng thực địa (ca cài khoa-2, 2026-12-04):** cài CORE giữ nguyên phân vùng xong xuôi, PostInstall chạy trọn (ứng dụng đủ, log/status khép ở 10:24) nhưng KHÔNG có tin hoàn tất nào về Telegram/Zalo. Đối chiếu thư mục `C:\ProgramData\QSU` trên máy mới: có `Telegram.ps1` nhưng **không có `Telegram.json`**, cũng không có `RelayNotify.json`. Anh Khoa chốt vấn đề ở tầng thiết kế: cơ chế cũ đòi một file cấu hình do người chạy script tạo tay — không hợp logic máy người dùng cuối không biết code.
- **Nguyên nhân gốc (đọc từ code, chuỗi khép kín):**
  - `telegram.ps1` (hàm `Send-SetupNotification`) đọc cấu hình từ `Telegram.json` cạnh nó; thiếu file thì ghi log `Telegram not configured` rồi trả về "xong" — bỏ qua lặng lẽ: không gửi, không outbox, không thử lại.
  - File đó chỉ tới được máy mới qua đường SAO CHÉP: wizard lúc staging gọi `copy_host_telegram_config` — chỉ chép khi đã có sẵn một `Telegram.json` cạnh .exe của wizard hoặc trong `C:\ProgramData\QSU` của máy chạy wizard (file do script `packaging/configure-telegram.ps1` tạo tay từ trước). Không có sẵn → trả `Ok(false)`, không lỗi, không cảnh báo; engine trong WinPE chép tiếp từ staging cũng lặng lẽ không có gì để chép.
  - Trong khi đó wizard GỬI ĐƯỢC tin thử và tin BẮT ĐẦU vì nó dùng `telegram_bot_token`/`telegram_chat_id` trong settings của chính nó — hai kho cấu hình tách rời, kho thứ hai (file) là điểm gãy duy nhất của chuỗi báo hoàn tất. Ca này wizard chạy từ USB nên file không đi kèm.
- **Sửa 1 — wizard tự sinh Telegram.json (`qsu_common::post_install` + staging của `cai_dat_win`):**
  - Helper mới `write_telegram_config(destination, bot_token, chat_id)`: kiểm định dạng bằng `valid_telegram_config` (hàm thuần, CÙNG quy tắc với bộ lọc trong `telegram.ps1`: token `^\d+:[A-Za-z0-9_-]+$`, chat_id `^-?\d+$` — wizard chỉ sinh file khi cấu hình qua đúng bộ lọc phía PowerShell sẽ áp); ghi JSON `{bot_token, chat_id}` với cùng kỷ luật ACL của đường sao chép (tạo file rỗng → icacls khoá SYSTEM + Administrators → mới ghi byte cấu hình).
  - Staging: khi `notify_enabled`, ưu tiên SINH file từ settings của wizard (log ghi rõ "đã sinh Telegram.json…"); sinh không được (settings trống/không hợp lệ) mới rơi về `copy_host_telegram_config` như trước; cả hai đều không có → dòng **CẢNH BÁO** trong log staging nêu rõ máy mới sẽ không gửi tin hoàn tất (trước đây lặng lẽ tuyệt đối). Lỗi I/O/ACL vẫn `fail` staging như cũ. Chuẩn bị Telegram.json nay đi theo cùng công tắc `notify_enabled` như mọi sản phẩm thông báo khác (tin BẮT ĐẦU, token relay) — đường sao chép vô điều kiện trước đây là điểm lệch duy nhất.
  - Kèm unit test `telegram_config_validation_matches_ps1_rules` (token/chat hợp lệ, chat nhóm âm, trim khoảng trắng; các dạng hỏng: trống, thiếu `:`, ký tự lạ, chat không phải số).
- **Sửa 2 — trình tự hoàn tất trong `post_install.ps1` (theo đúng thứ tự anh chốt: cài xong hết → xoá cache → tạo log → gửi hoàn tất lên Tele/Zalo):** ở nhánh thành công trọn vẹn (không ứng dụng nào `failed`), thứ tự mới là: (1) xoá toàn bộ nội dung cache bộ cài đã tải `$script:Cache` (`ProgramData\QSU\Installers`) + log `Installer cache cleared after completion`; (2) ghi dòng log chốt `All applications processed…`; (3) gửi báo hoàn tất qua `Send-SetupNotification` (Telegram) và `Send-RelaySetupNotification` (Zalo relay) như cũ; (4) huỷ task thử lại khi Telegram đã nhận như cũ. An toàn: outbox Telegram và `PostInstall-status.json` nằm ở thư mục gốc QSU (không thuộc cache); ứng dụng cài tay đã giải nén sẵn vào `Manual\<Id>` từ trước nên xoá cache không mất gì; nhánh còn ứng dụng lỗi KHÔNG xoá cache (lượt thử lại vẫn cần bộ cài đã tải).
- **Không đổi:** định dạng Telegram.json và bộ lọc phía `telegram.ps1`; cơ chế outbox/thử lại 12 lần; đường relay (RelayNotify.json do engine ghi từ stage.json như cũ — phía Zalo vẫn phụ thuộc relay nội bộ tới được từ máy mới, theo đúng phân định "Zalo nội bộ, Telegram ra public"); module CaiDatWinWinPE chưa áp dụng helper sinh file (phạm vi bản này là luồng wizard đã lỗi thực địa).
- **Kiểm chứng:** build release sạch (0 lỗi, 0 cảnh báo do mình tạo); test target `qsu_common` + `cai_dat_win` biên dịch đạt (binary test là PE Windows, không chạy trên VM Linux — cùng giới hạn các bản trước); riêng logic `valid_telegram_config` đã trích nguyên văn chạy kiểm chứng native trên VM: toàn bộ khẳng định của unit test đạt (`ALL ASSERTIONS PASSED`); 11 EXE đều PE32+ x86-64; chuỗi log staging mới có mặt trong `CaiDatWinTuDong.exe` (1 hit), chuỗi `Installer cache cleared` có mặt trong các binary nhúng `PostInstall.ps1`; gói `UtilityRebuild-v0.7.39.zip` kiểm chứng testzip + MD5 từng entry khớp thư mục `drop_v0.7.39` (tập entry giống hệt gói .38, 15 file). **Chưa test thực địa** — ca test quyết định: cài mới bằng wizard có sẵn cấu hình Telegram ở tab Thông báo → kỳ vọng log staging có dòng "đã sinh Telegram.json", máy mới tự gửi SETUP_COMPLETED về Telegram sau khi cài xong ứng dụng, thư mục Installers trống, PostInstall.log có dòng xoá cache. Các ca còn treo của .37/.38 giữ nguyên.

## v0.7.40 (2026-12-04) — Bỏ tự điền tài khoản từ %USERNAME% của máy chạy wizard: ô tài khoản luôn khởi đầu "Admin" — BRANCH final

- **Bằng chứng thực địa (hai ca cùng ngày 2026-12-04):** ca máy "khoa-2" (buổi sáng, cài CORE giữ phân vùng) và ca máy "demo" (buổi trưa, cài CORE xoá đĩa) đều ra máy mới với tài khoản **`licen`** — trong khi người cài chỉ đặt tên máy là "khoa"/"demo" và khẳng định rõ "không tự đặt licen. Mà là demo". Hệ quả nối tiếp: ca khoa-2 remote trượt vì đăng nhập bằng tên máy; ca demo khựng ở màn hình đăng nhập (AutoLogon 1 lượt đã tiêu ở phiên đầu, máy reboot giữa chừng trong lúc hậu cài) và mất Tailscale từ 11:14, tin SETUP_COMPLETED không về — phần khựng đó là do tài khoản không ai ngờ tới cộng với cửa sổ đăng nhập đầu, được ghi nhận riêng; bản này chỉ xử lý gốc tài khoản.
- **Nguyên nhân gốc (đọc từ code):** ô tài khoản `inp_user` của wizard chỉ có đúng một chỗ ghi ngoài thao tác gõ tay: bước tự điền sau khi quét hệ thống (thêm ở v0.7.36) — ô trống thì nạp `%USERNAME%` của **máy đang chạy wizard** (không hợp lệ mới rơi về "Admin"). Máy chạy wizard trong cả hai ca có user hiện tại tên "licen" (dấu tích một ca cài trước trên chính máy test đó) → ô tài khoản lặng lẽ thành "licen"; staging đọc nguyên văn ô này (`inp_user.text()` → `plan.admin_user` → `build_unattend` → `<LocalAccount><Name>`) nên máy đích nhận tài khoản "licen". Không có đường settings.json nào khác ghi vào ô này.
- **Sửa:** bỏ hẳn nguồn `%USERNAME%` khỏi bước tự điền trong `cai_dat_win`: ô tài khoản nay luôn khởi đầu **"Admin"** — cố định, giống nhau trên mọi máy chạy wizard, không phụ thuộc user của máy chủ. Muốn tài khoản khác thì gõ thẳng vào ô; staging vẫn chặn cứng tên không hợp lệ bằng `valid_admin_user` như cũ. Ô tên máy (tự điền tên máy hiện tại) giữ nguyên — không thuộc khiếm khuyết này. Module `CaiDatWinWinPE` không có cơ chế tự điền %USERNAME% (đã đối chiếu source) — không đụng.
- **Không đổi:** cấu trúc unattend, AutoLogon, cơ chế hậu cài/Telegram của v0.7.39; ca khựng "reboot trong cửa sổ đăng nhập đầu làm đứt chuỗi zero-touch" (LogonCount = 1) là vấn đề riêng, chưa thuộc phạm vi bản này.
- **Kiểm chứng:** build release sạch (chỉ `cai_dat_win` biên dịch lại, 0 lỗi); test target toàn workspace biên dịch đạt (binary test là PE Windows, không chạy trên VM Linux — cùng giới hạn các bản trước); 11 EXE đều PE32+ x86-64; gói `UtilityRebuild-v0.7.40.zip` (12.403.566 byte) kiểm chứng testzip + MD5 từng entry khớp thư mục `drop_v0.7.40` (tập entry giống hệt gói .39, 15 file). **Chưa test thực địa** — ca test quyết định: mở wizard trên máy chủ bất kỳ → ô Tài khoản phải hiện sẵn "Admin" (không phải tên user của máy chủ); gõ một tài khoản tuỳ ý rồi cài → máy mới phải có đúng tài khoản đã gõ và remote vào được bằng tài khoản đó. Ca test .39 (tin SETUP_COMPLETED + xoá cache) vẫn còn treo chờ ca cài trọn vẹn.

## v0.7.41 (2026-12-04) — Wizard mở là dùng ngay: bỏ quét hệ thống lúc khởi động, quét chạy theo nhu cầu — BRANCH final

- **Yêu cầu thực địa (2026-12-04):** anh Khoa: "Tools khi khởi chạy bỏ qua hết các tiến trình, không kiểm tra update. Tôi thấy khởi động lên từng bước" — mỗi lần mở wizard là phải xem nó chạy từng bước kiểm tra mới dùng được.
- **Đối chiếu code:** wizard KHÔNG có cơ chế tự kiểm tra cập nhật ở bất cứ đâu (đã rà toàn bộ source wizard + launcher + qsu_common: không check update, không gọi mạng lúc khởi động; fetch catalogue ISO chỉ chạy khi bấm nút ở tab Nguồn). Thứ chạy "từng bước" lúc mở wizard là **lượt quét tiền đề** mà `main()` kích hoạt vô điều kiện ngay sau khi dựng giao diện: liệt kê đĩa kèm chẩn đoán từng dòng, dò firmware hai API, kiểm BitLocker ổ OS, trạng thái nguồn, key OEM, ổ Data theo marker — xong lại nối tiếp **quét ISO trên mọi ổ cố định**. Mở wizard chỉ để cấu hình thông báo/QR cũng phải trả đủ chi phí này.
- **Sửa (`cai_dat_win`):** `main()` không còn gọi `spawn_preflight` lúc khởi động — cửa sổ mở, ghi một dòng "Sẵn sàng", dùng ngay. Thêm `ensure_preflight(app, force)` + cờ `Model.scan_running` (hạ cờ trong `on_preflight` khi kết quả về): quét kích hoạt tại đúng hai điểm có nhu cầu thật — (1) `start_edition_load` khi chọn ISO để cài (force=false: chỉ quét khi chưa có kết quả; chạy song song với đọc phiên bản), (2) nút "Quét lại" (force=true: luôn quét lại, trừ khi đang có lượt chạy dở). Mọi bất biến giữ nguyên: nút TIẾN HÀNH vẫn chỉ bật khi `preflight.is_some() && editions không rỗng && !running`; dữ liệu staging vẫn là kết quả quét đầy đủ như trước — chỉ đổi THỜI ĐIỂM chạy quét, không bỏ bước kiểm tra nào khỏi luồng cài.
- **Không đổi:** nội dung lượt quét tiền đề, chuỗi quét ISO sau quét (vẫn nối tiếp trong `on_preflight`), module WinPE và engine.
- **Kiểm chứng:** build release sạch (chỉ `cai_dat_win` biên dịch lại, 0 lỗi); test target toàn workspace biên dịch đạt (binary test là PE Windows, không chạy trên VM Linux — cùng giới hạn các bản trước); 11 EXE đều PE32+ x86-64; chuỗi log khởi động mới "Wizard không quét hệ thống lúc khởi động" có mặt trong `CaiDatWinTuDong.exe` (1 hit); gói `UtilityRebuild-v0.7.41.zip` (12.404.320 byte) kiểm chứng testzip + MD5 từng entry khớp thư mục `drop_v0.7.41` (tập entry giống hệt gói .40, 15 file). **Chưa test thực địa** — ca test quyết định: mở wizard → cửa sổ dùng ngay, log chỉ có dòng "Sẵn sàng", tab Thông báo thao tác được liền; chọn ISO → lượt quét + đọc phiên bản chạy, nút TIẾN HÀNH bật sau khi cả hai xong. Các ca còn treo của .39/.40 giữ nguyên.

## v0.7.42 (2026-12-04) — Tắt hẳn Windows Update trên máy mới ngay từ WinPE (registry offline, trước lần boot đầu) — BRANCH final

- **Yêu cầu thực địa (2026-12-04):** anh Khoa quan sát ca cài: ảnh bung 100% → restart → bản Windows mới boot lên chạy các bước, trong đó **có Windows Update tự chạy** — hỏi "bỏ qua cơ chế update này được không". Anh chốt phương án: **"Tắt hẳn, kỹ thuật chủ động bật khi cần"** (không tự bật lại sau cài).
- **Mối liên hệ ca demo:** mốc máy demo mất Tailscale ~11:14 giữa cửa sổ đăng nhập đầu — giả thuyết khớp nhất là Windows Update tự cài + khởi động lại giữa lúc hậu cài (chưa có log máy demo để khẳng định tuyệt đối; cơ chế + thời điểm khớp). Dù có phải thủ phạm ca đó hay không, update tự chạy trong cửa sổ hậu cài vẫn là rủi ro đứt chuỗi zero-touch có thật.
- **Sửa (`winpe_install` — engine dùng chung cho cả STANDARD + CORE):** hàm mới `disable_windows_update_offline` chạy ở pha 84% (sau bung ảnh + inject driver, trước finalize boot), dùng `reg.exe` của chính WinPE nạp hive offline của bản Windows mới và ghi hai lớp: (1) hive SOFTWARE — policy `HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU\NoAutoUpdate = 1`, đọc lại kiểm chứng `0x1` khi hive còn nạp; (2) hive SYSTEM — `Start = 4` (Disabled) cho `wuauserv`, `UsoSvc`, `WaaSMedicSvc` trên mọi ControlSet hiện có (001/002, dò tồn tại trước khi ghi) — Medic là dịch vụ chuyên tự sửa/bật lại Windows Update, tắt thiếu nó thì không bền. Xong việc luôn `reg unload`. Ghi từ WinPE nên update không có cơ hội chạy ở bất kỳ pha nào sau đó: bước kiểm tra update của OOBE, đăng nhập đầu, hậu cài.
- **Kỷ luật lỗi:** bước này là tuỳ chọn phụ — lỗi ở lớp nào thì log cài đặt ghi CẢNH BÁO nêu rõ phần xong/phần lỗi và **ca cài vẫn tiếp tục** (không return mã lỗi); log có dòng `[Cơ chế] Windows Update (v0.7.42): đã TẮT HẲN...` khi trọn vẹn để đối chiếu thực địa. Bật lại thủ công (ghi trong HUONG-DAN): xoá giá trị NoAutoUpdate + đặt lại Startup type cho ba dịch vụ.
- **Không đổi/không thuộc phạm vi:** module `CaiDatWinWinPE` (cài tương tác, kỹ thuật đứng cạnh máy) chưa áp cơ chế này — cùng cách phân phạm vi như v0.7.39; cơ chế AutoLogon 1 lượt (vấn đề riêng của ca demo) chưa sửa ở bản này.
- **Kiểm chứng:** build release sạch (chỉ `winpe_install` biên dịch lại, 0 lỗi); test target toàn workspace biên dịch đạt (binary test là PE Windows, không chạy trên VM Linux — cùng giới hạn các bản trước); 11 EXE đều PE32+ x86-64; chuỗi log `[Cơ chế] Windows Update (v0.7.42): đã TẮT HẲN...` có mặt trong `WinPEInstall.exe` (1 hit); gói `UtilityRebuild-v0.7.42.zip` (12.409.966 byte) kiểm chứng testzip + MD5 từng entry khớp thư mục `drop_v0.7.42` (tập entry giống hệt gói .41, 15 file). **Chưa test thực địa** — ca test quyết định: cài mới bằng wizard → log WinPE có dòng "đã TẮT HẲN"; máy lên desktop: Settings > Windows Update không tự kiểm tra, services.msc thấy wuauserv/UsoSvc/WaaSMedicSvc = Disabled; hậu cài chạy trọn không bị reboot chen ngang. Các ca còn treo của .39/.40/.41 giữ nguyên.

## v0.7.43 (2026-12-04) — Đóng dấu phiên bản (một hằng số chung), sửa cài VLC (đổi tên file đệm), cài thêm sremote cùng bước Tailscale — BRANCH final

- **Yêu cầu thực địa (2026-12-04):** ba việc chốt cùng ngày. (1) Ca máy "vila": bản build đang chạy phải suy luận gián tiếp từ giờ gửi tin Telegram vì tool và log đều không ghi version — anh chốt quy tắc §2b "sau này build nên ghi version trong tools và log". (2) Ca VLC trên máy "vila": bộ cài VLC báo "VLC appears to be running" — gốc rễ đã đối chứng thực địa: file đệm của hậu cài tên `VLC.exe` trùng tên tiến trình của chính bộ cài VideoLAN (nó tự nhận diện tiến trình đang chạy theo tên file), ở chế độ im lặng nó thoát 0 mà không cài gì; đổi tên file đệm là cài trọn. (3) Ca máy "nghe" (cài ảnh KulHunter LitePRO): ảnh Lite cắt RDP host và nuốt trigger tự chạy của unattend — anh chốt lúc 16:01 "Cài sremote chung Tailscale — đường remote khi không qua RDP" (chỉ đạo trực tiếp của anh sau khi đã được nêu rõ ranh giới cứng liên quan; AnyDesk anh bỏ, không đưa vào bản này).
- **Sửa 1 — đóng dấu phiên bản (`qsu_common` + `cai_dat_win` + `winpe_install` + `launcher` + `post_install.ps1`):** hằng số chung duy nhất `qsu_common::VERSION = "0.7.43"` đóng lên: tiêu đề cửa sổ wizard + dòng log đầu tiên của wizard ("Utility Rebuild v0.7.43 — wizard Cài Đặt Windows Tự Động."); chân màn hình tiến trình WinPE ("Utility Rebuild v0.7.43") + dòng log đầu tiên của engine ("=== WinPEInstall bắt đầu — Utility Rebuild v0.7.43 ===") — đồng thời banner console của engine hết mang chuỗi version chết "v0.7.30" mà dùng luôn hằng số; tiêu đề launcher (thanh tiêu đề + nhãn tiêu đề trong cửa sổ); dòng đầu log PostInstall (chuỗi tương ứng nằm trong `post_install.ps1` vì script chạy độc lập trên máy mới — sửa version thì sửa cả hai nơi, có ghi chú chéo ở cả hai file). Tab Tài liệu của wizard thêm mục 23 mô tả cơ chế này; `docs/co_che_v0.7.43.md` tạo mới (xem ghi chú kiểm chứng về dòng tài liệu co_che).
- **Sửa 2 — VLC (`qsu_common/src/post_install.ps1`):** mục VLC trong `Get-AppCatalogue`: `File='VLC.exe'` → `File='VLCSetup.exe'` — CHỈ tên file đệm; Url/Hash giữ nguyên, đường dẫn đã cài `VideoLAN\VLC\vlc.exe` trong Paths không đụng. Toàn file ps1 chỉ có đúng một tham chiếu tên file đệm này (đã grep kiểm chứng); các app khác không đổi.
- **Sửa 3 — sremote (`qsu_common::reentry`, sinh `Reentry.cmd`):** trong khối Tailscale (chỉ chạy khi có auth key như cũ), chèn khối 2a NGAY SAU hai khối cài Tailscale và TRƯỚC khối join `tailscale up`: glob `%ProgramData%\QSU\custom\*sremote*.msi` chạy `msiexec /i ... /quiet /norestart`, glob `*sremote*.exe` chạy `/quiet` — đúng mẫu bộ cài Tailscale, chỉ từ thư mục custom, KHÔNG tải gì lúc chạy. Trạng thái đi qua biến `SR_STATUS` và ghi thành dòng "SRemote: ..." trong `ReentryReport.txt` (cả hai bản ProgramData + ổ Data) cùng hai dòng RDP/Tailscale như cũ; chỉ có `*sremote*.zip` thì KHÔNG giải nén — báo cáo ghi rõ "tim thay file zip sremote trong custom nhung khong tu cai". Không có bước kiểm chứng sau cài cho sremote (không rõ đường dẫn/CLI của nó) — trạng thái chỉ ghi đã chạy bộ cài hay chưa, cùng kỷ luật với bước RDP. Có unit test mới `script_installs_sremote_with_tailscale_step` (glob + dòng báo cáo + thứ tự cài Tailscale → sremote → join; không auth key thì không có khối sremote). Ngoài khối này, hành vi Reentry không đổi (guard v0.7.33, tự xoá script, ACL giữ nguyên).
- **Không đổi/không thuộc phạm vi:** (c) trigger tự chạy hậu cài cấy thẳng vào ảnh offline và (d) gói remote qua thư mục custom kiểu khác KHÔNG có trong bản này — hai mục đó chờ anh chốt override riêng cho ranh giới cứng của quy trình; cơ chế hậu cài/Telegram giữ nguyên hành vi (chỉ thêm dòng header vào log); AnyDesk không đưa vào (anh bỏ); wizard Tài liệu chỉ thêm mục 23 + hai câu về sremote trong mục 22.
- **Kiểm chứng:** build release sạch toàn workspace (0 lỗi, 0 cảnh báo mới); test target toàn workspace biên dịch đạt (binary test là PE Windows, không chạy trên VM Linux — cùng giới hạn các bản trước; unit test sremote mới chỉ biên dịch, chưa chạy); 11 EXE đều PE32+ x86-64; chuỗi "0.7.43" có mặt trong `CaiDatWinTuDong.exe` (6 hit), `WinPEInstall.exe` (4), `launcher.exe` (3), `CaiDatWinWinPE.exe` (2); "VLCSetup.exe" có trong các binary nhúng `post_install.ps1`; "sremote" có trong `WinPEInstall.exe` (7) và `CaiDatWinTuDong.exe` (9, gồm cả văn bản Tài liệu). Tài liệu: mục 23 khớp từng chữ giữa `TAI_LIEU_TEXT` trong wizard và `docs/co_che_v0.7.43.md` (kiểm bằng script). LƯU Ý về dòng co_che: `docs/co_che_v0.7.42.md` KHÔNG hề tồn tại — dòng file co_che dừng ở v0.7.30, các bản .40–.42 không tạo file co_che và không sửa TAI_LIEU_TEXT; bản .43 nối tiếp từ v0.7.30 (header + mục 23), phần thân cũ có sẵn vài chỗ lệch chữ nhỏ giữa file md và bản nhúng trong wizard từ trước — giữ nguyên, không thuộc phạm vi bản này. Gói `UtilityRebuild-v0.7.43.zip` (12.420.221 byte) kiểm chứng testzip + MD5 từng entry khớp thư mục `drop_v0.7.43` (tập entry giống hệt gói .42, 15 file). **Chưa test thực địa** — ca test quyết định: mở wizard/launcher thấy v0.7.43 ở tiêu đề và dòng log đầu; cài mới: dòng đầu log WinPE + chân màn hình tiến trình ghi v0.7.43, hậu cài cài VLC trọn, PostInstall.log mở đầu bằng dòng version; thả bộ cài sremote vào custom rồi cài máy có bật đường vào Tailscale → ReentryReport.txt có dòng "SRemote: đã cài..." và vào lại máy bằng sremote được. Các ca còn treo của .39/.40/.41/.42 giữ nguyên.

## v0.7.44 (2026-12-05) — BẢN CHẨN ĐOÁN: nhật ký ra file cho module WinPE (chỉ thêm log, không đổi hành vi) — BRANCH final

- **Yêu cầu thực địa (2026-12-05):** ca module CaiDatWinWinPE trong WinPE Anhdv Boot Premium 25.3 (boot từ USB, chạy đúng gói v0.7.43 vừa chép đè): module mở lên, vẽ đủ giao diện và hiện dòng trạng thái "Đã liệt kê 6 phân vùng. diskpart: khớp 5/5 … vol: serial khớp 0/6 ổ" — dòng trạng thái đó trong code chỉ được ghi ở cuối nhánh volumes của `refresh()`, tức luồng liệt kê ĐÃ chạy xong và refresh ĐÃ xử lý payload ít nhất một lần — nhưng kỹ thuật viên báo KHÔNG thao tác nào có tác dụng, kể cả nút "Đóng" (nút này `set_busy_ui` không bao giờ khoá; handler của nó chỉ bị chặn khi `model.running` đang bật). Chẩn đoán qua ảnh chụp màn hình + mô tả qua lại nhiều vòng không chốt được điểm kẹt; anh chốt: "thêm cơ chế log ở tools để hiểu chứ nói chụp hình, mô tả mất thời gian". Bản này CHỈ thêm cơ chế log đó — ca lỗi giữ trạng thái MỞ, chờ file log của lần chạy thực địa tiếp theo, không vá đoán.
- **Thêm — nhật ký chẩn đoán ra file (`rust/cai_dat_win_winpe/src/main.rs`, tự chứa trong module; qsu_common chỉ đổi hằng số version):** logger tĩnh ghi `CaiDatWinWinPE.log` CẠNH EXE của module, chế độ append; mỗi phiên mở đầu bằng dòng tiêu đề mang `qsu_common::VERSION`; mỗi dòng mang tiền tố `[HH:MM:SS.mmm +<ms kể từ lúc tiến trình bắt đầu>]` (GetLocalTime + Instant); FLUSH sau mọi dòng nên tiến trình treo cứng thì phần đã ghi vẫn đọc được. Các điểm ghi: `main` (mở log trước mọi việc khác; detect_winpe = true/false; nwg::init xong; build_ui bắt đầu/xong; heartbeat + spawn_enumerate; dispatch bắt đầu/trả về); luồng liệt kê (`spawn_enumerate` được gọi; trong luồng nền: enumerate_volumes bắt đầu/xong + số volume, cross_check bắt đầu/xong, TỪNG subprocess — diskpart list volume và `vol` cho từng ổ — bắt đầu/kết thúc + thời lượng + ok/lỗi, disk::list_physical_disks bắt đầu/xong + thời lượng + số đĩa, hoàn tất OK hay PANIC qua catch_unwind, đã post notice); `refresh` (VÀO/RA + payload nào có mặt trong volumes/source/progress/status/done) và `set_busy_ui` ghi giá trị busy đã áp ở mỗi lần chạy; MỌI handler nút bấm — dòng CLICK ghi TRƯỚC thân handler (browse_source, load_source, refresh_vols, prep_refresh, browse_driver, start, confirm_format, prepare, reboot, close — kèm mốc ngay trước `stop_thread_dispatch` — và ba nút của cửa sổ trình duyệt file); start_load_source/spawn_load_source/spawn_install (điểm vào; luồng nạp nguồn: bắt đầu/xong/post notice); browser_open (mode) + browser_list_drives (bắt đầu/xong + QUANH TỪNG lời gọi GetVolumeInformationW của từng ổ: bắt đầu/kết thúc + thời lượng + ok) + browser_fill (bắt đầu/xong + số mục) + mốc đã hiện cửa sổ trình duyệt; info_box/error_box/confirm_box ghi title + nội dung rút gọn TRƯỚC khi hiện (confirm_box ghi thêm lựa chọn Yes/No khi đóng); sự kiện OnWindowClose (CHỈ ghi mốc — xử lý đóng mặc định của NWG giữ nguyên). Luồng NHỊP TIM riêng mỗi 2 giây: `HEARTBEAT #n events=<bộ đếm> busy=<…> running=<…>` — bộ đếm sự kiện tăng ở đầu mỗi lần handle_event/handle_browser_event chạy; busy đọc bằng try_lock trên Shared (nhịp tim không bao giờ tự kẹt theo mutex dùng chung), running soi qua biến nguyên tử DIAG_RUNNING đặt tại đúng các điểm đặt Model::running (begin_install / nhánh done của refresh). Cách đọc log: nhịp tim chạy tiếp + dòng mốc đứng yên = luồng UI kẹt trong lời gọi ở dòng mốc cuối; bộ đếm events không nhúc nhích khi bấm = sự kiện không tới được handler; nhịp tim cũng dừng = cả tiến trình đã kẹt.
- **Không đổi:** TOÀN BỘ hành vi — liệt kê ổ đĩa, đối chiếu diskpart/vol, trình duyệt file, nạp nguồn, dựng plan, cài đặt, chuẩn bị — giữ nguyên so với v0.7.43; thay đổi ngoài main.rs của module chỉ là `qsu_common::VERSION` "0.7.43" → "0.7.44" + literal tương ứng trong `post_install.ps1` (kỷ luật §2b) và tài liệu (mục 24 trong tab Tài liệu của wizard + `docs/co_che_v0.7.44.md`). Không sửa lỗi nào trong bản này — các nghi phạm đọc được khi cắm log (mục Kiểm chứng) để nguyên chờ bằng chứng.
- **Kiểm chứng:** build release sạch toàn workspace (0 lỗi, 0 cảnh báo mới); test target toàn workspace biên dịch đạt (binary test là PE Windows, không chạy trên VM Linux — cùng giới hạn các bản trước); 11 EXE đều PE32+ x86-64; chuỗi "0.7.44" có mặt trong `CaiDatWinTuDong.exe` (5 hit), `WinPEInstall.exe` (3), `launcher.exe` (2), `CaiDatWinWinPE.exe` (2); các chuỗi mốc chẩn đoán (`CaiDatWinWinPE.log`, `HEARTBEAT`, `PHIÊN MỚI`, `browser_list_drives`) có trong `CaiDatWinWinPE.exe`; dòng header `QSU Utility Rebuild v0.7.44 - PostInstall` có trong binary nhúng post_install.ps1. Tài liệu: mục 24 khớp TỪNG CHỮ giữa `TAI_LIEU_TEXT` trong wizard và `docs/co_che_v0.7.44.md` (kiểm bằng script; đối chiếu lại cả khối mục 23 + 24 vẫn khớp, trừ newline cuối file md). Gói `UtilityRebuild-v0.7.44.zip` (12.430.597 byte) kiểm chứng testzip + MD5 từng entry khớp thư mục `drop_v0.7.44` (15 file + 3 entry thư mục, như .43). **Chưa test thực địa** — ca test quyết định: chép gói .44 vào USB Anhdv, boot WinPE, mở module CaiDatWinWinPE, tái hiện tình trạng không thao tác được (bấm Chọn file/Nạp nguồn/Đóng như ca 05/12), chờ ~10 giây rồi gửi file `CaiDatWinWinPE.log` (cạnh exe trong thư mục modules) về — chẩn đoán từ log đó. QUAN SÁT khi đọc code cắm log (chưa kết luận, chờ log đối chứng): (1) cờ busy kẹt KHÔNG giải thích được nút Đóng — set_busy_ui không khoá nút Đóng, và dòng trạng thái trong ảnh chứng tỏ busy đã nhả ít nhất một lần; điểm kẹt phải ở tầng vòng lặp sự kiện/modal hoặc trong một lời gọi trên luồng UI sau khởi động. (2) refresh() trì hoãn hộp thoại của nó tới cuối refresh (vá v0.7.19), nhưng các handler nút khác gọi error_box/confirm_box ĐỒNG BỘ ngay trong handler (start_load_source khi thiếu file, build_plan, confirm_install…) — một hộp thoại NWG hiện mà không lên tiền cảnh/không nhìn thấy trong shell WinPE lạ sẽ khoá modal toàn cửa sổ trong khi màn hình trông hoàn toàn bình thường; log sẽ cho thấy dòng "dialog: … SẮP HIỆN" là dòng mốc cuối và nhịp tim vẫn chạy. (3) browser_list_drives gọi GetVolumeInformationW cho từng ổ NGAY trên luồng UI trong browser_open — một ổ phản hồi kẹt (nghi nhất: BOX USB) đóng băng cả cửa sổ từ cú bấm Chọn file đầu tiên; mốc quanh từng ổ trong log chỉ đúng ổ đó — nhưng nghi phạm này chỉ đứng nếu cú bấm đầu tiên là Chọn file. Các ca còn treo của .39–.43 giữ nguyên.

## v0.7.45 (2026-12-05) — BẢN CHẨN ĐOÁN #2: ghi LOẠI sự kiện cho module WinPE (chỉ thêm log, không đổi hành vi) — BRANCH final

- **Bằng chứng thực địa của v0.7.44 (WinPE Anhdv, 05/12/2026, phiên 10:31):** khởi động hoàn toàn khoẻ — build_ui 183 ms, liệt kê xong ~1 giây (diskpart 152 ms; `vol` lỗi tức thì 0 ms ở MỌI ổ nên đối chiếu serial qua vol 0/6 — giới hạn của môi trường PE này; diskpart gánh phần đối chiếu 5/5), refresh chạy trọn, set_busy_ui ghi MỞ khoá nút, nhịp tim 100+ nhịp đều busy=false/running=false; KHÔNG mốc hộp thoại nào từng hiện (nghi phạm "hộp thoại modal vô hình" CHẾT); bộ đếm sự kiện tăng tới 734 trong ~85 giây (sự kiện dạng chuột vẫn chảy) nhưng KHÔNG một dòng CLICK nào — không handler nút nào, kể cả Đóng, từng chạy; sau ~10:33:18 bộ đếm đứng yên (nhiều khả năng đã buông tay, chưa kết luận). Điểm mù của .44: sự kiện chỉ được ĐẾM, không ghi LOẠI — chưa phân định được cú bấm vật lý có tới cửa sổ dưới dạng nhấn/thả chuột hay không, hay tới mà không thành OnButtonClick.
- **Thêm — ghi loại sự kiện (`rust/cai_dat_win_winpe/src/main.rs`, tự chứa trong module):** hai lớp bổ trợ ở đầu cả hai handler (handle_event + handle_browser_event): (1) diag_log_event ghi từng dòng `event-type: <loại> control=<tên>` cho danh sách chẩn đoán — nhấn/thả chuột (NWG 1.0.13 gộp WM_LBUTTONDOWN/UP… thành OnMousePress bốn biến thể LeftDown/LeftUp/RightDown/RightUp; KHÔNG có OnMouseDown/OnMouseUp riêng), OnButtonClick, OnButtonDoubleClick, OnWindowClose, OnNotice, OnListBoxSelect, OnListBoxDoubleClick, OnListViewItemChanged, OnListViewFocus, OnListViewFocusLost, OnChar, OnKeyPress, OnKeyRelease, OnSysKeyPress, OnSysKeyRelease, OnKeyEnter, OnKeyEsc — tên control tra theo handle (không khớp ghi "unmatched"); (2) diag_count_event đếm MỌI sự kiện theo 8 xô loại (mouse_move/mouse_press/btn_click/win_close/listbox/listview/notice/other) và nhịp tim ghi kèm bảng đếm mỗi nhịp. OnMouseMove/OnPaint chỉ đếm, không ghi dòng. Kỷ luật bí mật: KHÔNG ghi ký tự của OnChar; KHÔNG ghi mã phím khi control đích là ô mật khẩu inp_pw1/inp_pw2 (các control khác ghi vk=<mã>).
- **Điểm ghi KHÔNG làm được bằng NWG thuần (nói thẳng):** sự kiện focus/activate MỨC CỬA SỔ — native-windows-gui 1.0.13 không phơi ra sự kiện nào như vậy (chỉ có focus của ListView/TreeView); theo kỷ luật không tự chế wndproc nên điểm này bỏ qua — focus của danh sách đích (OnListViewFocus/OnListViewFocusLost) ghi được và đã ghi.
- **Thêm — probe sau build_ui:** diag_probe_visibility đọc thẳng Win32 (IsWindowVisible/IsWindowEnabled) của cửa sổ chính, 10 nút bấm chính và cửa sổ trình duyệt file ngay sau khi dựng giao diện, ghi 12 dòng "probe:" — loại trừ khả năng control bị ẩn/vô hiệu hoá mà NWG vẫn tưởng là mở, và cửa sổ phụ hiện sẵn che khuất (win_browser + btn_confirm_format ẩn lúc đầu là đúng thiết kế, dòng probe ghi chú rõ).
- **Không đổi:** toàn bộ hành vi như v0.7.44; ngoài module chỉ đổi qsu_common::VERSION "0.7.44" → "0.7.45" + literal ps1 (§2b) và tài liệu (mục 25 tab Tài liệu + docs/co_che_v0.7.45.md, đồng bộ từng chữ kiểm bằng script).
- **Kiểm chứng:** build release sạch toàn workspace (0 lỗi, 0 cảnh báo); test target toàn workspace biên dịch đạt (giới hạn như các bản trước); 11 EXE trong drop đều PE32+ x86-64; chuỗi "0.7.45": CaiDatWinTuDong.exe ×5, WinPEInstall.exe ×3, launcher.exe ×2, CaiDatWinWinPE.exe ×2; các chuỗi chẩn đoán mới (event-type:, mouse_down_left, unmatched, probe: win_browser, btn_click=) có trong CaiDatWinWinPE.exe; header ps1 v0.7.45 có trong binary nhúng post_install.ps1. Gói UtilityRebuild-v0.7.45.zip (12.436.685 byte) testzip OK + MD5 từng entry khớp drop_v0.7.45 (15 file + 3 entry thư mục, layout như .44). **Chưa test thực địa** — ca test quyết định: chép gói .45 vào USB Anhdv, boot WinPE, mở module, bấm MỖI nút MỘT LẦN THẬT CHẬM (Chọn file..., Nạp nguồn, Quét lại ổ đĩa, Đóng), chờ ~10 giây, gửi CaiDatWinWinPE.log về. Đọc log: có mouse_down/mouse_up trên nút mà không có button_click ngay sau = chuột tới cửa sổ nhưng không thành lệnh bấm; không có cả mouse_down = sự kiện không tới cửa sổ; 12 dòng probe cho trạng thái visible/enabled thật của từng nút ngay từ đầu phiên. Ca lỗi giữ trạng thái MỞ.
- **Lưu ý quá trình build (để lần sau không ngạc nhiên):** trong lúc build bản này, cây làm việc ghi nhận HAI luồng sửa song song cùng file main.rs của module (một bản thảo chẩn đoán thứ hai cùng ý tưởng: bộ đếm theo loại + probe — khác cách làm). Đã hợp nhất thành MỘT bản duy nhất trước khi build chốt: giữ cả hai lớp ghi (dòng log theo loại + bảng đếm trong nhịp tim + probe), một hàm tên control duy nhất (bản hợp nhất, fallback "unmatched"), bỏ hàm phân loại trùng đã chết (diag_event_kind) và các dòng log sự kiện thô trùng lặp; bản hợp nhất build sạch 0 cảnh báo — vì vậy trong file có hai phong cách đặt tên log (event-type: và probe:) cùng tồn tại, đều thuộc v0.7.45.

## v0.7.46 (2026-12-05) — BẢN CHẨN ĐOÁN #3: toạ độ cú nhấn + bảng rect cho module WinPE (chỉ thêm log, không đổi hành vi) — BRANCH final

- **Bằng chứng thực địa của v0.7.45 (WinPE Anhdv, 05/12/2026, phiên 11:07):** probe sau build_ui — cửa sổ chính visible+enabled; mọi nút chính visible+enabled (btn_reboot enabled=false là đúng thiết kế); win_browser ẩn đúng thiết kế; khởi động + liệt kê khoẻ (~760 ms; diskpart 556 ms; `vol` vẫn lỗi tức thì 0 ms ở mọi ổ nên đối chiếu serial qua vol 0/6, diskpart gánh 5/5). Trong phiên có 52 sự kiện mouse_press tới cửa sổ nhưng btn_click = 0 ở MỌI nhịp tim, và KHÔNG cú nhấn nào khớp một nút bấm — các cú nhấn khớp được chỉ trúng inp_driver (ô nhập đường dẫn driver) và lbl_source_info (nhãn thông tin), còn lại control=unmatched (nền cửa sổ). Kết luận tầng này: cú bấm rơi vào nền/control không-phải-nút, không rơi vào vùng trúng của nút nào, dù nút hiện và mở. Điểm mù của .45: chưa ghi TOẠ ĐỘ cú nhấn lẫn HÌNH CHỮ NHẬT của control — chưa phân định được lệch toạ độ (vị trí vẽ ≠ vị trí trúng), một control khác chồng lên nút, hay rect thật của nút bị dời đi.
- **Thêm — toạ độ cú nhấn (`rust/cai_dat_win_winpe/src/main.rs`, tự chứa trong module):** mọi dòng mouse_down/mouse_up của `diag_log_event` (hàm dùng chung cho cả `handle_event` lẫn `handle_browser_event`) nay kèm `at=(x,y)` — toạ độ con trỏ tại thời điểm xử lý sự kiện, đổi về hệ client của cửa sổ gốc chứa control đích. **Đường lấy toạ độ (nói rõ):** NWG 1.0.13 KHÔNG đính toạ độ vào OnMousePress — `MousePressEvent` chỉ là enum bốn biến thể nút+nhấn/thả (đã đọc source của crate), `EventData` không có payload cho sự kiện này — nên dùng đường Win32 qua crate winapi sẵn có: `GetCursorPos` → `ScreenToClient` trên cửa sổ gốc lấy bằng `GetAncestor(GA_ROOT)` từ hwnd của control đích (hàm `diag_press_point`). Lời gọi Win32 lỗi thì dòng log giữ nguyên dạng .45 (không kèm at=).
- **Thêm — bảng rects + dòng DPI:** hàm `diag_dump_rects` ghi sau build_ui (gọi trong main ngay sau probe + dòng DPI) và ở cuối mỗi `refresh()` (ngay trước dòng "refresh: RA"): một dòng mở bảng `rects (<khi nào>): cua-so-chinh client_w=<..> client_h=<..>` + một dòng `rect: <tên> x=<..> y=<..> w=<..> h=<..>` cho 14 control — 8 nút chính (btn_browse_source, btn_load_source, btn_refresh_vols, btn_browse_driver, btn_start, btn_reboot, btn_close, btn_prepare) + btn_prep_refresh, btn_confirm_format, inp_source, inp_driver, lst_targets (ListView danh sách đích), lbl_source_info. Hình học đọc bằng GetWindowRect (toạ độ màn hình) rồi ScreenToClient trên cửa sổ chính (hwnd gốc leo bằng GetAncestor GA_ROOT từ btn_close — App không giữ handle của cửa sổ chính) — CÙNG hệ toạ độ với at= nên đối chiếu trực tiếp được. Hàm `diag_log_dpi` ghi một lần lúc khởi động: `dpi: cua-so-chinh GetDpiForWindow=<..>` (winapi 0.3.9 có sẵn GetDpiForWindow trong winuser — không thêm dependency nào; mọi hàm Win32 mới dùng đều thuộc feature winuser đã bật sẵn).
- **Cách đọc log .46:** lấy at= của cú bấm nhắm vào một nút, so với dòng rect của chính nút đó trong bảng gần nhất TRƯỚC cú bấm: at= nằm NGOÀI rect của nút nhưng đúng chỗ nút hiện trên màn hình = lệch toạ độ vẽ/trúng; at= nằm TRONG rect của một control khác = control đó chồng lên nút; rect của nút tự nó nằm lệch khỏi vị trí thiết kế = hình học của nút bị dời; dòng dpi cho biết hệ số scale của môi trường (96 = 100%).
- **Không đổi:** toàn bộ hành vi như v0.7.45 — mọi điểm ghi của .44/.45 giữ nguyên (dòng event-type, bảng đếm theo loại trong nhịp tim, 12 dòng probe); ngoài module chỉ đổi `qsu_common::VERSION` "0.7.45" → "0.7.46" + literal ps1 (§2b) và tài liệu (mục 26 tab Tài liệu + `docs/co_che_v0.7.46.md` — mục 26 đồng bộ từng chữ kiểm bằng script; thân cũ giữ nguyên từ .45, kể cả vài chỗ lệch chữ nhỏ có từ trước giữa file md và bản nhúng ở mục 15 — ngoài phạm vi, như đã ghi chú ở bản .43).
- **Kiểm chứng:** build release sạch toàn workspace (0 lỗi, 0 cảnh báo); test target toàn workspace biên dịch đạt (giới hạn như các bản trước); 11 EXE trong drop đều PE32+ x86-64; chuỗi "0.7.46": CaiDatWinTuDong.exe ×5, WinPEInstall.exe ×3, launcher.exe ×2, CaiDatWinWinPE.exe ×2 (khớp đúng mẫu đếm của .45); các chuỗi chẩn đoán mới (`at=(`, `rect:`, `rects (`, `GetDpiForWindow`) có trong CaiDatWinWinPE.exe; header ps1 v0.7.46 có trong các binary nhúng post_install.ps1. Tài liệu: mục 26 khớp TỪNG CHỮ giữa `TAI_LIEU_TEXT` trong wizard và `docs/co_che_v0.7.46.md` (kiểm bằng script trích xuất–so sánh, 2.242 ký tự). Gói `UtilityRebuild-v0.7.46.zip` (12.439.260 byte) testzip OK + MD5 từng entry khớp drop_v0.7.46 (15 file + 3 entry thư mục, layout như .45). **Chưa test thực địa** — ca test quyết định: chép gói .46 vào USB Anhdv, boot WinPE, mở module, bấm MỖI nút MỘT LẦN THẬT CHẬM (Chọn file..., Nạp nguồn, Quét lại ổ đĩa, Đóng), chờ ~10 giây, gửi `CaiDatWinWinPE.log` về. Đọc log: đối chiếu at= của từng cú bấm với rect của nút trong bảng rects gần nhất trước nó (mục Cách đọc ở trên). Ca lỗi giữ trạng thái MỞ.

## v0.7.47 (2026-12-05) — BẢN SỬA LỖI: module WinPE dựng lại theo mẫu wizard (một cửa sổ/một handler, trình duyệt file thành panel, Frame xuống đáy z-order) + NHẬT KÝ THỐNG NHẤT UtilityRebuild.log cho mọi module — BRANCH final

- **Bằng chứng khép lại vòng chẩn đoán (log .46, WinPE Anhdv, 05/12/2026, phiên 11:23):** DPI = 96 (100%, không scale); bảng rect ổn định và đúng thiết kế ở mọi lần refresh; toạ độ cú nhấn rơi ĐÚNG vào rect của nút đích — (738,113) ∈ btn_browse_source (628,96,150×32), (891,111) ∈ btn_load_source, (844,339) ∈ btn_refresh_vols, (814,294) ∈ lst_targets, (785,658) ∈ btn_start, (891,689) và (912,702) ∈ btn_close — nhưng MỌI cú nhấn vẫn tới handler với control=unmatched và btn_click = 0 ở mọi nhịp tim. Cả ba khả năng bản .46 đặt ra đều bị loại: không lệch toạ độ (at= nằm trong rect), không phải rect bị dời (rect đúng thiết kế), không phải nút bị khoá/ẩn (probe visible+enabled). Kết luận ở tầng Win32: hit-testing giao cú bấm cho một cửa sổ KHÔNG PHẢI nút bấm (nền cửa sổ chính hoặc một cửa sổ phủ), dù nút hiện, mở và đúng vị trí. (Các cú nhấn vào btn_reboot đang bị khoá hiện "unmatched" là đúng bản chất Win32 — cửa sổ bị vô hiệu bị bỏ qua khi hit-test — không phải lỗi.) Điểm mù cuối cùng của bộ log .44–.46: hàm tra tên `diag_control_name` KHÔNG chứa cửa sổ chính lẫn năm Frame nhóm, nên cú bấm rơi vào Frame cũng hiện "unmatched" y hệt rơi vào nền cửa sổ — log không phân biệt được hai nơi nhận đó.
- **Đối chiếu code (đọc sống cả hai main.rs + source crate NWG 1.0.13):** wizard CaiDatWinTuDong — chạy bình thường trong CÙNG phiên WinPE (anh chọn được chế độ, mở dropdown, gõ chữ; ảnh 11:14) — có MỘT cửa sổ top-level, MỘT `full_bind_event_handler` (ở `finish_build`, closure bọc `catch_unwind`), và KHÔNG một `nwg::Frame` nào (grep: wizard 0, module 5). Module WinPE khác ở đúng ba điểm cấu trúc: (1) HAI cửa sổ top-level với HAI `full_bind_event_handler` (cửa sổ chính + `win_browser`). Đã đọc cơ chế trong `win32/window.rs` của crate: `full_bind_event_handler` gắn subclass `process_events` lên cửa sổ đích + toàn bộ cửa sổ con tồn tại TẠI THỜI ĐIỂM bind (EnumChildWindows), mỗi lần bind một `subclass_id` và một callback riêng; hai cây cửa sổ rời nhau nên lần bind thứ hai không đè/thay được handler của cây thứ nhất theo cơ chế subclass — khác biệt này vì thế là nghi phạm YẾU hơn trên lý thuyết, nhưng vẫn là khác biệt thật so với mẫu đã chạy. (2) NĂM `nwg::Frame` của bố cục v0.7.28 — mỗi Frame là một cửa sổ con thật (class `NWG_FRAME` do crate tự đăng ký với `blank_window_proc`, ex_flags luôn kèm WS_EX_CONTROLPARENT, xem `controls/frame.rs`) phủ kín đúng vùng chứa các nút của từng nhóm; các control của module được parent vào CỬA SỔ CHÍNH chứ không vào Frame — Frame là cửa sổ anh em nằm cùng cấp, phủ diện tích lớn nhất trong cửa sổ chính, và là ứng viên cụ thể nhất cho vai "cửa sổ nhận cú bấm thay cho nút". NHƯNG: log .44–.46 không gọi được tên Frame nên chưa chứng minh được tại trường, và log .45 từng ghi hai cú nhấn khớp inp_driver/lbl_source_info — cũng nằm trong vùng Frame — nên cơ chế chính xác VẪN CHƯA CHỨNG MINH ĐƯỢC; bản này không khẳng định hơn bằng chứng, chỉ loại bỏ toàn bộ các khác biệt cấu trúc so với mẫu đã chạy. (3) Closure handler của module không bọc `catch_unwind` như wizard.
- **Sửa — dựng lại theo mẫu wizard (`rust/cai_dat_win_winpe/src/main.rs`; anh chốt hướng: "hãy logic module cài windows tự động ok... dựa vào module đó mà xử lý"):** (a) Xoá cửa sổ top-level `win_browser`: bảy control của trình duyệt file (lbl_btitle, lst_bdrives, lbl_bpath, lst_bentries, btn_bup, btn_bchoose, btn_bcancel) thành PANEL con của chính cửa sổ chính tại gốc (140,120) + toạ độ tương đối như trong cửa sổ 720×520 cũ, tạo sau mọi control chính. `browser_open` → `browser_show` (ẩn cụm cài đặt + cụm chuẩn bị + hàng serial + trạng thái/log, hiện panel); đóng panel (Huỷ / Chọn thư mục driver / chọn file) → `browser_hide` (ẩn panel, hiện lại trạng thái/log, khôi phục hiển thị theo chế độ qua `apply_mode_visibility` — vòng lặp hiện/ẩn theo chế độ được gom từ build_ui vào hàm này, hai danh sách handle cất vào Model; hàng serial khôi phục theo `pending_plan`). (b) Còn đúng MỘT `full_bind_event_handler` trên cửa sổ chính, closure bọc `catch_unwind` y hệt `finish_build` của wizard; `handle_event` rẽ nhánh theo handle sang `handle_browser_event` (thân xử lý giữ nguyên; bỏ tiền tố đếm/ghi chẩn đoán trùng vì handler chính đã làm; tham số data đổi tên `_data`). App bỏ field `win_browser`, thêm `window_handle`. (c) Năm Frame bị đẩy xuống ĐÁY z-order (SetWindowPos HWND_BOTTOM với SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE) ngay sau khi dựng giao diện — chỉ còn vai trò trang trí. (d) Để ca thực địa sau phân định dứt điểm nếu còn lỗi: bảng tra tên chẩn đoán nay có `cua-so-chinh` + cả năm `grp_*`, và bảng rects thêm rect của năm Frame. Mọi điểm ghi .44–.46 giữ nguyên (dòng CLICK trước thân handler, mốc hộp thoại, nhịp tim + bảng đếm theo loại, probe — dòng probe của trình duyệt nay soi btn_bchoose đại diện cho panel —, toạ độ at=, rects, DPI); tính năng giữ nguyên (liệt kê, nạp nguồn, trình duyệt file cả hai chế độ, cài đặt, chuẩn bị).
- **Nhật ký THỐNG NHẤT (quy định của anh, 05/12/2026: "tất cả module đều ra 1 log"):** logger mới trong `qsu_common::log`: `unified_log_path()` (đi lên từ thư mục chứa exe — gặp thư mục tên "modules" thì gốc là thư mục cha của nó, không gặp thì chính thư mục chứa exe), `unified_init(module)` ghi dòng tiêu đề phiên `===== <MODULE> v<phiên bản> — PHIÊN MỚI (pid …) — log: <đường dẫn> =====`, `unified_line()` ghi `[HH:MM:SS.mmm +<ms>] [<MODULE>] …`, append + flush từng dòng, nuốt mọi lỗi IO (mở file lỗi thì log im lặng vô hiệu, không chặn module). File đích: **UtilityRebuild.log ở thư mục GỐC của bộ công cụ**. Cả 11 binary gọi `unified_init` ở đầu `main()`: launcher ("UtilityRebuild"), wizard ("CaiDatWinTuDong", sau install_panic_hook), engine ("WinPEInstall" — log cài đặt riêng trên ổ Data của engine giữ nguyên), module WinPE (qua `diag_init`), BackupRestoreDriver, DonRacMayTinh, PhimTatBIOS, QuanLyUpdateWindows, SaoLuuWifi, TatBitlocker, TuyChinhWindows. Phía module WinPE: `diag_log` chuyển qua `unified_line` — file riêng `CaiDatWinWinPE.log` CHẤM DỨT từ bản này; `diag_init` giữ chữ ký (tham số không còn dùng) và chuyển thành `unified_init("CaiDatWinWinPE")`; gỡ các static `DIAG_T0`/`DIAG_FILE` + hàm `diag_clock`/`diag_elapsed_ms` (mốc giờ và ms trôi qua do logger chung cấp, mốc 0 vẫn là đầu main) và import `std::io::Write` không còn dùng.
- **Tài liệu:** mục 27 tab Tài liệu của wizard + `docs/co_che_v0.7.47.md` (mục 27 khớp TỪNG CHỮ giữa hai nơi — kiểm bằng script trích xuất–so sánh, 2.444 ký tự; các mục 1–26 mang nguyên từ bản .46, kể cả chỗ lệch chữ nhỏ có từ trước ở mục 15 — ngoài phạm vi, như đã ghi chú ở bản .43/.46); README cập nhật phiên bản + gạch đầu dòng .47; `docs/HUONG-DAN-SU-DUNG.md` cập nhật số bản; HUONG-DAN.txt trong drop thêm mục .47 (gồm quy định: module nào có sự cố cũng chỉ gửi file UtilityRebuild.log ở thư mục gốc).
- **Kiểm chứng:** build release sạch toàn workspace (0 lỗi, 0 cảnh báo); `cargo test --workspace --no-run` biên dịch đạt; 11/11 EXE trong drop đều PE32+ x86-64. Chuỗi "0.7.47": CaiDatWinTuDong.exe ×5, WinPEInstall.exe ×4, launcher.exe ×3, CaiDatWinWinPE.exe ×2 (engine/launcher tăng 1 so với .46 vì logger thống nhất trong qsu_common mang thêm một tham chiếu hằng VERSION); chuỗi mới có trong CaiDatWinWinPE.exe: `UtilityRebuild.log`, `cua-so-chinh` (×6), `grp_source`, `grp_progress`, dòng "đã hiện panel trình duyệt trong cửa sổ chính", tiêu đề `PHIÊN MỚI`; header ps1 v0.7.47 có trong binary nhúng post_install.ps1. Gói `UtilityRebuild-v0.7.47.zip` (12.461.185 byte) testzip OK + MD5 từng entry khớp drop_v0.7.47 (15 file + 3 entry thư mục, layout như .46). **Chưa test thực địa** — ca quyết định: chép gói .47 vào USB Anhdv, boot WinPE, mở module Cài Windows trong WinPE: bấm Chọn file... (panel trình duyệt hiện ngay trong cửa sổ chính) → chọn một ISO → Nạp nguồn → Quét lại ổ đĩa → Đóng; mọi nút phải phản hồi. Mở thêm wizard + một module nhỏ từ launcher: `UtilityRebuild.log` ở thư mục gốc phải có dòng PHIÊN MỚI của từng module đã mở. Nếu vẫn không phản hồi: gửi `UtilityRebuild.log` — lần này dòng event-type ghi ĐÚNG TÊN cửa sổ nhận cú bấm (`grp_*` hoặc `cua-so-chinh`) thay vì "unmatched". Ca lỗi giữ trạng thái MỞ cho tới khi có kết quả thực địa của bản .47.

## v0.7.48 (2026-12-08) — BẢN SỬA LỖI: bước format có giới hạn thời gian + probe, cơ chế format gộp về qsu_common — BRANCH final

- **Bằng chứng thực địa của v0.7.47 (máy ảo w11 trên CANHDONGVANG, WinPE Anhdv, 08/12/2026):** phần SỬA LỖI của .47 ĐẠT — module mở trong WinPE, mọi cú bấm đều ăn (Chọn file → panel trình duyệt → chọn D: → nạp nguồn ISO Tiny11 `tiny191126.iso` → install.esd index 1 Windows 11 Pro 26100 → quét đĩa → chọn đích C: "w" 64.5 GB serial BE5F-8340 → tick Format + hồ sơ CORE Tiny11 → BẮT ĐẦU CÀI ĐẶT chạy thật). Ca .47 khép lại: lỗi bấm nút đã sửa xong. NHƯNG ca cài dừng ở bước FORMAT: log `D:\QSU-Logs\winpe-manual-20261208-0809.log` ghi `format C: /fs:NTFS /q /y /v:Windows` → "không chạy được format.com: program not found" (ảnh WinPE Anhdv rút gọn không có format.com) → `$ diskpart /s X:\windows\SystemTemp\qsu_diskpart_fmt.txt` lúc 08:09:44 → không thêm dòng nào trong hơn 8 phút (anh chụp log lúc 08:17, nhận xét "chờ lâu"). Diskpart chờ dịch vụ Virtual Disk vô hạn — đúng họ lỗi v0.7.38 đã xử lý cho các lệnh diskpart ĐỐI CHIẾU (run_capture_timeout), nhưng đường FORMAT của cả hai nơi vẫn chạy `run_logged` không timeout. (Quan sát phụ, không đổi ở bản này: một lần "Quét lại ổ đĩa" làm mất lựa chọn đích đã chọn — anh chọn lại C: rồi cài tiếp; giữ nguyên hành vi.)
- **Sửa — cơ chế format dùng chung (`rust/qsu_common/src/disk.rs` + `cmd.rs`):** (a) `cmd::run_logged_timeout` mới: như `run_logged` (ghi dòng lệnh + output + mã thoát) nhưng xây trên `run_capture_timeout` — quá hạn thì huỷ tiến trình con, ghi rõ vào log và trả Err (phần ghi output tách thành helper `log_cmd_out` dùng chung, `run_logged` giữ nguyên hành vi). (b) `disk::format_volume_ntfs(log, letter)` mới: đường 1 format.com theo ĐƯỜNG DẪN TUYỆT ĐỐI `{SystemRoot}\System32\format.com` (file không tồn tại mới lùi về tên trần "format"), giới hạn 120 giây; đường 2 diskpart với script thêm dòng `exit` chốt cuối, giới hạn 120 giây; đường nào thoát 0 cũng phải qua `probe_volume_writable` (ghi rồi xoá file `.qsu_fmt_probe` ở gốc phân vùng, có dòng log probe) mới tính là thành công — thoát 0 mà ổ không ghi được (RAW/chưa sẵn sàng) vẫn là thất bại. (c) HAI BẢN SAO CỤC BỘ bị gỡ: `format_partition` trong `cai_dat_win_winpe/src/main.rs` và `format_os_partition` trong `winpe_install/src/main.rs` nay chỉ còn là hàm uỷ thác sang cơ chế chung (đúng bài học find_efi_letter v0.7.19: không để hai bản sao của một cơ chế).
- **Không đổi:** mọi hành vi còn lại — đối số format (`/fs:NTFS /q /y /v:Windows`, diskpart `format fs=ntfs quick label="Windows"` theo ký tự ổ), luồng cài đặt, giao diện; các đường diskpart phá huỷ của wipe/rebuild trong disk.rs vẫn chạy `run_logged` như cũ (ngoài phạm vi ca này — chúng không phải bước bị treo đã có bằng chứng).
- **Tài liệu:** mục 28 tab Tài liệu của wizard + `docs/co_che_v0.7.48.md` (mục 28 khớp TỪNG CHỮ giữa hai nơi — kiểm bằng script trích xuất–so sánh, 1.262 ký tự; thân mục 1–27 của file md giữ nguyên từng byte so với bản .47); README cập nhật phiên bản + gạch đầu dòng .48; `docs/HUONG-DAN-SU-DUNG.md` cập nhật số bản; HUONG-DAN.txt trong drop thêm mục .48 (sinh bằng `make_huong_dan_v0748.py`).
- **Kiểm chứng:** build release sạch toàn workspace (0 lỗi, 0 cảnh báo); `cargo test --workspace --no-run` biên dịch đạt; 11/11 EXE trong drop đều PE32+ x86-64. Chuỗi "0.7.48": CaiDatWinTuDong.exe ×4, WinPEInstall.exe ×4, UtilityRebuild.exe (launcher) ×3, CaiDatWinWinPE.exe ×2; chuỗi cơ chế mới có trong cả CaiDatWinWinPE.exe lẫn WinPEInstall.exe (`qsu_diskpart_fmt`, dòng probe "ghi được sau format", thông điệp timeout); header ps1 `QSU Utility Rebuild v0.7.48 - PostInstall` có trong binary nhúng post_install.ps1. Gói `UtilityRebuild-v0.7.48.zip` (12.495.097 byte) testzip OK + MD5 từng entry khớp drop_v0.7.48 (15 file + 3 entry thư mục, layout như .47). **Chưa test thực địa** — ca quyết định: chạy lại đúng ca đã treo trên máy ảo w11 (ISO Tiny11 → đích C: → Format + Tiny11 Core → cài): bước format phải qua trong vài giây kèm dòng log "probe: ổ C: ghi được sau format", hoặc nếu môi trường vẫn lỗi thì DỪNG trong vòng 120 giây kèm dòng log rõ ràng — tuyệt đối không treo im lặng; cài chạy tiếp qua bung ảnh + chốt boot và máy khởi động lại vào Windows mới.

## v0.7.49 (2026-12-08) — BẢN SỬA LỖI: bước chuẩn bị trước DISM (privilege + scratch trên ổ cứng + log RAM) dùng chung + gói PORTABLE tích hợp WinPE — BRANCH final

- **Bằng chứng thực địa của v0.7.48 (máy ảo w11 trên CANHDONGVANG, WinPE Anhdv, 08/12/2026):** phần SỬA LỖI của .48 ĐẠT trọn — log `winpe-manual-20261208-0842.log`: format.com theo đường dẫn tuyệt đối `X:\windows\System32\format.com` format xong C: 64.5 GB trong ~1 giây, probe đạt, "Format xong." (Kết luận kèm theo: format.com CÓ trong ảnh Anhdv — lỗi .47 là gọi tên trần không phân giải được, không phải thiếu file.) Ca .48 khép lại. NHƯNG ca cài dừng ở bước DISM với HAI lỗi tách bạch: (1) DISM do module gọi chết **Error 1314** "A required privilege is not held by the client" ngay ở khởi động — module chạy trong phiên desktop của WinPE mod (tài khoản Administrator của phiên, KHÔNG phải SYSTEM như WinPE gốc; module chủ đích không tự nâng quyền trong WinPE — `if !in_winpe && !sys::is_admin()`), còn engine chạy SYSTEM nên chưa từng lộ lỗi này; (2) cùng lệnh DISM anh chạy tay từ CMD cùng phiên QUA được bước quyền, vào tới "Applying image" rồi chết **Error 14** "Not enough memory resources are available to complete this operation" — RAM máy ảo nhỏ + scratch mặc định của DISM trên ramdisk X: không đủ cho ESD 9 GB. (whoami.exe không có trong ảnh PE rút gọn này — không dùng làm công cụ chẩn đoán được.)
- **Sửa — bước chuẩn bị chung trong qsu_common:** (a) `sys::ensure_dism_privileges(log)`: mở token tiến trình, đọc toàn bộ privilege hiện có (GetTokenInformation TokenPrivileges), đối chiếu 5 privilege DISM cần (SeBackupPrivilege, SeRestorePrivilege, SeSecurityPrivilege, SeTakeOwnershipPrivilege, SeManageVolumePrivilege) — privilege đã bật thì ghi "đã bật sẵn", có mà đang tắt thì AdjustTokenPrivileges BẬT lên (kiểm cả GetLastError sau lệnh — ERROR_NOT_ALL_ASSIGNED tính là thất bại), không có thì ghi rõ "KHÔNG CÓ trong token — DISM có thể báo Error 1314"; cuối bước ghi tổng "x/5 privilege DISM cần đã sẵn sàng". DISM con thừa hưởng token của tiến trình cha nên bật ở đây có hiệu lực cho DISM. (b) `sys::log_memory(log)`: dòng "RAM: tổng … GB, khả dụng … GB (đang dùng …%)" qua GlobalMemoryStatusEx. (c) `disk::prepare_scratch_dir(log, letter)`: tạo `<ổ đích>:\QSU-Scratch` cho DISM /ScratchDir thay scratch mặc định trên ramdisk; tạo không được thì chạy DISM không kèm /ScratchDir như trước. Cả module (`cai_dat_win_winpe`) lẫn engine (`winpe_install`) đều gọi: log RAM đầu ca (module: trước bước format; engine: ngay khi chốt ổ OS đích), ensure privilege + scratch ngay trước DISM /Apply-Image, xoá thư mục scratch sau khi apply xong (đường lỗi giữ nguyên thư mục — vô hại, lần chạy sau format lại sẽ xoá).
- **Gói PORTABLE cho WinPE (yêu cầu của anh, 08/12/2026):** thêm gói riêng `UtilityRebuild-WinPE-Portable-v0.7.49.zip` (1.159.394 byte, 2 file): `CaiDatWinWinPE.exe` (đúng binary trong drop, 1 file tự chứa) + `TICH-HOP-WINPE.txt` (nguồn ở `packaging/TICH-HOP-WINPE.txt`): mount boot.wim bằng DISM, chép exe vào `\QSU\` trong ảnh, tuỳ chọn winpeshl.ini (kèm cảnh báo không sửa nếu ảnh đang dùng winpeshl.ini cho menu riêng), unmount /Commit; ghi rõ vị trí hai loại log khi chạy bản tích hợp (log cài đặt ở `<ổ dữ liệu>:\QSU-Logs` còn sau khi tắt máy; UtilityRebuild.log nằm trên ramdisk X: chỉ xem tại chỗ).
- **Không đổi:** đối số DISM ngoài /ScratchDir mới; luồng cài, giao diện, cơ chế format của .48 giữ nguyên. Lưu ý môi trường cho ca test lại: máy ảo tăng RAM lên 8 GB (anh thực hiện ở Hyper-V) — bản này không thay được phần cứng, chỉ bỏ hai đầu mối phần mềm (privilege + scratch ramdisk) và ghi bằng chứng vào log.
- **Tài liệu:** mục 29 tab Tài liệu của wizard + `docs/co_che_v0.7.49.md` (mục 29 khớp TỪNG CHỮ giữa hai nơi — kiểm bằng script trích xuất–so sánh, 1.401 ký tự; thân mục 1–28 của file md giữ nguyên từng byte so với bản .48); README cập nhật phiên bản + gạch đầu dòng .49; `docs/HUONG-DAN-SU-DUNG.md` cập nhật số bản; HUONG-DAN.txt trong drop thêm mục .49 (sinh bằng `make_huong_dan_v0749.py`, có thêm đoạn giới thiệu gói portable).
- **Kiểm chứng:** build release sạch toàn workspace (0 lỗi, 0 cảnh báo — một lỗi import ở vòng build đầu: LookupPrivilegeValueW thuộc winbase chứ không phải securitybaseapi trong winapi 0.3, đã sửa); `cargo test --workspace --no-run` biên dịch đạt; 11/11 EXE trong drop đều PE32+ x86-64. Chuỗi "0.7.49": CaiDatWinTuDong.exe ×4, WinPEInstall.exe ×4, UtilityRebuild.exe (launcher) ×3, CaiDatWinWinPE.exe ×2; chuỗi cơ chế mới có trong CaiDatWinWinPE.exe (`SeRestorePrivilege`, `QSU-Scratch`, dòng RAM "khả dụng"); header ps1 `QSU Utility Rebuild v0.7.49 - PostInstall` có trong binary nhúng post_install.ps1. Gói chính `UtilityRebuild-v0.7.49.zip` (12.613.611 byte) testzip OK + MD5 từng entry khớp drop_v0.7.49 (15 file + 3 entry thư mục, layout như .48); gói portable testzip OK + MD5 khớp (2 file). **Chưa test thực địa** — ca quyết định: máy ảo w11 đã tăng RAM 8 GB, boot WinPE Anhdv, chạy lại ca Tiny11 bằng module .49: format qua như .48; log phải có dòng RAM + 5 dòng privilege + dòng "DISM scratch: C:\QSU-Scratch"; DISM bung tới 100% ("Apply-Image hoàn tất."), máy khởi động lại vào Windows mới. Nếu DISM vẫn 1314 kèm dòng "KHÔNG CÓ trong token" thì hướng xử lý tiếp theo là đổi cách khởi chạy module trong PE (không phải sửa DISM) — log của bản này phân định dứt khoát trường hợp đó.

## v0.7.50 (2026-12-08) — LAUNCHER MỞ MODULE BẰNG "open" TRONG WINPE (chốt DISM Error 1314) + KHUNG DANH SÁCH ĐÍCH CỦA MODULE NỚI CAO THEO MÀN HÌNH — BRANCH final

- **Bằng chứng thực địa của v0.7.49 (máy ảo w11, WinPE Anhdv, 08/12/2026):** log `winpe-manual-20261208-0938.log` — RAM đã tăng 8.0 GB (dòng RAM mới ghi rõ), format đạt như .48, scratch `C:\QSU-Scratch` được dùng, nhưng DISM VẪN Error 1314. Dòng privilege mới của .49 phân định dứt khoát: SeSecurityPrivilege và SeManageVolumePrivilege BẬT được từ tiến trình module, còn **SeBackupPrivilege, SeRestorePrivilege, SeTakeOwnershipPrivilege — đúng ba quyền DISM cần nhất — "có sẵn nhưng bật thất bại (AdjustTokenPrivileges ok=1, lỗi 1300 ERROR_NOT_ALL_ASSIGNED)"**, tức đã bị tước khỏi token của tiến trình module theo cách nó được mở. Đối chứng cùng ngày: anh xác nhận ca .49 mở module **theo quy trình UtilityRebuild (qua launcher)**; mở **trực tiếp trong thư mục modules** thì log `winpe-manual-20261208-0944.log` chạy TRỌN CA — DISM bung ảnh 100%, gán ký tự boot S: bằng diskpart, bcdboot `/f UEFI` "Boot files successfully created", chốt boot + chuẩn hoá entry (v0.7.25) đạt, kết thúc "=== CaiDatWinWinPE hoàn tất — sẵn sàng khởi động lại vào Windows mới ===". **Đây là ca cài trọn vẹn đầu tiên của module WinPE được kiểm chứng đầu-cuối bằng log.** Gốc lỗi 1314 chốt hẳn: launcher mở MỌI module bằng ShellExecute verb **"runas"** vô điều kiện (`rust/launcher/src/main.rs`) — trên Windows thật runas cho token admin đầy đủ, nhưng đường runas của bản WinPE mod sinh token bị tước ba privilege trên; token phiên thường (như CMD, như mở trực tiếp) thì đầy đủ.
- **Sửa 1 — launcher theo môi trường:** `start_module` chọn verb bằng `qsu_common::sys::running_in_winpe()` (khoá MiniNT — cùng dấu hiệu mọi nơi trong bộ): trong WinPE dùng **"open"** (tiến trình con giữ token của phiên), Windows thường giữ **"runas"** như trước. Cập nhật cả comment đầu file + doc của hàm. Mọi module hưởng lợi, không riêng module WinPE.
- **Sửa 2 — giao diện module WinPE theo yêu cầu của anh ("build lại giao diện đẹp, chuẩn UI; phần chọn disk đích box nhỏ"):** bố cục cũ (chuẩn v0.7.28, token `qsu_common::ui` giữ nguyên — font/lề 16/lưới 8px/một nút chính không đổi) có danh sách đích chỉ cao **56px ≈ 1 dòng**. Nay: nhóm 2 thu 6px (82→76), nhóm 3 bắt đầu sớm 6px (224→218) → danh sách cao cơ sở **68px** ngay ở màn hình 1024×768; cộng thêm `dy = clamp(chiều cao màn hình − 768, 0, 120)` (GetSystemMetrics SM_CYSCREEN) dồn HẾT vào chiều cao danh sách đích, cửa sổ cao 760+dy, khung nhóm 3 cao 154+dy, toàn bộ control từ nhóm 4 trở xuống (gồm nhóm 5, lbl_status, txt_log) dịch xuống đúng dy. Màn hình 864 của máy ảo test: dy=96 → danh sách **164px ≈ 6 dòng**, cửa sổ 856px. Ở màn hình 768 (dy=0) bố cục chỉ khác bản cũ đúng 12px tĩnh nêu trên — đường đã kiểm chứng không bị xáo. Cụm chuẩn bị (Windows thường) và panel trình duyệt file giữ nguyên toạ độ (không phụ thuộc dy); mã bố cục theo chế độ chỉ đổi vị trí status/log ở chế độ chuẩn bị nên không xung đột. Chuẩn giao diện đã ghi bổ sung ở `docs/chuan_giao_dien.md` mục 8.
- **Tài liệu:** mục 30 tab Tài liệu của wizard + `docs/co_che_v0.7.50.md` (mục 30 khớp TỪNG CHỮ giữa hai nơi — kiểm bằng script, 1.637 ký tự; thân mục 1–29 giữ nguyên từng byte so với bản .49); `docs/chuan_giao_dien.md` thêm mục 8; README cập nhật phiên bản + gạch đầu dòng .50; `docs/HUONG-DAN-SU-DUNG.md` cập nhật số bản; HUONG-DAN.txt trong drop thêm mục .50 (sinh bằng `make_huong_dan_v0750.py`); `packaging/TICH-HOP-WINPE.txt` cập nhật nhãn bản .50 (gói portable sinh lại với module mới).
- **Kiểm chứng:** build release sạch toàn workspace (0 lỗi, 0 cảnh báo — vòng build đầu có 2 lỗi kiểu u32/i32 ở set_size do dy là i32, đã ép kiểu tại đúng 2 điểm size; `cargo test --workspace --no-run` biên dịch đạt); 11/11 EXE trong drop đều PE32+ x86-64. Chuỗi "0.7.50": CaiDatWinTuDong.exe ×4, WinPEInstall.exe ×4, UtilityRebuild.exe (launcher) ×3, CaiDatWinWinPE.exe ×2; chuỗi đường dẫn khoá `MiniNT` (của running_in_winpe) có trong binary launcher. Gói chính `UtilityRebuild-v0.7.50.zip` (12.614.739 byte) testzip OK + MD5 từng entry khớp drop_v0.7.50 (layout như .49); gói portable `UtilityRebuild-WinPE-Portable-v0.7.50.zip` (1.159.519 byte, 2 file) testzip OK + MD5 khớp. **Chưa test thực địa** — ca quyết định: (1) mở QUA LAUNCHER trong WinPE (đúng quy trình UtilityRebuild) chạy lại ca Tiny11 — DISM phải bung tới 100% như ca mở trực tiếp 09:44; (2) khung danh sách đích ở mục 3 phải thấy ~6 dòng cùng lúc trên màn hình 864, các nhóm không che/chồng nhau. Ca boot thật vào Windows mới từ ca cài 09:44 (khởi động lại + đăng nhập Admin) cũng chưa có báo cáo tại thời điểm đóng gói.
- **Kết quả thực địa bổ sung (08/12/2026 ~10:05, anh báo):** máy ảo w11 đã **khởi động vào Windows mới thành công** từ ca cài 09:44 — ảnh chụp cho thấy desktop Windows 11 (Tiny11) đã vào thẳng tài khoản Admin, biểu tượng UltraViewer có trên desktop (đường Tự thiết lập Windows đã chạy). Anh cũng đã **test chế độ WIPE (xoá cả đĩa) — OK**. Như vậy cả hai đường cài của module (giữ phân vùng/format và wipe cả đĩa) đều đã qua thực địa. Riêng ca chốt của bản .50 (mở module QUA LAUNCHER trong WinPE sau khi đổi verb) chưa có báo cáo riêng tại thời điểm cập nhật này.

## v0.7.51 (2026-12-08) — FONT TIẾNG VIỆT TRONG TRÌNH CHỌN Ổ ĐĨA/FILE CỦA MODULE WINPE + LAUNCHER MỞ MODULE BẰNG CreateProcessW TRONG WINPE KÈM KIỂM TOÁN TOKEN — BRANCH final

- **Bằng chứng thực địa của v0.7.50 (sáng 08/12/2026, hai báo cáo):** (1) Ca chốt launcher — log `winpe-manual-20261208-1018.log` (10:18, mở QUA LAUNCHER, nguồn `F:\sources\install.esd`): format đạt, scratch `C:\QSU-Scratch` dùng đúng, nhưng dòng privilege vẫn đúng mẫu cũ (SeSecurity + SeManageVolume bật được; SeBackup/SeRestore/SeTakeOwnership lỗi 1300) và DISM vẫn **Error 1314**. KẾT LUẬN: verb "open" của .50 **KHÔNG sửa được lỗi 1314** — token bị tước ở khâu khác (launcher tự mang token đã tước, hoặc ShellExecute "open" cũng qua trung gian tước), suy luận không phân định được, phải đo bằng log. Anh chốt: "TEST QUA LAUNCHER CHƯA ĐƯỢC. TRÊN MODULE THÌ OK". (2) Ảnh trình duyệt file của module: chữ tiếng Việt trong danh sách ổ đĩa/mục vỡ dấu thành ký tự rác ("cố định" → "c| l|nh", "[Thư mục]" vỡ) — hai ListBox của panel không gắn font nên dùng font mặc định của NWG, bị WinPE rút gọn thay thế bừa; anh yêu cầu bỏ lỗi font và chê chọn disk/file chưa trực quan.
- **Sửa 1 — font (yêu cầu trực tiếp của anh):** mọi ListBox/ComboBox của module CaiDatWinWinPE gắn `ui::font_normal` (Segoe UI): danh sách phiên bản, hai danh sách của trình duyệt file, combo ổ đĩa chế độ chuẩn bị. Nhãn đường dẫn của trình duyệt file chuyển từ Consolas (`f_mono`) sang `font_normal` — tên thư mục tiếng Việt trên ổ dữ liệu cũng vỡ dấu dưới Consolas. Danh sách ổ đĩa trong panel cao 56→68px (thấy 3 dòng ở cỡ font chuẩn), nhãn đường dẫn và danh sách mục dịch xuống tương ứng (y 236/260, danh sách mục cao 272, đáy panel không đổi). ListView danh sách đích: NWG 1.0.13 **không có API đổi font** (builder không `.font()`, control không `set_font` — đã kiểm nguồn NWG) và nó dùng font GUI mặc định của hệ thống, vốn hiển thị tiếng Việt đúng ở thực địa → giữ nguyên. Chuẩn giao diện bổ sung mục 9 (`docs/chuan_giao_dien.md`).
- **Sửa 2 — launcher + chẩn đoán token:** `qsu_common::sys` thêm `audit_token_privileges()` (chỉ đọc, tái dùng `current_token_privileges` của .49): trả một dòng trạng thái 5 privilege DISM (có-đang bật / có-đang tắt / VẮNG MẶT). Launcher ghi dòng này + đường dẫn exe của chính nó + kết quả `running_in_winpe()` vào UtilityRebuild.log mỗi lần `start_module`; module WinPE cũng ghi dòng kiểm toán của nó ngay sau dòng `detect_winpe` lúc khởi động. Trong WinPE, launcher chạy module bằng **CreateProcessW** (tiến trình con kế thừa token của launcher nguyên vẹn, bỏ hẳn ShellExecute; CreateProcess lỗi mới lùi về ShellExecute "open"); Windows thường giữ "runas". Ca test .51 phân định dứt khoát: launcher audit đủ 5/5 mà module chỉ 2/5 → khâu tạo tiến trình; launcher cũng 2/5 → token bị tước từ trước launcher (môi trường shell của PE).
- **Tài liệu:** mục 31 tab Tài liệu của wizard + `docs/co_che_v0.7.51.md` (mục 31 khớp từng chữ giữa hai nơi — kiểm bằng script; LƯU Ý: khi đồng bộ phát hiện thân file md của .50 đã lệch văn bản wizard ở một câu thuộc mục cũ từ các bản trước — bản .51 sinh lại thân md từ đúng `TAI_LIEU_TEXT` trong wizard nên nay khớp toàn bộ 50.242 ký tự); `docs/chuan_giao_dien.md` thêm mục 9; README cập nhật phiên bản + gạch đầu dòng .51 (ghi rõ verb "open" của .50 không sửa được 1314); `docs/HUONG-DAN-SU-DUNG.md` cập nhật số bản; HUONG-DAN.txt trong drop thêm mục .51 (sinh bằng `make_huong_dan_v0751.py`); `packaging/TICH-HOP-WINPE.txt` cập nhật nhãn bản .51.
- **Kiểm chứng:** build release sạch toàn workspace (0 lỗi, 0 cảnh báo — hai vòng build đầu vấp API font của NWG: ListBox/ComboBox có `.font()` ở builder, ListView thì không có cả hai đường, đã xử lý như Sửa 1); `cargo test --workspace --no-run` biên dịch đạt; 11/11 EXE trong drop đều PE32+ x86-64. Chuỗi "0.7.51": CaiDatWinTuDong.exe ×4, WinPEInstall.exe ×4, UtilityRebuild.exe (launcher) ×3, CaiDatWinWinPE.exe ×2; binary launcher chứa chuỗi `MiniNT` và `CreateProcess`. Gói chính `UtilityRebuild-v0.7.51.zip` (12.631.101 byte, 18 entry) testzip OK + MD5 từng entry khớp drop_v0.7.51; gói portable `UtilityRebuild-WinPE-Portable-v0.7.51.zip` (1.161.437 byte, 2 file) testzip OK + MD5 khớp. **Chưa test thực địa** — ca quyết định: mở QUA LAUNCHER trong WinPE → (a) trình chọn file: chữ nguyên dấu, đọc rõ; (b) chạy lại ca Tiny11: DISM phải bung tới 100%. Nếu vẫn 1314: gửi UtilityRebuild.log — hai dòng token audit của launcher và module sẽ chỉ ra khâu tước.

## v0.7.52 (2026-12-08) — MODULE WINPE TỰ MỞ LẠI QUA EXPLORER KHI TOKEN BỊ TƯỚC QUYỀN (SE_PRIVILEGE_REMOVED) + KIỂM TOÁN TOKEN MỞ RỘNG — BRANCH final

- **Bằng chứng thực địa của v0.7.51 (quyết định toàn bộ hướng bản này):** anh gửi file `UtilityRebuild.log` của ca 10:42 (mở QUA LAUNCHER, bản .51): launcher ghi `winpe=true`, audit của launcher đủ 5 privilege "có (đang tắt)", `CreateProcess OK`, module (pid 3636) audit giống hệt — **cả hai đầu đều "đủ" trên danh sách**. Vậy mà log cài đặt cùng ca vẫn: SeBackup/SeRestore/SeTakeOwnership "bật thất bại (lỗi 1300)", SeSecurity/SeManageVolume bật được, DISM Error 1314. Anh xác nhận ca này đúng là .51 mở qua launcher. Kết luận đo được: nhận diện WinPE KHÔNG sai (loại trừ giả thuyết MiniNT/PEBootType), CreateProcess KHÔNG cứu được vì token của chính launcher đã mang sẵn trạng thái tước — ba privilege cốt lõi bị đánh dấu **SE_PRIVILEGE_REMOVED** (attrs 0x4): còn tên trong danh sách token nhưng AdjustTokenPrivileges không bao giờ bật lại được (đúng chữ ký lỗi 1300 cho đúng 3 quyền đó, 2 quyền còn lại attrs sạch nên bật được). Đường mở trực tiếp/CMD qua Explorer của PE mang token sạch — đó là đường duy nhất đã kiểm chứng cho token tốt.
- **Sửa 1 — module tự chữa (cơ chế chính):** `cai_dat_win_winpe` lúc khởi động, nếu `in_winpe` và `qsu_common::sys::token_has_removed_dism_privileges()` đúng → ghi tem chống lặp vào `std::env::temp_dir()/qsu_shell_relaunch.stamp` (ramdisk X: tự sạch mỗi lần boot; cửa sổ 120 giây) rồi `sys::relaunch_via_explorer()` — ShellExecute "open" lên `{SystemRoot}\explorer.exe` với tham số là đường dẫn exe của module: tiến trình mới do shell tạo, nhận token của shell — rồi thoát. Bản mở lại token sạch thì cài bình thường; nếu vẫn bị tước (tem còn tươi) thì chạy tiếp bằng token hiện tại và ghi rõ vào log, không lặp. Mở trực tiếp không đổi hành vi (token sạch → không kích hoạt).
- **Sửa 2 — kiểm toán mở rộng (để ca test .52 tự kết luận nếu cơ chế chữa chưa trúng):** `audit_token_privileges` nay in attrs thô hex của từng privilege + dấu `[ĐÃ TƯỚC]` khi bit REMOVED có mặt; thêm `token_identity_line()` (user SID + tên quen thuộc cho SID hệ thống, elevationType, integrity level đọc từ TokenUser/TokenElevationType/TokenIntegrityLevel) và `parent_process_line()` (tên + pid tiến trình cha qua Toolhelp snapshot; qsu_common thêm feature winapi `tlhelp32`). Launcher ghi cả ba dòng trong `start_module`, module ghi cả ba ngay đầu `main()`.
- **Tài liệu:** mục 32 tab Tài liệu của wizard + `docs/co_che_v0.7.52.md` (mục 32 khớp từng chữ — kiểm bằng script `sync_doc_v0752.py`, thân 51.965 ký tự); README cập nhật phiên bản + gạch đầu dòng .52; `docs/HUONG-DAN-SU-DUNG.md` cập nhật số bản; HUONG-DAN.txt trong drop thêm mục .52 (`make_huong_dan_v0752.py`); `packaging/TICH-HOP-WINPE.txt` cập nhật nhãn .52. Không đổi giao diện nên `docs/chuan_giao_dien.md` không thêm mục.
- **Kiểm chứng:** build release sạch toàn workspace (0 lỗi, 0 cảnh báo — vòng đầu có 2 lỗi kiểu `*mut`/`*const c_void` ở helper sao chép SID, đã sửa); `cargo test --workspace --no-run` biên dịch đạt; 11/11 EXE trong drop đều PE32+ x86-64. Chuỗi "0.7.52": CaiDatWinTuDong.exe ×4, WinPEInstall.exe ×4, UtilityRebuild.exe ×3, CaiDatWinWinPE.exe ×2. Gói chính `UtilityRebuild-v0.7.52.zip` (12.679.498 byte, 18 entry) testzip OK + MD5 từng entry khớp drop_v0.7.52; gói portable `UtilityRebuild-WinPE-Portable-v0.7.52.zip` (1.165.110 byte, 2 file) testzip OK + MD5 khớp. **Chưa test thực địa** — ca quyết định: mở QUA LAUNCHER trong WinPE → module tự mở lại một lần qua shell (cửa sổ chớp tắt) → chạy ca Tiny11, DISM phải bung tới 100%. Nếu vẫn 1314: UtilityRebuild.log nay có attrs/danh tính/tiến trình cha của mọi khâu để chốt hướng tiếp theo (chạy DISM dưới token SYSTEM qua service/WMI là hướng dự phòng đã xác định).

## Khác biệt có chủ đích so với bản gốc

- Không cổng key bản quyền, không biến môi trường "token" khóa module.
- Không telemetry, không tự cài root CA, không ngoại lệ Defender,
  không tự cập nhật từ GitHub của tác giả.
- Launcher dùng cửa sổ Windows Forms chuẩn (có viền/title bar) thay cho
  cửa sổ không viền vẽ tay của bản gốc; lưới nút, nhãn và thứ tự giữ nguyên.
- Module driver bỏ liên kết credit ở footer của bản gốc.

## v0.7.52 UI (2026-12-29) — Launcher một cửa sổ

- Nhánh ui/single-window-0752 dựa trên 40b364f. Launcher hiển thị 9 công cụ, bỏ ô tìm kiếm và các nút chưa có EXE. WinPEInstall.exe vẫn là engine riêng.
- Windows hỏi quyền quản trị lúc mở launcher nếu cần. Công cụ chạy bằng CreateProcessW và kế thừa quyền. WinPE vẫn có thể mở lại công cụ qua Explorer khi thiếu quyền DISM.
- Launcher ghép cửa sổ đã sẵn sàng theo PID, tự chỉnh chiều cao và có thanh cuộn khi thiếu chỗ. Giữ các nhãn NWG sống đến khi đóng công cụ. Nút quay lại chờ module hết bận.
- Đã kiểm tra mở và quay lại trên 9 công cụ trong Windows 11 x64, 17 unit test đạt. Chưa thử cài đặt, khởi động WinPE hoặc DPI 125/150%. Dùng nguyên gói UtilityRebuild-v0.7.52-UI.zip.

### UI FixTab (2026-12-29)

Khi nhúng một công cụ, launcher đặt WS_EX_CONTROLPARENT trên cửa sổ con trước SetParent để Windows có thể duyệt các ô nhập trong khung và trang con. Nếu ghép thất bại, khôi phục kiểu cửa sổ ban đầu.

Kiểm thử hồi quy trên Windows 11 x64 với cấu hình trống. Mở Cài Đặt Win Tự Động, chuyển qua cả 5 tab, nhập dữ liệu thử và nhấn Tab lần lượt ở 4 ô trong Thông báo, đặc biệt ô cuối. Quay lại Nguồn cài đặt, đóng bằng Đóng hoặc Tất cả công cụ. Không lưu hoặc gửi thử. Lặp 3 lần đều thành công. Chưa thử cài hệ điều hành.

## v0.7.53 (2026-12-30) — QR chung Telegram và Zalo

- Tạo QR qua /pair-create. Điện thoại duyệt bằng mã kỹ thuật viên, wizard tự kiểm tra /pair-poll. Chỉ gửi vé riêng trong thân POST. QR không có ticket hoặc bot token.
- Máy chủ Flask/SQLite tại relay/, có cấu hình Docker Compose và HTTPS. Dùng Telegram Bot API và Zalo Bot Platform với đích được đặt trên server. Giữ nhập thủ công cho hạ tầng cũ.
- Gửi trạng thái theo giai đoạn qua /notify-once. QR không sao chép Telegram.json vào staging. Cài đè không theo dõi kết quả của setup.exe sau khi bàn giao.
- Kiểm thử bằng máy chủ cục bộ với bot giả lập và giải mã ảnh QR của wizard. Chưa chạy bot thật, Docker công khai hay cài máy thật.

## v0.7.54 (2026-12-30) — Tự chữa token DISM ở launcher, giữ preflight

- Audit f13065a: preflight check_dism_rights trước format đúng (phủ vắng
  mặt/bị tước/bật thất bại, kết quả không còn bị bỏ qua, cả module WinPE
  lẫn engine), nhưng bản đó gỡ hẳn tự chữa qua Explorer của .52 nên ca
  token thiếu quyền chỉ dừng trước format chứ không cài được.
- .54 khôi phục tự chữa, chuyển lên launcher (trước UI) để module nhúng
  một cửa sổ kế thừa token shell sạch; module độc lập (không hosted) tự
  chữa như .52 nhưng kích hoạt khi bất kỳ quyền nào không bật được.
  Tem chống lặp 120s giữ nguyên; mở lại fail/vẫn thiếu quyền thì
  preflight dừng trước format.
- Kiểm chứng: cargo build --release launcher + cai_dat_win_winpe sạch,
  cargo test --no-run qsu_common + tuy_chinh_windows biên dịch đạt,
  EXE PE32+ x86-64, chuỗi 0.7.54 trong launcher. Chưa test WinPE thật:
  ca chốt mở qua launcher trong WinPE Anhdv, DISM bung 100%.

## v0.7.55 (2026-12-30) — TỐI ƯU DUNG LƯỢNG/KHỞI ĐỘNG + TEM TỰ CHỮA KHÔNG CHẶN TEST LIÊN TIẾP

- **Bằng chứng thực địa .53 (VM w11, 30/12 12:52):** preflight dừng
  đúng trước format, DISM 2/5 quyền (thiếu SeBackup/SeRestore/
  SeTakeOwnership). .54 tự chữa ở launcher phủ đúng ca này; .55 bổ
  sung: tem chống lặp theo từng exe, bản mở lại vẫn thiếu quyền thì
  xoá tem ngay (lần mở tay sau, kể cả test liên tiếp trong 120s,
  được thử tự chữa lại — không lặp vô hạn vì bản đã mở lại chạy
  tiếp tới UI trong phiên đó), mở lại thất bại cũng xoá tem; đặt
  QSU_HEAL_TRIED để preflight ghi rõ "Đã thử tự chữa bằng cách mở
  lại qua explorer.exe (token của shell) mà vẫn thiếu quyền".
- **Tối ưu đo được:** thêm [profile.release] opt-level="s" +
  lto="fat" + codegen-units=1 + strip="symbols" (panic giữ unwind);
  native-windows-gui bỏ default-features="all", chỉ giữ 9 feature
  control thật dùng (file-dialog/progress-bar/notice/list-view/
  tabs/listbox/combobox/frame/textbox) — hết plotters/stretch/libm.
  Số đo trước/sau: tổng 11 EXE 32.862.995 -> 6.954.496 byte
  (-79%); launcher 2.939.932 -> 568.832; CaiDatWinWinPE
  3.195.558 -> 927.232; zip gói 12.679.498 (.52) -> 3.983.538
  byte (-69%, đã gồm Tailscale đóng sẵn 1,4 MB). Dependency duy
  nhất trong cây workspace 33 -> 27. Build release toàn workspace
  38,7s (baseline, cache ấm một phần) -> 53-60s (LTO) — đánh đổi
  thời gian build lấy dung lượng/khởi động.
- **Idle/I/O:** heartbeat module WinPE chỉ ghi khi số liệu đổi hoặc
  mỗi 60s (trước: ghi+flush mỗi 2s = 1.800 dòng/giờ idle, nay tối
  đa 60 dòng/giờ khi đứng yên; chẩn đoán treo giữ nguyên). Tick
  launcher 150ms không còn đọc back.text() cấp phát String, cache
  trạng thái busy. Log flush từng dòng giữ nguyên (an toàn treo).
- **Kiểm chứng:** build release toàn workspace sạch, cargo test
  --workspace --no-run biên dịch đạt; drop_v0.7.55 15 file layout
  như .52, zip testzip OK + MD5 từng entry khớp drop; EXE PE32+
  x86-64; chuỗi 0.7.55/QSU_HEAL_TRIED/thông báo tự chữa có trong
  binary. **Chưa test WinPE thật** — ca chốt: chép gói .55 vào VM
  w11, mở qua launcher trong WinPE Anhdv, DISM bung 100%; nếu vẫn
  2/5 kèm dòng đã thử tự chữa thì gửi UtilityRebuild.log +
  winpe-manual-*.log.

## v0.7.56 (2026-12-30) — SỬA "MỞ LAUNCHER TỰ OUT" (.55)

- **Thực địa:** anh báo mở UtilityRebuild.exe v0.7.55 tự out, không
  chạy. Gốc: tự chữa token .54/.55 thoát tiến trình gốc ngay khi
  ShellExecuteW(explorer.exe) trả >32 — mã đó chỉ nói explorer
  nhận lệnh, shell WinPE mod có thể không sinh tiến trình mới,
  không còn cửa sổ nào. Ngoài WinPE tự chữa đã bị chặn bởi
  running_in_winpe (MiniNT), NWG feature trim chỉ bỏ control
  không dùng (type thiếu feature sẽ lỗi biên dịch, build sạch).
- **Sửa:** bản gốc chờ tối đa 10s file báo sống
  qsu_shell_relaunch_<exe>.alive của bản mở lại; xác nhận sống
  mới thoát (một cửa sổ), hết giờ/mở lại fail thì bản gốc CHẠY
  TIẾP hiện UI, xoá tem, QSU_HEAL_TRIED=1, log dòng "heal:" từng
  nhánh. Bản mở lại báo sống + chạy tiếp UI dù quyền đủ/thiếu.
  Quyết định tách thuần heal_decision + unit test (ngoài WinPE
  không bao giờ tự chữa). Launcher: nâng quyền admin fail/huỷ
  UAC vẫn hiện cửa sổ; panic hook ghi UtilityRebuild.log.
- **Kiểm chứng:** cargo test -p qsu_common --no-run biên dịch đạt,
  build release toàn workspace sạch, EXE PE32+ x86-64, chuỗi
  0.7.56/PANIC launcher trong binary, zip testzip + MD5 entry
  khớp drop. Chưa test WinPE/Windows thật — ca chốt: mở launcher
  phải hiện cửa sổ cả hai môi trường.

## v0.7.57 (2026-12-30) — SỬA GỐC "BẤM LAUNCHER KHÔNG LÊN GÌ" (.55/.56)

- **Log thật .56 (VM w11 WinPE, E:\UtilityRebuild-v0.7.56):**
  privilege SeBackup/SeRestore/SeTakeOwnership có sẵn nhưng bật
  thất bại (AdjustTokenPrivileges ok=1 lỗi 1300), DISM 2/5; heal
  mở lại qua explorer, bản mới báo sống, rồi PANIC launcher
  "not implemented: Loading icons from memory require the
  image-decoder feature"; bản gốc thoát theo. Lặp mỗi lần mở.
  Kết luận: feature trim .55 LÀ thủ phạm — NWG chỉ có đúng một
  stub unimplemented! là image-decoder (icon/bitmap from_bin),
  các feature còn lại thiếu là lỗi biên dịch. .56 chẩn đoán sai
  ở điểm này ("NWG trim không phải thủ phạm").
- **Sửa:** khôi phục "image-decoder" cho cả 11 crate dùng NWG
  (mọi module đều load qsu.ico qua qsu_common::ui, launcher còn
  Bitmap::from_bin cho icon nút). Kiểm chứng binary: chuỗi
  "image-decoder" biến mất khỏi cả 11 EXE (stub đã compile-out),
  launcher 563.712 byte.
- **Logic mới:** launcher mở là HIỆN CỬA SỔ NGAY — bỏ tự chữa
  token ở khởi động launcher. Tự chữa chuyển sang module Cài
  Win WinPE lúc bấm mở (kể cả nhúng): thiếu quyền thì module tự
  mở lại qua explorer.exe, bản mới chỉ báo sống SAU khi build_ui
  xong (report_heal_alive, chờ tối đa 15s), bản cũ mới thoát;
  fail thì chạy tiếp, preflight dừng trước format. Panic hook
  launcher + module WinPE hiện hộp thoại lỗi rõ, không out trắng.
- **Tài liệu:** API listing app (browse config 31, thư mục CÀI
  WINS) thực tế ĐÃ có UtilityRebuild-v0.7.56.zip 3.999.732 byte
  — ảnh anh thấy thiếu .56 là ảnh cũ/cache hiển thị, browse
  cache server chỉ 45s và upload qua API có xoá cache. .57
  upload qua chính API upload của app rồi verify listing.
- **Kiểm chứng:** build release toàn workspace sạch, cargo test
  --workspace --no-run biên dịch đạt, EXE PE32+ x86-64, chuỗi
  0.7.57 trong launcher. Chưa test WinPE thật — ca chốt: trong
  WinPE bấm launcher hiện cửa sổ ngay, rồi DISM bung 100%.

## v0.7.58 (2026-12-30) — MỘT LẦN BẤM VÀO MODULE WINPE

- **Log thật .57 anh up Tài liệu CÀI WINS** (UtilityRebuild.log
  162.394 byte, VM w11 WinPE): launcher pid 1572 mở 13:19:14;
  bấm module 13:19:15.668, bản nhúng pid 3084 DISM 2/5
  (SeBackup/SeRestore/SeTakeOwnership lỗi 1300) heal qua
  explorer, bản mới pid 2392 dựng UI 13:19:16.074 probe
  cua-so-chinh visible=false, báo sống, bản gốc thoát
  13:19:16.079. Launcher .57 thấy con thoát là về màn hình
  chính, không nhận PID mới; cửa sổ module ẩn (hosted) chờ
  timeout 5s mới hiện riêng. Anh bấm tiếp 13:19:18.019,
  13:19:19.710, 13:19:20.765 — tổng 8 start_module trong
  log, mỗi lần cùng mẫu. Sau heal quyền vẫn 2/5.
- **Sửa:** launcher nhận nuôi PID bản mở lại (file báo sống,
  chỉ PID mới trong phiên, còn chạy) vào cùng Session, giữ
  màn hình chờ "Đang mở…", ghép cửa sổ khi READY; dấu .hosted
  cho bản mở lại nhận vai nhúng; chống bấm đúp bằng session
  đang mở + nút quay lại khoá lúc chờ. Heal fail: bản gốc
  hiện UI, preflight dừng trước format như cũ.
- **Kiểm chứng:** build release toàn workspace sạch, cargo
  test --workspace --no-run đạt, zip testzip + MD5 entry
  khớp drop, upload Tài liệu GOOGLE DRIVE>SOFT>CÀI WINS qua
  API app + verify listing .58. Chưa test WinPE thật — ca
  chốt: bấm một lần module hiện nhúng trong launcher.

## v0.7.59 (2026-12-30) — BỎ CHẶN CỨNG PREFLIGHT + DISM DƯỚI SYSTEM

- **Regression:** bản chạy OK là .49/final .52 (mở module trực
  tiếp trong WinPE Anhdv, token Explorer sạch, DISM bung 100%,
  không preflight chặn). f13065a/.53 thêm preflight chặn cứng
  + nhánh single-window module nhúng kế thừa token launcher bị
  tước — ca cài được bị dừng trước format. PhoenixPE shell token
  cũng 2/5 nên heal qua explorer vô ích (log .58 13:35).
- **Sửa:** giữ heal qua explorer (đường .49); thêm đường DISM
  dưới SYSTEM qua service tạm do chính module/engine đăng ký
  (probe 5/5 trước format, stream output, xoá service mọi lối
  ra); mọi đường kiểm trước fail thì cảnh báo + thử DISM trực
  tiếp như bản cũ, không chặn cứng.
- **Kiểm chứng:** build release workspace sạch, cargo test
  --workspace --no-run đạt, zip testzip + MD5 entry khớp drop,
  upload Tài liệu CÀI WINS + verify listing. Chưa test WinPE
  thật — ca chốt chọn C, tick format, BẮT ĐẦU, DISM bung 100%.

## v0.7.60 (2026-12-30) — COPY/DÁN SERIAL XÁC NHẬN Ổ ĐÍCH

- Anh chốt 13:40: nhập serial disk phải có copy/dán, không
  gõ tay nhiều ký tự. Thêm helper clipboard CF_UNICODETEXT
  trong qsu_common::ui (không dependency mới).
- Module WinPE: nhãn hàng xác nhận hiện serial đầy đủ,
  nút Copy serial + Dán cạnh ô nhập (Ctrl+V vẫn dùng
  được), báo đã copy/đã dán trên dòng trạng thái.
- Wizard: nút Copy serial cạnh dòng định danh đĩa, nút
  Dán cạnh ô nhập, phản hồi khớp cập nhật ngay sau dán.
- An toàn giữ nguyên: chốt so khớp serial ổ đích ở cả
  hai bề mặt không đổi, dán sai vẫn chặn.
- Kiểm chứng: build release workspace sạch, cargo test
  --workspace --no-run đạt, zip testzip + MD5 entry khớp
  drop, upload Tài liệu CÀI WINS + verify listing. Chưa
  test WinPE thật — ca chốt Copy serial → Dán → xác nhận
  → DISM bung 100% trên đích C:.

## v0.7.61 (2026-12-30) — TỰ TẠO EFI/MSR KHI CÀI THEO PHÂN VÙNG + CỨU BOOT

- Ca thật .59 13:44: đĩa GPT chỉ C: Windows 65,1GB + D: data
  61,9GB, không ESP; DISM bung 100% rồi chết bcdboot "không
  tìm thấy phân vùng EFI System trên đĩa 0". Anh chốt: khi
  chạy phải format/tạo lại các phân vùng cần chạy như cài
  Win trên Win đang chạy (Windows Setup).
- qsu_common::disk thêm preflight_boot_layout +
  ensure_boot_partition + plan_boot_layout (unit test):
  GPT/UEFI thiếu ESP -> thu nhỏ chính phân vùng đích 280MB
  (hoặc dùng Unallocated sẵn), tạo ESP 260MB FAT32 đúng GUID
  loại + MSR 16MB, gán ký tự tạm, xác minh liệt kê thật;
  không đụng D data. MBR/BIOS thiếu System Reserved -> thu
  nhỏ đích 104MB tạo System 100MB NTFS active; hết slot
  primary -> self-boot đặt active. Có ESP: dùng lại, chỉ
  format lại khi hệ file không phải FAT32.
- Tiền kiểm layout trước format/DISM ở module WinPE +
  engine preserve; tạo phân vùng boot sau format, trước
  DISM. finalize_boot tự ensure trước bcdboot.
- Nút "Cứu boot EFI" trong module WinPE: phân vùng đã có
  Windows mà thiếu ESP/bcdboot thì tạo ESP + bcdboot,
  không format/bung lại. HUONG-DAN có bước tay diskpart
  dự phòng copy-paste được.
- Kiểm chứng: cargo test qsu_common boot_layout --no-run
  đạt (7 test logic layout), build release workspace sạch,
  EXE PE32+ x86-64, zip testzip OK 15 file. Chưa test WinPE
  thật — ca chốt Cứu boot trên C đã bung Windows + cài mới
  theo phân vùng đĩa GPT chưa ESP, D data nguyên vẹn.

## v0.7.66 (2026-12-30) — SỬA ESP KHÔNG MOUNT (DEVICE NOT READY)

- Ca thật .65 15:01: Cứu boot fail 43s, đích boot phân vùng #3 đĩa 0 ký tự K:, bcdboot SYSTEM mã 4 thiếu bootmgfw, thủ công chép bootmgfw device not ready os error 21; trước đó F:/J:/W: cùng lỗi. Layout MiniTool: C 63.85 + Recovery 1024 + SYSTEM EFI 260 FAT32 + MSR 16 + D data — #3 đúng ESP, volume không mount/ghi được thật.
- `repair_boot_volume` trong qsu_common::disk: diskpart detail partition/volume (log GUID/FS/mount), online volume, attributes clear readonly/hidden, ESP chưa có BCD/bootmgfw thì format quick FAT32 label SYSTEM + assign lại ký tự + xác minh extent/FAT32/ghi thử. Chạy TRƯỚC chốt boot khi boot files thiếu; chốt boot fail device-not-ready/os error 21/mã 4 thì sửa ESP rồi thử lại một lần. Tổng chốt boot giữ dưới ~60s.
- Kiểm chứng: cargo test --workspace --no-run đạt, build release workspace sạch. Chưa test WinPE thật — ca chốt Cứu boot EFI ghi BCD/bootmgfw, reboot vào Windows, D nguyên vẹn.

## v0.7.65 (2026-12-30) — GIAO DIỆN GỌN MỘT CỬA SỔ + KÝ TỰ ESP XÁC MINH THẬT

- Ảnh .64 14:52: khoảng trống lớn giữa Nguồn và Ổ đĩa đích,
  nhãn 01/02/04 biến mất, log đáy bị cắt phải cuộn. Anh chốt:
  xoá "Bộ công cụ Windows", 01/02 chỉ nạp bộ cài thu gọn một
  hàng. Bố cục mới 984x618 cố định vừa 1024x768 cả khi nhúng
  launcher (header launcher 54->44, bỏ tiêu đề), 01+02 một
  hàng h68, 03 bảng h66 + hàng nút, 04 tài khoản 1 hàng 4 ô,
  05 log h84 cố định đáy tự cuộn dòng mới nhất, nút chính luôn
  thấy. Nhãn nhóm đưa HWND_TOP hết bị Frame che.
- Cứu boot .64 fail 14:53: ESP gán ký tự F: trùng DVD ISO
  tiny191126, probe gốc đạt nên dùng lại, chép bootmgfw chết
  "device is not ready" (21); bcdboot trực tiếp treo 15s.
  verify_boot_letter: extent khớp (đĩa,offset) + FAT32/NTFS
  đúng loại + ghi thử; ký tự xung đột bỏ qua không gỡ ổ khác,
  gán ký tự trống thật thử tối đa 6 ứng viên. Token thiếu
  quyền: bỏ bcdboot/bcdedit trực tiếp, SYSTEM trước + thủ công.
- Kiểm chứng: cargo test --workspace --no-run đạt, build
  release workspace sạch. Chưa test WinPE thật — ca chốt:
  Cứu boot EFI ghi BCD/bootmgfw thật, reboot vào Windows,
  giao diện vừa màn hình không cuộn, log thấy dòng mới nhất.

## v0.7.64 (2026-12-30) — CHỐT BOOT 3 ĐƯỜNG KHÔNG TREO + MỞ NHANH

- Ca thật .63 14:34-14:37: Cứu boot kiểm layout xong,
  đứng "chốt bcdboot" ~35%; heartbeat chỉ vào log, nhãn
  UI tĩnh; bcdboot SYSTEM timeout 120s x2, service child
  không kill thật, stdin không đóng.
- disk::finalize_boot_files 3 đường: bcdboot trực tiếp
  15s (/l en-us) -> SYSTEM 20s (job timeout + kill child
  trong service, stdin null) -> thủ công chép
  bootmgfw/bootx64 (BIOS bootmgr) + bcdedit /createstore
  + osloader GUID trỏ phân vùng Windows, BCD cũ .qsu-bak.
  bcdedit chuẩn hoá trực tiếp 8s -> SYSTEM 8s. Wipe/
  rebuild module+engine dùng finalize_boot_on_letter.
- Heartbeat UI 2s kèm giây chờ (Cứu boot + cài bước 6).
- Mở module: bỏ cross_check diskpart 20s + vol 5s/ổ,
  hiện danh sách ổ ngay rồi quét đĩa nền, log
  [Thời gian mở]. Worst-case mở giảm 20s+5s/ổ.
- Kiểm chứng: cargo test --workspace --no-run đạt
  (thêm test parse GUID osloader), build release sạch.
  Chưa test WinPE thật — ca chốt cài lại chọn C giữ D /
  Cứu boot, chốt dưới ~60s, reboot vào Windows.

## v0.7.63 (2026-12-30) — NHẬN DIỆN ESP ĐÚNG + DỌN BOOT TRÙNG + NHANH + HEARTBEAT

- Ca thật 14:08/14:11/14:12: layout đĩa thật sạch
  (C 63,85GB + Recovery 1024 + SYSTEM 260 EFI +
  MSR 16 + D data 61,87) nhưng This PC hiện hàng
  loạt SYSTEM G-U (ký tự tạm/stale), cứu boot .62
  lâu/đứng giữa chừng không heartbeat. Tiền kiểm
  layout PhoenixPE: PowerShell Get-Disk không chạy,
  liệt kê dự phòng để ESP kind=Unknown nên ESP đã
  có không được nhận ra; mỗi lượt gán thêm ký tự.
- Nhận diện ESP/MSR/Recovery bằng diskpart detail
  partition (GUID loại) hợp nhất trong
  disk_and_target + finalize_boot, không cần
  PowerShell. Đã có ESP thì dùng lại (ưu tiên ESP
  có BCD/bootmgfw), log "Đã có EFI System #x —
  dùng lại, không tạo thêm". Idempotent.
- Nút "Dọn boot trùng" module WinPE: liệt kê kế
  hoạch, xác nhận serial đĩa (Copy/Dán), giữ 1
  ESP/1 MSR/1 Recovery/1 System, xoá trùng thật
  (trần dung lượng, đối chiếu lại trước xoá),
  extend C nếu liền kề, gỡ ký tự thừa/stale.
  Không đụng C Windows/D data/ổ công cụ.
- Tốc độ: WinPE bỏ qua PowerShell fail-nhanh,
  cache định danh 60s + layout diskpart 15s, log
  [Thời gian] từng bước; chốt boot xong gỡ ký tự
  tạm ESP/Recovery. Cứu boot kỳ vọng 10-30s.
- Timeout cứng + heartbeat 5s: bcdboot/reagentc
  120s, bcdedit 60s, diskpart 180s (trước đây
  run_privileged mặc định 1800s); heartbeat log
  ghi bước đang chờ, UI hiện tên bước cứu boot.
- Kiểm chứng: cargo test --workspace --no-run đạt
  (test parser detail partition, apply kinds nhận
  ESP sẵn, plan dọn trùng giữ BCD/không đụng data,
  ESP to bất thường không xoá), build release sạch.
  Chưa test WinPE thật.

## v0.7.62 (2026-12-30) — BCDBOOT + MỌI LỆNH TRIỂN KHAI QUA SYSTEM

- Log thật anh up CÀI WINS: manual 13:50 token 2/5, probe
  SYSTEM 5/5, format C trực tiếp đạt, DISM SYSTEM bung
  13:50:03-13:52:48 mã 0, chết bcdboot thiếu ESP (.60);
  rescue 13:53:33-35 diskpart trực tiếp thu nhỏ C 65.1->
  64.9GB, tạo ESP #2 + MSR, gán T:/U:, bcdboot 13:53:37
  hai lần 1314 c0000061 thiếu BCD trên U:.
- Ca thật .61 13:54: Cứu boot tạo ESP xong (phân vùng #2 đĩa 0,
  ký tự U:) nhưng bcdboot chết 1314 "BFSVC Error: Could not open
  the BCD template store. Status = [c0000061]", thiếu
  U:\EFI\Microsoft\Boot\BCD. DISM qua SYSTEM từ .59, bcdboot vẫn
  token bị tước 2/5.
- qsu_common::sys thêm run_privileged_logged(+timeout): cùng
  đường với DISM — token đủ 5/5 trực tiếp; thiếu quyền trong
  WinPE chạy qua service SYSTEM tạm; ngoài WinPE luôn trực
  tiếp. Route cache từ plan_dism_route, chưa plan thì tự plan
  (ca Cứu boot đứng riêng).
- Rà pipeline: bcdboot (finalize_boot + wipe module + wipe
  engine), bcdedit chuẩn hoá entry, reagentc WinRE, reg
  load/add/query/unload hive offline, DISM Add-Driver
  engine — qua runner. diskpart/format GIỮ trực tiếp: log
  thật 13:53 chứng minh shrink/tạo ESP/gán ký tự/format
  chạy trực tiếp đạt, và ký tự ổ gán trong phiên SYSTEM có
  thể không hiện ở tiến trình chính. Liệt kê chỉ đọc
  (diskpart list, Get-Disk, vol, DISM Get-WimInfo, icacls thư
  mục tự tạo) giữ trực tiếp.
- Cứu boot chạy lại trên ESP U: sẵn có: ensure dùng lại ESP,
  không tạo trùng, chỉ bcdboot SYSTEM + kiểm chứng BCD/
  bootmgfw thật.
- Kiểm chứng: cargo test --workspace --no-run đạt, build
  release workspace sạch. Chưa test WinPE thật — ca chốt Cứu
  boot .62 trên trạng thái hiện tại, boot vào Windows.
- Rà layout theo logic anh chốt 13:58 (chọn đĩa cài, format
  NTFS, phải chia các phân vùng cài Win như cài trực tiếp):
  toàn đĩa GPT = ESP 260 FAT32 + MSR 500 + Recovery 1024
  NTFS WinRE GUID/attrs + Windows NTFS; MBR = System 100
  NTFS active + Windows NTFS + Recovery 1024 id27 (wipe +
  rebuild cùng script); theo phân vùng = format NTFS đích
  + tự tạo ESP/MSR hoặc System khi thiếu (.61). Không thiếu
  chỗ nào, không đổi layout đã chứng minh thực địa.
- Anh chốt 13:59-14:00: chọn nguyên ổ mất D, chọn C thì
  thiếu EFI/MSR/Recovery — chế độ phân vùng nay tự cắt từ
  chính C tạo đủ EFI 260 FAT32 + MSR 16 + Recovery 1024
  NTFS GUID WinRE/attrs (MBR System 100 active + Recovery
  id27), D không đụng; đã có ESP thiếu Recovery cắt 1028MB
  bổ sung, không tạo trùng; finalize chép WinRE + reagentc
  qua SYSTEM (Core bỏ WinRE). Một lần bấm cài tự lo layout
  + quyền, log [Bước layout]/[Bước WinRE] từng bước.
## v0.7.67 (2026-12-30) — REPO THAM KHẢO + LOG DISM BỀN
- Khảo sát GitHub: winutil (MIT), Winhance (PolyForm Shield),
  UnattendedWinstall (MIT), tiny11builder, Sophia Script (MIT),
  Atlas (GPL-3.0), Dism++, mysysprep (MIT), schneegans unattend.
  Bảng repo/ý tưởng/giấy phép trong README.
- Áp chắc chắn: DISM /LogPath bền cạnh log QSU + đo thời gian/
  MB/s bung ảnh, cả module WinPE lẫn engine.
- Chưa áp: /Verify, /Compact ổ nhỏ, preset đọc-trước, ResetBase.

## v0.7.68 (2026-12-30) — SỬA ESP: SCRIPT DISKPART TỰ HỦY TRƯỚC FORMAT
- Log thật winpe-rescue-boot-20261230-1512.log (.66): ESP #3
  đúng GUID c12a7328, FAT32 SYSTEM 260MB Hidden, ký tự F:
  theo diskpart nhưng liệt kê báo chưa có; gán L: rồi M:,
  probe gốc ghi được. Script sửa ESP chết ở `online volume`:
  diskpart từ chối lệnh trên ESP và HỦY toàn bộ script, nên
  format/assign phía sau không bao giờ chạy; bcdboot SYSTEM
  mã 4 sau 20s, thủ công device not ready.
- Sửa: bỏ online/attributes khỏi script sửa ESP (chỉ select +
  detail + format FAT32 + assign), repair chỉ tính đạt khi
  diskpart báo successfully formatted; probe xác minh tạo
  thư mục con thật; quét extent mọi ký tự dùng lại ký tự đã
  gán (hết L rồi M); thủ công fail qua ký tự thì thử lại qua
  volume GUID path.
- Kiểm chứng: cargo test --workspace --no-run + build release
  sạch. Chưa test WinPE thật — ca chốt Cứu boot EFI .68 ghi
  BCD/bootmgfw, reboot vào Windows, D nguyên vẹn.

## v0.7.69 (2026-12-30) — DỌN BOOT TRÙNG GỠ KÝ TỰ THẬT + SERIAL ĐĨA
- Anh: 'bấm dọn trùng có được đâu' — hàng Local Disk H:-Z:
  không gỡ được. Nguyên nhân: kế hoạch chỉ lấy ký tự thứ 2+
  của phân vùng giữ lại qua GetVolumePathNames (ESP ẩn không
  trả đủ); gỡ dùng DeleteVolumeMountPointA chuỗi Rust không
  NUL kết thúc nên không bao giờ đạt, vẫn báo theo kế hoạch.
- Sửa: quét mọi ký tự A-Z (GetLogicalDrives + QueryDosDevice +
  extent khớp loại phân vùng + FS/nhãn + probe gốc), phán quyết
  thuần classify_letter_removal: giữ C Windows/D data/E tool/
  B Ramdisk/X Boot/Y DVD PhoenixPE/removable/mạng/phân vùng
  thường; gỡ ký tự trỏ ESP/MSR/Recovery/System ẩn (mọi ký tự)
  và stale không hệ file/probe fail. Kế hoạch + log [quét ký tự]
  từng ký tự kèm lý do.
- Gỡ 4 đường, xác minh biến mất thật sau từng đường:
  DeleteVolumeMountPointW, mountvol /D, diskpart remove letter,
  DefineDosDevice exact-remove/plain. Đếm gỡ theo xác minh,
  chưa gỡ được liệt kê rõ, không báo khống.
- Serial: ngữ cảnh Dọn boot trùng Copy serial ĐĨA DP-... ưu
  tiên tuyệt đối, nhãn ghi serial ĐĨA, xoá ngữ cảnh FORMAT cũ;
  FORMAT ổ C giữ Copy serial volume. Ca 15:43 chép E2F3-CCA0.
- Kiểm chứng: cargo test --workspace --no-run + build release
  sạch, test phán quyết H-Z gỡ/CDEBXY giữ. Chưa test WinPE thật
  — ca chốt Dọn boot trùng: kế hoạch H:-Z:, Copy serial đĩa ->
  Dán -> xác nhận, This PC sạch ký tự thừa, D nguyên vẹn.

## v0.7.70 (2026-12-30) — TẮT CHECK UPDATE Ở OOBE
- Anh gửi ảnh VM OOBE 'Checking for updates', hỏi vì sao + tắt sao.
  Nguyên nhân: OOBE Win11 tự check ZDP khi có mạng trước first
  logon; ProtectYourPC=3/HideOnlineAccountScreens không chặn;
  AUOptions=2 chỉ đặt ở FirstLogonCommands nên quá muộn; engine
  tự động tắt WU offline từ .42 nhưng module WinPE cài tay chưa
  từng gọi cơ chế đó.
- Sửa: qsu_common::wu dùng chung engine + module WinPE. Offline
  trước boot đầu: NoAutoUpdate=1 (+AUOptions=2 khi ô 'Windows
  Update hỏi trước khi tải' tick, mặc định) + vô hiệu
  wuauserv/UsoSvc/WaaSMedicSvc + BypassNRO=1. First logon
  PostInstall gỡ NoAutoUpdate, giữ AUOptions=2, khôi phục dịch
  vụ Manual. Bỏ tick = tắt hẳn như .42.
- Kiểm chứng: cargo test --workspace --no-run + build release.
  Chưa test WinPE thật — ca chốt cài chọn C giữ D, OOBE không
  dừng Checking for updates, vào desktop, log v0.7.70.
- Bổ sung cùng .70: OOBE tối ưu toàn diện, giữ mặc định
  tiếng Anh en-US (anh đính chính, không đặt vi-VN),
  HideLocalAccountScreen, BypassNRO, ProtectYourPC=3,
  tzutil SE Asia first logon cả CORE.
- Preset tối ưu sau cài .70: telemetry/quảng cáo/Copilot/
  Widgets tắt bằng policy, DiagTrack/dmwappush/RetailDemo/
  MapsBroker disabled giảm RAM, rollback ghi README,
  không đụng Update/Defender.
