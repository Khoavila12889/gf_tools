# Utility Rebuild — Bộ công cụ hỗ trợ kỹ thuật Windows

Bản dựng lại **độc lập (clean-room)** của bộ tiện ích "Quick System Utility
v2026.1.3 - Pro" (32 chức năng), viết hoàn toàn mới bằng **Rust** — mỗi module
là một file `.exe` native độc lập, giao diện tiếng Việt. Mục tiêu là **tương
đương về chức năng** với công cụ gốc mà người dùng đang sử dụng hợp pháp,
không sao chép mã nguồn, tài nguyên đồ họa hay văn bản của bản gốc (ngoại trừ
các nhãn nút chức năng — vốn thuần túy mô tả tính năng).

**Phiên bản hiện tại v0.7.70** dùng launcher một cửa sổ. Trong **Cài Đặt Win Tự Động → Thông báo**, tạo một QR, quét bằng Zalo hoặc camera rồi chọn Telegram, Zalo hoặc cả hai. Bot token và nơi nhận được cấu hình một lần trên máy chủ. Xem [triển khai QR Relay](relay/README.md), [hướng dẫn kỹ thuật viên](docs/HUONG-DAN-SU-DUNG.md) và [lịch sử build](BUILD_NOTES.md).

## Luồng đầy đủ v0.7.70 (2026-12-30)

- Giao diện module WinPE gọn một cửa sổ 984x618 vừa WinPE 1024x768
  không cuộn trang: xoá tiêu đề "Bộ công cụ Windows" ở launcher,
  01 Nguồn + 02 Phiên bản một hàng gọn (chỉ nạp bộ cài), 03 Ổ đĩa
  đích, 04 Thiết lập 2 cột gọn (tài khoản 1 hàng 4 ô), 05 Tiến
  trình + log cố định chiều cao ở đáy, log tự cuộn dòng mới nhất,
  nút BẮT ĐẦU CÀI ĐẶT/Khởi động lại/Đóng luôn thấy. Nhãn mục
  01-05 luôn hiện (không bị Frame che).
- Chốt boot: ký tự ESP chỉ dùng khi xác minh extent khớp đúng
  phân vùng + hệ file FAT32 + ghi thử được — ký tự xung đột
  DVD/ISO/stale (F:/W: ca 14:49-14:53) bị bỏ qua, gán ký tự
  trống thật khác. Token thiếu quyền: bỏ bcdboot trực tiếp
  (treo 15s trong PhoenixPE), đi SYSTEM trước rồi thủ công.

## Luồng đầy đủ v0.7.64 (2026-12-30)

**Launcher một cửa sổ:** mở `UtilityRebuild.exe` là hiện cửa sổ ngay,
không tự chữa/tự thoát lúc mở. Bấm công cụ thì module nhúng trong cùng
cửa sổ (một lần bấm là vào, có màn hình chờ + heartbeat); quay lại bằng
nút Tất cả công cụ. Gói tối ưu từ .55: 11 EXE ~7MB, zip ~4MB
(opt-level s + LTO + strip, NWG chỉ feature thật dùng + image-decoder).

**Cài Windows trong WinPE (luồng chuẩn, một lần bấm):**
1. Mở module: khung giao diện + danh sách ổ hiện ngay, quét đĩa vật lý
   chạy nền có trạng thái (log `[Thời gian mở]`); không đối chiếu
   diskpart/vol thừa lúc mở.
2. Chọn nguồn ISO/WIM/ESD/SWM → Nạp nguồn → chọn phiên bản.
3. Chọn đích:
   - **Phân vùng C:** (giữ D data): format NTFS phân vùng đích; thiếu
     EFI/MSR/Recovery thì tự cắt từ chính C tạo đủ EFI 260MB FAT32 +
     MSR 16MB + Recovery 1024MB như Windows Setup, D không đụng.
   - **Toàn bộ ổ đĩa:** xoá & chia lại từ đầu (GPT: EFI/MSR/Recovery/
     Windows; MBR: System/Windows/Recovery) — mất mọi phân vùng trên
     đĩa đó, gồm D nếu cùng đĩa.
4. Xác nhận serial: nút **Copy serial → Dán** (hoặc Ctrl+V), không gõ
   tay; sai serial vẫn chặn.
5. Quyền triển khai: token đủ thì DISM/bcdboot trực tiếp; token bị
   tước (WinPE mod 2/5) thì DISM + lệnh triển khai chạy dưới SYSTEM
   qua service tạm tự xoá. Không chặn cứng preflight.
6. Bung DISM → chốt boot 3 đường dưới ~60s: bcdboot trực tiếp 15s →
   bcdboot SYSTEM 20s (kill thật) → thủ công chép bootmgfw/bootx64 +
   `bcdedit /createstore` tạo BCD/osloader. Kiểm chứng BCD + bootmgfw
   thật, heartbeat UI mỗi 2s kèm giây chờ, không đứng im.
7. WinRE vào Recovery (trừ Tiny11 Core), unattend/tự thiết lập,
   khởi động lại vào Windows mới.

**Cứu boot EFI / Dọn boot trùng:** chỉ cho ca cũ/lỗi giữa chừng
(Windows đã bung mà thiếu BCD/ESP, ký tự ổ thừa) — luồng cài mới
không cần bấm hai nút này. Idempotent: dùng lại ESP sẵn có, không
tạo phân vùng trùng, không đụng D data/ổ công cụ.

**Ca test WinPE chốt:** VM/máy thật, chọn C giữ D, cài từ đầu →
DISM 100% → chốt boot ghi đường đạt → reboot vào Windows, D nguyên.
Log: `QSU-Logs\winpe-manual-*.log`, `winpe-rescue-boot-*.log`.

## Trạng thái

- **9 công cụ có giao diện và 1 engine WinPE** (liệt kê bên dưới); launcher chỉ hiển thị các công cụ đã triển khai.
- Module trọng điểm — **Cài Đặt Win Tự Động** — đã chạy trọn vẹn trên máy
  thật (máy test chuyên dụng, vòng lặp: chạy thử → gửi log → chẩn đoán →
  sửa → bản mới): wizard staging → engine trong WinPE chia đĩa, bung ảnh,
  gắn boot → Windows mới tự chạy qua OOBE vào desktop bằng tài khoản đã
  đặt, không cần người trông. Riêng ảnh Windows rút gọn (Tiny11 Core)
  từng lỗi CRITICAL_PROCESS_DIED (0xEF) ở lần boot đầu — đã chẩn đoán
  đến gốc (entry boot do bcdboot dựng theo BCD-Template đã bị sửa trong
  ảnh) và sửa ở v0.7.25 bằng bước chuẩn hoá entry boot; kiểm chứng thực
  địa thành công ngày 2026-11-20.
- **Đường vào sau cài đã kiểm chứng thực địa trọn vòng (2026-12-02):**
  ca cài mới hoàn toàn không người trông — Windows mới tự bật Remote
  Desktop và tự join Tailscale bằng auth key, kỹ thuật viên remote vào
  được ngay, máy client cần **0 thao tác chuẩn bị** (từ v0.7.31 gói
  phát hành kèm sẵn bộ cài Tailscale chính hãng). Cùng một auth key
  dùng lại được cho nhiều máy (key reusable — đã xác nhận thực địa).
- **Tự cài ứng dụng cơ bản** (UltraViewer, Chrome, 7-Zip, Notepad++,
  VLC, SumatraPDF + UniKey dạng để-sẵn) chạy ở lần đăng nhập đầu cho
  **cả hai hồ sơ STANDARD và CORE** từ v0.7.32 (trước đó hồ sơ CORE
  bỏ qua bước này — nguyên nhân các ca thực địa thiếu ứng dụng).
- **Lính canh Tailscale tự chữa (v0.7.33):** scheduled task quyền
  SYSTEM kiểm tra mỗi 5 phút + lúc khởi động; máy bị rớt khỏi tailnet
  (ví dụ backend tự văng về trạng thái chưa đăng nhập — đã gặp thực
  địa 2026-12-02) thì tự join lại, người tại chỗ không phải làm gì.
  Đã đóng gói, chờ kiểm chứng thực địa.
- **Module WinPE tự chữa token bị tước quyền (v0.7.52 — bản sửa lỗi):** bản .51 đo được tận gốc ca 1314 qua launcher (log 10:42 ngày 08/12/2026): token của module có đủ tên 5 privilege DISM nhưng 3 quyền cốt lõi bị đánh dấu ĐÃ TƯỚC (SE_PRIVILEGE_REMOVED) — còn tên mà bật lại trả lỗi 1300, DISM chết 1314; tiến trình do Explorer của WinPE mở trực tiếp mang token sạch nên cài được. Từ .52, module khởi động trong WinPE mà phát hiện token bị tước sẽ tự mở lại chính nó qua explorer.exe (nhận token của shell) rồi mới chạy, có tem chống lặp 120 giây; kiểm toán token nay ghi attrs thô + danh tính token + tiến trình cha ở cả launcher lẫn module. Chờ kiểm chứng thực địa: mở qua launcher — module tự mở lại một lần, DISM phải bung 100%.
- **Font tiếng Việt trong trình chọn ổ đĩa/file + đường mở module qua launcher đo bằng log (v0.7.51 — bản sửa lỗi):** hai việc từ thực địa sáng 08/12/2026. (1) Anh báo font lỗi khi chọn disk/file: hai danh sách của trình duyệt file trong module WinPE không gắn font nên dùng font mặc định của NWG — vào WinPE rút gọn là vỡ dấu ("ổ cố định", "[Thư mục]" thành ký tự rác); nay mọi danh sách/combo của module gắn font chuẩn Segoe UI (`ui::font_normal`), nhãn đường dẫn bỏ Consolas sang Segoe UI, danh sách ổ đĩa trong panel cao 68px (3 dòng). (2) Ca chốt của .50 chạy lúc 10:18: mở QUA LAUNCHER vẫn DISM Error 1314 với đúng mẫu 2/5 privilege như verb "runas" — verb "open" KHÔNG sửa được lỗi này, token bị tước ở khâu khác. Từ .51, trong WinPE launcher chạy module bằng CreateProcessW (con kế thừa token của launcher nguyên vẹn, bỏ hẳn ShellExecute; lỗi mới lùi về "open") và cả launcher lẫn module đều ghi dòng kiểm toán token vào UtilityRebuild.log lúc khởi động — ca test tiếp theo đối chiếu hai dòng là định vị được khâu tước, không đoán nữa. Windows thường giữ nguyên "runas". Chờ kiểm chứng thực địa (mở qua launcher trong WinPE: DISM phải bung 100%; chữ trong trình chọn file phải nguyên dấu).
- **Launcher hết lỗi DISM 1314 trong WinPE + khung chọn ổ đích lớn hơn (v0.7.50 — bản sửa lỗi):** thực địa 08/12/2026 đối chứng dứt khoát — cùng module .49, mở QUA LAUNCHER thì DISM chết Error 1314 (verb "runas" của launcher sinh token bị tước SeBackup/SeRestore/SeTakeOwnership trên bản WinPE mod; log .49 ghi lỗi 1300 khi module tự bật privilege), mở TRỰC TIẾP trong thư mục modules thì cài TRỌN CA (format → bung ảnh 100% → chốt boot → "hoàn tất, sẵn sàng khởi động lại vào Windows mới"). Từ .50 launcher tự nhận diện WinPE (khoá MiniNT) và mở module bằng "open" trong WinPE; Windows thường vẫn "runas". Đồng thời nới khung danh sách ổ đĩa đích của module theo yêu cầu của anh: cao 68px ngay ở màn hình 1024×768 (trước 56px, ~1 dòng) và tự nới theo chiều cao màn hình tối đa +120px (màn hình 864 → 164px, ~6 dòng); cửa sổ và các nhóm dưới dịch tương ứng, token giao diện giữ đúng chuẩn. Đã đóng gói, chờ kiểm chứng thực địa (mở qua launcher trong WinPE chạy lại ca Tiny11 phải bung tới 100%; khung đích thấy nhiều dòng cùng lúc).
- **DISM hết lỗi quyền và thiếu bộ nhớ trong WinPE mod (v0.7.49 — bản sửa lỗi):** thực địa 08/12/2026 trên máy ảo w11 (WinPE Anhdv): bản .48 qua bước format trong ~1 giây nhưng DISM do module gọi chết **Error 1314** (thiếu privilege — module chạy trong phiên desktop của WinPE mod, không phải SYSTEM) ngay ở khởi động; cùng lệnh DISM chạy từ CMD cùng phiên qua được bước quyền nhưng chết **Error 14** (thiếu bộ nhớ: RAM máy ảo ít + scratch mặc định trên ramdisk X:). Nay cả engine lẫn module WinPE dùng chung bước chuẩn bị trong thư viện chung: kiểm tra và BẬT năm privilege DISM cần trên token tiến trình (ghi log từng privilege: đã bật sẵn / vừa bật / không có), DISM kèm `/ScratchDir` trên chính phân vùng đích, và log ghi dung lượng RAM ngay đầu ca. Đã đóng gói, chờ kiểm chứng thực địa (chạy lại ca cài Tiny11 trên máy ảo w11 đã tăng RAM lên 8 GB: DISM phải bung ảnh qua 100%, log có đủ dòng privilege + RAM + scratch).
- **Sửa treo bước format trong WinPE (v0.7.48 — bản sửa lỗi):** thực địa 08/12/2026 (máy ảo w11, WinPE Anhdv): bước format của module Cài Đặt Win = WinPE đứng im hơn 8 phút — ảnh PE rút gọn không có format.com, đường dự phòng diskpart chờ dịch vụ Virtual Disk vô hạn vì chạy không giới hạn thời gian (log dừng đúng ở lệnh `diskpart /s`). Nay cơ chế format là MỘT hàm dùng chung trong `qsu_common::disk` cho cả engine lẫn module WinPE (gỡ hai bản sao): format.com gọi theo đường dẫn tuyệt đối trong SystemRoot, script diskpart thêm dòng `exit` chốt cuối, cả hai đường giới hạn 120 giây (quá hạn thì huỷ tiến trình con và bước format dừng có báo), và đường nào báo thành công cũng phải qua probe ghi-xoá một file tạm trên chính phân vùng đích. Đã đóng gói, chờ kiểm chứng thực địa (chạy lại ca cài Tiny11 trên máy ảo w11: bước format phải qua trong vài giây, hoặc dừng kèm dòng log rõ ràng thay vì treo).
- **Sửa lỗi bấm nút trong WinPE + nhật ký thống nhất (v0.7.47 — bản sửa lỗi):** ba log chẩn đoán .44–.46 chốt được tầng lỗi: nút hiện/mở khoá/đúng vị trí, toạ độ cú nhấn rơi đúng vào hình chữ nhật của nút (kể cả Đóng), DPI 96 — nhưng sự kiện bấm không bao giờ phát sinh, cú nhấn bị tầng hit-testing giao cho một cửa sổ không phải nút. Wizard (cùng thư viện giao diện) chạy bình thường trong cùng phiên WinPE, nên module WinPE được dựng lại đúng mẫu wizard: xoá cửa sổ top-level thứ hai (trình duyệt file thành panel bảy control trong chính cửa sổ chính), còn một handler sự kiện duy nhất bọc bắt panic như wizard, năm Frame nhóm bị đẩy xuống đáy z-order (chỉ còn trang trí); bảng tra tên trong log nay gọi được tên cửa sổ chính và cả năm Frame. Kèm quy định của anh (05/12/2026): **mọi module ghi vào MỘT file `UtilityRebuild.log`** ở thư mục gốc của bộ công cụ (logger dùng chung trong `qsu_common::log`, mỗi dòng gắn thẻ tên module) — module WinPE thôi ghi file riêng `CaiDatWinWinPE.log`, toàn bộ nhật ký chẩn đoán của nó chuyển vào file chung với thẻ `[CaiDatWinWinPE]`. Đã đóng gói, chờ kiểm chứng thực địa (mở module trong WinPE Anhdv: Chọn file → Nạp nguồn → Quét lại → Đóng phải phản hồi; file log chung phải có dòng mở phiên của từng module đã mở).
- **Nhật ký chẩn đoán cho module WinPE (v0.7.44 — bản chẩn đoán thuần):** module Cài Windows trong WinPE tự ghi file `CaiDatWinWinPE.log` cạnh exe — mốc khởi động/liệt kê ổ đĩa (từng subprocess diskpart/vol kèm thời lượng)/mọi lần bấm nút/hộp thoại/nhịp tim 2 giây, flush sau từng dòng — để lần chạy thực địa sau chỉ đúng lời gọi đang kẹt trong ca module hiện giao diện nhưng không thao tác nào có tác dụng trong WinPE Anhdv (thực địa 2026-12-05, kể cả nút Đóng). Chỉ thêm log, không đổi hành vi so với v0.7.43; ca lỗi còn MỞ, chờ file log thực địa.
- **Nhật ký chẩn đoán hình học: toạ độ cú nhấn + bảng rect (v0.7.46 — bản chẩn đoán thứ ba):** log thực địa của v0.7.45 cho thấy khởi động + liệt kê khoẻ (~760 ms), dòng kiểm tra ghi cửa sổ chính và mọi nút chính đều hiện và mở khoá — nhưng 52 sự kiện nhấn/thả chuột trong phiên không khớp một nút bấm nào (chỉ trúng ô nhập driver và một nhãn, còn lại là nền cửa sổ) và số lần bấm nút bằng 0 ở mọi nhịp tim. Bản v0.7.46 ghi thêm vào cùng file log: toạ độ at=(x,y) cho mọi dòng nhấn/thả chuột (tính bằng Win32 ngay tại thời điểm sự kiện — NWG 1.0.13 không đính toạ độ vào sự kiện nhấn chuột), bảng hình chữ nhật trong hệ toạ độ client của cửa sổ chính cho các control chính sau khi dựng giao diện và ở cuối mỗi lần làm mới giao diện, và một dòng DPI của cửa sổ chính. Đối chiếu toạ độ cú bấm với hình chữ nhật của nút sẽ phân định được: lệch toạ độ vẽ/trúng, control khác chồng lên nút, hay hình học của nút bị dời. Vẫn chỉ thêm log, không đổi hành vi so với v0.7.45; ca lỗi còn MỞ, chờ file log thực địa của bản .46 (mở module, bấm mỗi nút một lần thật chậm, chờ ~10 giây, gửi log về).
- **Nhật ký chẩn đoán bổ sung: ghi loại sự kiện (v0.7.45 — bản chẩn đoán thứ hai):** log thực địa của v0.7.44 cho thấy module khởi động hoàn toàn khoẻ (build_ui 183 ms, liệt kê xong ~1 giây, refresh chạy trọn, nút mở khoá, nhịp tim 100+ nhịp busy=false, không hộp thoại nào từng hiện) nhưng bộ đếm sự kiện tăng tới 734 trong ~85 giây mà không một lần bấm nút nào tới được handler, kể cả nút Đóng. Bản v0.7.45 ghi thêm vào cùng file log từng sự kiện KÈM LOẠI và control đích danh — nhấn/thả chuột, bấm nút, chọn danh sách, focus danh sách đích, phím, đóng cửa sổ (di chuột/vẽ lại vẫn chỉ đếm; không ghi ký tự đã gõ, không ghi mã phím ở ô mật khẩu) — cộng một dòng trạng thái hiển thị ban đầu của cửa sổ trình duyệt file ngay sau khi dựng giao diện. Vẫn chỉ thêm log, không đổi hành vi so với v0.7.44; ca lỗi còn MỞ, chờ file log thực địa của bản .45 (mở module, bấm mỗi nút một lần thật chậm, chờ ~10 giây, gửi log về).
- **Đóng dấu phiên bản + sửa cài VLC + cài thêm sremote (v0.7.43):** từ bản này mọi bề mặt đều ghi phiên bản lấy từ một hằng số chung trong `qsu_common` — tiêu đề + dòng log đầu tiên của wizard, chân màn hình tiến trình + dòng log đầu tiên của engine WinPE, tiêu đề launcher, dòng đầu log PostInstall — để ảnh chụp/log gửi về đọc ra ngay bản build (anh chốt 04/12/2026 sau ca vila phải suy luận bản build gián tiếp). Kèm hai sửa thực địa cùng ngày: (1) bộ cài VLC trong thư mục đệm hậu cài đổi tên `VLC.exe` → `VLCSetup.exe` — file trùng tên tiến trình khiến bộ cài tưởng VLC đang chạy và tự đóng ở chế độ im lặng (ca máy "vila": đổi tên là cài được ngay); (2) theo chốt của anh (04/12/2026), script đường vào sau cài (Reentry) cài thêm **sremote** từ thư mục `custom` cùng bước Tailscale — đường remote dự phòng cho máy cài ảnh Lite bị cắt RDP host (ca máy "nghe"); chỉ có file .zip sremote thì ghi vào báo cáo chứ không tự cài. Đã đóng gói, chờ kiểm chứng thực địa.
- **Máy mới tắt hẳn Windows Update ngay từ WinPE (v0.7.42):** theo chốt của anh Khoa (04/12/2026) — engine ghi registry offline vào bản Windows mới trước lần boot đầu: policy `NoAutoUpdate = 1` + vô hiệu ba dịch vụ `wuauserv`/`UsoSvc`/`WaaSMedicSvc`, nên máy mới không tự kiểm tra/tải/cài update ở bất kỳ pha nào (kể cả bước update của OOBE và cửa sổ hậu cài — nghi phạm làm ca demo đứt chuỗi). Kỹ thuật chủ động bật lại khi cần (cách bật lại ghi trong HUONG-DAN). Đã đóng gói, chờ ca cài mới kiểm chứng.
- **Wizard mở là dùng ngay, không quét lúc khởi động (v0.7.41):** trước đây mỗi lần mở wizard là nó chạy hết lượt quét tiền đề (liệt kê đĩa, firmware, BitLocker, quét ISO mọi ổ) mới dùng được. Nay khởi động **không chạy tiến trình kiểm tra nào** — cửa sổ mở là thao tác được ngay (cấu hình thông báo, QR); lượt quét chỉ tự chạy khi chọn ISO để cài hoặc bấm "Quét lại", và nút cài vẫn chỉ bật khi đã quét xong như cũ. Bộ công cụ vốn không có cơ chế tự kiểm tra cập nhật nào. Đã đóng gói, chờ mở thử wizard kiểm chứng.
- **Ô tài khoản không còn tự điền theo máy chạy wizard (v0.7.40):** thực địa 04/12/2026 hai ca liên tiếp (máy "khoa-2" và máy "demo") đều ra tài khoản `licen` dù người cài chỉ đặt tên máy — vì wizard tự nạp %USERNAME% của máy đang chạy nó (user "licen") vào ô tài khoản. Nay ô tài khoản luôn khởi đầu **"Admin"**, cố định trên mọi máy chạy wizard; muốn tên khác thì gõ thẳng vào ô. Đã đóng gói, chờ ca cài mới kiểm chứng tài khoản máy mới khớp đúng ô đã điền.
- **Máy mới tự có cấu hình Telegram + trình tự hoàn tất hậu cài (v0.7.39):** thực địa 04/12/2026 máy cài xong, hậu cài chạy đủ nhưng không có tin hoàn tất — máy mới thiếu `Telegram.json` vì chuỗi hậu cài chỉ nhận file này bằng đường sao chép một file phải tạo tay sẵn bên máy chạy wizard (chạy từ USB là mất). Nay wizard **tự sinh Telegram.json vào bộ cài từ Bot Token + Chat ID trong tab Thông báo của chính nó** (không cần chạy script chuẩn bị nào; thiếu cấu hình thì log staging cảnh báo rõ thay vì lặng lẽ). Đồng thời trình tự hoàn tất trong PostInstall chốt lại: cài xong hết → **xoá cache bộ cài đã tải** (thư mục Installers) → ghi log chốt → **gửi báo hoàn tất lên Telegram + Zalo**. Đã đóng gói, chờ ca cài mới để kiểm chứng tin SETUP_COMPLETED.
- **Module Cài Windows trong WinPE hết kẹt nút (v0.7.38):** thực địa 03/12/2026 module mở lên trong WinPE Anhdv nhưng không nút nào bấm được — lượt liệt kê ổ đĩa mở đầu khoá mọi nút chờ kết quả, mà bước đối chiếu diskpart bên trong nó chờ không giới hạn trong khi diskpart phụ thuộc dịch vụ Virtual Disk (không lên được trên WinPE mod) nên liệt kê không bao giờ xong. Nay mọi lệnh ngoài trên đường liệt kê đều có giới hạn thời gian (`run_capture_timeout` mới trong qsu_common: diskpart 20 giây, vol 5 giây, dự phòng PowerShell 30 giây / diskpart 20 giây) — quá hạn thì bỏ qua phần đối chiếu như thiết kế gốc; wizard và engine cài đặt cũng được hưởng cùng giới hạn. Đã đóng gói, chờ mở lại module ngay trong WinPE đã lỗi để kiểm chứng.
- **Cài từ USB boot: đăng ký BCD đúng store + chặn QR thiếu cấu hình (v0.7.37):** nối tiếp ca test Anhdv 03/12/2026 — wizard chạy trong WinPE ngoại từng chết ở bước đăng ký BCD vì `bcdedit` trần ghi vào store của chuỗi boot USB (không mở được, và cũng là nhầm store); nay wizard tự nhận diện WinPE (khoá MiniNT), tìm đĩa trong chứa một bản Windows đã cài, mount phân vùng EFI của đĩa đó và ghi BCD bằng `/store` thẳng vào ESP của đĩa trong (không tìm thấy store an toàn thì dừng trước mọi thao tác phá huỷ; chạy từ Windows thật giữ nguyên hành vi cũ). Đồng thời hai nút QR ở tab Thông báo nay báo lỗi và không sinh mã khi chưa điền Bot Token Telegram (tránh QR trỏ nhầm bot mặc định `@gfwin_bot`) hoặc chưa điền Relay URL (tránh QR rơi về link `zalo.me` vô dụng). Đã đóng gói, chờ kiểm chứng thực địa.
- **Sửa 2 lỗi thực địa khi cài từ USB boot (v0.7.36):** ca test
  Anhdv Boot trên máy hai đĩa (03/12/2026) lộ hai lỗi: (1) wizard
  kẹt "Không tìm thấy boot.sdi" vì ISO rút gọn bị lược file này và
  WinPE trên USB không có sẵn như Windows thật — nay wizard tự
  quét các ổ còn lại trong máy, mượn `boot.sdi` từ một bản Windows
  đã cài trên đĩa khác; (2) ô tài khoản admin từng được nạp sẵn
  "SYSTEM" khi chạy trong WinPE (tên Windows cấm — bản mới sẽ
  không có admin để đăng nhập) — nay tên môi trường không hợp lệ
  tự rơi về "Admin" và staging chặn cứng các tên hệ thống / ký tự
  cấm / quá 20 ký tự. Đã đóng gói, chờ kiểm chứng thực địa.
- **Gộp nhánh + nạp cấu hình QR đầu-cuối (v0.7.35):** hợp nhất line
  PC (popup QR cải tiến theo DPI + bộ quy chuẩn giao diện gf-ui) với
  line sửa danh mục hậu cài của v0.7.34 thành một bản duy nhất. Phía
  relay đã bổ sung trang điện thoại `/pair` và đầu `/pair-poll`, nên
  tính năng quét QR nạp cấu hình (Telegram Bot Token / Chat ID /
  Relay Secret) vào wizard nay chạy thật đầu-cuối: phiên sống 15
  phút, cấu hình chỉ giao đúng một lần, relay tự cấp kèm one-time
  token khi Secret khớp. Đã kiểm chứng vòng tròn đầy đủ trên server;
  chờ kiểm chứng thực địa.
- **Sửa danh mục ứng dụng hậu cài (v0.7.34):** ca thực địa 2026-12-03
  cho thấy VLC và UniKey bị chặn oan ở bước đối chiếu SHA256 (hash
  ghim của VLC sai 1 ký tự, của UniKey thiếu 1 ký tự — đã sửa theo
  mã băm lại từ file chính hãng) và SumatraPDF bị báo thiếu file vì
  cài theo người dùng (nay bước kiểm tra quét thêm `LOCALAPPDATA`).
  Có unit test canh giữ mọi hash ghim phải đủ 64 ký tự hex. Đã đóng
  gói, chờ kiểm chứng thực địa.

## Các module đã xây dựng

| Module | Mô tả ngắn |
|---|---|
| Launcher | Cửa sổ chính: lưới nút chức năng + tìm kiếm |
| Cài Đặt Win Tự Động | Wizard phía Windows + engine cài đặt chạy trong WinPE (chi tiết bên dưới) |
| Cài Đặt Win (WinPE) | Trình cài tương tác chạy ngay trong WinPE, dùng chung engine |
| Backup / Restore Driver | Sao lưu & khôi phục driver (port từ source đã dịch ngược, đối chiếu CRC) |
| Tắt BitLocker | Giải mã / tắt BitLocker cho ổ hệ thống |
| Sao Lưu WiFi | Xuất & khôi phục các profile WiFi đã lưu |
| Dọn Rác Máy Tính | Dọn file tạm, cache, thùng rác… theo danh mục tick chọn |
| Quản Lý Update Windows | Bật/tắt Windows Update theo chính sách |
| Phím Tắt BIOS | Tra cứu phím vào BIOS/Boot Menu theo hãng máy |
| Tuỳ Chỉnh Windows | 49 tinh chỉnh + gỡ 27 Appx, mỗi mục có hoàn tác, hỏi tạo điểm khôi phục trước |

## Module Cài Đặt Win Tự Động

Luồng hai giai đoạn:

1. **Wizard (Windows):** quét hệ thống → chọn ISO (gắn ISO 3 lớp: dùng lại
   bản đã gắn / PowerShell có bắt lỗi đầy đủ / API Virtual Disk dự phòng) →
   chọn edition → sao lưu driver → chép bộ cài vào phân vùng dữ liệu
   (staging) → nạp engine vào ảnh WinPE → **đóng gói lại ảnh PE thành WIM
   một ảnh bootable** → đăng ký BCD một lần (bootsequence) → restart.
2. **Engine (WinPE):** tìm staging bằng file marker + serial (không tin ký
   tự ổ), đối chiếu serial đĩa đích, thực thi theo một trong **3 chế độ
   phân vùng**:
   - **Giữ phân vùng** — chỉ format phân vùng Windows cũ.
   - **Xoá toàn bộ ổ đĩa (wipe)** — chia lại chuẩn GPT: EFI 260 MB + MSR
     500 MB + Recovery 1024 MB (đặt trước phân vùng Windows) + Windows
     (phần còn lại của đĩa). Đĩa chứa dữ
     liệu staging **không bao giờ** là đĩa đích.
   - **Cài lại phân vùng hệ thống (rebuild)** — chỉ xoá/tạo lại EFI, MSR,
     Windows cũ (và Recovery nếu tick) trên cùng đĩa; phân vùng DATA khoá
     cứng không thể tick.
   Sau chia phân vùng, engine **tự gán ký tự ổ cho phân vùng boot** nếu
   thiếu (kiểm chứng bằng truy cập đường dẫn thật), rồi bung ảnh bằng DISM,
   cài driver đã sao lưu, sinh `autounattend.xml` (mật khẩu admin **tuỳ
   chọn** — cài hàng loạt được để trống), gắn boot bằng `bcdboot` + chuẩn hoá entry boot (v0.7.25), chép
   WinRE và tự restart vào Windows mới.

**Đường vào sau cài & tự hồi phục (v0.7.30 → v0.7.33):** với ca cài
mới, wizard có mục "Đường vào sau cài": nhập một **auth key Tailscale**
(loại reusable) + tên máy. Engine ghi `Reentry.cmd` vào Windows mới;
script này chạy một lần bằng quyền SYSTEM ở cuối setup: bật Remote
Desktop (giữ NLA, mở nhóm tường lửa), cài Tailscale lặng từ bộ cài kèm
theo gói rồi `tailscale up` bằng auth key (xác minh bằng IP tailnet
thật), ghi kết quả vào `ReentryReport.txt`. Ở lần đăng nhập đầu,
`PostInstall.ps1` tự cài các ứng dụng cơ bản (mọi bản tải đều đối
chiếu SHA256; ứng dụng không có bản cài lặng như UniKey được tải +
giải nén sẵn vào `ProgramData\QSU\Manual` kèm hướng dẫn cài tay).
Cuối cùng, hai scheduled task **lính canh** (`QSU-TailscaleGuard`,
`QSU-TailscaleGuard-Boot`) giữ máy trong tailnet: rớt là tự join lại
bằng key lưu trong `ProgramData\QSU\tskey.dat` (ACL chỉ SYSTEM +
Administrators — đánh đổi có chủ đích để máy tự hồi phục mà không
cần người tại chỗ), mọi lần xử lý ghi vào `TailscaleGuard.log`.
Auth key không bao giờ vào `stage.json`, log cài đặt hay báo cáo.

**An toàn:** thao tác phá huỷ bắt buộc gõ đúng **serial đĩa đích** để xác
nhận (giao diện hiện đầy đủ tên đĩa + serial và báo khớp/chưa khớp trực
tiếp); đĩa đích luôn được nhận diện bằng serial, sai serial là dừng cứng.

**Hiển thị tiến trình trong WinPE (v0.7.18):** màn hình toàn màn hình có
màu theo mẫu trình cài đặt quen thuộc — bước hiện tại, số % rất lớn (lấy
trực tiếp từ DISM khi bung ảnh), thanh tiến trình, đồng hồ thời gian chạy
từng giây, cảnh báo "Vui lòng KHÔNG tắt máy" — kèm dòng tiến trình dạng
chữ trên console khởi động làm kênh dự phòng. Khi lỗi, màn hình đứng lại
ở đúng bước lỗi kèm thông báo và đường dẫn log.

## Kiến trúc & mã nguồn

- **Ngôn ngữ:** Rust (workspace nhiều crate), biên dịch đích
  `x86_64-pc-windows-gnu`; mỗi module một exe native, tự nâng quyền admin
  một lần, tác vụ dài chạy trên luồng nền, log ghi cạnh exe / trong
  `<Ổ dữ liệu>:\QSU-Logs`.
- **Cấu trúc thư mục:**

  ```
  utility_rebuild/
  ├── README.md
  ├── BUILD_NOTES.md            ← nhật ký thay đổi từng phiên bản
  ├── docs/
  │   ├── README_FULL.md        ← tài liệu đầy đủ cho người kiểm thử
  │   └── co_che_v*.md          ← cơ chế module cài Win theo từng bản
  └── rust/
      ├── qsu_common/           ← thư viện dùng chung (đĩa, lệnh, log…)
      ├── launcher/             ← cửa sổ chính
      ├── cai_dat_win/          ← wizard Cài Đặt Win Tự Động
      ├── winpe_install/        ← engine cài đặt trong WinPE
      └── …                     ← mỗi module một crate
  ```

## Chính sách trung thực chức năng (fidelity policy)

Mỗi module được xây dựng để **hành xử tương đương** bản gốc ở phần chức
năng phục vụ người dùng. Các hành vi sau của bản gốc **cố ý KHÔNG tái
tạo**:

- Cổng kiểm tra key bản quyền / kích hoạt online và biến môi trường
  "token" mà các module gốc dùng để tự khóa.
- Gửi telemetry (thông tin máy/người dùng) về server của tác giả.
- Tự cài chứng thư gốc (root CA) của tác giả vào máy.
- Tự thêm ngoại lệ Windows Defender cho chính chương trình.
- Cơ chế kích hoạt KMS bên thứ ba — module kích hoạt chỉ hỗ trợ key
  chính hãng.

## Build

```bash
cd rust
cargo build --release --target x86_64-pc-windows-gnu
```

Gói phát hành nội bộ gồm launcher + các module exe + `HUONG-DAN.txt`;
mã nguồn trong repo này là nguồn sự thật duy nhất của bản rebuild.


## v0.7.66 — Sửa ESP không mount

ESP chưa có BCD/bootmgfw mà volume device-not-ready (os error 21): online volume, xoá readonly/hidden, format lại FAT32 quick, gán ký tự, xác minh ghi được trước chốt boot; fail thì sửa ESP thử lại một lần.

## Luồng OOBE đã tối ưu v0.7.70

Cài xong vào thẳng desktop, không dừng màn hình thiết lập:
bỏ EULA (HideEULAPage), tài khoản Microsoft/online
(HideOnlineAccountScreens + BypassNRO=1 offline), wifi
(HideWirelessSetupInOOBE), tài khoản local
(HideLocalAccountScreen, Admin tạo sẵn + AutoLogon 1 lần),
privacy/diagnostics (ProtectYourPC=3), check update OOBE
(NoAutoUpdate=1 + vô hiệu dịch vụ trước boot đầu; ô hỏi
trước khi tải thì first logon chuyển AUOptions=2).
Ngôn ngữ giữ mặc định tiếng Anh en-US (anh đính chính);
chỉ đặt múi giờ SE Asia Standard Time.

## Preset tối ưu sau cài v0.7.70

PostInstall áp tự động ở lần đăng nhập đầu, ghi từng mục vào
PostInstall.log, rollback bằng cách xoá policy/đặt lại dịch
vụ Manual: telemetry AllowTelemetry=1 (mức tối thiểu), tắt
tailored experiences, Advertising ID, activity history
(Publish/UploadUserActivities=0); bỏ quảng cáo/gợi ý Start
(Start_IrisRecommendations, SystemPaneSuggestions), Lock/
Settings (SubscribedContent-*), Explorer
(ShowSyncProviderNotifications); tắt Copilot
(TurnOffWindowsCopilot), Widgets/News (AllowNewsAndInterests,
TaskbarDa/Mn). Dịch vụ theo dõi/không thiết yếu vô hiệu để
giảm RAM nền: DiagTrack, dmwappushservice, RetailDemo,
MapsBroker. Không đụng Windows Update/Defender hay dịch vụ
hệ thống nguy hiểm.

## Maintenance — lỗi đã gặp .53–.70 (để bảo trì sau này)

| Bản | Triệu chứng | Nguyên nhân | Bản sửa | Cách kiểm chứng |
|---|---|---|---|---|
| .53 | DISM /Apply-Image chết 1314 sau format; preflight 2/5 chặn cài | Token launcher bị tước SeBackup/SeRestore/SeTakeOwnership, module nhúng kế thừa token xấu; preflight chặn cứng thêm ở f13065a là regression so bản .49/.52 chạy OK | .54 tự chữa launcher qua explorer; .59 bỏ chặn cứng, DISM chạy SYSTEM qua service tạm khi shell cũng bị tước | WinPE token 2/5: log probe SYSTEM 5/5, DISM bung 100% không chặn trước format |
| .55/.56 | Mở launcher tự out, bấm không lên gì trong WinPE | Cắt NWG feature làm mất `image-decoder`, launcher panic load icon; bản mở lại báo sống trước UI rồi panic, bản gốc thoát theo | .57 khôi phục image-decoder cả 11 crate, báo sống sau khi dựng UI, panic hiện hộp thoại; launcher mở là hiện cửa sổ, tự chữa chuyển lúc bấm module | Bấm launcher trong WinPE hiện cửa sổ ngay; log không PANIC image-decoder |
| .57 | Bấm module Cài Win 3 lần mới vào | Heal qua explorer xong launcher quay màn hình chính không nhận PID mới, cửa sổ module ẩn chờ timeout | .58 launcher giữ màn hình chờ, nhận nuôi PID bản mới, ghép nhúng ngay, chống bấm đúp | Một lần bấm module hiện nhúng trong launcher |
| .59/.60 | Chọn C giữ D data thì bcdboot fail thiếu EFI; chọn nguyên ổ thì mất D | Cài theo phân vùng không tự tạo ESP/MSR/Recovery như Windows Setup | .61/.62 tự cắt từ chính C tạo EFI 260 + MSR 16 + Recovery 1024, D không đụng; Copy/Dán serial .60 | Layout MiniTool: C + Recovery + SYSTEM EFI + MSR + D; D nguyên vẹn |
| .61 | Cứu boot tạo ESP xong bcdboot 1314, BCD template c0000061 | bcdboot cũng cần quyền triển khai như DISM, token shell bị tước | .62 bcdboot/bcdedit/reagentc/reg/DISM driver qua SYSTEM như DISM | Log `bcdboot chạy dưới SYSTEM`, BCD + bootmgfw kiểm chứng thật |
| .62 | This PC hàng loạt SYSTEM G–U, cứu boot lâu/treo giữa chừng | Tiền kiểm không nhận ESP đã có (PowerShell Get-Disk không chạy trong PhoenixPE) nên gán thêm ký tự stale; timeout liệt kê + run_privileged 1800s không heartbeat | .63 nhận diện ESP bằng diskpart detail GUID, Dọn boot trùng, gỡ ký tự thừa, timeout cứng + heartbeat 5s, bỏ PowerShell fail-nhanh | Layout sạch dùng lại ESP sẵn có, không tạo thêm; cứu boot 10–30s có heartbeat |
| .63/.64 | Chốt bcdboot đứng im; reboot Recovery 0xc000000f thiếu BCD | bcdboot SYSTEM chờ 120s×2, tiến trình con không kill thật, heartbeat chỉ vào log | .64 chốt boot 3 đường dưới ~60s: trực tiếp 15s / SYSTEM 20s kill thật / thủ công chép bootmgfw + bcdedit createstore; heartbeat UI 2s | Chốt boot xong ghi đường đạt, verify BCD/bootmgfw thật |
| .64/.65 | ESP ký tự F:/J:/W:/K: device not ready os error 21 khi bcdboot/chép tay | Ký tự ESP xung đột DVD ISO/stale, volume không mount/ghi được thật dù probe gốc đạt | .65 xác minh extent+FAT32+ghi thử, bỏ bcdboot trực tiếp khi thiếu quyền; .66 online volume, xoá readonly/hidden, format lại FAT32 ESP trống trước chốt boot, fail thì sửa ESP thử lại 1 lần | Log detail partition/volume GUID/FS/mount; Cứu boot ghi BCD/bootmgfw, reboot vào Windows |
| .63/.64 | Mở module load chậm, giao diện trắng | Đối chiếu diskpart/vol liệt kê ổ chặn UI lúc mở | .64 bỏ đối chiếu diskpart 20s + vol 5s/ổ, danh sách hiện ngay, quét nền có trạng thái, log [Thời gian mở] | Mở module hiện khung ngay, log thời gian mở đo thật |
| .64/.65 | UI trống nhiều ở trên, log đáy phải cuộn, nhãn mục biến mất | Bố cục module WinPE không vừa 1024×768, Frame che nhãn 01/02/04 | .65 xoá tiêu đề Bộ công cụ Windows, 01+02 một hàng gọn, log cố định đáy tự cuộn dòng mới, nhãn 01–05 lên trên cùng | Mở module vừa màn hình không cuộn trang, log thấy dòng mới nhất |

| .68 | Dọn boot trùng không gỡ hàng Local Disk H:–Z:; Copy serial chép serial volume C (E2F3-CCA0) nên xác nhận serial đĩa DP-... luôn sai | Kế hoạch chỉ lấy ký tự thứ 2+ của phân vùng giữ lại qua GetVolumePathNames (ESP ẩn không trả đủ); gỡ dùng DeleteVolumeMountPointA chuỗi không NUL; Copy ưu tiên pending_plan (FORMAT) hơn pending_cleanup | .69 quét mọi ký tự A–Z (GetLogicalDrives+QueryDosDevice+extent+FS+probe) phán quyết giữ C/D/E/B/X/Y gỡ hệ thống ẩn/stale; gỡ 4 đường DeleteVolumeMountPointW/mountvol/diskpart/DefineDosDevice + xác minh biến mất; ngữ cảnh Dọn trùng Copy serial ĐĨA DP-..., FORMAT giữ serial volume | Kế hoạch liệt kê H:–Z: kèm lý do; log gỡ từng ký tự OK/biến mất, This PC sạch; Copy serial đĩa → Dán → xác nhận khớp |

| .69 | Máy mới lên OOBE dừng 'Checking for updates' dù ProtectYourPC=3, ô 'Windows Update hỏi trước khi tải' đã tick | OOBE Win11 tự check ZDP khi có mạng trước first logon; AUOptions=2 chỉ đặt ở FirstLogonCommands nên quá muộn; engine tự động tắt WU offline từ .42 nhưng module WinPE cài tay chưa từng gọi | .70 cơ chế dùng chung qsu_common::wu cho cả engine + module WinPE: offline NoAutoUpdate=1 (+AUOptions=2 khi tick hỏi trước) + vô hiệu wuauserv/UsoSvc/WaaSMedicSvc + BypassNRO=1 trước boot đầu; first logon PostInstall gỡ NoAutoUpdate, giữ AUOptions=2, khôi phục dịch vụ Manual; bỏ tick = tắt hẳn | Cài chọn C giữ D: log '[Cơ chế] Windows Update (v0.7.70)', OOBE không dừng Checking for updates, vào desktop; PostInstall.log ghi AUOptions=2 |

### Maintenance v0.7.70 — OOBE/update/tiếng Anh/tối ưu, rollback từng mục

| Mục | Cơ chế | Rollback |
|---|---|---|
| Tắt check update OOBE | Offline WinPE: NoAutoUpdate=1 + vô hiệu wuauserv/UsoSvc/WaaSMedicSvc + BypassNRO=1 (`qsu_common::wu`, engine + module WinPE) | Module Quản Lý Update → Bật cập nhật tự động; hoặc xoá NoAutoUpdate + đặt 3 dịch vụ Manual |
| Hỏi trước khi tải (mặc định tick) | Offline AUOptions=2 kèm NoAutoUpdate; first logon PostInstall gỡ NoAutoUpdate, giữ AUOptions=2, khôi phục dịch vụ Manual | Bỏ tick trước cài = tắt hẳn; sau cài xoá AUOptions trong Policies\\Microsoft\\Windows\\WindowsUpdate\\AU |
| OOBE tối ưu | HideEULAPage/HideOnlineAccountScreens/HideWirelessSetupInOOBE/HideLocalAccountScreen, ProtectYourPC=3, Admin + AutoLogon 1 lần | Chỉ áp lúc cài; máy đã cài không đổi |
| Mặc định tiếng Anh | en-US UILanguage/SystemLocale/UserLocale, bàn phím 0409:00000409 (anh đính chính, không vi-VN); múi giờ SE Asia Standard Time | Settings → Time & language; tzutil /s "SE Asia Standard Time" là mặc định tool |
| Telemetry/theo dõi | AllowTelemetry=1, tắt tailored experiences, Advertising ID, Publish/UploadUserActivities; DiagTrack + dmwappushservice Disabled | Xoá policy tương ứng; Set-Service DiagTrack,dmwappushservice -StartupType Manual |
| Quảng cáo/gợi ý bỏ hết | SubscribedContent-*, SystemPaneSuggestions, Start_IrisRecommendations, ShowSyncProviderNotifications = 0 | Xoá các giá trị ContentDeliveryManager/Explorer\\Advanced tương ứng |
| Copilot/Widgets/News | TurnOffWindowsCopilot=1, AllowNewsAndInterests=0, TaskbarDa/Mn=0 | Xoá policy, đặt TaskbarDa=1 |
| Giảm RAM nền | RetailDemo + MapsBroker Disabled (cùng DiagTrack/dmwappush) | Set-Service RetailDemo,MapsBroker -StartupType Manual |
| Không đụng | Windows Update (ngoài cơ chế trên)/Defender/dịch vụ hệ thống nguy hiểm giữ nguyên | — |

Preset ghi từng mục vào PostInstall.log (dòng `Optimize:`).

Nguyên tắc rút ra: không chặn cứng khi còn đường chạy khác; mọi bước sau thao tác phá huỷ phải tự chữa; kiểm chứng file boot thật, không tin mã thoát; ký tự ổ phải xác minh extent + hệ file + ghi thử; timeout cứng + heartbeat UI cho mọi bước chờ.
## v0.7.67 — Repo tham khảo GitHub + cải thiện đã lấy

Khảo sát 2026-12-30 (chỉ đọc README/source công khai, không chép code,
không chạy code ngoài):

| Repo | Giấy phép | Ý tưởng lấy được | Áp vào QSU |
|---|---|---|---|
| ChrisTitusTech/winutil | MIT | Preset Minimal/Standard/Advanced đọc trước được, restore point trước tweak sâu, nhãn CAUTION | Đã có profile 4GB/HDD + undo; preset đọc-trước ghi đề xuất |
| memstechtips/Winhance | PolyForm Shield 1.0.0 (dùng/servicing được, cấm fork cạnh tranh) | Optimize có giá trị khuyến nghị + rollback, WIMUtil/unattend | Đã tích hợp tải chính chủ pin SHA-256 từ trước; không chép code |
| memstechtips/UnattendedWinstall | MIT | Answer file debloat ngay lúc Setup, mô tả từng tweak trong XML | Đề xuất: chú thích từng tweak trong unattend QSU |
| ntdevlabs/tiny11builder | Không ghi phép rõ trong README khảo sát | DISM-only, /compact qua unattend, recovery compression, ResetBase | /compact cho ổ nhỏ ghi đề xuất chưa áp (HDD chậm hơn); không chép |
| farag2/Sophia-Script-for-Windows | MIT | 150+ tweak qua API chính thức, mỗi tweak có hàm khôi phục mặc định | Chuẩn undo đã áp cho profile 4GB/HDD |
| Atlas-OS/Atlas | GPL-3.0 | Playbook text minh bạch, không phát hành ISO sửa, hash binary công khai | Nguyên tắc minh bạch log/hash đã áp; tweak sâu không áp |
| Chuyu-Team/Dism++ | Freeware, repo dịch/rule MIT, core không mở | GUI DISM/CBS: apply/mount image, boot repair theo loại bảng phân vùng, cleanup WinSxS | Ý tưởng boot-repair theo GPT/MBR đã có; .67 lấy log DISM bền |
| wataru-c/mysysprep | MIT | DISM apply /verify, mountvol u: /s + bcdboot, capture /checkintegrity | mountvol dự phòng đã có; /verify chậm ghi đề xuất tuỳ chọn |
| schneegans.de unattend generator | Dịch vụ web, không repo | Chọn đĩa đích theo tiêu chí khớp duy nhất, UTF-8 không BOM, cảnh báo Panther cache mật khẩu | Tiêu chí đĩa duy nhất ~ serial QSU đã chặt hơn; ghi cảnh báo Panther |

**Đã áp .67 (chắc chắn, an toàn):** DISM /Apply-Image kèm
`/LogPath:<QSU-Logs>/dism-apply.log` ở cả module WinPE lẫn engine
(log DISM không còn mất trên ramdisk X: khi reboot), log dung lượng
file ảnh trước bung và thời gian + MB/s sau bung để đối chiếu tốc độ
thật từng máy/ISO. ScratchDir trên ổ đích đã có từ .49 giữ nguyên.

**Đề xuất chưa áp (rủi ro, chờ anh chốt):** /Verify hoặc
/CheckIntegrity khi apply (chậm hơn, bắt ảnh hỏng sớm); /Compact
CompactOS cho phân vùng đích nhỏ trên SSD (tiết kiệm ~2GB, HDD chậm);
preset tweak đọc-trước kiểu winutil; chú thích từng tweak trong
unattend; StartComponentCleanup/ResetBase offline sau apply (chậm,
không gỡ update được nữa).


### .67–.68: chốt boot device not ready — script sửa ESP tự hủy
Triệu chứng: Cứu boot/cài lại fail, bcdboot SYSTEM mã 4, chép
bootmgfw device not ready (21) mọi ký tự, dù probe gốc ESP ghi
được. Nguyên nhân (log winpe-rescue-boot-20261230-1512.log):
script diskpart sửa ESP chứa `online volume`/`attributes
volume clear` — diskpart từ chối hai lệnh trên ESP và hủy toàn
bộ script tại đó, format FAT32 phía sau không bao giờ chạy;
liệt kê không thấy ký tự ESP ẩn nên mỗi lượt gán ký tự mới
(L: rồi M:). Sửa .68: script chỉ select+detail+format+assign,
repair chỉ đạt khi successfully formatted, probe tạo thư mục
con, quét extent dùng lại ký tự đã gán, thủ công thử lại qua
volume GUID. Kiểm chứng: log có successfully formatted +
BCD/bootmgfw thật, reboot vào Windows.
