#![windows_subsystem = "windows"]
//! CaiDatWinWinPE — module "Cài Đặt Win=WinPE" (Rust).
//!
//! Trình cài Windows TƯƠNG TÁC chạy bên trong WinPE: kỹ thuật viên boot
//! WinPE từ USB, chạy file exe này từ ổ dữ liệu, chọn nguồn cài đặt
//! (ISO hoặc install.wim/.esd/.swm), chọn phân vùng đích, rồi cài ngay
//! tại máy. Đây là bản mặt trước tương tác của cùng một engine mà
//! wizard Cài Đặt Win Tự Động dùng ở luồng staging tự động
//! (`WinPEInstall.exe` + stage.json) — module này KHÔNG đọc stage.json,
//! mọi lựa chọn do kỹ thuật viên quyết tại chỗ.
//!
//! Hai chế độ theo môi trường:
//! - Trong WinPE (nhận diện qua khoá registry MiniNT / giá trị
//!   PEBootType): chế độ cài đặt đầy đủ.
//! - Trong Windows thường: chỉ hiện giải thích + nút "Chuẩn bị" chép
//!   công cụ ra USB/ổ dữ liệu để sẵn sàng dùng trong WinPE.
//!
//! Kỷ luật an toàn (kế thừa winpe_install, chặn ở tầng code):
//! - Liệt kê phân vùng bằng Win32 API gốc (GetVolumeInformationW...),
//!   KHÔNG dùng WMI (không đảm bảo có trong WinPE); đối chiếu chéo
//!   bằng `diskpart list volume` (ký tự/dung lượng) và lệnh `vol`
//!   (serial dạng XXXX-XXXX — mẫu hex không phụ thuộc ngôn ngữ).
//! - Ổ chứa chính file exe và ổ chứa nguồn cài đặt bị LOẠI TRỪ khỏi
//!   đích cài theo mặc định; muốn chọn phải bật ô ghi đè riêng kèm
//!   cảnh báo, và tầng thực thi kiểm tra lại lần nữa trước khi ghi.
//! - Danh sách đích còn có tuỳ chọn TOÀN BỘ Ổ ĐĨA (xoá & chia lại từ
//!   đầu, §6b): đích là cả đĩa vật lý nhận diện bằng serial phần
//!   cứng; đĩa chứa ổ của công cụ hoặc ổ chứa nguồn bị TỪ CHỐI TUYỆT
//!   ĐỐI (không có ghi đè); phải nhập đúng serial của ĐĨA để xác
//!   nhận; thực thi đối chiếu lại serial + số đĩa chứa các ổ cấm
//!   ngay trước khi chạy diskpart chia lại (EFI/MSR/Windows/Recovery
//!   theo chuẩn, copy WinRE vào phân vùng Recovery mới, bcdboot trỏ
//!   vào phân vùng boot mới).
//! - Format chỉ khi kỹ thuật viên nhập đúng serial của phân vùng đích.
//! - Trước khi format/apply, thực thi đọc lại serial của ổ đích và
//!   đối chiếu với serial đã chọn — lệch là dừng (ký tự ổ có thể đã
//!   thay đổi do cắm/rút thiết bị).
//! - Chuỗi thao tác: [format] → DISM /Apply-Image (log theo dòng) →
//!   inject driver offline → ghi autounattend vào Windows\Panther →
//!   copy thư mục `custom` (nếu có cạnh exe) → bcdboot. Lỗi ở bước
//!   format/apply/unattend/bcdboot thì DỪNG và báo đúng bước lỗi;
//!   lỗi inject driver / copy custom chỉ cảnh báo (giống engine) vì
//!   bản Windows vẫn hoàn chỉnh và sửa được sau. Nút Khởi động lại
//!   chỉ bật sau khi cài thành công toàn bộ.
//! - Mật khẩu admin là TUỲ CHỌN (v0.7.2): để trống = tài khoản
//!   không mật khẩu (unattend bỏ hẳn phần tử <Password>); có đặt
//!   thì mật khẩu chỉ nằm trong autounattend.xml, KHÔNG bao giờ
//!   ghi vào log.
//!
//! v0.7.19 (sửa ba lỗi thực địa 2026-11-18 + một lỗi hậu boot):
//! - CHỐT BOOT: đường cài theo phân vùng dùng chung
//!   `disk::finalize_boot()` của qsu_common — tìm phân vùng boot
//!   TRÊN CÙNG ĐĨA với phân vùng Windows (GPT: EFI System theo
//!   GUID; MBR: System Reserved active), tự gán ký tự nếu thiếu,
//!   bcdboot + kiểm chứng file boot thật, lỗi kèm output của
//!   bcdboot. Thay hẳn `find_efi_letter()` cũ (quét thư mục \EFI
//!   theo ký tự ổ + mountvol /s) — ca thực địa: bung ảnh 100%
//!   nhưng bcdboot thất bại vì EFI của SSD không có ký tự ổ, kỹ
//!   thuật viên phải chạy bcdboot tay.
//! - NGUỒN ISO: mount bằng VirtDisk API gốc qua
//!   `qsu_common::iso` — KHÔNG còn phụ thuộc PowerShell/cmdlet
//!   Storage (WinPE BHT/Anhdv không có, bản cũ báo ngõ cụt).
//!   Nút "Chọn file..."/"Duyệt..." mở TRÌNH DUYỆT FILE TÍCH
//!   HỢP của module (hộp thoại file của Windows không mở được
//!   trong các WinPE này); ô gõ đường dẫn trực tiếp giữ nguyên.
//! - NÚT BẤM: luồng nền nạp nguồn/liệt kê được bọc bắt lỗi toàn
//!   diện — busy LUÔN được nhả và giao diện LUÔN quay lại trạng
//!   thái bấm được sau mọi kết quả nạp (bản cũ từng kẹt nút
//!   "Nạp nguồn" sau một lần nạp lỗi, phải mở lại module); hộp
//!   thoại trong refresh() chỉ hiện SAU khi đã cập nhật trạng
//!   thái nút.
//! - AUTOUNATTEND: thêm hai lệnh FirstLogonCommands dọn cờ
//!   "phải đổi mật khẩu ở lần đăng nhập đầu" của tài khoản
//!   admin (net user /logonpasswordchg:no + PasswordNeverExpires)
//!   — ca thực địa: AutoLogon bị chặn ở màn hình đổi mật khẩu
//!   thay vì vào thẳng desktop. Áp dụng cả khi mật khẩu trống.
//!
//! v0.7.28:
//! - TIỀN KIỂM EFI: cài theo phân vùng (preserve) trên đĩa GPT
//!   không có phân vùng EFI System bị chặn NGAY ở build_plan —
//!   trước format/apply — kèm hộp thoại chỉ rõ hai đường xử lý
//!   (chọn dòng toàn bộ ổ đĩa để chia lại, hoặc đĩa đã có EFI).
//!   Ca thực địa 2026-11-26: đĩa Toshiba GPT chỉ có một phân
//!   vùng thường, apply 100% mới chết ở bcdboot. Phán quyết dùng
//!   liệt kê của qsu_common::disk (PhysicalDisk::has_efi_partition)
//!   — cùng nguồn dữ liệu với finalize_boot, không bản sao cục bộ.
//! - BỐ CỤC: cửa sổ 1000×760 (vừa màn hình 1024×768 của WinPE),
//!   năm khung nhóm có tiêu đề (Nguồn cài đặt / Phiên bản / Ổ đĩa
//!   đích / Thông tin thiết lập / Tiến trình và nhật ký), lưới
//!   thông tin tài khoản nhãn thẳng cột + ô nhập thẳng hàng,
//!   hàng nút dưới cùng căn phải với BẮT ĐẦU CÀI ĐẶT là nút
//!   chính duy nhất. Control ID/logic/luồng chạy giữ nguyên.
//!
//! v0.7.44 (BẢN CHẨN ĐOÁN — chỉ thêm log, KHÔNG đổi hành vi):
//! - NHẬT KÝ RA FILE `CaiDatWinWinPE.log` cạnh exe (xem khối
//!   "NHẬT KÝ CHẨN ĐOÁN RA FILE" dưới đây): mốc khởi động, từng
//!   pha liệt kê ổ đĩa (kèm từng lần gọi subprocess diskpart/vol
//!   và thời lượng), từng lần bấm nút (ghi TRƯỚC khi xử lý), các
//!   bước mở trình duyệt file tích hợp (kèm thời lượng
//!   GetVolumeInformationW của từng ổ), hộp thoại sắp hiện, đóng
//!   cửa sổ, và nhịp tim 2 giây (busy/running + bộ đếm sự kiện
//!   giao diện). Flush sau MỌI dòng — tiến trình có treo cứng thì
//!   các dòng đã ghi vẫn nằm trên đĩa; dòng mốc cuối cùng chỉ
//!   đúng lời gọi đang kẹt.
//! - Lý do: ca thực địa 2026-12-05 trong WinPE Anhdv Boot
//!   Premium 25.3 (boot từ USB) — module hiện đủ giao diện và
//!   dòng trạng thái "Đã liệt kê 6 phân vùng..." nhưng không
//!   thao tác nào có tác dụng, kể cả nút Đóng (nút set_busy_ui
//!   không bao giờ khoá). Chẩn đoán qua ảnh chụp/mô tả nhiều
//!   vòng không chốt được điểm kẹt; anh chốt cơ chế log này để
//!   lần chạy thực địa sau cho thấy chính xác nó dừng ở đâu.
//!   Liệt kê ổ đĩa, trình duyệt file và logic cài đặt của bản
//!   này giữ nguyên từng dòng so với v0.7.43.
//!
//! v0.7.45 (BẢN CHẨN ĐOÁN #2 — chỉ thêm log, KHÔNG đổi hành vi):
//! - Bổ sung cho nhật ký v0.7.44 sau khi có LOG THỰC ĐỊA của
//!   chính bản .44 (WinPE Anhdv, 05/12/2026): khởi động hoàn
//!   toàn khoẻ — build_ui 183 ms, liệt kê xong ~1 giây, refresh
//!   chạy trọn, set_busy_ui MỞ khoá nút, nhịp tim 100+ nhịp với
//!   busy=false/running=false, không mốc hộp thoại nào từng
//!   hiện — nhưng bộ đếm sự kiện tăng tới 734 trong ~85 giây
//!   mà KHÔNG một dòng CLICK nào xuất hiện: không handler nút
//!   nào (kể cả Đóng) từng chạy trong phiên đó. Bản .44 chỉ
//!   ĐẾM sự kiện chứ không ghi LOẠI, nên chưa phân định được:
//!   cú bấm vật lý có tới cửa sổ dưới dạng sự kiện chuột hay
//!   không, hay tới nơi mà không trở thành OnButtonClick.
//!   Nghi phạm "hộp thoại modal vô hình" đã CHẾT theo log .44.
//! - Ghi LOẠI sự kiện, hai lớp bổ trợ nhau: (1) ở đầu
//!   handle_event/handle_browser_event, hàm diag_log_event
//!   ghi từng sự kiện thuộc danh sách chẩn đoán KÈM control
//!   đích danh (khớp handle thì ghi tên control, không khớp
//!   ghi "unmatched"): nhấn/thả chuột (NWG 1.0.13 gộp thành
//!   OnMousePress với bốn biến thể LeftDown/LeftUp/
//!   RightDown/RightUp; KHÔNG có OnMouseDown/OnMouseUp
//!   riêng), OnButtonClick, OnButtonDoubleClick,
//!   OnWindowClose, OnNotice, chọn danh sách
//!   (OnListBoxSelect, OnListBoxDoubleClick,
//!   OnListViewItemChanged), focus của danh sách đích
//!   (OnListViewFocus/OnListViewFocusLost) và phím (OnChar,
//!   OnKeyPress, OnKeyRelease, OnSysKeyPress,
//!   OnSysKeyRelease, OnKeyEnter, OnKeyEsc); (2) bộ đếm theo
//!   loại (diag_count_event) cho MỌI sự kiện, nhịp tim ghi
//!   kèm bảng đếm — đọc một nhịp là biết các sự kiện đã qua
//!   gồm những loại nào. Sự kiện focus/activate MỨC CỬA SỔ
//!   thì NWG 1.0.13 KHÔNG phơi ra (chỉ có focus của
//!   ListView/TreeView) — điểm ghi đó bỏ qua, không tự chế
//!   wndproc. OnMouseMove và các sự kiện vẽ (OnPaint…) chỉ
//!   ĐẾM, không ghi từng dòng (tránh ngập log).
//! - Kỷ luật bí mật của phần ghi mới: KHÔNG ghi ký tự của
//!   OnChar (chỉ ghi loại sự kiện + control đích); KHÔNG ghi
//!   mã phím khi control đích là ô mật khẩu inp_pw1/inp_pw2.
//! - Thêm mốc kiểm tra hiển thị/bật-tắt (probe) ngay sau khi
//!   dựng giao diện xong: cửa sổ chính, từng nút bấm, và cửa
//!   sổ trình duyệt file ẩn — đọc thẳng trạng thái Win32
//!   (IsWindowVisible/IsWindowEnabled) để loại trừ khả năng
//!   nút bị ẩn/vô hiệu hoá mà NWG vẫn tưởng là mở, và khả
//!   năng cửa sổ phụ hiện sẵn từ đầu che khuất cửa sổ chính.
//! - Mọi điểm ghi của v0.7.44 giữ nguyên. Hành vi liệt kê ổ
//!   đĩa, trình duyệt file và logic cài đặt giữ nguyên từng
//!   dòng so với v0.7.44. Ca lỗi vẫn MỞ, chờ log .45 của lần
//!   chạy thực địa tiếp theo.
//!
//! v0.7.46 (BẢN CHẨN ĐOÁN #3 — chỉ thêm log, KHÔNG đổi hành vi):
//! - LOG THỰC ĐỊA của bản .45 (WinPE Anhdv, 05/12/2026, phiên
//!   11:07) chốt thêm một tầng: probe sau build_ui cho thấy
//!   cửa sổ chính + mọi nút chính visible=true/enabled=true
//!   (btn_reboot khoá là đúng thiết kế), win_browser ẩn đúng
//!   thiết kế; khởi động + liệt kê khoẻ (~760 ms). Trong
//!   phiên có 52 sự kiện nhấn/thả chuột tới cửa sổ nhưng
//!   btn_click = 0 ở MỌI nhịp tim và KHÔNG cú nhấn nào khớp
//!   một nút bấm — các cú nhấn khớp được chỉ rơi vào ô nhập
//!   đường dẫn driver (inp_driver) và một nhãn
//!   (lbl_source_info), còn lại là "unmatched" (nền cửa sổ).
//!   Tức cú bấm rơi vào nền/control không-phải-nút, không
//!   rơi vào vùng trúng của nút nào, dù nút hiện và mở.
//!   Câu hỏi còn mở: VÌ SAO — lệch toạ độ (vị trí vẽ khác
//!   vị trí trúng), một control khác chồng lên nút, hay
//!   hình chữ nhật thật của nút bị dời đi. Bản .45 chưa ghi
//!   toạ độ cú nhấn lẫn hình chữ nhật của control nên chưa
//!   phân định được; bản .46 bịt đúng điểm mù đó.
//! - TOẠ ĐỘ CÚ NHẤN: mọi dòng mouse_down/mouse_up (cả hai
//!   handler, qua hàm diag_log_event chung) nay kèm
//!   at=(x,y) trong hệ toạ độ client của cửa sổ gốc chứa
//!   control đích. NWG 1.0.13 KHÔNG đính toạ độ vào
//!   OnMousePress (MousePressEvent chỉ là enum bốn biến
//!   thể; EventData không có payload cho sự kiện này) nên
//!   toạ độ được tính bằng Win32 tại thời điểm sự kiện:
//!   GetCursorPos → ScreenToClient trên cửa sổ gốc
//!   (GetAncestor GA_ROOT) — hàm diag_press_point.
//! - BẢNG RECTS: sau build_ui và ở cuối mỗi refresh(), ghi
//!   hình chữ nhật client-relative (x, y, w, h — một dòng
//!   "rect: <tên> ..." cho mỗi control) của 8 nút chính +
//!   btn_prep_refresh/btn_confirm_format, inp_source,
//!   inp_driver, lst_targets (ListView danh sách đích),
//!   lbl_source_info, kèm kích thước client của cửa sổ
//!   chính — hàm diag_dump_rects, đọc hình học bằng
//!   GetWindowRect + ScreenToClient. Cách đối chiếu: at=
//!   của cú bấm nằm NGOÀI rect của nút nó nhắm tới nhưng
//!   đúng chỗ nút hiện trên màn hình = lệch toạ độ
//!   vẽ/trúng; at= nằm TRONG rect của một control khác =
//!   control đó chồng lên nút; rect của nút tự nó nằm lệch
//!   khỏi vị trí thiết kế = hình học của nút bị dời.
//! - DPI: một dòng GetDpiForWindow của cửa sổ chính lúc
//!   khởi động (hàm diag_log_dpi) — loại trừ/khẳng định
//!   nghi phạm scale DPI làm toạ độ vẽ và toạ độ trúng
//!   lệch nhau.
//! - Mọi điểm ghi của v0.7.44/.45 giữ nguyên (gồm bảng đếm
//!   theo loại trong nhịp tim và probe). Hành vi giữ
//!   nguyên từng dòng so với v0.7.45. Ca lỗi vẫn MỞ, chờ
//!   log .46 của lần chạy thực địa tiếp theo.
//!
//! v0.7.47 (BẢN SỬA LỖI — dựng lại cấu trúc sự kiện theo
//! wizard + NHẬT KÝ THỐNG NHẤT cho cả bộ công cụ):
//! - LOG THỰC ĐỊA của bản .46 (WinPE Anhdv, 05/12/2026,
//!   phiên 11:23) khép lại vòng chẩn đoán: DPI = 96 (100%,
//!   không scale), bảng rect ổn định và đúng thiết kế ở mọi
//!   lần refresh, và toạ độ các cú nhấn rơi ĐÚNG vào trong
//!   rect của nút đích — (738,113) trong btn_browse_source,
//!   (891,111) trong btn_load_source, (844,339) trong
//!   btn_refresh_vols, (785,658) trong btn_start, (891,689)
//!   và (912,702) trong btn_close, (814,294) trong danh sách
//!   đích — nhưng MỌI cú nhấn vẫn tới handler với handle
//!   không khớp một control nào ("unmatched") và
//!   OnButtonClick không bao giờ phát sinh. Tức hit-testing
//!   của Windows giao cú bấm cho một cửa sổ KHÔNG PHẢI nút
//!   (nền cửa sổ chính hoặc một cửa sổ phủ) dù nút hiện, mở
//!   khoá và đúng vị trí. (Riêng các cú nhấn vào btn_reboot
//!   đang bị khoá hiện "unmatched" là đúng bản chất Win32 —
//!   cửa sổ bị vô hiệu bị bỏ qua khi hit-test.)
//! - ĐỐI CHIẾU CODE với wizard CaiDatWinTuDong — module
//!   chạy bình thường trong CÙNG phiên WinPE đó (chọn được
//!   chế độ, mở được dropdown, gõ được chữ): wizard có MỘT
//!   cửa sổ top-level + MỘT full_bind_event_handler (closure
//!   bọc catch_unwind) + KHÔNG dùng nwg::Frame. Module này
//!   khác wizard ở đúng ba điểm cấu trúc: (1) HAI cửa sổ
//!   top-level với HAI full_bind_event_handler (cửa sổ
//!   chính + cửa sổ trình duyệt file riêng); (2) NĂM
//!   nwg::Frame phủ kín mọi cụm control — mỗi Frame là một
//!   cửa sổ con thật (class NWG_FRAME, WS_EX_CONTROLPARENT)
//!   phủ đúng vùng chứa các nút, mà bảng tra tên chẩn đoán
//!   của các bản .44–.46 KHÔNG hề chứa các Frame lẫn cửa
//!   sổ chính, nên cú bấm rơi vào Frame cũng hiện
//!   "unmatched" y hệt rơi vào nền cửa sổ — log không phân
//!   biệt được hai nơi nhận đó; (3) closure handler không
//!   bọc catch_unwind như wizard.
//! - SỬA theo đúng mẫu wizard (anh chốt: "dựa vào module
//!   đó mà xử lý"): trình duyệt file thôi là cửa sổ
//!   top-level — bảy control của nó chuyển thành PANEL con
//!   của chính cửa sổ chính (mở thì ẩn các cụm chính, đóng
//!   thì khôi phục hiển thị theo chế độ), toàn module còn
//!   MỘT cửa sổ + MỘT handler duy nhất (sự kiện của panel
//!   được handle_event rẽ nhánh theo handle sang thân xử
//!   lý trình duyệt), closure bọc catch_unwind như
//!   finish_build của wizard; năm Frame chỉ còn vai trò
//!   trang trí và bị đẩy xuống ĐÁY z-order (HWND_BOTTOM)
//!   ngay sau khi dựng giao diện. Bảng tra tên chẩn đoán
//!   từ bản này gọi được tên cửa sổ chính và cả năm Frame
//!   — nếu còn cú bấm nào bị một cửa sổ phủ nuốt, log sẽ
//!   ghi đúng tên nó thay vì "unmatched".
//! - NHẬT KÝ THỐNG NHẤT (quy định của anh 05/12/2026: "tất
//!   cả module đều ra 1 log"): module này thôi ghi ra file
//!   riêng CaiDatWinWinPE.log — toàn bộ điểm ghi chẩn đoán
//!   của .44–.46 giữ nguyên nhưng ghi qua logger dùng
//!   chung qsu_common::log vào MỘT file UtilityRebuild.log
//!   ở thư mục gốc của bộ công cụ, mỗi dòng gắn thẻ
//!   [CaiDatWinWinPE]. Mọi module khác trong gói cũng mở
//!   cùng file đó và ghi dòng tiêu đề phiên của mình.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::ptr;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use native_windows_gui as nwg;
use qsu_common::cmd;
use qsu_common::disk::{self, PhysicalDisk};
use qsu_common::log::Logger;
use qsu_common::settings::Settings;
use qsu_common::sys;
use winapi::shared::minwindef::{DWORD, HKEY};
use winapi::shared::windef::{HWND, POINT, RECT};
use winapi::um::fileapi::{
    GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDriveStringsW, GetVolumeInformationW,
};
use winapi::um::winbase::{DRIVE_CDROM, DRIVE_FIXED, DRIVE_RAMDISK, DRIVE_REMOTE, DRIVE_REMOVABLE};
use winapi::um::winnt::KEY_READ;
use winapi::um::winreg::{RegCloseKey, RegOpenKeyExW};
use winapi::um::winuser::{
    GetAncestor, GetClientRect, GetCursorPos, GetDpiForWindow, GetWindowLongPtrW,
    GetWindowRect, InvalidateRect, IsWindowEnabled, IsWindowVisible, ScreenToClient,
    MessageBoxW, SendMessageW, SetWindowLongPtrW, ES_PASSWORD, MB_ICONERROR, MB_OK, ES_READONLY, GA_ROOT, GWL_STYLE,
};

const GB: u64 = 1_073_741_824;

// ---------------------------------------------------------------------------
// NHẬT KÝ CHẨN ĐOÁN RA FILE (v0.7.44) — CaiDatWinWinPE.log cạnh exe
// ---------------------------------------------------------------------------
// Xem bối cảnh ở đầu file (mục v0.7.44). Kỷ luật của nhật ký này:
// - File mở ở chế độ NỐI TIẾP (append); mỗi lần mở module là một
//   phiên mới, mở đầu bằng dòng tiêu đề mang version lấy từ hằng
//   số chung qsu_common::VERSION.
// - Mỗi dòng: [HH:MM:SS.mmm +<ms kể từ lúc tiến trình bắt đầu>]
//   — mốc tương đối cho thấy lời gọi nào ngốn thời gian/chặn đứng.
// - FLUSH sau MỌI dòng: tiến trình treo cứng thì log vẫn đọc được.
// - Luồng nhịp tim (heartbeat) riêng, mỗi 2 giây: trạng thái
//   busy/running + bộ đếm sự kiện giao diện (tăng ở đầu mỗi lần
//   handle_event/handle_browser_event chạy). Luồng giao diện kẹt
//   trong một lời gọi → nhịp tim vẫn chạy, dòng mốc đứng yên, và
//   dòng mốc CUỐI CÙNG chỉ đúng lời gọi đang kẹt. Nhịp tim cũng
//   dừng → cả tiến trình đã kẹt. Nhịp tim đọc busy bằng try_lock
//   nên tự nó không bao giờ kẹt theo mutex dùng chung.
// - CHỈ ghi mốc — không đổi bất kỳ hành vi nào của module.
// - (v0.7.45) handle_event/handle_browser_event ghi thêm LOẠI
//   sự kiện + control đích danh ở đầu handler (hàm
//   diag_log_event, xem mục v0.7.45 ở đầu file): nhấn/thả
//   chuột, click nút, chọn danh sách, focus danh sách đích,
//   phím, đóng cửa sổ. OnMouseMove/OnPaint chỉ đếm, không
//   ghi dòng. Không ghi ký tự OnChar; không ghi mã phím khi
//   control đích là ô mật khẩu.
// - (v0.7.46) Dòng nhấn/thả chuột ghi thêm TOẠ ĐỘ at=(x,y)
//   trong hệ client của cửa sổ gốc chứa control đích (hàm
//   diag_press_point — GetCursorPos + ScreenToClient, vì
//   OnMousePress của NWG 1.0.13 không mang toạ độ); bảng
//   RECTS (hàm diag_dump_rects) ghi hình chữ nhật client
//   của các control chính sau build_ui + ở cuối mỗi
//   refresh, cùng hệ toạ độ với at= — đối chiếu hai thứ là
//   biết cú bấm rơi vào đâu so với vùng trúng của nút. Kèm
//   một dòng DPI của cửa sổ chính lúc khởi động (hàm
//   diag_log_dpi). Vẫn CHỈ ghi mốc, không đổi hành vi.
// - (v0.7.47) File đích đổi: diag_log GIỜ ghi qua logger
//   THỐNG NHẤT qsu_common::log (file UtilityRebuild.log ở
//   thư mục gốc của bộ công cụ, mỗi dòng gắn thẻ module) —
//   xem mục v0.7.47 ở đầu file. Mọi điểm ghi giữ nguyên;
//   mốc thời gian + số ms trôi qua do logger chung cấp
//   (mốc 0 là lúc diag_init chạy, tức đầu main như trước).
static DIAG_EVENTS: AtomicU64 = AtomicU64::new(0);
/// Soi của Model::running cho luồng nhịp tim (Model nằm trong
/// RefCell của luồng UI — luồng nền không chạm vào được). Các
/// điểm đặt model.running đều cập nhật biến này cùng lúc.
static DIAG_RUNNING: AtomicBool = AtomicBool::new(false);

/// (v0.7.45) Bộ đếm theo LOẠI sự kiện — bản .44 chỉ có một bộ
/// đếm chung, nên 734 sự kiện trong log thực địa không cho biết
/// chúng là loại nào: chuột có nhấn/thả tới cửa sổ không, hay
/// toàn là di chuột/vẽ lại.
static DIAG_EV_MOUSE_MOVE: AtomicU64 = AtomicU64::new(0);
static DIAG_EV_MOUSE_PRESS: AtomicU64 = AtomicU64::new(0);
static DIAG_EV_BUTTON_CLICK: AtomicU64 = AtomicU64::new(0);
static DIAG_EV_WINDOW_CLOSE: AtomicU64 = AtomicU64::new(0);
static DIAG_EV_LISTBOX: AtomicU64 = AtomicU64::new(0);
static DIAG_EV_LISTVIEW: AtomicU64 = AtomicU64::new(0);
static DIAG_EV_NOTICE: AtomicU64 = AtomicU64::new(0);
static DIAG_EV_OTHER: AtomicU64 = AtomicU64::new(0);

/// Tăng bộ đếm của đúng loại sự kiện (gọi ở đầu mọi handler).
fn diag_count_event(evt: &nwg::Event) {
    let c = match evt {
        nwg::Event::OnMouseMove => &DIAG_EV_MOUSE_MOVE,
        nwg::Event::OnMousePress(_) => &DIAG_EV_MOUSE_PRESS,
        nwg::Event::OnButtonClick => &DIAG_EV_BUTTON_CLICK,
        nwg::Event::OnWindowClose => &DIAG_EV_WINDOW_CLOSE,
        nwg::Event::OnListBoxSelect | nwg::Event::OnListBoxDoubleClick => &DIAG_EV_LISTBOX,
        nwg::Event::OnListViewItemChanged
        | nwg::Event::OnListViewClick
        | nwg::Event::OnListViewDoubleClick => &DIAG_EV_LISTVIEW,
        nwg::Event::OnNotice => &DIAG_EV_NOTICE,
        _ => &DIAG_EV_OTHER,
    };
    c.fetch_add(1, Ordering::SeqCst);
}

/// Ghi một dòng nhật ký chẩn đoán. Từ v0.7.47 dòng này đi qua
/// logger THỐNG NHẤT của qsu_common (file UtilityRebuild.log ở
/// thư mục gốc của bộ công cụ, tiền tố giờ + ms trôi qua + thẻ
/// [CaiDatWinWinPE] do logger cấp, flush sau từng dòng) — trước
/// v0.7.47 module tự ghi file CaiDatWinWinPE.log cạnh exe bằng
/// đúng định dạng đó. Logger nuốt mọi lỗi ghi — nhật ký không
/// bao giờ được phép làm hỏng luồng chính.
fn diag_log(msg: &str) {
    qsu_common::log::unified_line(msg);
}

/// Thu gọn nội dung nhiều dòng thành một dòng cho log chẩn đoán
/// (giới hạn 300 ký tự). Nội dung hộp thoại của module theo thiết
/// kế sẵn có không chứa mật khẩu.
fn diag_oneline(s: &str) -> String {
    let flat: String = s
        .chars()
        .map(|c| if c == '\n' || c == '\r' { ' ' } else { c })
        .collect();
    if flat.chars().count() > 300 {
        format!("{}…", flat.chars().take(300).collect::<String>())
    } else {
        flat
    }
}

/// Khởi tạo nhật ký chẩn đoán = mở log THỐNG NHẤT của cả bộ
/// công cụ (qsu_common::log::unified_init tự ghi dòng tiêu đề
/// phiên kèm tên module + phiên bản + pid + đường dẫn file).
/// Gọi càng sớm trong main() càng tốt; lỗi mở file thì nhật ký
/// im lặng vô hiệu (diag_log thành no-op) chứ không chặn
/// module. Tham số exe_dir giữ cho chữ ký cũ — đường dẫn file
/// nay do logger chung quyết định (thư mục gốc của bộ công cụ),
/// không còn cạnh exe như bản .44–.46.
fn diag_init(_exe_dir: &Path) {
    qsu_common::log::unified_init("CaiDatWinWinPE");
}

/// Sinh luồng nhịp tim (xem kỷ luật ở đầu khối). Chạy tới khi
/// tiến trình kết thúc — không cần cơ chế dừng riêng.
fn diag_spawn_heartbeat(shared: SharedRef) {
    std::thread::spawn(move || {
        let mut beat: u64 = 0;
        // (v0.7.55) Chỉ ghi khi số liệu đổi hoặc mỗi 30 nhịp (60s)
        // làm bằng chứng còn sống: idle không còn ghi+flush đĩa mỗi
        // 2s (1.800 dòng/giờ -> tối đa 60 dòng/giờ khi đứng yên).
        // Chẩn đoán treo giữ nguyên: dòng cuối vẫn chỉ đúng trạng
        // thái lúc kẹt, nhịp 60s phân biệt còn sống với đã chết.
        let mut last: Option<(u64, String, bool)> = None;
        loop {
            std::thread::sleep(std::time::Duration::from_secs(2));
            beat += 1;
            let busy_txt = match shared.try_lock() {
                Ok(s) => format!("{}", s.busy),
                Err(_) => "?(mutex đang bị giữ)".to_string(),
            };
            let snap = (
                DIAG_EVENTS.load(Ordering::SeqCst),
                busy_txt.clone(),
                DIAG_RUNNING.load(Ordering::SeqCst),
            );
            if last.as_ref() == Some(&snap) && beat % 30 != 0 {
                continue;
            }
            last = Some(snap);
            // (v0.7.45) Nhịp tim ghi thêm bảng đếm theo loại sự
            // kiện — đọc một nhịp là biết các sự kiện đã qua
            // gồm những gì (nhấn chuột có tới không, hay toàn
            // di chuột/vẽ lại).
            diag_log(&format!(
                "HEARTBEAT #{} events={} busy={} running={} [mouse_move={} mouse_press={} btn_click={} win_close={} listbox={} listview={} notice={} other={}]",
                beat,
                DIAG_EVENTS.load(Ordering::SeqCst),
                busy_txt,
                DIAG_RUNNING.load(Ordering::SeqCst),
                DIAG_EV_MOUSE_MOVE.load(Ordering::SeqCst),
                DIAG_EV_MOUSE_PRESS.load(Ordering::SeqCst),
                DIAG_EV_BUTTON_CLICK.load(Ordering::SeqCst),
                DIAG_EV_WINDOW_CLOSE.load(Ordering::SeqCst),
                DIAG_EV_LISTBOX.load(Ordering::SeqCst),
                DIAG_EV_LISTVIEW.load(Ordering::SeqCst),
                DIAG_EV_NOTICE.load(Ordering::SeqCst),
                DIAG_EV_OTHER.load(Ordering::SeqCst)
            ));
        }
    });
}

/// (v0.7.45) Tên control mà một sự kiện trúng — so handle với
/// các handle đã biết trong App; không khớp thì ghi
/// "unmatched". (v0.7.47: bảng tra NAY chứa cả cửa sổ chính
/// "cua-so-chinh" và năm Frame nhóm "grp_*" — các bản
/// .44–.46 không chứa chúng nên cú bấm rơi vào Frame cũng
/// hiện "unmatched" y hệt nền cửa sổ; từ .47, "unmatched"
/// chỉ còn là các nhãn rời không giữ trong App — nhãn tiêu
/// đề nhóm, nhãn header — và các handle lạ khác.) Chỉ dùng
/// cho dòng log chẩn đoán, không ảnh hưởng xử lý sự kiện.
fn diag_control_name(app: &App, handle: &nwg::ControlHandle) -> &'static str {
    if handle == &app.btn_close.handle {
        "btn_close"
    } else if handle == &app.btn_browse_source.handle {
        "btn_browse_source"
    } else if handle == &app.btn_load_source.handle {
        "btn_load_source"
    } else if handle == &app.btn_refresh_vols.handle {
        "btn_refresh_vols"
    } else if handle == &app.btn_prep_refresh.handle {
        "btn_prep_refresh"
    } else if handle == &app.btn_browse_driver.handle {
        "btn_browse_driver"
    } else if handle == &app.btn_start.handle {
        "btn_start"
    } else if handle == &app.btn_confirm_format.handle {
        "btn_confirm_format"
    } else if handle == &app.btn_reboot.handle {
        "btn_reboot"
    } else if handle == &app.btn_prepare.handle {
        "btn_prepare"
    } else if handle == &app.btn_bup.handle {
        "btn_bup"
    } else if handle == &app.btn_bchoose.handle {
        "btn_bchoose"
    } else if handle == &app.btn_bcancel.handle {
        "btn_bcancel"
    } else if handle == &app.lst_editions.handle {
        "lst_editions"
    } else if handle == &app.lst_targets.handle {
        "lst_targets"
    } else if handle == &app.lst_bdrives.handle {
        "lst_bdrives"
    } else if handle == &app.lst_bentries.handle {
        "lst_bentries"
    } else if handle == &app.inp_source.handle {
        "inp_source"
    } else if handle == &app.inp_driver.handle {
        "inp_driver"
    } else if handle == &app.inp_computer.handle {
        "inp_computer"
    } else if handle == &app.inp_user.handle {
        "inp_user"
    } else if handle == &app.inp_pw1.handle {
        "inp_pw1"
    } else if handle == &app.inp_pw2.handle {
        "inp_pw2"
    } else if handle == &app.inp_serial.handle {
        "inp_serial"
    } else if handle == &app.chk_override.handle {
        "chk_override"
    } else if handle == &app.chk_format.handle {
        "chk_format"
    } else if handle == &app.chk_unattend.handle {
        "chk_unattend"
    } else if handle == &app.chk_core.handle {
        "chk_core"
    } else if handle == &app.cmb_prep_drive.handle {
        "cmb_prep_drive"
    } else if handle == &app.txt_log.handle {
        "txt_log"
    } else if handle == &app.bar.handle {
        "bar"
    } else if handle == &app.window_handle {
        "cua-so-chinh"
    } else if handle == &app.grp_source.handle {
        "grp_source"
    } else if handle == &app.grp_edition.handle {
        "grp_edition"
    } else if handle == &app.grp_target.handle {
        "grp_target"
    } else if handle == &app.grp_setup.handle {
        "grp_setup"
    } else if handle == &app.grp_progress.handle {
        "grp_progress"
    } else if handle == &app.notice.handle {
        "notice"
    } else if handle == &app.lbl_source_info.handle {
        "lbl_source_info"
    } else if handle == &app.lbl_edition_info.handle {
        "lbl_edition_info"
    } else if handle == &app.lbl_target_info.handle {
        "lbl_target_info"
    } else if handle == &app.lbl_serial.handle {
        "lbl_serial"
    } else if handle == &app.lbl_progress.handle {
        "lbl_progress"
    } else if handle == &app.lbl_prep_result.handle {
        "lbl_prep_result"
    } else if handle == &app.lbl_status.handle {
        "lbl_status"
    } else if handle == &app.lbl_btitle.handle {
        "lbl_btitle"
    } else if handle == &app.lbl_bpath.handle {
        "lbl_bpath"
    } else {
        "unmatched"
    }
}

/// (v0.7.45) Mốc kiểm tra hiển thị/bật-tắt ngay sau build_ui:
/// đọc thẳng trạng thái Win32 của cửa sổ chính, từng nút bấm và
/// cửa sổ trình duyệt file ẩn — loại trừ khả năng control bị
/// ẩn/vô hiệu hoá mà phía NWG vẫn tưởng là mở. CHỈ đọc trạng
/// thái, không đổi bất kỳ trạng thái nào. Ghi chú trong dòng:
/// Panel trình duyệt file ẩn lúc đầu là đúng thiết kế (chỉ
/// hiện khi bấm "Chọn file...") — dòng probe của nó soi nút
/// Chọn đại diện; btn_confirm_format ẩn lúc đầu cũng đúng
/// (chỉ hiện khi tới bước xác nhận format).
fn diag_probe_visibility(window: &nwg::Window, app: &App) {
    fn st(h: &nwg::ControlHandle) -> String {
        match h.hwnd() {
            Some(hwnd) => unsafe {
                format!(
                    "visible={} enabled={}",
                    IsWindowVisible(hwnd) != 0,
                    IsWindowEnabled(hwnd) != 0
                )
            },
            None => "khong-co-hwnd".to_string(),
        }
    }
    diag_log(&format!(
        "probe: sau build_ui — cua-so-chinh {}",
        st(&window.handle)
    ));
    for (name, h) in [
        ("btn_browse_source", &app.btn_browse_source.handle),
        ("btn_load_source", &app.btn_load_source.handle),
        ("btn_refresh_vols", &app.btn_refresh_vols.handle),
        ("btn_browse_driver", &app.btn_browse_driver.handle),
        ("btn_start", &app.btn_start.handle),
        ("btn_reboot", &app.btn_reboot.handle),
        ("btn_close", &app.btn_close.handle),
        ("btn_prepare", &app.btn_prepare.handle),
        ("btn_prep_refresh", &app.btn_prep_refresh.handle),
        ("btn_confirm_format", &app.btn_confirm_format.handle),
    ] {
        diag_log(&format!("probe: {} {}", name, st(h)));
    }
    diag_log(&format!(
        "probe: panel-trinh-duyet-file (btn_bchoose dai dien, an luc dau la dung thiet ke) {}",
        st(&app.btn_bchoose.handle)
    ));
}

/// (v0.7.46) HWND của cửa sổ gốc (top-level) chứa các control
/// chính — leo bằng GetAncestor(GA_ROOT) từ một control chính
/// bất kỳ (App không giữ handle của cửa sổ chính; các control
/// lồng trong các Frame nên phải leo tới gốc). Mọi toạ độ
/// client trong nhật ký .46 đều quy về cửa sổ này.
fn diag_main_hwnd(app: &App) -> Option<HWND> {
    let hwnd = app.btn_close.handle.hwnd()?;
    unsafe {
        let root = GetAncestor(hwnd, GA_ROOT);
        if root.is_null() {
            None
        } else {
            Some(root)
        }
    }
}

/// (v0.7.46) Toạ độ con trỏ tại thời điểm sự kiện nhấn/thả
/// chuột, đổi về hệ client của cửa sổ gốc chứa control đích
/// (cửa sổ chính với handle_event, cửa sổ trình duyệt file
/// với handle_browser_event) — cùng hệ với bảng rects của
/// diag_dump_rects nên đối chiếu trực tiếp được. Đường lấy
/// toạ độ: NWG 1.0.13 KHÔNG đính toạ độ vào OnMousePress —
/// MousePressEvent chỉ là enum bốn biến thể (nút chuột +
/// nhấn/thả), EventData không có payload cho sự kiện này —
/// nên tính bằng Win32 ngay tại thời điểm xử lý sự kiện:
/// GetCursorPos (toạ độ màn hình) → ScreenToClient trên
/// cửa sổ gốc (GetAncestor GA_ROOT từ hwnd của control
/// đích). Handler chạy ngay khi sự kiện được lấy khỏi hàng
/// đợi nên con trỏ còn nguyên ở điểm nhấn/thả. Trả None khi
/// một lời gọi Win32 lỗi — dòng log khi đó giữ nguyên dạng
/// như bản .45 (không kèm at=).
fn diag_press_point(handle: &nwg::ControlHandle) -> Option<(i32, i32)> {
    let hwnd = handle.hwnd()?;
    unsafe {
        let root = GetAncestor(hwnd, GA_ROOT);
        if root.is_null() {
            return None;
        }
        let mut pt: POINT = std::mem::zeroed();
        if GetCursorPos(&mut pt) == 0 {
            return None;
        }
        if ScreenToClient(root, &mut pt) == 0 {
            return None;
        }
        Some((pt.x, pt.y))
    }
}

/// (v0.7.46) DPI của cửa sổ chính, ghi một lần lúc khởi
/// động: GetDpiForWindow (96 = 100%, 120 = 125%, 144 =
/// 150%; 0 = đọc lỗi). Mọi toạ độ rect/at= trong log đều
/// là pixel vật lý trong hệ client của cửa sổ; dòng này
/// cho biết hệ số scale của môi trường chạy để loại trừ
/// hoặc khẳng định nghi phạm lệch toạ độ do DPI.
fn diag_log_dpi(app: &App) {
    match diag_main_hwnd(app) {
        Some(root) => {
            let dpi = unsafe { GetDpiForWindow(root) };
            diag_log(&format!(
                "dpi: cua-so-chinh GetDpiForWindow={} (96=100%, 120=125%, 144=150%; 0=doc loi)",
                dpi
            ));
        }
        None => diag_log("dpi: khong-tim-duoc-cua-so-chinh"),
    }
}

/// (v0.7.46) Bảng HÌNH CHỮ NHẬT của các control chính, quy
/// về hệ toạ độ client của cửa sổ chính — cùng hệ với toạ
/// độ at=(x,y) của các dòng nhấn/thả chuột: đối chiếu một
/// cú bấm với rect của từng nút là biết nó rơi vào trong
/// vùng trúng của nút, rơi lệch ra ngoài, hay rơi lên một
/// control khác chồng lên nút. Cách đọc hình học:
/// GetWindowRect (toạ độ màn hình) → ScreenToClient trên
/// cửa sổ chính cho góc trên-trái; w/h là hiệu hai cạnh.
/// Gọi sau build_ui và ở cuối mỗi refresh() — refresh là
/// nơi bố cục có thể đổi (hiện/ẩn cụm chuẩn bị, hàng xác
/// nhận format…). CHỈ đọc hình học, không đổi bất kỳ
/// trạng thái nào. lst_targets là ListView danh sách
/// phân vùng/đĩa đích.
fn diag_dump_rects(app: &App, when: &str) {
    let Some(root) = diag_main_hwnd(app) else {
        diag_log(&format!("rects ({}): khong-tim-duoc-cua-so-chinh", when));
        return;
    };
    unsafe {
        let mut rc: RECT = std::mem::zeroed();
        if GetClientRect(root, &mut rc) != 0 {
            diag_log(&format!(
                "rects ({}): cua-so-chinh client_w={} client_h={}",
                when,
                rc.right - rc.left,
                rc.bottom - rc.top
            ));
        } else {
            diag_log(&format!("rects ({}): cua-so-chinh loi-doc-client-rect", when));
        }
    }
    for (name, h) in [
        ("btn_browse_source", &app.btn_browse_source.handle),
        ("btn_load_source", &app.btn_load_source.handle),
        ("btn_refresh_vols", &app.btn_refresh_vols.handle),
        ("btn_browse_driver", &app.btn_browse_driver.handle),
        ("btn_start", &app.btn_start.handle),
        ("btn_reboot", &app.btn_reboot.handle),
        ("btn_close", &app.btn_close.handle),
        ("btn_prepare", &app.btn_prepare.handle),
        ("btn_prep_refresh", &app.btn_prep_refresh.handle),
        ("btn_confirm_format", &app.btn_confirm_format.handle),
        ("inp_source", &app.inp_source.handle),
        ("inp_driver", &app.inp_driver.handle),
        ("lst_targets", &app.lst_targets.handle),
        ("lbl_source_info", &app.lbl_source_info.handle),
        // (v0.7.47) Thêm rect của năm Frame nhóm: đối chiếu
        // thẳng vùng phủ của Frame với vùng của các nút nằm
        // trong nó — phần hình học trung tâm của ca lỗi bấm.
        ("grp_source", &app.grp_source.handle),
        ("grp_edition", &app.grp_edition.handle),
        ("grp_target", &app.grp_target.handle),
        ("grp_setup", &app.grp_setup.handle),
        ("grp_progress", &app.grp_progress.handle),
    ] {
        diag_rect_line(root, name, h);
    }
}

/// Một dòng rect của diag_dump_rects: "rect: <tên> x=<..>
/// y=<..> w=<..> h=<..>" — x/y là góc trên-trái trong hệ
/// client của cửa sổ chính.
fn diag_rect_line(root: HWND, name: &str, handle: &nwg::ControlHandle) {
    let Some(hwnd) = handle.hwnd() else {
        diag_log(&format!("rect: {} khong-co-hwnd", name));
        return;
    };
    unsafe {
        let mut rc: RECT = std::mem::zeroed();
        if GetWindowRect(hwnd, &mut rc) == 0 {
            diag_log(&format!("rect: {} loi-doc-rect", name));
            return;
        }
        let mut pt: POINT = std::mem::zeroed();
        pt.x = rc.left;
        pt.y = rc.top;
        if ScreenToClient(root, &mut pt) == 0 {
            diag_log(&format!("rect: {} loi-doi-toa-do", name));
            return;
        }
        diag_log(&format!(
            "rect: {} x={} y={} w={} h={}",
            name,
            pt.x,
            pt.y,
            rc.right - rc.left,
            rc.bottom - rc.top
        ));
    }
}

/// (v0.7.45) Ghi LOẠI sự kiện + control đích danh ở đầu mỗi
/// handler. Chỉ các loại trong danh sách chẩn đoán mới ghi
/// dòng; OnMouseMove/OnPaint và các loại còn lại chỉ được
/// ĐẾM (ở đầu handler) chứ không ghi — tránh ngập log. Cách
/// đọc: có dòng mouse_down/mouse_up trên một nút mà không có
/// dòng button_click ngay sau = sự kiện chuột tới cửa sổ
/// nhưng không thành lệnh bấm; không có cả dòng mouse_down
/// = sự kiện không tới được cửa sổ module. Kỷ luật bí mật:
/// KHÔNG ghi ký tự của OnChar; KHÔNG ghi mã phím khi control
/// đích là ô mật khẩu inp_pw1/inp_pw2.
/// (v0.7.46) Các dòng mouse_down/mouse_up kèm thêm toạ độ
/// at=(x,y) (hàm diag_press_point) — log .45 cho thấy các
/// cú nhấn KHÔNG khớp nút nào; toạ độ + bảng rects của
/// diag_dump_rects cho biết chúng thực ra rơi vào đâu.
fn diag_log_event(app: &Rc<App>, evt: nwg::Event, data: &nwg::EventData, handle: nwg::ControlHandle) {
    let name = || diag_control_name(app, &handle);
    let tag: String = match evt {
        nwg::Event::OnMousePress(mp) => {
            let base = match mp {
                nwg::MousePressEvent::MousePressLeftDown => "mouse_down_left",
                nwg::MousePressEvent::MousePressLeftUp => "mouse_up_left",
                nwg::MousePressEvent::MousePressRightDown => "mouse_down_right",
                nwg::MousePressEvent::MousePressRightUp => "mouse_up_right",
            };
            // (v0.7.46) Kèm toạ độ cú nhấn at=(x,y) trong hệ
            // client của cửa sổ gốc chứa control đích — đối
            // chiếu trực tiếp với bảng rects của
            // diag_dump_rects. Không đọc được toạ độ thì giữ
            // nguyên dạng dòng của bản .45.
            match diag_press_point(&handle) {
                Some((x, y)) => format!("{} at=({},{})", base, x, y),
                None => base.to_string(),
            }
        }
        nwg::Event::OnButtonClick => "button_click".to_string(),
        nwg::Event::OnButtonDoubleClick => "button_double_click".to_string(),
        nwg::Event::OnWindowClose => "window_close".to_string(),
        nwg::Event::OnNotice => "notice".to_string(),
        nwg::Event::OnListBoxSelect => "listbox_select".to_string(),
        nwg::Event::OnListBoxDoubleClick => "listbox_double_click".to_string(),
        nwg::Event::OnListViewItemChanged => "listview_item_changed".to_string(),
        nwg::Event::OnListViewFocus => "listview_focus".to_string(),
        nwg::Event::OnListViewFocusLost => "listview_focus_lost".to_string(),
        // Chỉ ghi loại sự kiện — KHÔNG ghi ký tự đã gõ.
        nwg::Event::OnChar => "char (không ghi ký tự)".to_string(),
        nwg::Event::OnKeyEnter => "key_enter".to_string(),
        nwg::Event::OnKeyEsc => "key_esc".to_string(),
        nwg::Event::OnKeyPress
        | nwg::Event::OnKeyRelease
        | nwg::Event::OnSysKeyPress
        | nwg::Event::OnSysKeyRelease => {
            let kind = match evt {
                nwg::Event::OnKeyPress => "key_press",
                nwg::Event::OnKeyRelease => "key_release",
                nwg::Event::OnSysKeyPress => "sys_key_press",
                _ => "sys_key_release",
            };
            let n = name();
            if n == "inp_pw1" || n == "inp_pw2" {
                format!("{} (ô mật khẩu — không ghi mã phím)", kind)
            } else {
                // Match trực tiếp EventData::OnKey thay vì
                // data.on_key() (hàm đó panic khi data không
                // khớp loại).
                match data {
                    nwg::EventData::OnKey(k) => format!("{} vk={}", kind, k),
                    _ => kind.to_string(),
                }
            }
        }
        _ => return,
    };
    diag_log(&format!("event-type: {} control={}", tag, name()));
}

// ---------------------------------------------------------------------------
// Nhận diện môi trường WinPE
// ---------------------------------------------------------------------------
fn reg_key_exists(subkey: &str) -> bool {
    unsafe {
        let sk = sys::wide(subkey);
        let mut hkey: HKEY = ptr::null_mut();
        let rc = RegOpenKeyExW(sys::hklm(), sk.as_ptr(), 0, KEY_READ, &mut hkey);
        if rc == 0 {
            RegCloseKey(hkey);
            true
        } else {
            false
        }
    }
}

/// WinPE luôn có khoá `...\Control\MiniNT` và giá trị `PEBootType`
/// trong `...\Control`; Windows thường không có cả hai.
fn detect_winpe() -> bool {
    if reg_key_exists("SYSTEM\\CurrentControlSet\\Control\\MiniNT") {
        return true;
    }
    if let Some(v) = sys::reg_get_sz(sys::hklm(), "SYSTEM\\CurrentControlSet\\Control", "PEBootType") {
        if !v.trim().is_empty() {
            return true;
        }
    }
    false
}

// ---------------------------------------------------------------------------
// Phân vùng (volume) — liệt kê bằng Win32 API, không WMI
// ---------------------------------------------------------------------------
#[derive(Clone)]
struct VolumeInfo {
    letter: char,
    label: String,
    fs: String,
    serial: u32,
    total: u64,
    free: u64,
    drive_type: u32,
    has_windows: bool,
    has_users: bool,
}

impl VolumeInfo {
    fn type_vi(&self) -> &'static str {
        match self.drive_type {
            DRIVE_FIXED => "Ổ cố định",
            DRIVE_REMOVABLE => "USB/di động",
            DRIVE_RAMDISK => "Ổ RAM (WinPE)",
            _ => "Khác",
        }
    }
    /// Mô tả nội dung hiện có trên phân vùng (để kỹ thuật viên cân nhắc)
    fn contents_vi(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.has_windows {
            parts.push("có Windows cũ".to_string());
        }
        if self.has_users {
            parts.push("có thư mục Users (dữ liệu người dùng)".to_string());
        }
        if parts.is_empty() {
            "không thấy Windows/dữ liệu người dùng".to_string()
        } else {
            parts.join("; ")
        }
    }
}

/// Serial hiển thị dạng XXXX-XXXX như lệnh `vol` của Windows.
fn format_serial(serial: u32) -> String {
    format!("{:04X}-{:04X}", (serial >> 16) & 0xFFFF, serial & 0xFFFF)
}

/// Một dòng trong danh sách đích cài: hoặc một PHÂN VÙNG (đường giữ
/// nguyên cấu trúc đĩa) hoặc TOÀN BỘ MỘT Ổ ĐĨA VẬT LÝ (đường wipe —
/// xoá & chia lại từ đầu, §6b).
#[derive(Clone)]
enum TargetEntry {
    Volume(VolumeInfo),
    Disk(PhysicalDisk),
}

/// Lý do một ĐĨA bị cấm làm đích wipe (None = được chọn). Khác với
/// phân vùng: đĩa chứa ổ của công cụ / ổ chứa nguồn bị cấm TUYỆT ĐỐI,
/// không có cơ chế ghi đè — wipe đĩa đó là tự phá nguồn đang chạy.
fn disk_block_reason(m: &Model, d: &PhysicalDisk) -> Option<String> {
    if let Some(l) = m.exe_letter {
        if d.contains_letter(l) {
            return Some(format!("đĩa chứa chính công cụ này (ổ {}:)", l));
        }
    }
    if let Some(src) = &m.source_file {
        if let Some(l) = path_letter(src) {
            if d.contains_letter(l) {
                return Some(format!("đĩa chứa nguồn cài đặt (ổ {}:)", l));
            }
        }
    }
    None
}

/// Đọc serial hiện tại của một ký tự ổ (dùng để đối chiếu lại ngay
/// trước khi ghi — ký tự ổ có thể đã đổi chủ sau khi cắm/rút thiết bị).
fn volume_serial_of(letter: char) -> Option<u32> {
    unsafe {
        let root = sys::wide(&format!("{}:\\", letter));
        let mut label_buf = vec![0u16; 256];
        let mut serial: DWORD = 0;
        let mut fs_buf = vec![0u16; 64];
        let ok = GetVolumeInformationW(
            root.as_ptr(),
            label_buf.as_mut_ptr(),
            label_buf.len() as DWORD,
            &mut serial,
            ptr::null_mut(),
            ptr::null_mut(),
            fs_buf.as_mut_ptr(),
            fs_buf.len() as DWORD,
        );
        if ok == 0 {
            None
        } else {
            Some(serial)
        }
    }
}

/// Liệt kê mọi volume có ký tự ổ: cố định + USB + RAM disk (bỏ qua
/// CD-ROM/mạng). Serial/nhãn/hệ file từ GetVolumeInformationW —
/// không phụ thuộc ngôn ngữ hiển thị.
fn enumerate_volumes() -> Vec<VolumeInfo> {
    diag_log("enumerate_volumes: bắt đầu");
    let mut out = Vec::new();
    unsafe {
        let mut buf = vec![0u16; 512];
        let n = GetLogicalDriveStringsW(buf.len() as DWORD, buf.as_mut_ptr());
        if n == 0 {
            diag_log("enumerate_volumes: GetLogicalDriveStringsW trả 0 — không có volume nào");
            return out;
        }
        let mut i = 0usize;
        while i < buf.len() && buf[i] != 0 {
            let start = i;
            while i < buf.len() && buf[i] != 0 {
                i += 1;
            }
            let root = sys::from_wide(&buf[start..i]);
            i += 1;
            if root.len() < 2 {
                continue;
            }
            let root_w = sys::wide(&root);
            let dtype = GetDriveTypeW(root_w.as_ptr());
            if dtype != DRIVE_FIXED && dtype != DRIVE_REMOVABLE && dtype != DRIVE_RAMDISK {
                continue;
            }
            let letter = root.chars().next().unwrap_or('?').to_ascii_uppercase();
            let mut label_buf = vec![0u16; 256];
            let mut serial: DWORD = 0;
            let mut fs_buf = vec![0u16; 64];
            let ok = GetVolumeInformationW(
                root_w.as_ptr(),
                label_buf.as_mut_ptr(),
                label_buf.len() as DWORD,
                &mut serial,
                ptr::null_mut(),
                ptr::null_mut(),
                fs_buf.as_mut_ptr(),
                fs_buf.len() as DWORD,
            );
            if ok == 0 {
                continue; // ổ chưa format / chưa sẵn sàng
            }
            let mut free: u64 = 0;
            let mut total: u64 = 0;
            GetDiskFreeSpaceExW(
                root_w.as_ptr(),
                &mut free as *mut u64 as *mut _,
                &mut total as *mut u64 as *mut _,
                ptr::null_mut(),
            );
            out.push(VolumeInfo {
                letter,
                label: sys::from_wide(&label_buf),
                fs: sys::from_wide(&fs_buf),
                serial,
                total,
                free,
                drive_type: dtype,
                has_windows: Path::new(&format!("{}Windows", root)).is_dir(),
                has_users: Path::new(&format!("{}Users", root)).is_dir(),
            });
        }
    }
    out.sort_by_key(|v| v.letter);
    diag_log(&format!("enumerate_volumes: xong — {} volume", out.len()));
    out
}

fn cross_check(volumes: &[VolumeInfo]) -> String {
    // (v0.7.64) Mở module nhanh: KHÔNG chạy diskpart list volume
    // (timeout cũ 20s) + vol từng ổ (5s/ổ) lúc mở nữa — số liệu
    // Win32 là chuẩn, layout đĩa thật do list_physical_disks lo.
    // Trước: worst-case 20s + 5s x số ổ chỉ để đối chiếu hiển thị.
    let summary = format!("Win32: {} ổ (bỏ đối chiếu diskpart/vol lúc mở — .64 mở nhanh)", volumes.len());
    diag_log(&format!("cross_check nhanh: {}", summary));
    summary
}

// ---------------------------------------------------------------------------
// DISM + đọc phiên bản (cùng cách wizard Cài Đặt Win Tự Động)
// ---------------------------------------------------------------------------
#[derive(Clone)]
struct EditionInfo {
    index: u32,
    name: String,
    edition: String,
    build: u32,
    arch: String,
    size_bytes: u64,
}

/// Đường dẫn dism.exe: ưu tiên bản trong SystemRoot (trong WinPE là
/// X:\Windows\System32\dism.exe) như engine winpe_install.
fn dism_exe() -> String {
    let sr = std::env::var("SystemRoot").unwrap_or_else(|_| "X:\\Windows".to_string());
    let p = Path::new(&sr).join("System32").join("dism.exe");
    if p.exists() {
        p.to_string_lossy().into_owned()
    } else {
        "dism".to_string()
    }
}

fn dism_wim_info(wim: &Path, index: Option<u32>) -> Result<String, String> {
    let wim_arg = format!("/WimFile:{}", wim.to_string_lossy());
    let mut args: Vec<String> = vec!["/English".to_string(), "/Get-WimInfo".to_string(), wim_arg];
    if let Some(i) = index {
        args.push(format!("/Index:{}", i));
    }
    let arg_refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    let out = cmd::run_capture(&dism_exe(), &arg_refs)
        .map_err(|e| format!("không chạy được DISM: {}", e))?;
    if out.code != Some(0) {
        return Err(format!(
            "DISM /Get-WimInfo thất bại (mã {:?}): {}",
            out.code,
            out.stderr.trim()
        ));
    }
    Ok(out.stdout)
}

/// Phân tích các dòng "Key : Value" trong output DISM
fn parse_kv(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in text.lines() {
        if let Some(pos) = line.find(':') {
            let k = line[..pos].trim().to_string();
            let v = line[pos + 1..].trim().to_string();
            if !k.is_empty() {
                out.push((k, v));
            }
        }
    }
    out
}

fn kv_get(kv: &[(String, String)], key: &str) -> String {
    kv.iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(key))
        .map(|(_, v)| v.clone())
        .unwrap_or_default()
}

fn parse_build(version: &str) -> u32 {
    version.split('.').nth(2).and_then(|p| p.trim().parse().ok()).unwrap_or(0)
}

fn load_editions(wim: &Path) -> Result<Vec<EditionInfo>, String> {
    let summary = dism_wim_info(wim, None)?;
    let indexes: Vec<u32> = parse_kv(&summary)
        .iter()
        .filter(|(k, _)| k.eq_ignore_ascii_case("Index"))
        .filter_map(|(_, v)| v.parse().ok())
        .collect();
    if indexes.is_empty() {
        return Err("DISM không liệt kê được index nào trong file image.".to_string());
    }
    let mut out = Vec::new();
    for idx in indexes {
        let detail = dism_wim_info(wim, Some(idx))?;
        let kv = parse_kv(&detail);
        let version = kv_get(&kv, "Version");
        let size_bytes = kv_get(&kv, "Size")
            .replace(',', "")
            .replace("bytes", "")
            .trim()
            .parse()
            .unwrap_or(0);
        out.push(EditionInfo {
            index: idx,
            name: kv_get(&kv, "Name"),
            edition: kv_get(&kv, "Edition"),
            build: parse_build(&version),
            arch: kv_get(&kv, "Architecture"),
            size_bytes,
        });
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Mount ISO — VirtDisk API gốc qua qsu_common::iso (v0.7.19)
// ---------------------------------------------------------------------------
// Các bản trước mount bằng PowerShell Mount-DiskImage và khi
// WinPE không có PowerShell (BHT/Anhdv đều vậy) thì báo ngõ cụt
// "WinPE này không có PowerShell/cmdlet Storage nên không mount
// được ISO" — thực địa 2026-11-18. Từ v0.7.19 mount/dismount đi
// thẳng xuống VirtDisk API trong thư viện dùng chung (sổ đăng
// ký mount + gỡ đối xứng bằng DetachVirtualDisk); lỗi attach
// mang sẵn hướng dẫn dự phòng (mount sẵn bằng công cụ của
// WinPE rồi chọn/gõ thẳng sources\install.*).
use qsu_common::iso::{dismount_iso, mount_iso};

/// Tìm file image trong ISO đã mount: install.wim / .esd / .swm
fn find_image_file(mounted_letter: char) -> Option<PathBuf> {
    let sources = PathBuf::from(format!("{}:\\sources", mounted_letter));
    for name in ["install.wim", "install.esd", "install.swm"] {
        let p = sources.join(name);
        if p.exists() {
            return Some(p);
        }
    }
    None
}

/// Mẫu SWM đi kèm khi image là file .swm chia nhỏ: cùng thư mục, cùng
/// tiền tố (bỏ số thứ tự ở cuối tên) + "*.swm".
fn swm_pattern_for(image: &Path) -> Option<String> {
    let name = image.file_name()?.to_string_lossy().into_owned();
    if !name.to_ascii_lowercase().ends_with(".swm") {
        return None;
    }
    let stem = &name[..name.len() - 4];
    let stem = stem.trim_end_matches(|c: char| c.is_ascii_digit());
    let dir = image.parent()?;
    Some(format!("{}\\{}*.swm", dir.to_string_lossy(), stem))
}

// ---------------------------------------------------------------------------
// autounattend.xml — cùng bản sinh của wizard (đặc tả §7 của luồng cài
// Win): vi-VN, bỏ qua OOBE, tạo tài khoản admin + AutoLogon 1 lần.
// Mật khẩu là TUỲ CHỌN (v0.7.2, cùng logic wizard): để trống → tài
// khoản KHÔNG mật khẩu và unattend BỎ HẲN phần tử <Password> ở cả
// LocalAccount lẫn AutoLogon (cấu trúc Schneegans — AutoLogon không
// mật khẩu được Setup hỗ trợ; KHÔNG sinh <Value> rỗng). Khi có mật
// khẩu, mật khẩu chỉ xuất hiện tại đây và không vào log.
// FirstLogonCommands (v0.7.19) chỉ chứa hai lệnh DỌN CỜ MẬT KHẨU
// cho chính tài khoản admin vừa tạo (không phải lệnh cài ứng
// dụng): `net user <tên> /logonpasswordchg:no` dọn cờ "phải đổi
// mật khẩu ở lần đăng nhập đầu" (pwdLastSet = 0) mà Setup gắn
// cho tài khoản tạo từ unattend — cờ này chặn AutoLogon ở màn
// hình đổi mật khẩu (thực địa 2026-11-18); lệnh PowerShell đặt
// PasswordNeverExpires cho tài khoản.
// ---------------------------------------------------------------------------
fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

// Hồ sơ CORE (tham số `core_profile`): cho ảnh Windows rút gọn
// kiểu Tiny11 Core — các ảnh này thiếu nhiều component mà một
// unattend đầy đủ chạm tới, và thực địa cho thấy chúng boot
// vòng lỗi 0xEF khi cài bằng pipeline chuẩn nhưng lên ngon khi
// cài tay tối thiểu kiểu WinNTSetup. Diễn tiến hồ sơ CORE:
// v0.7.21 rút gọn unattend (bỏ FirstLogonCommands, dọn cờ mật
// khẩu bằng SetupComplete.cmd) — vẫn 0xEF. v0.7.22 bỏ hẳn
// unattend/driver/WinRE/agent — boot QUA được 0xEF (thực địa
// 2026-11-20) nhưng phải ngồi bấm OOBE và nhập tên thủ công.
// Từ v0.7.23, unattend của hồ sơ CORE CHỈ chứa pha oobeSystem
// (pha specialize vắng hẳn): vẫn tự qua các màn hình thiết
// lập, tự tạo LocalAccount và AutoLogon như hồ sơ standard —
// tiêu chí của tool là cài TỰ ĐỘNG — trong khi mọi phần còn
// lại giữ công thức WinNTSetup (có FirstLogonCommands cài ứng dụng,
// không SetupComplete, không agent hậu cài; driver/WinRE do
// engine/module bỏ qua ở tầng của chúng). Đánh đổi: không
// đặt được tên máy và múi giờ (chỉ nằm ở pha specialize —
// tên máy để Windows tự sinh, múi giờ theo mặc định của
// ảnh); và không có lệnh dọn cờ "phải đổi mật khẩu ở lần
// đăng nhập đầu" — nếu ảnh đặt cờ đó cho tài khoản tạo từ
// unattend, lần đăng nhập đầu có thể dừng ở màn hình đổi
// mật khẩu (để trống cả ba ô rồi Enter) như ca v0.7.18.
// v0.7.26: engine/module khôi phục SetupComplete.cmd tối
// thiểu của v0.7.21 để dọn cờ đó — chẩn đoán 2026-11-20 đã
// minh oan SetupComplete (0xEF là do entry boot của bcdboot,
// xem mục 17) — nên ca cài CORE từ v0.7.26 vào thẳng desktop,
// không còn dừng ở màn hình đổi mật khẩu.
fn build_unattend(st: &Settings, computer_name: &str, admin_user: &str, admin_password: &str, core_profile: bool, desktop: &DesktopOptions) -> String {
    let comp = xml_escape(computer_name);
    let user = xml_escape(admin_user);
    let pass = xml_escape(admin_password);
    // Khối <Password> cho LocalAccount (thụt 12) và AutoLogon (thụt 8);
    // chuỗi rỗng khi không đặt mật khẩu — xem ghi chú đầu hàm.
    let account_pw = if admin_password.is_empty() {
        String::new()
    } else {
        format!(
            "\n            <Password>\n              <Value>{}</Value>\n              <PlainText>true</PlainText>\n            </Password>",
            pass
        )
    };
    let autologon_pw = if admin_password.is_empty() {
        String::new()
    } else {
        format!(
            "\n        <Password>\n          <Value>{}</Value>\n          <PlainText>true</PlainText>\n        </Password>",
            pass
        )
    };
    // Lệnh chạy ở lần đăng nhập đầu (v0.7.19, cùng bản sửa với
    // wizard): tài khoản Setup tạo từ unattend mang cờ "phải
    // đổi mật khẩu ở lần đăng nhập đầu tiên" (pwdLastSet = 0)
    // — thực địa 2026-11-18: AutoLogon bị chặn ở màn hình đổi
    // mật khẩu thay vì vào thẳng desktop. Hai lệnh này dọn cờ
    // đó + đặt mật khẩu không hết hạn, áp dụng CẢ khi mật khẩu
    // để trống lẫn khi có đặt.
    let fl_commands = format!(
        r#"        <SynchronousCommand wcm:action="add">
          <Order>1</Order>
          <CommandLine>net user {user} /logonpasswordchg:no</CommandLine>
          <Description>Không bắt đổi mật khẩu ở lần đăng nhập đầu tiên</Description>
          <RequiresUserInput>false</RequiresUserInput>
        </SynchronousCommand>
        <SynchronousCommand wcm:action="add">
          <Order>2</Order>
          <CommandLine>powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "Set-LocalUser -Name '{user}' -PasswordNeverExpires $true"</CommandLine>
          <Description>Mật khẩu tài khoản admin không hết hạn</Description>
          <RequiresUserInput>false</RequiresUserInput>
        </SynchronousCommand>"#,
        user = user
    );
    // v0.7.70 OOBE tối ưu: mặc định vi-VN + múi giờ SE Asia ngay
    // first logon (CORE không có pha specialize nên TimeZone chỉ
    // đặt được ở đây). UI tiếng Việt chỉ hiện khi ISO có gói ngôn
    // ngữ vi-VN; Tiny11 thường thiếu pack thì UI vẫn en-US nhưng
    // locale/format/bàn phím/múi giờ vẫn Việt Nam tối đa.
    let locale_command = |order: u32| format!(
        "        <SynchronousCommand wcm:action=\"add\">\n          <Order>{order}</Order>\n          <CommandLine>powershell.exe -NoProfile -ExecutionPolicy Bypass -Command \"tzutil.exe /s 'SE Asia Standard Time'; Set-Culture vi-VN; Set-WinUserLanguageList -LanguageList vi-VN,en-US -Force; Set-WinUILanguageOverride -Language vi-VN; Set-WinHomeLocation -GeoId 251\"</CommandLine>\n          <Description>Mặc định tiếng Việt vi-VN, múi giờ SE Asia</Description>\n          <RequiresUserInput>false</RequiresUserInput>\n        </SynchronousCommand>"
    );
    // Khối <FirstLogonCommands> của hồ sơ standard: hai lệnh dọn
    // cờ mật khẩu + lệnh hậu cài. Hồ sơ CORE: từ v0.7.32 khối này
    // CHỈ chứa đúng lệnh hậu cài (Order 1) — hai lệnh dọn cờ mật
    // khẩu của CORE vẫn do SetupComplete.cmd lo như v0.7.26.
    // Trước v0.7.32 CORE không có lệnh hậu cài nên máy cài hồ sơ
    // CORE không bao giờ tự cài ứng dụng (thực địa 2026-12-02).
    let fl_block = if core_profile {
        format!(
            "      <FirstLogonCommands>\n{locale}\n        <SynchronousCommand wcm:action=\"add\">\n          <Order>2</Order>\n          <CommandLine>{post}</CommandLine>\n          <Description>Tự cài các ứng dụng cơ bản sau khi vào Windows mới</Description>\n          <RequiresUserInput>false</RequiresUserInput>\n        </SynchronousCommand>\n      </FirstLogonCommands>\n",
            post = xml_escape(&desktop.command()),
            locale = locale_command(1),
        )
    } else {
        format!(
            "      <FirstLogonCommands>\n{flc}\n{locale}\n        <SynchronousCommand wcm:action=\"add\">\n          <Order>4</Order>\n          <CommandLine>{post}</CommandLine>\n          <Description>Tự cài các ứng dụng cơ bản sau khi vào Windows mới</Description>\n          <RequiresUserInput>false</RequiresUserInput>\n        </SynchronousCommand>\n      </FirstLogonCommands>\n",
            flc = fl_commands,
            post = xml_escape(&desktop.command()),
            locale = locale_command(3),
        )
    };
    // Pha specialize của hồ sơ standard. Hồ sơ CORE: vắng hẳn —
    // unattend CORE chỉ còn pha oobeSystem (xem ghi chú đầu hàm).
    let spec_block = if core_profile {
        String::new()
    } else {
        format!(
            r#"  <settings pass="specialize">
    <component name="Microsoft-Windows-International-Core" processorArchitecture="amd64" publicKeyToken="31bf3856ad364e35" language="neutral" versionScope="nonSxS" xmlns:wcm="http://schemas.microsoft.com/WMIConfig/2002/State" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
      <InputLocale>{input}</InputLocale>
      <SystemLocale>{locale}</SystemLocale>
      <UILanguage>{ui}</UILanguage>
      <UserLocale>{locale}</UserLocale>
    </component>
    <component name="Microsoft-Windows-Shell-Setup" processorArchitecture="amd64" publicKeyToken="31bf3856ad364e35" language="neutral" versionScope="nonSxS" xmlns:wcm="http://schemas.microsoft.com/WMIConfig/2002/State" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
      <ComputerName>{comp}</ComputerName>
      <TimeZone>{tz}</TimeZone>
    </component>
  </settings>
"#,
            input = xml_escape(&st.input_locale),
            locale = xml_escape(&st.locale),
            ui = xml_escape(&st.ui_language),
            tz = xml_escape(&st.timezone),
            comp = comp,
        )
    };
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<unattend xmlns="urn:schemas-microsoft-com:unattend">
{spec}  <settings pass="oobeSystem">
    <component name="Microsoft-Windows-International-Core" processorArchitecture="amd64" publicKeyToken="31bf3856ad364e35" language="neutral" versionScope="nonSxS" xmlns:wcm="http://schemas.microsoft.com/WMIConfig/2002/State" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
      <InputLocale>{input}</InputLocale>
      <SystemLocale>{locale}</SystemLocale>
      <UILanguage>{ui}</UILanguage>
      <UserLocale>{locale}</UserLocale>
    </component>
    <component name="Microsoft-Windows-Shell-Setup" processorArchitecture="amd64" publicKeyToken="31bf3856ad364e35" language="neutral" versionScope="nonSxS" xmlns:wcm="http://schemas.microsoft.com/WMIConfig/2002/State" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
      <OOBE>
        <HideEULAPage>true</HideEULAPage>
        <HideOEMRegistrationScreen>true</HideOEMRegistrationScreen>
        <HideOnlineAccountScreens>true</HideOnlineAccountScreens>
        <HideWirelessSetupInOOBE>true</HideWirelessSetupInOOBE>
        <HideLocalAccountScreen>true</HideLocalAccountScreen>
        <ProtectYourPC>3</ProtectYourPC>
      </OOBE>
      <UserAccounts>
        <LocalAccounts>
          <LocalAccount wcm:action="add">
            <Name>{user}</Name>
            <Group>Administrators</Group>{account_pw}
          </LocalAccount>
        </LocalAccounts>
      </UserAccounts>
      <AutoLogon>
        <Enabled>true</Enabled>
        <Username>{user}</Username>{autologon_pw}
        <LogonCount>1</LogonCount>
      </AutoLogon>
{fl_block}
    </component>
  </settings>
</unattend>
"#,
        spec = spec_block,
        input = xml_escape(&st.input_locale),
        locale = xml_escape(&st.locale),
        ui = xml_escape(&st.ui_language),
        user = user,
        fl_block = fl_block,
    )
}

// ---------------------------------------------------------------------------
// Thao tác đĩa ở tầng thực thi (kế thừa winpe_install)
// ---------------------------------------------------------------------------
/// Format một phân vùng: dùng cơ chế CHUNG `disk::format_volume_ntfs`
/// trong qsu_common (v0.7.48). Bản sao cục bộ ở đây trước kia chạy
/// format.com rồi diskpart bằng `run_logged` KHÔNG giới hạn thời
/// gian — thực địa 2026-12-08 (WinPE Anhdv, máy ảo w11): ảnh PE
/// không có format.com, đường diskpart chờ dịch vụ Virtual Disk vô
/// hạn, bước format treo hơn 8 phút không thêm dòng log nào.
fn format_partition(log: &Arc<Logger>, letter: char) -> bool {
    disk::format_volume_ntfs(log, letter)
}

/// (Đã gỡ ở v0.7.19) Hàm find_efi_letter() cũ — quét các ổ ĐÃ CÓ
/// ký tự để tìm thư mục \EFI ở gốc, dự phòng mountvol /s — không
/// thấy được phân vùng EFI chưa có ký tự ổ và có thể trỏ nhầm
/// phân vùng EFI của đĩa khác (rủi ro R1; ca thực địa
/// 2026-11-18: bung ảnh 100% nhưng bcdboot thất bại, phải chạy
/// bcdboot tay). Bước chốt boot của đường cài theo phân vùng nay
/// dùng chung `disk::finalize_boot()` trong qsu_common.

/// Copy đệ quy một thư mục (dùng cho payload `custom`). Nội dung chỉ
/// được copy nguyên trạng — không bao giờ được diễn giải hay thực thi.
fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<u64> {
    std::fs::create_dir_all(dst)?;
    let mut count = 0u64;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        let ft = entry.file_type()?;
        if ft.is_dir() {
            count += copy_dir_recursive(&from, &to)?;
        } else if ft.is_file() {
            std::fs::copy(&from, &to)?;
            count += 1;
        }
    }
    Ok(count)
}

fn valid_computer_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 15
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        && !name.chars().all(|c| c.is_ascii_digit())
}

// ---------------------------------------------------------------------------
// Trạng thái dùng chung luồng nền -> giao diện (qua NWG Notice)
// ---------------------------------------------------------------------------
struct SourceLoaded {
    mounted_letter: Option<char>,
    image_path: PathBuf,
    swm_pattern: Option<String>,
    editions: Vec<EditionInfo>,
}

/// Chế độ của trình duyệt file TÍCH HỢP (v0.7.19): chọn file
/// nguồn cài đặt, hoặc chọn thư mục driver. Trình duyệt này
/// thay hẳn hộp thoại file của Windows (NWG FileDialog /
/// GetOpenFileName) — hộp thoại đó KHÔNG mở được trong WinPE
/// BHT/Anhdv (thực địa 2026-11-18: bấm "Chọn file..." không có
/// cửa sổ nào hiện), trong khi cửa sổ Win32 thường của module
/// thì chạy bình thường.
#[derive(Clone, Copy, PartialEq)]
enum BrowserMode {
    SourceFile,
    DriverFolder,
}

#[derive(Default)]
struct Shared {
    log_lines: VecDeque<String>,
    volumes: Option<(Vec<VolumeInfo>, Vec<PhysicalDisk>, String)>,
    source: Option<Result<SourceLoaded, String>>,
    progress: Option<(u32, String)>,
    status: Option<String>,
    install_done: Option<Result<String, String>>,
    busy: bool,
}

type SharedRef = Arc<Mutex<Shared>>;

fn push_log(shared: &SharedRef, sender: &nwg::NoticeSender, msg: &str) {
    {
        let mut s = shared.lock().unwrap();
        s.log_lines.push_back(msg.to_string());
        while s.log_lines.len() > 400 {
            s.log_lines.pop_front();
        }
    }
    sender.notice();
}

fn set_status(shared: &SharedRef, sender: &nwg::NoticeSender, msg: &str) {
    {
        let mut s = shared.lock().unwrap();
        s.status = Some(msg.to_string());
    }
    sender.notice();
}

fn set_progress(shared: &SharedRef, sender: &nwg::NoticeSender, pct: u32, label: &str) {
    {
        let mut s = shared.lock().unwrap();
        s.progress = Some((pct, label.to_string()));
    }
    sender.notice();
}


/// (v0.7.64) Heartbeat UI: nhãn tiến trình cập nhật mỗi 2s kèm
/// số giây đã chờ — chốt boot không còn đứng im giữa chừng.
fn spawn_progress_heartbeat(shared: &SharedRef, sender: &nwg::NoticeSender, pct: u32, label: &'static str) -> std::sync::Arc<std::sync::atomic::AtomicBool> {
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stop2 = stop.clone();
    let sh = shared.clone();
    let snd = sender.clone();
    std::thread::spawn(move || {
        let t0 = std::time::Instant::now();
        while !stop2.load(std::sync::atomic::Ordering::Relaxed) {
            std::thread::sleep(std::time::Duration::from_secs(2));
            if !stop2.load(std::sync::atomic::Ordering::Relaxed) {
                set_progress(&sh, &snd, pct, &format!("{} (đã {:.0}s)", label, t0.elapsed().as_secs_f32()));
            }
        }
    });
    stop
}

// ---------------------------------------------------------------------------
// Hộp thoại
// ---------------------------------------------------------------------------
fn info_box(title: &str, content: &str) {
    // (v0.7.44) Ghi mốc TRƯỚC khi hộp thoại hiện: hộp thoại modal
    // mà không thấy/không đóng được là một nghi phạm của ca module
    // đứng hình — dòng này là dòng mốc cuối trong trường hợp đó.
    diag_log(&format!(
        "dialog: info_box SẮP HIỆN title=\"{}\" content=\"{}\"",
        title,
        diag_oneline(content)
    ));
    let p = nwg::MessageParams { title, content, buttons: nwg::MessageButtons::Ok, icons: nwg::MessageIcons::Info };
    nwg::message(&p);
    diag_log("dialog: info_box đã đóng");
}

fn error_box(title: &str, content: &str) {
    diag_log(&format!(
        "dialog: error_box SẮP HIỆN title=\"{}\" content=\"{}\"",
        title,
        diag_oneline(content)
    ));
    let p = nwg::MessageParams { title, content, buttons: nwg::MessageButtons::Ok, icons: nwg::MessageIcons::Error };
    nwg::message(&p);
    diag_log("dialog: error_box đã đóng");
}

fn confirm_box(title: &str, content: &str, warning: bool) -> bool {
    diag_log(&format!(
        "dialog: confirm_box SẮP HIỆN title=\"{}\" content=\"{}\"",
        title,
        diag_oneline(content)
    ));
    let p = nwg::MessageParams {
        title,
        content,
        buttons: nwg::MessageButtons::YesNo,
        icons: if warning { nwg::MessageIcons::Warning } else { nwg::MessageIcons::Question },
    };
    let yes = nwg::message(&p) == nwg::MessageChoice::Yes;
    diag_log(&format!("dialog: confirm_box đã đóng — chọn {}", if yes { "Yes" } else { "No" }));
    yes
}

fn set_edit_style(ctrl_hwnd: Option<HWND>, add_style: u32) {
    if let Some(hwnd) = ctrl_hwnd {
        unsafe {
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
            SetWindowLongPtrW(hwnd, GWL_STYLE, style | add_style as isize);
            InvalidateRect(hwnd, std::ptr::null(), 1);
        }
    }
}

fn lv_insert_row(lv: &nwg::ListView, row: i32, cols: &[String]) {
    for (c, t) in cols.iter().enumerate() {
        lv.insert_item(nwg::InsertListViewItem {
            index: Some(row),
            column_index: c as i32,
            text: Some(t.clone()),
            ..Default::default()
        });
    }
}

// ---------------------------------------------------------------------------
// Luồng nền: liệt kê phân vùng + đối chiếu chéo
// ---------------------------------------------------------------------------
fn spawn_enumerate(shared: SharedRef, sender: nwg::NoticeSender) {
    diag_log("spawn_enumerate: được gọi — đặt busy=true, sinh luồng liệt kê");
    {
        shared.lock().unwrap().busy = true;
    }
    set_status(&shared, &sender, "Đang liệt kê phân vùng…");
    std::thread::spawn(move || {
        diag_log("enum-thread: bắt đầu");
        // Bọc bắt lỗi toàn diện như luồng nạp nguồn (v0.7.19):
        // panic trong liệt kê cũng phải nhả `busy`, nếu không
        // mọi nút bấm kẹt cứng tới khi mở lại module.
        let t_open = Instant::now();
        let work = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let vols = enumerate_volumes();
            let summary = cross_check(&vols);
            // (v0.7.64) Hiện danh sách ổ NGAY, quét đĩa vật lý
            // chạy tiếp nền có trạng thái rõ.
            {
                let mut st = shared.lock().unwrap();
                st.volumes = Some((vols.clone(), Vec::new(), summary.clone()));
                st.status = Some("Đã có danh sách ổ — đang quét đĩa vật lý…".to_string());
            }
            sender.notice();
            diag_log(&format!("[Thời gian mở] danh sách ổ hiện sau {}ms", t_open.elapsed().as_millis()));
            // Đĩa vật lý cho tuỳ chọn đích "Toàn bộ ổ đĩa" (§6b)
            diag_log("enum-thread: disk::list_physical_disks — bắt đầu");
            let t0 = Instant::now();
            let disks = disk::list_physical_disks();
            diag_log(&format!(
                "enum-thread: disk::list_physical_disks — xong sau {}ms, {} đĩa",
                t0.elapsed().as_millis(),
                disks.len()
            ));
            (vols, disks, summary)
        }));
        match work {
            Ok((vols, disks, summary)) => {
                push_log(&shared, &sender, &format!("Đối chiếu chéo: {}", summary));
                push_log(&shared, &sender, &format!("Đã liệt kê {} đĩa vật lý. [Thời gian mở] quét xong {}ms.", disks.len(), t_open.elapsed().as_millis()));
                let mut s = shared.lock().unwrap();
                s.volumes = Some((vols, disks, summary));
                s.busy = false;
                drop(s);
                diag_log("enum-thread: hoàn tất OK (busy=false) — sắp post notice");
            }
            Err(_) => {
                push_log(&shared, &sender, "LỖI nội bộ khi liệt kê ổ đĩa (luồng nền bị sập) — bấm \"Quét lại ổ đĩa\" để thử lại.");
                let mut s = shared.lock().unwrap();
                s.busy = false;
                s.status = Some("Liệt kê ổ đĩa lỗi nội bộ — bấm \"Quét lại ổ đĩa\" để thử lại.".to_string());
                drop(s);
                diag_log("enum-thread: PANIC đã bắt bằng catch_unwind (busy=false) — sắp post notice");
            }
        }
        sender.notice();
        diag_log("enum-thread: đã post notice — luồng kết thúc");
    });
}

// ---------------------------------------------------------------------------
// Luồng nền: nạp nguồn (mount ISO nếu cần + đọc danh sách phiên bản)
// ---------------------------------------------------------------------------
fn spawn_load_source(
    shared: SharedRef,
    sender: nwg::NoticeSender,
    path: PathBuf,
    prev_mounted: Option<(PathBuf, char)>,
) {
    diag_log(&format!("spawn_load_source: được gọi — path={} — đặt busy=true, sinh luồng nạp nguồn", path.display()));
    {
        shared.lock().unwrap().busy = true;
    }
    set_status(&shared, &sender, &format!("Đang nạp nguồn {}...", path.display()));
    std::thread::spawn(move || {
        diag_log("load-thread: bắt đầu");
        // Bọc bắt lỗi TOÀN DIỆN (v0.7.19): bất kỳ panic nào trong
        // luồng nền cũng thành một kết quả Err bình thường —
        // `busy` LUÔN được nhả và notice LUÔN được gửi, giao
        // diện không bao giờ kẹt ở trạng thái khoá nút như ca
        // thực địa "Không cho bấm nạp" (phải mở lại module).
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<SourceLoaded, String> {
            // Gỡ mount ISO cũ nếu đổi nguồn
            if let Some((prev_iso, _)) = &prev_mounted {
                if prev_iso != &path {
                    dismount_iso(prev_iso);
                }
            }
            let ext = path
                .extension()
                .map(|e| e.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            if ext == "iso" {
                if let Some((prev_iso, prev_letter)) = &prev_mounted {
                    if prev_iso == &path {
                        // ISO cũ vẫn đang mount — dùng lại
                        let image = find_image_file(*prev_letter)
                            .ok_or_else(|| "ISO đã mount nhưng thiếu sources\\install.*".to_string())?;
                        let editions = load_editions(&image)?;
                        return Ok(SourceLoaded {
                            mounted_letter: Some(*prev_letter),
                            swm_pattern: swm_pattern_for(&image),
                            image_path: image,
                            editions,
                        });
                    }
                }
                // Mount bằng VirtDisk API gốc (qsu_common::iso) —
                // KHÔNG qua PowerShell (v0.7.19). Lỗi attach đã
                // mang sẵn hướng dẫn dự phòng trong thông điệp.
                let letter = mount_iso(&path)?;
                match find_image_file(letter) {
                    Some(image) => match load_editions(&image) {
                        Ok(editions) => Ok(SourceLoaded {
                            mounted_letter: Some(letter),
                            swm_pattern: swm_pattern_for(&image),
                            image_path: image,
                            editions,
                        }),
                        Err(e) => {
                            dismount_iso(&path);
                            Err(e)
                        }
                    },
                    None => {
                        dismount_iso(&path);
                        Err("Trong ISO không có sources\\install.wim / .esd / .swm.".to_string())
                    }
                }
            } else if ["wim", "esd", "swm"].contains(&ext.as_str()) {
                let editions = load_editions(&path)?;
                Ok(SourceLoaded {
                    mounted_letter: None,
                    swm_pattern: swm_pattern_for(&path),
                    image_path: path.clone(),
                    editions,
                })
            } else {
                Err("File nguồn phải là .iso hoặc install.wim / .esd / .swm.".to_string())
            }
        }))
        .unwrap_or_else(|_| {
            Err("Lỗi nội bộ khi nạp nguồn (luồng nền bị sập) — hãy thử nạp lại; nếu lặp lại, ghi lại đường dẫn file nguồn và báo người hỗ trợ.".to_string())
        });
        let mut s = shared.lock().unwrap();
        s.source = Some(result);
        s.busy = false;
        drop(s);
        diag_log("load-thread: nạp nguồn xong (busy=false) — sắp post notice");
        sender.notice();
        diag_log("load-thread: đã post notice — luồng kết thúc");
    });
}

// ---------------------------------------------------------------------------
// Kế hoạch cài đặt (đã kiểm tra ở UI, thực thi kiểm tra lại lần nữa)
// ---------------------------------------------------------------------------
/// Đích wipe toàn bộ ổ đĩa (§6b) khi người dùng chọn một dòng ĐĨA.
#[derive(Clone)]
struct WipeTarget {
    disk_number: u32,
    disk_serial: String,
    /// Danh sách phân vùng hiện có trên đĩa (cho hộp xác nhận + log)
    disk_parts: String,
}

const TS_SETUP: &str = "tailscale-setup-1.104.7.exe";
const TS_HASH: &str = "F56D1BC9B154717DDA97DBC5CEC5722F42212383D096BCA4F3F69DC225DA2AA2";

fn checked_setup(dir: &Path) -> Result<PathBuf, String> {
    let file = dir.join("custom").join(TS_SETUP);
    if !file.is_file() || !qsu_common::sha256::hash_file(&file, None)
        .is_ok_and(|hash| hash.eq_ignore_ascii_case(TS_HASH)) {
        return Err(format!("Thiếu hoặc sai bộ cài custom\\{}. Giải nén lại gói WinPE hoặc bỏ chọn Tailscale.", TS_SETUP));
    }
    Ok(file)
}

#[derive(Default)]
struct DesktopOptions {
    notify_updates: bool,
    tailscale: bool,
    profiles: Vec<PathBuf>,
}

impl DesktopOptions {
    fn command(&self) -> String {
        let mut cmd = qsu_common::post_install::FIRST_LOGON_COMMAND.to_owned();
        if self.notify_updates { cmd.push_str(" -NotifyUpdates"); }
        if self.tailscale { cmd.push_str(" -InstallTailscale"); }
        if !self.profiles.is_empty() { cmd.push_str(" -PeWifi"); }
        cmd
    }

    fn prepare(dir: &Path, auto: bool, notify_updates: bool, tailscale: bool, wifi: bool) -> Result<Self, String> {
        if !auto && (tailscale || wifi || notify_updates) {
            return Err("Bật tự thiết lập Windows để chạy các tùy chọn sau đăng nhập, hoặc bỏ chọn cả ba tùy chọn.".into());
        }
        if tailscale { checked_setup(dir)?; }
        let mut profiles = Vec::new();
        if wifi {
            let folder = dir.join(qsu_common::wifi::WIFI_PROFILES_FOLDER);
            let err = "Cần tệp XML trong WifiProfiles cạnh CaiDatWinWinPE.exe. Xuất hồ sơ từ Windows cũ trước khi xóa ổ.";
            for entry in std::fs::read_dir(folder).map_err(|_| err)? {
                let entry = entry.map_err(|_| err)?;
                let path = entry.path();
                if entry.file_type().map_err(|_| err)?.is_file() &&
                    path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("xml")) {
                    profiles.push(path);
                }
            }
            if profiles.is_empty() { return Err(err.into()); }
        }
        Ok(Self { notify_updates, tailscale, profiles })
    }

    fn stage_wifi(&self, root: &Path) -> std::io::Result<()> {
        if self.profiles.is_empty() { return Ok(()); }
        let folder = root.join("ProgramData").join("QSU").join("PeWifi");
        std::fs::create_dir(&folder)?;
        let acl = qsu_common::cmd::run_capture("icacls.exe", &[&folder.to_string_lossy(),
            "/inheritance:r", "/grant:r", "*S-1-5-18:(OI)(CI)F", "*S-1-5-32-544:(OI)(CI)F"])?;
        if acl.code != Some(0) {
            return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "Không bảo vệ được thư mục Wi-Fi"));
        }
        for (i, file) in self.profiles.iter().enumerate() {
            std::fs::copy(file, folder.join(format!("profile-{}.xml", i)))?;
        }
        Ok(())
    }
}

struct InstallPlan {
    desktop: DesktopOptions,
    image_path: PathBuf,
    swm_pattern: Option<String>,
    index: u32,
    edition_name: String,
    target_letter: char,
    target_serial: u32,
    format: bool,
    driver_dir: Option<PathBuf>,
    unattend_xml: Option<String>,
    /// Tên tài khoản admin trong autounattend (rỗng khi không sinh
    /// autounattend) + cờ "không đặt mật khẩu" — chỉ để hộp xác nhận
    /// và log nói rõ trạng thái; mật khẩu KHÔNG nằm trong plan.
    admin_user: String,
    admin_passwordless: bool,
    /// Hồ sơ CORE cho ảnh rút gọn (v0.7.21): bước thực thi bỏ qua
    /// agent hậu cài, ghi SetupComplete.cmd tối thiểu thay thế.
    core_profile: bool,
    custom_dir: Option<PathBuf>,
    log_dir: PathBuf,
    uefi: bool,
    /// Các ký tự ổ bị cấm làm đích (ổ chứa exe + ổ chứa nguồn) — tầng
    /// thực thi đối chiếu lại, không tin tưởng riêng tầng giao diện.
    forbidden_letters: Vec<char>,
    /// Some(...) khi đích là TOÀN BỘ Ổ ĐĨA (xoá & chia lại). Khi đó
    /// target_letter/target_serial chỉ là trị giữ chỗ — ký tự ổ thật
    /// của phân vùng Windows mới được xác định sau khi diskpart chạy.
    wipe: Option<WipeTarget>,
    /// Serial kỳ vọng đã chuẩn hoá cho ô xác nhận gõ tay (volume:
    /// dạng hex 8 ký tự; đĩa: serial phần cứng đã chuẩn hoá).
    serial_expect_norm: String,
    /// Serial hiển thị cho người dùng nhìn để gõ lại.
    confirm_display: String,
    /// Mô tả đích (cho hộp xác nhận cuối): nhãn phân vùng hoặc tóm
    /// tắt đĩa.
    target_desc: String,
}

// ---------------------------------------------------------------------------
// Luồng nền: thực thi cài đặt (kỷ luật winpe_install)
// ---------------------------------------------------------------------------
/// (v0.7.61) Cứu boot cho phân vùng đã có Windows mà thiếu
/// ESP/System hoặc bcdboot chưa chốt: tạo phân vùng boot
/// (thu nhỏ chính phân vùng đó) + finalize_boot. Không
/// format, không bung lại ảnh, không đụng phân vùng data.
fn spawn_rescue_boot(shared: SharedRef, sender: nwg::NoticeSender, letter: char, uefi: bool, log_dir: PathBuf) {
    {
        shared.lock().unwrap().busy = true;
    }
    std::thread::spawn(move || {
        let log_path = log_dir.join(format!("winpe-rescue-boot-{}.log", qsu_common::log::log_stamp()));
        let sh = shared.clone();
        let snd = sender;
        let sink = Box::new(move |line: &str| push_log(&sh, &snd, line));
        let log = Arc::new(Logger::new(log_path, Some(sink)));
        set_progress(&shared, &sender, 20, "Cứu boot: kiểm layout đĩa…");
        let t0 = std::time::Instant::now();
        log.line(&format!("=== Cứu boot phân vùng {}: (UEFI={}) — không format, không bung lại ảnh ===", letter, uefi));
        let res = disk::preflight_boot_layout(&log, letter, uefi, false)
            .and_then(|_| {
                set_progress(&shared, &sender, 60, "Cứu boot: chốt boot (trực tiếp/SYSTEM/thủ công)…");
                let hb = spawn_progress_heartbeat(&shared, &sender, 60, "Cứu boot: chốt boot…");
                let r = disk::finalize_boot(&log, letter, uefi);
                hb.store(true, std::sync::atomic::Ordering::Relaxed);
                r
            })
            .map(|f| format!(
                "Đã chốt boot cho Windows trên ổ {}: — phân vùng boot {}: trên đĩa {}.\nBấm Khởi động lại để vào Windows.\nLog: {}",
                letter, f.boot_letter, f.disk_number, log.path().display()
            ))
            .map(|m| format!("{} (thời gian cứu boot: {:.0}s)", m, t0.elapsed().as_secs_f32()))
            .map_err(|e| format!("Cứu boot thất bại sau {:.0}s: {}\nLog: {}", t0.elapsed().as_secs_f32(), e, log.path().display()));
        {
            let mut s = shared.lock().unwrap();
            s.install_done = Some(res);
            s.busy = false;
        }
        sender.notice();
    });
}

/// (v0.7.63) Dọn phân vùng boot trùng + ký tự ổ thừa trên đĩa
/// chứa Windows đích, sau khi xác nhận serial đĩa.
fn spawn_cleanup_boot(shared: SharedRef, sender: nwg::NoticeSender, letter: char, serial: String, log_dir: PathBuf) {
    {
        shared.lock().unwrap().busy = true;
    }
    std::thread::spawn(move || {
        let log_path = log_dir.join(format!("winpe-cleanup-boot-{}.log", qsu_common::log::log_stamp()));
        let sh = shared.clone();
        let snd = sender;
        let sink = Box::new(move |line: &str| push_log(&sh, &snd, line));
        let log = Arc::new(Logger::new(log_path, Some(sink)));
        set_progress(&shared, &sender, 50, "Đang dọn phân vùng boot trùng…");
        log.line(&format!("=== Dọn phân vùng boot trùng trên đĩa chứa {}: — giữ 1 ESP/1 MSR/1 Recovery, không đụng data ===", letter));
        let res = disk::cleanup_boot_dups(&log, letter, &serial)
            .map(|m| format!("{}\nLog: {}", m, log.path().display()))
            .map_err(|e| format!("Dọn boot trùng thất bại: {}\nLog: {}", e, log.path().display()));
        {
            let mut s = shared.lock().unwrap();
            s.install_done = Some(res);
            s.busy = false;
        }
        sender.notice();
    });
}

fn spawn_install(shared: SharedRef, sender: nwg::NoticeSender, plan: InstallPlan) {
    diag_log("spawn_install: được gọi — đặt busy=true, sinh luồng cài đặt");
    {
        shared.lock().unwrap().busy = true;
    }
    std::thread::spawn(move || {
        let done = |shared: &SharedRef, sender: &nwg::NoticeSender, r: Result<String, String>| {
            let mut s = shared.lock().unwrap();
            s.install_done = Some(r);
            s.busy = false;
            drop(s);
            sender.notice();
        };
        let log_path = plan
            .log_dir
            .join(format!("winpe-manual-{}.log", qsu_common::log::log_stamp()));
        let sh = shared.clone();
        let snd = sender;
        let sink = Box::new(move |line: &str| {
            push_log(&sh, &snd, line);
        });
        let log = Arc::new(Logger::new(log_path, Some(sink)));
        let fail = |step: &str, why: String| -> Result<String, String> {
            log.line(&format!("LỖI ở bước {}: {}", step, why));
            Err(format!("Bước \"{}\" thất bại: {}", step, why))
        };

        log.line("=== CaiDatWinWinPE bắt đầu cài đặt ===");
        log.line(&format!(
            "Image: {} (index {} — {})",
            plan.image_path.display(),
            plan.index,
            plan.edition_name
        ));
        // Chỉ ghi trạng thái không-mật-khẩu; mật khẩu không vào log.
        if plan.admin_passwordless {
            log.line("Tài khoản admin: không đặt mật khẩu (theo lựa chọn)");
        }
        // Before serial revalidation, wipeDisk, diskpart or format.
        set_progress(&shared, &sender, 1, "Kiểm tra quyền DISM…");
        log.line(&format!("Trước thao tác ổ đĩa: {}", sys::audit_token_privileges()));
        // (v0.7.59) Không chặn cứng như .53+: token thiếu quyền
        // thì chuyển đường service SYSTEM; mọi đường kiểm trước
        // fail vẫn thử DISM trực tiếp như bản .49 chạy OK.
        let dism_route = match sys::plan_dism_route(&log) {
            Ok(r) => r,
            Err(e) => {
                let msg = format!("Chưa format hoặc chia lại đĩa trong lần chạy này.\n{}\nNhật ký: {}", e, log.path().display());
                done(&shared, &sender, fail("Kiểm tra quyền WinPE", msg));
                return;
            }
        };
        let mut eff_letter = plan.target_letter;
        let mut wipe_boot: Option<char> = None;
        let mut wipe_recovery: Option<char> = None;
        if let Some(w) = &plan.wipe {
            log.line(&format!(
                "Đích: TOÀN BỘ ĐĨA {} — serial phần cứng {} — XOÁ & CHIA LẠI TỪ ĐẦU",
                w.disk_number, w.disk_serial
            ));
            log.line(&format!("Các phân vùng trên đĩa đích sắp bị XOÁ TOÀN BỘ:\n{}", w.disk_parts));
        } else {
            log.line(&format!(
                "Đích: {}: serial kỳ vọng {} — format: {}",
                plan.target_letter,
                format_serial(plan.target_serial),
                if plan.format { "CÓ" } else { "không" }
            ));
        }
        set_progress(&shared, &sender, 2, "Đang kiểm tra lại đích cài...");

        // --- Kiểm tra lại ở tầng thực thi (không tin riêng giao diện) ---
        if plan.wipe.is_none() {
            if plan.forbidden_letters.contains(&plan.target_letter) {
                done(&shared, &sender, fail("Kiểm tra an toàn", "đích cài trùng ổ chứa công cụ/nguồn cài đặt".to_string()));
                return;
            }
            match volume_serial_of(plan.target_letter) {
                Some(s) if s == plan.target_serial => {}
                Some(s) => {
                    done(
                        &shared,
                        &sender,
                        fail(
                            "Kiểm tra an toàn",
                            format!(
                                "serial ổ {}: đã thay đổi (đã chọn {}, hiện tại {}) — có thể do cắm/rút thiết bị. Hãy quét lại danh sách ổ và chọn lại.",
                                plan.target_letter,
                                format_serial(plan.target_serial),
                                format_serial(s)
                            ),
                        ),
                    );
                    return;
                }
                None => {
                    done(
                        &shared,
                        &sender,
                        fail("Kiểm tra an toàn", format!("không đọc được ổ {}: nữa", plan.target_letter)),
                    );
                    return;
                }
            }
        }
        if !plan.image_path.exists() {
            done(&shared, &sender, fail("Kiểm tra nguồn", format!("không thấy file image {}", plan.image_path.display())));
            return;
        }

        // (v0.7.61) Tiền kiểm layout boot TRƯỚC format/DISM khi
        // cài theo phân vùng: thiếu ESP/System mà không tạo
        // được thì dừng sớm, không bung xong mới chết bcdboot.
        if plan.wipe.is_none() {
            set_progress(&shared, &sender, 3, "Kiểm tra layout phân vùng boot…");
            if let Err(e) = disk::preflight_boot_layout(&log, plan.target_letter, plan.uefi, plan.format) {
                done(&shared, &sender, fail("Kiểm tra layout boot", format!("Chưa format hay bung ảnh.\n{}", e)));
                return;
            }
        }

        // --- Bước 0 (chỉ wipeDisk): xoá & chia lại toàn bộ ổ đĩa ---
        if let Some(w) = &plan.wipe {
            // Đối chiếu lại tại thời điểm thực thi: tìm đĩa theo serial
            // phần cứng trong liệt kê THẬT (số đĩa có thể đã đổi do
            // cắm/rút thiết bị — serial mới là căn cứ).
            let disks = disk::list_physical_disks();
            let live = match disk::find_disk_by_serial(&disks, &w.disk_serial) {
                Some(d) => d.clone(),
                None => {
                    done(
                        &shared,
                        &sender,
                        fail(
                            "Kiểm tra an toàn (wipe)",
                            format!("không tìm thấy đĩa vật lý có serial '{}' trong liệt kê hiện tại. Dừng, không đụng đĩa nào.", w.disk_serial),
                        ),
                    );
                    return;
                }
            };
            // Đĩa đích KHÔNG được chứa bất kỳ ổ cấm nào (ổ chứa công
            // cụ / ổ chứa nguồn) — kiểm tra theo số đĩa vật lý thật.
            for l in &plan.forbidden_letters {
                match disk::volume_disk_number(*l) {
                    Some(n) if n == live.number => {
                        done(
                            &shared,
                            &sender,
                            fail(
                                "Kiểm tra an toàn (wipe)",
                                format!("đĩa đích (đĩa {}) đang chứa ổ {}: bị cấm (ổ chứa công cụ/nguồn). Từ chối wipe.", live.number, l),
                            ),
                        );
                        return;
                    }
                    _ => {}
                }
            }
            set_progress(&shared, &sender, 4, &format!("Đang xoá & chia lại đĩa {} (diskpart)...", live.number));
            match disk::execute_wipe(&log, live.number, &live.serial, live.size, plan.uefi) {
                Ok(r) => {
                    eff_letter = r.windows_letter;
                    wipe_boot = Some(r.boot_letter);
                    wipe_recovery = r.recovery_letter;
                    log.line(&format!(
                        "Wipe xong: phân vùng Windows mới = {}:, boot = {}:, recovery = {}",
                        r.windows_letter,
                        r.boot_letter,
                        r.recovery_letter.map(|c| format!("{}:", c)).unwrap_or_else(|| "(không ký tự)".to_string())
                    ));
                }
                Err(e) => {
                    done(&shared, &sender, fail("Xoá & chia lại ổ đĩa (diskpart)", e));
                    return;
                }
            }
        }

        let target_root = format!("{}:\\", eff_letter);
        let mut warnings: Vec<String> = Vec::new();

        // [Cơ chế] (v0.7.24): ghi rõ hồ sơ triển khai ngay đầu ca —
        // log phải tự chứng minh ca chạy đi theo hồ sơ nào.
        if plan.core_profile {
            log.line("[Cơ chế] HỒ SƠ TRIỂN KHAI: CORE — ảnh rút gọn Tiny11 Core (unattend chỉ pha OOBE, không inject driver, không chép WinRE; từ v0.7.32 có tự cài ứng dụng cơ bản).");
        } else {
            log.line("[Cơ chế] HỒ SƠ TRIỂN KHAI: STANDARD — hồ sơ đầy đủ. Nếu đang cài ảnh rút gọn Tiny11 Core mà thấy dòng này là CHƯA tick ô 'Ảnh rút gọn (Tiny11 Core)'.");
        }

        // (v0.7.49) Ghi RAM ngay đầu ca: DISM bung ảnh lớn chết vì
        // thiếu bộ nhớ thì log phải cho thấy ngay dung lượng RAM.
        sys::log_memory(&log);

        // --- Bước 1: format (nếu chọn; wipeDisk đã format trong diskpart) ---
        if plan.wipe.is_some() {
            log.line("Chế độ wipeDisk: phân vùng Windows đã được format trong script diskpart — bỏ qua bước format riêng.");
        } else if plan.format {
            set_progress(&shared, &sender, 5, &format!("Đang format phân vùng {}: (NTFS)...", plan.target_letter));
            log.line(&format!("Đang format phân vùng {}: (NTFS, quick)...", plan.target_letter));
            if !format_partition(&log, plan.target_letter) {
                done(&shared, &sender, fail("Format phân vùng đích", "format.com và diskpart đều thất bại".to_string()));
                return;
            }
            log.line("Format xong.");
        }

        // (v0.7.61) Tạo phân vùng boot còn thiếu NGAY SAU format
        // (thu nhỏ phân vùng đích rỗng dễ nhất) và TRƯỚC DISM —
        // như Windows Setup. Không đụng phân vùng data.
        if plan.wipe.is_none() {
            set_progress(&shared, &sender, 7, "Chuẩn bị phân vùng boot (EFI/System)…");
            if let Err(e) = disk::ensure_boot_partition(&log, eff_letter, plan.uefi) {
                done(&shared, &sender, fail("Tạo phân vùng boot", format!("Chưa bung ảnh.\n{}", e)));
                return;
            }
        }

        // --- Bước 2: DISM /Apply-Image (đường đã chọn ở preflight) ---
        let scratch = disk::prepare_scratch_dir(&log, eff_letter);
        let dism = dism_exe();
        let image_arg = format!("/ImageFile:{}", plan.image_path.to_string_lossy());
        let index_arg = format!("/Index:{}", plan.index);
        let apply_arg = format!("/ApplyDir:{}", target_root);
        let mut args: Vec<String> = vec!["/Apply-Image".to_string(), image_arg, index_arg, apply_arg];
        if let Some(swm) = &plan.swm_pattern {
            args.push(format!("/SWMFile:{}", swm));
        }
        if let Some(d) = &scratch {
            args.push(format!("/ScratchDir:{}", d));
        }
        // (v0.7.67, tham khảo DISM++/mysysprep) Log DISM ghi bền
        // cạnh log QSU thay vì ramdisk X: mất khi reboot; đo thời
        // gian + dung lượng ảnh để đối chiếu tốc độ bung.
        let dism_log = log.path().with_file_name("dism-apply.log");
        args.push(format!("/LogPath:{}", dism_log.display()));
        let image_bytes = std::fs::metadata(&plan.image_path).map(|m| m.len()).unwrap_or(0);
        log.line(&format!("[DISM] Ảnh {} ({:.2} GB), log DISM: {}", plan.image_path.display(), image_bytes as f64 / 1e9, dism_log.display()));
        let apply_t0 = std::time::Instant::now();
        let arg_refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        log.line(&format!("$ {} {}", dism, arg_refs.join(" ")));
        set_progress(&shared, &sender, 10, "Đang apply image (DISM)...");
        let sh2 = shared.clone();
        let snd2 = sender;
        let apply_res = sys::run_dism(&log, dism_route, &dism, &arg_refs, |line| {
            let t = line.trim();
            if t.is_empty() {
                return;
            }
            log.line(&format!("  | {}", t));
            if let Some(pos) = t.rfind('%') {
                let num: String = t[..pos].chars().rev().take_while(|c| c.is_ascii_digit() || *c == '.').collect::<String>().chars().rev().collect();
                if let Ok(pct) = num.parse::<f32>() {
                    let mapped = 10 + (pct * 0.7) as u32;
                    set_progress(&sh2, &snd2, mapped.min(80), &format!("Đang apply image: {:.0}%", pct));
                }
            }
        });
        match apply_res {
            Ok(Some(0)) => log.line(&format!("Apply-Image hoàn tất sau {:.0}s ({:.1} MB/s theo dung lượng file ảnh).", apply_t0.elapsed().as_secs_f32(), if apply_t0.elapsed().as_secs_f32() > 0.0 { image_bytes as f64 / 1e6 / apply_t0.elapsed().as_secs_f32() as f64 } else { 0.0 })),
            other => {
                done(
                    &shared,
                    &sender,
                    fail("DISM /Apply-Image", format!("{}\nNhật ký: {}\nDISM: {}\\Logs\\DISM\\dism.log",
                        sys::dism_apply_error(other), log.path().display(), std::env::var("SystemRoot").unwrap_or_else(|_| r"X:\Windows".into()))),
                );
                return;
            }
        }

        if let Some(d) = &scratch {
            let _ = std::fs::remove_dir_all(d);
        }

        // --- Bước 3: inject driver offline (lỗi = cảnh báo, như engine) ---
        // Hồ sơ CORE (v0.7.22): không inject driver dù đã chọn thư
        // mục — giữ đúng bộ driver trong ảnh như đường WinNTSetup.
        if plan.core_profile && plan.driver_dir.is_some() {
            log.line("[Cơ chế] Hồ sơ CORE (v0.7.22): BỎ QUA inject driver offline — giữ đúng bộ driver trong ảnh như đường cài WinNTSetup.");
        }
        let drv_to_inject = if plan.core_profile { None } else { plan.driver_dir.as_ref() };
        if let Some(drv) = drv_to_inject {
            set_progress(&shared, &sender, 85, "Đang inject driver offline...");
            let img_arg = format!("/Image:{}", target_root);
            let drv_arg = format!("/Driver:{}", drv.to_string_lossy());
            log.line(&format!("Đang inject driver từ {}...", drv.display()));
            log.line(&format!("$ {} {} /Add-Driver {} /Recurse", dism, img_arg, drv_arg));
            match sys::run_dism(&log, dism_route, &dism, &[&img_arg, "/Add-Driver", &drv_arg, "/Recurse"], |line| {
                let t = line.trim();
                if !t.is_empty() { log.line(&format!("  | {}", t)); }
            }) {
                Ok(Some(0)) => log.line("Inject driver xong."),
                Ok(code) => {
                    let w = format!("inject driver trả mã {:?} — Windows vẫn dùng được, kiểm tra lại driver sau khi vào Windows", code);
                    log.line(&format!("CẢNH BÁO: {}", w));
                    warnings.push(w);
                }
                Err(e) => {
                    let w = format!("không chạy được DISM inject driver: {}", e);
                    log.line(&format!("CẢNH BÁO: {}", w));
                    warnings.push(w);
                }
            }
        }

        // --- Bước 4: autounattend vào Windows\Panther ---
        if plan.core_profile {
            // Hồ sơ CORE (v0.7.23 → v0.7.26): ghi autounattend
            // CHỈ-pha-OOBE (plan luôn sinh sẵn cho CORE) vào
            // Panther để ca cài tự qua màn hình thiết lập + tạo
            // tài khoản + AutoLogon; ngoài file đó ra giữ công
            // thức WinNTSetup — KHÔNG agent hậu cài, KHÔNG
            // FirstLogonCommands. v0.7.26: khôi phục cơ chế
            // v0.7.21 — ghi thêm SetupComplete.cmd TỐI THIỂU
            // (một lệnh net user dọn cờ "phải đổi mật khẩu ở lần
            // đăng nhập đầu"); chẩn đoán 2026-11-20 đã chốt 0xEF
            // do entry boot của bcdboot, SetupComplete vô tội —
            // ca thực địa v0.7.25 boot qua 0xEF nhưng dừng ở màn
            // hình đổi mật khẩu.
            if let Some(xml) = &plan.unattend_xml {
                let panther = Path::new(&target_root).join("Windows").join("Panther");
                let write_res = std::fs::create_dir_all(&panther).and_then(|_| {
                    std::fs::write(panther.join("autounattend.xml"), xml)?;
                    std::fs::write(panther.join("unattend.xml"), xml)
                });
                match write_res {
                    Ok(_) => log.line("[Cơ chế] Hồ sơ CORE (v0.7.23): đã ghi autounattend (chỉ pha oobeSystem) vào Windows\\Panther — có lệnh cài ứng dụng ở lần đăng nhập đầu."),
                    Err(e) => {
                        done(&shared, &sender, fail("Ghi autounattend.xml", e.to_string()));
                        return;
                    }
                }
                // SetupComplete.cmd tối thiểu (v0.7.26): Windows
                // chạy bằng quyền SYSTEM ở cuối pha setup, trước
                // lần đăng nhập đầu tiên. Ảnh đã có sẵn
                // SetupComplete.cmd (từ bộ tuỳ biến) thì nối
                // thêm dòng của mình, KHÔNG ghi đè nội dung sẵn
                // có của ảnh.
                let scripts = Path::new(&target_root).join("Windows").join("Setup").join("Scripts");
                let sc_line = format!("net user {} /logonpasswordchg:no", plan.admin_user);
                let sc_res = std::fs::create_dir_all(&scripts).and_then(|_| {
                    let sc = scripts.join("SetupComplete.cmd");
                    if sc.exists() {
                        let mut cur = std::fs::read_to_string(&sc).unwrap_or_default();
                        if !cur.ends_with('\n') {
                            cur.push_str("\r\n");
                        }
                        cur.push_str(&sc_line);
                        cur.push_str("\r\n");
                        std::fs::write(&sc, cur)
                    } else {
                        std::fs::write(&sc, format!("@echo off\r\n{}\r\n", sc_line))
                    }
                });
                if let Err(e) = sc_res {
                    done(&shared, &sender, fail("Ghi SetupComplete.cmd", e.to_string()));
                    return;
                }
                log.line("[Cơ chế] Hồ sơ CORE (v0.7.26): đã ghi SetupComplete.cmd tối thiểu (net user <tên> /logonpasswordchg:no) vào Windows\\Setup\\Scripts — dọn cờ 'phải đổi mật khẩu ở lần đăng nhập đầu' trước khi AutoLogon chạy.");
                // v0.7.32: hồ sơ CORE cũng chuẩn bị tự cài ứng dụng
                // cơ bản như standard — trước đây bỏ qua hẳn bước
                // này (thực địa 2026-12-02). Lệnh chạy nằm ở
                // FirstLogonCommands của unattend CORE (v0.7.32).
                if let Err(e) = qsu_common::post_install::write_to_windows(Path::new(&target_root)) {
                    done(&shared, &sender, fail("Chuẩn bị tự cài ứng dụng", e.to_string()));
                    return;
                }
                let notify_dir = Path::new(&target_root).join("ProgramData").join("QSU");
                if let Err(e) = qsu_common::post_install::copy_host_telegram_config(&notify_dir) {
                    done(&shared, &sender, fail("Cấu hình Telegram", e.to_string()));
                    return;
                }
                log.line("Đã chuẩn bị tự cài các ứng dụng cơ bản ở lần đăng nhập đầu (hồ sơ CORE, v0.7.32).");
            }
        } else if let Some(xml) = &plan.unattend_xml {
            if let Err(e) = qsu_common::post_install::write_to_windows(Path::new(&target_root)) {
                done(&shared, &sender, fail("Chuẩn bị tự cài ứng dụng", e.to_string()));
                return;
            }
            log.line("Đã chuẩn bị tự cài các ứng dụng cơ bản ở lần đăng nhập đầu.");
            let notify_dir = Path::new(&target_root).join("ProgramData").join("QSU");
            if let Err(e) = qsu_common::post_install::copy_host_telegram_config(&notify_dir) {
                done(&shared, &sender, fail("Cấu hình Telegram", e.to_string()));
                return;
            }
            set_progress(&shared, &sender, 90, "Đang ghi autounattend.xml...");
            let panther = Path::new(&target_root).join("Windows").join("Panther");
            let write_res = std::fs::create_dir_all(&panther).and_then(|_| {
                std::fs::write(panther.join("autounattend.xml"), xml)?;
                std::fs::write(panther.join("unattend.xml"), xml)
            });
            match write_res {
                Ok(_) => {
                    log.line("Đã ghi autounattend.xml + unattend.xml vào Windows\\Panther.");
                    // [Cơ chế] (v0.7.19): dọn cờ "phải đổi mật khẩu ở lần đăng nhập đầu" của tài khoản admin.
                    log.line("[Cơ chế] autounattend.xml mang hai lệnh FirstLogonCommands cho tài khoản admin — `net user <tên> /logonpasswordchg:no` và đặt PasswordNeverExpires: tài khoản Setup tạo từ unattend mang cờ phải đổi mật khẩu ở lần đăng nhập đầu (pwdLastSet=0), không dọn cờ thì AutoLogon bị chặn ở màn hình đổi mật khẩu thay vì vào thẳng desktop (thực địa 2026-11-18). Áp dụng cả khi mật khẩu để trống lẫn khi có đặt.");
                }
                Err(e) => {
                    done(&shared, &sender, fail("Ghi autounattend.xml", e.to_string()));
                    return;
                }
            }
        }

        // --- Bước 4b: Windows Update offline (v0.7.70) ---
        // Chặn OOBE 'Checking for updates' trước boot đầu; theo ô
        // 'Windows Update hỏi trước khi tải' (mặc định tick).
        qsu_common::wu::apply_windows_update_policy_offline(
            &log,
            &target_root,
            plan.desktop.notify_updates,
        );

        // --- Bước 5: thư mục custom (copy nguyên trạng, lỗi = cảnh báo) ---
        if let Some(custom) = &plan.custom_dir {
            let dst = Path::new(&target_root).join("ProgramData").join("QSU").join("custom");
            match copy_dir_recursive(custom, &dst) {
                Ok(n) => log.line(&format!("Đã copy thư mục custom ({} file) vào ProgramData\\QSU\\custom.", n)),
                Err(e) => {
                    let w = format!("copy thư mục custom thất bại: {}", e);
                    log.line(&format!("CẢNH BÁO: {}", w));
                    warnings.push(w);
                }
            }
        }

        if let Err(e) = plan.desktop.stage_wifi(Path::new(&target_root)) {
            let warning = format!("Không chuẩn bị đủ hồ sơ Wi-Fi ({}). Giữ lại bản sao trên USB.", e);
            log.line(&warning);
            warnings.push(warning);
        }

        // --- Bước 5b: WinRE vào phân vùng Recovery mới (chỉ wipeDisk) ---
        if plan.wipe.is_some() {
            if plan.core_profile {
                // Hồ sơ CORE (v0.7.22): không chép WinRE — phân
                // vùng Recovery để trống như layout cài tay.
                log.line("[Cơ chế] Hồ sơ CORE (v0.7.22): bỏ qua chép WinRE vào phân vùng Recovery — để trống như layout cài tay WinNTSetup.");
            } else {
                match wipe_recovery {
                    Some(r) => {
                        disk::copy_winre(&log, eff_letter, r);
                    }
                    None => log.line(
                        "CẢNH BÁO: chế độ wipeDisk nhưng phân vùng Recovery không có ký tự ổ — bỏ qua bước WinRE.",
                    ),
                }
            }
        }

        // --- Bước 6: chốt boot (bcdboot) ---
        set_progress(&shared, &sender, 95, "Đang chốt boot (trực tiếp/SYSTEM/thủ công)...");
        let hb_boot = spawn_progress_heartbeat(&shared, &sender, 95, "Đang chốt boot...");
        let boot_res: Result<char, String> = if let Some(bl) = wipe_boot {
            // wipeDisk: trỏ vào phân vùng boot MỚI vừa chia (EFI mới /
            // System Reserved mới), không dùng phân vùng EFI cũ.
            // (Giữ nguyên đường đã chạy đúng ở thực địa.)
            let bcdboot_path = Path::new(&target_root).join("Windows").join("System32").join("bcdboot.exe");
            let bcdboot_s = if bcdboot_path.exists() {
                bcdboot_path.to_string_lossy().into_owned()
            } else {
                "bcdboot".to_string()
            };
            let win_arg = format!("{}\\Windows", target_root);
            let s_arg = format!("{}:", bl);
            let fw = if plan.uefi { "UEFI" } else { "BIOS" };
            let _ = (&bcdboot_s, &win_arg, &s_arg, fw);
            // (v0.7.64) Cùng 3 đường chốt boot không treo như
            // Cứu boot/cài phân vùng.
            disk::finalize_boot_on_letter(&log, eff_letter, bl, plan.uefi).map(|_| bl)
        } else {
            // Cài theo phân vùng (v0.7.19): helper DÙNG CHUNG
            // disk::finalize_boot — tìm phân vùng boot TRÊN CÙNG
            // ĐĨA với phân vùng đích theo loại phân vùng, tự gán
            // ký tự nếu thiếu, bcdboot + kiểm chứng file boot
            // thật; Err mang theo output của bcdboot. Thay hẳn
            // find_efi_letter() cũ (ca thực địa 2026-11-18: bung
            // ảnh 100% nhưng bước này thất bại vì phân vùng EFI
            // của SSD không có ký tự ổ).
            disk::finalize_boot_ex(&log, eff_letter, plan.uefi, !plan.core_profile).map(|f| f.boot_letter)
        };
        hb_boot.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Err(e) = boot_res {
            done(&shared, &sender, fail("bcdboot", e));
            return;
        }

        set_progress(&shared, &sender, 100, "Cài đặt hoàn tất.");
        log.line("=== CaiDatWinWinPE hoàn tất — sẵn sàng khởi động lại vào Windows mới ===");
        let mut msg = format!(
            "Đã cài xong Windows ({}) vào ổ {}:.\nMáy đã sẵn sàng khởi động vào Windows mới.",
            plan.edition_name, eff_letter
        );
        if !warnings.is_empty() {
            msg.push_str(&format!("\n\nCảnh báo trong quá trình cài:\n- {}", warnings.join("\n- ")));
        }
        msg.push_str(&format!("\n\nLog đầy đủ: {}", log.path().display()));
        done(&shared, &sender, Ok(msg));
    });
}

// ---------------------------------------------------------------------------
// Ứng dụng
// ---------------------------------------------------------------------------
struct Model {
    in_winpe: bool,
    uefi: bool,
    exe_dir: PathBuf,
    exe_letter: Option<char>,
    settings: Settings,
    volumes: Vec<VolumeInfo>,
    targets: Vec<TargetEntry>,
    source_file: Option<PathBuf>,
    mounted_iso: Option<PathBuf>,
    mounted_letter: Option<char>,
    image_path: Option<PathBuf>,
    swm_pattern: Option<String>,
    editions: Vec<EditionInfo>,
    pending_plan: Option<InstallPlan>,
    /// (v0.7.63) Chờ xác nhận serial để dọn boot trùng:
    /// (ký tự Windows, serial đĩa, mô tả kế hoạch).
    pending_cleanup: Option<(char, String, String)>,
    running: bool,
    succeeded: bool,
    log_rendered: usize,
    // --- Trình duyệt file tích hợp (v0.7.19) ---
    browser_mode: BrowserMode,
    browser_dir: PathBuf,
    /// Các mục đang hiện, song song với lst_bentries:
    /// (đường dẫn đầy đủ, là thư mục?)
    browser_entries: Vec<(PathBuf, bool)>,
    browser_drives: Vec<char>,
    // --- Danh sách handle theo cụm hiển thị (v0.7.47) ---
    // Gom ở build_ui để apply_mode_visibility/browser_show
    // dùng chung một nguồn (trước .47 hai vòng lặp hiện/ẩn
    // nằm chết trong build_ui, panel trình duyệt không có
    // đường khôi phục hiển thị).
    install_handles: Vec<nwg::ControlHandle>,
    prep_handles: Vec<nwg::ControlHandle>,
}

struct App {
    // NWG huỷ control khi Label bị drop, kể cả nhãn tĩnh.
    _static_labels: Vec<nwg::Label>,
    notice: nwg::Notice,
    // --- Khung nhóm giao diện (v0.7.28): NWG Frame tự huỷ cửa sổ
    // khi wrapper bị drop nên PHẢI giữ sống trong App (khác Label —
    // Drop của Label chỉ gỡ handler). Chỉ là lớp vỏ bố cục, không
    // mang logic.
    grp_source: nwg::Frame,
    grp_edition: nwg::Frame,
    grp_target: nwg::Frame,
    grp_setup: nwg::Frame,
    grp_progress: nwg::Frame,
    // --- Cụm cài đặt (chỉ hiện trong WinPE) ---
    inp_source: nwg::TextInput,
    btn_browse_source: nwg::Button,
    btn_load_source: nwg::Button,
    lbl_source_info: nwg::Label,
    lst_editions: nwg::ListBox<String>,
    lbl_edition_info: nwg::Label,
    lst_targets: nwg::ListView,
    chk_override: nwg::CheckBox,
    btn_check_rights: nwg::Button,
    btn_rescue_boot: nwg::Button,
    btn_cleanup_boot: nwg::Button,
    btn_refresh_vols: nwg::Button,
    lbl_target_info: nwg::Label,
    chk_ts: nwg::CheckBox,
    chk_wifi: nwg::CheckBox,
    chk_updates: nwg::CheckBox,
    chk_format: nwg::CheckBox,
    inp_driver: nwg::TextInput,
    btn_browse_driver: nwg::Button,
    chk_unattend: nwg::CheckBox,
    chk_core: nwg::CheckBox,
    inp_computer: nwg::TextInput,
    inp_user: nwg::TextInput,
    inp_pw1: nwg::TextInput,
    inp_pw2: nwg::TextInput,
    lbl_serial: nwg::Label,
    btn_copy_serial: nwg::Button,
    inp_serial: nwg::TextInput,
    btn_paste_serial: nwg::Button,
    btn_confirm_format: nwg::Button,
    bar: nwg::ProgressBar,
    lbl_progress: nwg::Label,
    btn_start: nwg::Button,
    btn_reboot: nwg::Button,
    // --- Cụm chuẩn bị (chỉ hiện trong Windows thường) ---
    cmb_prep_drive: nwg::ComboBox<String>,
    btn_prep_refresh: nwg::Button,
    btn_prepare: nwg::Button,
    lbl_prep_result: nwg::Label,
    // --- Chung ---
    txt_log: nwg::TextBox,
    lbl_status: nwg::Label,
    btn_close: nwg::Button,
    /// Handle của cửa sổ chính — giữ để nhật ký chẩn đoán gọi
    /// được tên "cua-so-chinh" cho sự kiện rơi vào chính cửa
    /// sổ (v0.7.47; các bản trước không phân biệt được nó với
    /// các Frame trong dòng "unmatched").
    window_handle: nwg::ControlHandle,
    // --- Trình duyệt file tích hợp (v0.7.19; từ v0.7.47 là
    // PANEL con của cửa sổ chính, không còn cửa sổ riêng) ---
    lbl_btitle: nwg::Label,
    lst_bdrives: nwg::ListBox<String>,
    lbl_bpath: nwg::Label,
    lst_bentries: nwg::ListBox<String>,
    btn_bup: nwg::Button,
    btn_bchoose: nwg::Button,
    btn_bcancel: nwg::Button,
    model: RefCell<Model>,
    shared: SharedRef,
}

fn set_ctrl_visible(handle: &nwg::ControlHandle, visible: bool) {
    if let Some(hwnd) = handle.hwnd() {
        unsafe {
            winapi::um::winuser::ShowWindow(
                hwnd,
                if visible { winapi::um::winuser::SW_SHOW } else { winapi::um::winuser::SW_HIDE },
            );
        }
    }
}

fn path_letter(p: &Path) -> Option<char> {
    p.to_string_lossy().chars().next().map(|c| c.to_ascii_uppercase())
}

/// Lý do một phân vùng bị loại trừ khỏi đích cài (None = được chọn).
fn exclusion_reason(m: &Model, v: &VolumeInfo) -> Option<String> {
    if Some(v.letter) == m.exe_letter {
        return Some("ổ chứa chính công cụ này".to_string());
    }
    if let Some(src) = &m.source_file {
        if path_letter(src) == Some(v.letter) {
            return Some("ổ chứa nguồn cài đặt".to_string());
        }
    }
    if m.mounted_letter == Some(v.letter) {
        return Some("ổ ảo của ISO đã mount".to_string());
    }
    None
}

fn build_ui(exe_dir: PathBuf, in_winpe: bool) -> (nwg::Window, Rc<App>) {
    // --- Fonts chuẩn dùng chung (qsu_common::ui) ---
    let f_section = qsu_common::ui::font_section();
    let f_normal = qsu_common::ui::font_normal();
    let f_small = qsu_common::ui::font_small();
    let f_button = qsu_common::ui::font_button();
    let f_mono = qsu_common::ui::font_mono();

    // Dành chỗ cho viền cửa sổ và thanh điều hướng khi chạy trong launcher.
    // (v0.7.65) Bố cục cố định 984x618 vừa WinPE 1024x768 cả khi
    // nhúng trong launcher (header launcher 44 + chrome cửa sổ):
    // không cuộn trang, log cố định ở đáy luôn thấy dòng mới nhất.
    let _dy = 0;

    let mut window = Default::default();
    nwg::Window::builder()
        .size((984, 618))
        .position((10, 4))
        .title("Cài Windows từ WinPE — Utility Rebuild")
        .flags(qsu_common::ui::module_flags())
        .build(&mut window)
        .expect("window");
    qsu_common::ui::set_window_icon(&window);
    let (client_w, client_h) = {
        let mut rc: RECT = unsafe { std::mem::zeroed() };
        unsafe { GetClientRect(window.handle.hwnd().unwrap(), &mut rc) };
        (rc.right, rc.bottom)
    };
    let _ = (client_w, client_h);

    macro_rules! add_label {
        ($text:expr, $font:expr, $pos:expr, $size:expr) => {{
            let mut lbl = Default::default();
            nwg::Label::builder().text($text).font(Some($font)).parent(&window).build(&mut lbl).expect("label");
            lbl.set_position($pos.0, $pos.1);
            lbl.set_size($size.0, $size.1);
            lbl
        }};
    }
    macro_rules! add_button {
        ($text:expr, $pos:expr, $size:expr) => {{
            let mut b = Default::default();
            nwg::Button::builder().text($text).font(Some(f_button)).parent(&window).build(&mut b).expect("button");
            b.set_position($pos.0, $pos.1);
            b.set_size($size.0, $size.1);
            b
        }};
    }
    macro_rules! add_input {
        ($pos:expr, $size:expr) => {{
            let mut t = Default::default();
            nwg::TextInput::builder().font(Some(f_normal)).parent(&window).build(&mut t).expect("input");
            t.set_position($pos.0, $pos.1);
            t.set_size($size.0, $size.1);
            t
        }};
    }
    // Khung nhóm có tiêu đề (v0.7.28): Frame (viền) + nhãn tiêu đề
    // font_section nằm đè lên cạnh trên của khung như groupbox.
    // Frame phải được tạo TRƯỚC các control trong nhóm (z-order
    // nằm dưới) và giữ sống trong App (Drop của Frame huỷ cửa sổ).
    macro_rules! add_group {
        ($title:expr, $pos:expr, $size:expr) => {{
            let mut fr = Default::default();
            nwg::Frame::builder().flags(nwg::FrameFlags::VISIBLE).parent(&window).build(&mut fr).expect("frame");
            fr.set_position($pos.0, $pos.1);
            fr.set_size($size.0, $size.1);
            let mut lbl = Default::default();
            nwg::Label::builder().text($title).background_color(Some([219, 234, 249])).font(Some(f_section)).parent(&window).build(&mut lbl).expect("group title");
            lbl.set_position($pos.0, $pos.1);
            lbl.set_size($size.0, 22);
            (fr, lbl)
        }};
    }

    // --- Header ---
    let uefi = sys::firmware_is_uefi();
    let (title, subtitle, mode) = if in_winpe {
        let mode = if uefi { "WinPE   /   UEFI" } else { "WinPE   /   Legacy BIOS" };
        ("Cài Windows từ WinPE", "Tùy chọn sau đăng nhập áp dụng cho Standard và Tiny11 Core. Wi-Fi cần hồ sơ XML đã sao lưu.", mode)
    } else {
        ("Chuẩn bị công cụ WinPE", "Chép công cụ vào USB hoặc ổ dữ liệu. Khởi động vào WinPE để cài Windows.", "Windows   /   Chuẩn bị")
    };
    let _t1 = add_label!(title, qsu_common::ui::font_title(), (16, 2), (720, 26));
    let _t2 = add_label!(subtitle, f_small, (16, 29), (952, 17));
    let _mode = add_label!(mode, f_section, (770, 4), (198, 22));

    let (grp_source, lbl_g1) = add_group!("  01    Nguồn cài đặt", (16, 48), (596, 68));
    let inp_source = add_input!((16, 72), (276, 28));
    let btn_browse_source = add_button!("Chọn file...", (300, 70), (104, 32));
    let btn_load_source = add_button!("Nạp nguồn", (412, 70), (104, 32));

    let (grp_edition, lbl_g2) = add_group!("  02    Phiên bản Windows", (620, 48), (348, 68));
    let lbl_source_info = add_label!(
        "Chọn tệp ISO, WIM, ESD hoặc SWM rồi bấm Nạp nguồn.",
        f_small, (16, 100), (596, 15)
    );
    let mut lst_editions = Default::default();
    nwg::ListBox::builder().font(Some(f_normal)).parent(&window).build(&mut lst_editions).expect("listbox");
    lst_editions.set_position(620, 70);
    lst_editions.set_size(348, 30);
    let lbl_edition_info = add_label!(
        "Nạp nguồn để xem các phiên bản Windows.",
        f_small, (620, 100), (348, 15)
    );

    let (grp_target, lbl_g3) = add_group!("  03    Ổ đĩa đích", (16, 120), (952, 132));
    let mut lst_targets = Default::default();
    nwg::ListView::builder()
        .parent(&window)
        .list_style(nwg::ListViewStyle::Detailed)
        .flags(nwg::ListViewFlags::VISIBLE | nwg::ListViewFlags::TAB_STOP | nwg::ListViewFlags::ALWAYS_SHOW_SELECTION)
        .ex_flags(nwg::ListViewExFlags::GRID | nwg::ListViewExFlags::FULL_ROW_SELECT)
        .build(&mut lst_targets)
        .expect("listview");
    // (v0.7.51) ListView của NWG 1.0.13 không có API đổi
    // font (không .font() ở builder, không set_font) — nó
    // dùng font GUI mặc định của hệ thống, vốn đã hiển thị
    // tiếng Việt đúng ở thực địa; giữ nguyên như bản .47–.50.
    lst_targets.set_headers_enabled(true);
    lst_targets.set_position(16, 144);
    lst_targets.set_size(952, 66);
    for (i, (name, w)) in [
        ("Ổ", 44),
        ("Nhãn", 110),
        ("FS", 52),
        ("Tổng", 80),
        ("Trống", 80),
        ("Serial", 90),
        ("Loại", 84),
        ("Nội dung / Ghi chú", 388),
    ]
    .iter()
    .enumerate()
    {
        lst_targets.insert_column(nwg::InsertListViewColumn {
            index: Some(i as i32),
            text: Some(name.to_string()),
            width: Some(*w),
            ..Default::default()
        });
    }
    let mut chk_override = Default::default();
    nwg::CheckBox::builder()
        .text("NGUY HIỂM: cho phép chọn ổ bị loại trừ (ổ chứa công cụ hoặc nguồn cài)")
        .font(Some(f_normal))
        .parent(&window)
        .build(&mut chk_override)
        .expect("checkbox");
    chk_override.set_position(16, 214);
    chk_override.set_size(580, 20);
    let lbl_target_info = add_label!(
        "Chọn phân vùng đích. Chọn TOÀN BỘ Ổ ĐĨA sẽ xóa tất cả phân vùng trên ổ đó.",
        f_small, (16, 234), (580, 16)
    );
    let btn_check_rights = add_button!("Quyền DISM", (604, 216), (92, 30));
    // (v0.7.61) Cứu boot: Windows đã bung xong chỉ thiếu ESP/bcdboot
    // thì tạo ESP (thu nhỏ phân vùng đích) + bcdboot, không cài lại.
    let btn_rescue_boot = add_button!("Cứu boot EFI", (700, 216), (92, 30));
    // (v0.7.63) Dọn ESP/MSR/Recovery trùng + ký tự ổ thừa.
    let btn_cleanup_boot = add_button!("Dọn boot trùng", (796, 216), (104, 30));
    let btn_refresh_vols = add_button!("Quét lại", (904, 216), (64, 30));

    let (grp_setup, lbl_g4) = add_group!("  04    Thiết lập Windows", (16, 256), (952, 198));
    let mut chk_format = Default::default();
    nwg::CheckBox::builder()
        .text("Định dạng nhanh NTFS trước khi cài. Xóa toàn bộ dữ liệu trên phân vùng đích.")
        .font(Some(f_normal))
        .parent(&window)
        .build(&mut chk_format)
        .expect("checkbox");
    chk_format.set_position(16, 280);
    chk_format.set_size(618, 20);
    let custom_dir = exe_dir.join("custom");
    let custom_text = if custom_dir.is_dir() {
        "Sẽ chép thư mục custom vào Windows mới."
    } else {
        "Thư mục custom: không có (bỏ qua)"
    };
    // Trạng thái thư mục custom nằm ở hàng tiêu đề của nhóm (v0.7.28)
    let lbl_custom = add_label!(custom_text, f_small, (640, 282), (328, 18));
    let lbl_driver_cap = add_label!("Thư mục driver (tuỳ chọn):", f_normal, (16, 308), (190, 20));
    let inp_driver = add_input!((214, 304), (590, 28));
    let btn_browse_driver = add_button!("Duyệt...", (812, 302), (156, 32));
    let mut chk_unattend = Default::default();
    nwg::CheckBox::builder()
        .text("Tự thiết lập Windows, đăng nhập và cài 6 ứng dụng (gồm UltraViewer)")
        .font(Some(f_normal))
        .parent(&window)
        .check_state(nwg::CheckBoxState::Checked)
        .build(&mut chk_unattend)
        .expect("checkbox");
    chk_unattend.set_position(16, 336);
    chk_unattend.set_size(504, 20);
    // Ô chọn hồ sơ CORE cho ảnh rút gọn (v0.7.21; định nghĩa lại
    // ở v0.7.22) — nằm ngay dưới ô autounattend trong nhóm Thông
    // tin thiết lập (bố cục v0.7.28). Từ v0.7.22 ô này độc lập
    // với ô autounattend: tick CORE là ca cài đi đúng công thức
    // WinNTSetup (không unattend/driver/WinRE).
    let mut chk_core = Default::default();
    nwg::CheckBox::builder()
        .text("Tiny11 Core luôn tự thiết lập, bỏ qua driver và WinRE")
        .font(Some(f_normal))
        .parent(&window)
        .build(&mut chk_core)
        .expect("checkbox");
    chk_core.set_position(526, 336);
    chk_core.set_size(442, 20);
    let option = |caption: &str, x: i32, width: u32| {
        let mut c = nwg::CheckBox::default();
        nwg::CheckBox::builder().parent(&window).font(Some(f_normal)).text(caption)
            .build(&mut c).expect("desktop option");
        c.set_position(x, 358);
        c.set_size(width, 21);
        c
    };
    let chk_wifi = option("Khôi phục Wi-Fi từ WifiProfiles", 16, 262);
    let chk_ts = option("Cài Tailscale (cần đăng nhập)", 290, 274);
    let chk_updates = option("Windows Update hỏi trước khi tải", 576, 392);
    chk_updates.set_check_state(nwg::CheckBoxState::Checked);
    // Lưới thông tin tài khoản (v0.7.28): nhãn căn trái thẳng cột
    // ở x=28 (cột nhãn rộng 262 cho vừa câu chú thích mật khẩu) và
    // x=510; ô nhập thẳng hàng ở x=298 và x=668.
    let lbl_comp_cap = add_label!("Tên máy tính:", f_small, (16, 380), (232, 15));
    let inp_computer = add_input!((16, 395), (232, 26));
    inp_computer.set_text("QSU-PC");
    let lbl_user_cap = add_label!("Tài khoản admin:", f_small, (256, 380), (232, 15));
    let inp_user = add_input!((256, 395), (232, 26));
    inp_user.set_text("Admin");
    let lbl_pw_cap = add_label!("Mật khẩu (trống được, không vào log)", f_small, (496, 380), (232, 15));
    let inp_pw1 = add_input!((496, 395), (232, 26));
    set_edit_style(inp_pw1.handle.hwnd(), ES_PASSWORD);
    let lbl_pw2_cap = add_label!("Nhập lại mật khẩu:", f_small, (736, 380), (232, 15));
    let inp_pw2 = add_input!((736, 395), (232, 26));
    set_edit_style(inp_pw2.handle.hwnd(), ES_PASSWORD);
    let lbl_pw_note = add_label!("", f_small, (736, 380), (1, 1));

    // Hàng xác nhận serial cho format (ẩn cho tới khi cần)
    // Hàng xác nhận serial (v0.7.60): serial đầy đủ trên nhãn +
    // nút Copy serial / Dán — không bắt gõ tay nhiều ký tự.
    // Ô nhập vẫn nhận Ctrl+V như ô Windows thường.
    let lbl_serial = add_label!("", f_normal, (16, 428), (300, 20));
    let btn_copy_serial = add_button!("Copy serial", (324, 424), (108, 28));
    let inp_serial = add_input!((440, 424), (150, 28));
    let btn_paste_serial = add_button!("Dán", (598, 424), (62, 28));
    let btn_confirm_format = add_button!("Xác nhận serial và cài", (668, 422), (300, 30));

    // Nhóm tiến trình + hàng nút dưới cùng căn phải (v0.7.28):
    // BẮT ĐẦU CÀI ĐẶT là nút chính duy nhất của cửa sổ.
    let (grp_progress, lbl_g5) = add_group!("  05    Tiến trình và nhật ký", (16, 458), (952, 154));
    let mut bar = Default::default();
    nwg::ProgressBar::builder().parent(&window).build(&mut bar).expect("bar");
    bar.set_position(16, 484);
    bar.set_size(470, 14);
    bar.set_range(0..101);
    bar.set_pos(0);
    let lbl_progress = add_label!("Sẵn sàng — chọn nguồn và ổ đích", f_small, (496, 482), (452, 18));
    let btn_start = add_button!("BẮT ĐẦU CÀI ĐẶT", (696, 520), (272, 36));
    qsu_common::ui::make_primary(&btn_start);
    let btn_reboot = add_button!("Khởi động lại", (696, 564), (132, 32));
    let btn_close = add_button!("Đóng", (836, 564), (132, 32));

    // ================= Cụm CHUẨN BỊ (Windows thường) =================
    let lbl_prep_drive_cap = add_label!("01    Chọn USB hoặc ổ dữ liệu", f_section, (16, 78), (952, 24));
    let lbl_prep_explain = add_label!(
        "Cần có USB khởi động WinPE sẵn. Thao tác này chỉ chép công cụ, không tạo USB boot.",
        f_normal, (16, 106), (952, 22)
    );
    let mut cmb_prep_drive = Default::default();
    nwg::ComboBox::builder().font(Some(f_normal)).parent(&window).build(&mut cmb_prep_drive).expect("combo");
    cmb_prep_drive.set_position(16, 140);
    cmb_prep_drive.set_size(500, 28);
    let btn_prep_refresh = add_button!("Quét lại ổ đĩa", (528, 138), (152, 32));
    let btn_prepare = add_button!("Chép công cụ vào ổ đã chọn", (692, 138), (276, 32));
    qsu_common::ui::make_primary(&btn_prepare);
    let lbl_prep_note = add_label!(
        "Sau khi chép, vào Sao Lưu/Quản lý Wifi và xuất hồ sơ đã chọn vào thư mục WifiProfiles trên USB. Giữ kín USB có mật khẩu.",
        f_small, (16, 176), (952, 24)
    );
    let lbl_prep_result = add_label!("", f_normal, (16, 204), (952, 54));
    let lbl_steps_title = add_label!("02    Khởi động vào WinPE", f_section, (16, 264), (952, 24));
    let lbl_prep_steps = add_label!(
        "1.  Khởi động từ USB WinPE và mở CaiDatWinWinPE.exe trên ổ vừa chép.\n\n\
         2.  Chọn tệp ISO, WIM, ESD hoặc SWM, bấm Nạp nguồn rồi chọn phiên bản Windows.\n\n\
         3.  Kiểm tra dung lượng và serial. Chọn TOÀN BỘ Ổ ĐĨA sẽ xóa tất cả phân vùng trên đĩa đó.\n\n\
         4.  Chọn driver, tài khoản và bấm BẮT ĐẦU CÀI ĐẶT. Chỉ xác nhận serial sau khi đã sao lưu dữ liệu.",
        f_normal, (16, 296), (952, 142)
    );
    let lbl_log_title = add_label!("Nhật ký chuẩn bị", f_section, (16, 450), (952, 24));

    // ================= Cụm chung =================
    // Ở chế độ WinPE, trạng thái + log nằm trong nhóm 5 (Tiến
    // trình và nhật ký); ở chế độ Chuẩn bị chúng được dời xuống
    // dưới cụm chuẩn bị (xem khối bố cục theo chế độ bên dưới).
    let lbl_status = add_label!("Đang liệt kê ổ đĩa…", f_small, (16, 502), (664, 16));
    let mut txt_log = Default::default();
    nwg::TextBox::builder().font(Some(f_mono)).parent(&window).build(&mut txt_log).expect("log");
    txt_log.set_position(16, 520);
    txt_log.set_size(664, 84);
    set_edit_style(txt_log.handle.hwnd(), ES_READONLY);

    let mut notice = Default::default();
    nwg::Notice::builder().parent(&window).build(&mut notice).expect("notice");

    // --- Trình duyệt file TÍCH HỢP (v0.7.19) ---
    // Trình duyệt tự sở hữu của module — không phụ thuộc hộp
    // thoại file của Windows (không mở được trong WinPE
    // BHT/Anhdv). Ban đầu ẨN; mở khi bấm "Chọn file..." hoặc
    // "Duyệt..." (xem browser_open).
    // (v0.7.47) Từ bản này trình duyệt KHÔNG còn là cửa sổ
    // top-level riêng (win_browser, bản .19–.46) mà là PANEL
    // gồm bảy control con của CHÍNH cửa sổ chính — đúng mẫu
    // một cửa sổ/một handler của wizard (xem mục v0.7.47 ở
    // đầu file). Toạ độ = gốc panel (140,120) + toạ độ tương
    // đối như trong cửa sổ 720x520 cũ; panel được tạo SAU
    // mọi control chính nên nằm trên cùng trong vùng của nó,
    // và chỉ hiện khi mở (lúc đó các cụm chính đã ẩn).
    let mut lbl_btitle = Default::default();
    nwg::Label::builder()
        .text("Chọn file nguồn cài đặt (.iso / .wim / .esd / .swm)")
        .font(Some(f_section))
        .parent(&window)
        .build(&mut lbl_btitle)
        .expect("browser title");
    lbl_btitle.set_position(156, 130);
    lbl_btitle.set_size(688, 24);
    // (v0.7.51) Cả hai list của panel PHẢI gắn font chuẩn Segoe
    // UI (ui::font_normal): bản cũ để font mặc định của NWG —
    // trong WinPE rút gọn font đó thay thế bừa, chữ tiếng Việt
    // vỡ dấu ("cố định" thành ký tự rác) đúng như ảnh thực địa
    // 08/12/2026. Nhãn đường dẫn cũng chuyển từ Consolas sang
    // Segoe UI: tên thư mục tiếng Việt trên ổ dữ liệu vỡ dấu
    // dưới Consolas như mọi chữ tiếng Việt khác. List ổ đĩa
    // cao thêm 12px cho vừa 3 dòng ở cỡ font chuẩn, các control
    // dưới dịch tương ứng.
    let mut lst_bdrives = Default::default();
    nwg::ListBox::builder().font(Some(f_normal)).parent(&window).build(&mut lst_bdrives).expect("browser drives");
    lst_bdrives.set_position(156, 160);
    lst_bdrives.set_size(688, 68);
    let mut lbl_bpath = Default::default();
    nwg::Label::builder().text("").font(Some(f_normal)).parent(&window).build(&mut lbl_bpath).expect("browser path");
    lbl_bpath.set_position(156, 236);
    lbl_bpath.set_size(688, 20);
    let mut lst_bentries = Default::default();
    nwg::ListBox::builder().font(Some(f_normal)).parent(&window).build(&mut lst_bentries).expect("browser entries");
    lst_bentries.set_position(156, 260);
    lst_bentries.set_size(688, 272);
    let mut btn_bup = Default::default();
    nwg::Button::builder().text("Lên một cấp").font(Some(f_button)).parent(&window).build(&mut btn_bup).expect("browser up");
    btn_bup.set_position(156, 544);
    btn_bup.set_size(150, 38);
    let mut btn_bchoose = Default::default();
    nwg::Button::builder().text("Chọn").font(Some(f_button)).parent(&window).build(&mut btn_bchoose).expect("browser choose");
    btn_bchoose.set_position(512, 544);
    btn_bchoose.set_size(160, 38);
    let mut btn_bcancel = Default::default();
    nwg::Button::builder().text("Huỷ").font(Some(f_button)).parent(&window).build(&mut btn_bcancel).expect("browser cancel");
    btn_bcancel.set_position(688, 544);
    btn_bcancel.set_size(156, 38);

    let (settings, settings_err) = Settings::load(&exe_dir);
    let shared: SharedRef = Arc::new(Mutex::new(Shared::default()));
    if let Some(e) = &settings_err {
        shared.lock().unwrap().log_lines.push_back(format!("CẢNH BÁO: {}", e));
    }
    let exe_letter = std::env::current_exe()
        .ok()
        .and_then(|p| path_letter(&p));

    let mut app = Rc::new(App {
        _static_labels: vec![_mode, _t1, _t2],
        notice,
        grp_source,
        grp_edition,
        grp_target,
        grp_setup,
        grp_progress,
        inp_source,
        btn_browse_source,
        btn_load_source,
        lbl_source_info,
        lst_editions,
        lbl_edition_info,
        lst_targets,
        chk_override,
        btn_check_rights,
        btn_rescue_boot,
        btn_cleanup_boot,
        btn_refresh_vols,
        lbl_target_info,
        chk_ts, chk_wifi, chk_updates,
        chk_format,
        inp_driver,
        btn_browse_driver,
        chk_unattend,
        chk_core,
        inp_computer,
        inp_user,
        inp_pw1,
        inp_pw2,
        lbl_serial,
        btn_copy_serial,
        inp_serial,
        btn_paste_serial,
        btn_confirm_format,
        bar,
        lbl_progress,
        btn_start,
        btn_reboot,
        cmb_prep_drive,
        btn_prep_refresh,
        btn_prepare,
        lbl_prep_result,
        txt_log,
        lbl_status,
        btn_close,
        window_handle: window.handle.clone(),
        lbl_btitle,
        lst_bdrives,
        lbl_bpath,
        lst_bentries,
        btn_bup,
        btn_bchoose,
        btn_bcancel,
        model: RefCell::new(Model {
            in_winpe,
            uefi,
            exe_dir,
            exe_letter,
            settings,
            volumes: Vec::new(),
            targets: Vec::new(),
            source_file: None,
            mounted_iso: None,
            mounted_letter: None,
            image_path: None,
            swm_pattern: None,
            editions: Vec::new(),
            pending_plan: None,
            pending_cleanup: None,
            running: false,
            succeeded: false,
            log_rendered: 0,
            browser_mode: BrowserMode::SourceFile,
            browser_dir: PathBuf::new(),
            browser_entries: Vec::new(),
            browser_drives: Vec::new(),
            install_handles: Vec::new(),
            prep_handles: Vec::new(),
        }),
        shared,
    });

    // --- Bố cục theo chế độ: ẩn cụm không thuộc chế độ hiện tại ---
    let install_handles: Vec<nwg::ControlHandle> = vec![
        app.grp_source.handle.clone(),
        lbl_g1.handle.clone(),
        app.inp_source.handle.clone(),
        app.btn_browse_source.handle.clone(),
        app.btn_load_source.handle.clone(),
        app.grp_edition.handle.clone(),
        lbl_g2.handle.clone(),
        app.lbl_source_info.handle.clone(),
        app.lst_editions.handle.clone(),
        app.lbl_edition_info.handle.clone(),
        app.grp_target.handle.clone(),
        lbl_g3.handle.clone(),
        app.lst_targets.handle.clone(),
        app.chk_override.handle.clone(),
        app.btn_check_rights.handle.clone(),
        app.btn_rescue_boot.handle.clone(),
        app.btn_cleanup_boot.handle.clone(),
        app.btn_refresh_vols.handle.clone(),
        app.lbl_target_info.handle.clone(),
        app.grp_setup.handle.clone(),
        lbl_g4.handle.clone(),
        app.chk_ts.handle.clone(), app.chk_wifi.handle.clone(), app.chk_updates.handle.clone(),
        app.chk_format.handle.clone(),
        lbl_custom.handle.clone(),
        lbl_driver_cap.handle.clone(),
        app.inp_driver.handle.clone(),
        app.btn_browse_driver.handle.clone(),
        app.chk_unattend.handle.clone(),
        app.chk_core.handle.clone(),
        lbl_comp_cap.handle.clone(),
        app.inp_computer.handle.clone(),
        lbl_user_cap.handle.clone(),
        app.inp_user.handle.clone(),
        lbl_pw_cap.handle.clone(),
        app.inp_pw1.handle.clone(),
        lbl_pw2_cap.handle.clone(),
        app.inp_pw2.handle.clone(),
        lbl_pw_note.handle.clone(),
        app.grp_progress.handle.clone(),
        lbl_g5.handle.clone(),
        app.bar.handle.clone(),
        app.lbl_progress.handle.clone(),
        app.btn_start.handle.clone(),
        app.btn_reboot.handle.clone(),
    ];
    let prep_handles: Vec<nwg::ControlHandle> = vec![
        lbl_steps_title.handle.clone(), lbl_log_title.handle.clone(),
        lbl_prep_explain.handle.clone(),
        lbl_prep_steps.handle.clone(),
        lbl_prep_drive_cap.handle.clone(),
        app.cmb_prep_drive.handle.clone(),
        app.btn_prep_refresh.handle.clone(),
        app.btn_prepare.handle.clone(),
        app.lbl_prep_result.handle.clone(),
        lbl_prep_note.handle.clone(),
    ];
    // Các danh sách handle chỉ giữ HWND, không giữ quyền sở hữu Label.
    let group_title_handles: Vec<nwg::ControlHandle> = vec![
        lbl_g1.handle.clone(), lbl_g2.handle.clone(), lbl_g3.handle.clone(),
        lbl_g4.handle.clone(), lbl_g5.handle.clone(),
    ];
    Rc::get_mut(&mut app).unwrap()._static_labels.extend([
        lbl_g1, lbl_g2, lbl_g3, lbl_g4, lbl_g5, lbl_custom, lbl_driver_cap,
        lbl_comp_cap, lbl_user_cap, lbl_pw_cap, lbl_pw2_cap, lbl_pw_note,
        lbl_steps_title, lbl_log_title, lbl_prep_explain, lbl_prep_steps, lbl_prep_drive_cap, lbl_prep_note,
    ]);
    // (v0.7.47) Hai danh sách handle theo cụm được cất vào
    // Model để apply_mode_visibility dùng lại mỗi khi panel
    // trình duyệt đóng — trước .47 vòng lặp hiện/ẩn theo chế
    // độ chỉ tồn tại một lần tại đây trong build_ui.
    {
        let mut m = app.model.borrow_mut();
        m.install_handles = install_handles;
        m.prep_handles = prep_handles;
    }
    apply_mode_visibility(&app);
    app.btn_reboot.set_enabled(false);
    if !in_winpe {
        // Chế độ chuẩn bị: đưa vùng trạng thái + log xuống dưới
        // cụm chuẩn bị cho dễ theo dõi (vị trí WinPE nằm trong
        // nhóm 5, cụm đó đang ẩn ở chế độ này).
        app.lbl_status.set_position(16, 594);
        app.lbl_status.set_size(792, 22);
        app.txt_log.set_position(16, 450);
        app.txt_log.set_size(952, 140);
    }

    // Panel trình duyệt file: ẩn cho tới khi được mở.
    set_browser_panel_visible(&app, false);

    // (v0.7.47) Đẩy năm Frame nhóm xuống ĐÁY thứ tự z-order:
    // Frame chỉ còn là khung trang trí — mọi control tương
    // tác phải nằm trên nó trong thứ tự hit-test của
    // Windows, bất kể thứ tự tạo hay đặc thù môi trường.
    for h in [
        &app.grp_source.handle,
        &app.grp_edition.handle,
        &app.grp_target.handle,
        &app.grp_setup.handle,
        &app.grp_progress.handle,
    ] {
        if let Some(hwnd) = h.hwnd() {
            unsafe {
                winapi::um::winuser::SetWindowPos(
                    hwnd,
                    winapi::um::winuser::HWND_BOTTOM,
                    0,
                    0,
                    0,
                    0,
                    winapi::um::winuser::SWP_NOMOVE
                        | winapi::um::winuser::SWP_NOSIZE
                        | winapi::um::winuser::SWP_NOACTIVATE,
                );
            }
        }
    }

    // (v0.7.65) Nhãn tiêu đề nhóm lên TRÊN cùng: ảnh .64 nhãn
    // 01/02/04 biến mất vì Frame che nhãn tạo trước control sau.
    for h in &group_title_handles {
        if let Some(hwnd) = h.hwnd() {
            unsafe {
                winapi::um::winuser::SetWindowPos(
                    hwnd, winapi::um::winuser::HWND_TOP, 0, 0, 0, 0,
                    winapi::um::winuser::SWP_NOMOVE | winapi::um::winuser::SWP_NOSIZE
                        | winapi::um::winuser::SWP_NOACTIVATE,
                );
            }
        }
    }

    // (v0.7.47) MỘT handler duy nhất cho toàn bộ cửa sổ —
    // đúng mẫu wizard CaiDatWinTuDong (finish_build của
    // wizard): một cửa sổ top-level, một
    // full_bind_event_handler, closure bọc catch_unwind để
    // panic trong handler không unwind qua biên FFI của
    // wndproc (các lớp bắt panic bên trong handler vẫn ghi
    // hộp đen như cũ). Sự kiện của panel trình duyệt file —
    // nay là control con của chính cửa sổ này — được
    // handle_event rẽ nhánh theo handle như mọi control
    // khác; không còn cửa sổ top-level thứ hai, không còn
    // handler thứ hai.
    let handler = app.clone();
    nwg::full_bind_event_handler(&window.handle, move |evt, data, handle| {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            handle_event(&handler, evt, &data, handle);
        }));
    });

    (window, app)
}

/// (v0.7.47) Áp hiển thị theo chế độ hiện tại: cụm cài đặt
/// hiện trong WinPE, cụm chuẩn bị hiện trong Windows
/// thường, hàng xác nhận serial chỉ hiện khi đang chờ xác
/// nhận (pending_plan có mặt). Dùng ở cuối build_ui và mỗi
/// khi panel trình duyệt đóng (khôi phục lại đúng trạng
/// thái trước khi panel mở).
fn apply_mode_visibility(app: &Rc<App>) {
    let (in_winpe, serial_waiting) = {
        let m = app.model.borrow();
        (m.in_winpe, m.pending_plan.is_some() || m.pending_cleanup.is_some())
    };
    let m = app.model.borrow();
    for h in &m.install_handles {
        set_ctrl_visible(h, in_winpe);
    }
    for h in &m.prep_handles {
        set_ctrl_visible(h, !in_winpe);
    }
    drop(m);
    set_ctrl_visible(&app.lbl_serial.handle, serial_waiting);
    set_ctrl_visible(&app.btn_copy_serial.handle, serial_waiting);
    set_ctrl_visible(&app.inp_serial.handle, serial_waiting);
    set_ctrl_visible(&app.btn_paste_serial.handle, serial_waiting);
    set_ctrl_visible(&app.btn_confirm_format.handle, serial_waiting);
}

/// (v0.7.47) Hiện/ẩn bảy control của panel trình duyệt file.
fn set_browser_panel_visible(app: &Rc<App>, visible: bool) {
    for h in [
        &app.lbl_btitle.handle,
        &app.lst_bdrives.handle,
        &app.lbl_bpath.handle,
        &app.lst_bentries.handle,
        &app.btn_bup.handle,
        &app.btn_bchoose.handle,
        &app.btn_bcancel.handle,
    ] {
        set_ctrl_visible(h, visible);
    }
}

/// (v0.7.47) Mở panel trình duyệt: ẩn toàn bộ cụm chính
/// (cài đặt + chuẩn bị + hàng serial + trạng thái/log) rồi
/// hiện panel — trong lúc panel mở, vùng cửa sổ chỉ còn
/// panel là thao tác được, như cửa sổ riêng trước đây.
fn browser_show(app: &Rc<App>) {
    {
        let m = app.model.borrow();
        for h in &m.install_handles {
            set_ctrl_visible(h, false);
        }
        for h in &m.prep_handles {
            set_ctrl_visible(h, false);
        }
    }
    set_ctrl_visible(&app.lbl_serial.handle, false);
    set_ctrl_visible(&app.btn_copy_serial.handle, false);
    set_ctrl_visible(&app.inp_serial.handle, false);
    set_ctrl_visible(&app.btn_paste_serial.handle, false);
    set_ctrl_visible(&app.btn_confirm_format.handle, false);
    set_ctrl_visible(&app.lbl_status.handle, false);
    set_ctrl_visible(&app.txt_log.handle, false);
    set_browser_panel_visible(app, true);
}

/// (v0.7.47) Đóng panel trình duyệt: ẩn panel, hiện lại
/// trạng thái/log và khôi phục hiển thị theo chế độ.
fn browser_hide(app: &Rc<App>) {
    set_browser_panel_visible(app, false);
    set_ctrl_visible(&app.lbl_status.handle, true);
    set_ctrl_visible(&app.txt_log.handle, true);
    apply_mode_visibility(app);
}

/// (v0.7.47) Sự kiện thuộc về panel trình duyệt file?
/// handle_event dùng để rẽ nhánh sang thân xử lý trình
/// duyệt (trước .47 là handler riêng của cửa sổ thứ hai).
fn is_browser_handle(app: &App, handle: &nwg::ControlHandle) -> bool {
    handle == &app.lst_bdrives.handle
        || handle == &app.lst_bentries.handle
        || handle == &app.btn_bup.handle
        || handle == &app.btn_bchoose.handle
        || handle == &app.btn_bcancel.handle
}

// ---------------------------------------------------------------------------
// Đổ dữ liệu lên giao diện
// ---------------------------------------------------------------------------
fn refill_targets(app: &Rc<App>) {
    app.lst_targets.clear();
    let m = app.model.borrow();
    for (i, t) in m.targets.iter().enumerate() {
        match t {
            TargetEntry::Volume(v) => {
                let note = match exclusion_reason(&m, v) {
                    Some(r) => format!("LOẠI TRỪ — {} · {}", r, v.contents_vi()),
                    None => v.contents_vi(),
                };
                lv_insert_row(
                    &app.lst_targets,
                    i as i32,
                    &[
                        format!("{}:", v.letter),
                        if v.label.is_empty() { "(không nhãn)".to_string() } else { v.label.clone() },
                        v.fs.clone(),
                        sys::format_gb(v.total),
                        sys::format_gb(v.free),
                        format_serial(v.serial),
                        v.type_vi().to_string(),
                        note,
                    ],
                );
            }
            TargetEntry::Disk(d) => {
                let parts_inline = d
                    .partitions
                    .iter()
                    .map(|p| {
                        format!(
                            "{} {}",
                            p.letter.map(|c| format!("{}:", c)).unwrap_or_else(|| "•".to_string()),
                            sys::format_gb(p.size)
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                let note = match disk_block_reason(&m, d) {
                    Some(r) => format!(
                        "TOÀN BỘ Ổ ĐĨA — BỊ CẤM ({}). Gồm: {}",
                        r, parts_inline
                    ),
                    None => format!(
                        "TOÀN BỘ Ổ ĐĨA — XOÁ & CHIA LẠI TỪ ĐẦU (EFI/MSR/Windows/Recovery). Gồm: {}",
                        parts_inline
                    ),
                };
                lv_insert_row(
                    &app.lst_targets,
                    i as i32,
                    &[
                        format!("ĐĨA {}", d.number),
                        if d.model.is_empty() { "(không rõ model)".to_string() } else { d.model.clone() },
                        match d.style {
                            sys::PartitionStyle::Gpt => "GPT".to_string(),
                            sys::PartitionStyle::Mbr => "MBR".to_string(),
                            sys::PartitionStyle::Unknown => "?".to_string(),
                        },
                        sys::format_gb(d.size),
                        "—".to_string(),
                        if d.serial.is_empty() { "(không đọc được)".to_string() } else { d.serial.clone() },
                        "Toàn bộ ổ đĩa".to_string(),
                        note,
                    ],
                );
            }
        }
    }
}

fn refill_prep_drives(app: &Rc<App>) {
    let m = app.model.borrow();
    let items: Vec<String> = m
        .volumes
        .iter()
        .map(|v| {
            format!(
                "{}: — {} — {} (trống {})",
                v.letter,
                if v.label.is_empty() { "không nhãn".to_string() } else { v.label.clone() },
                sys::format_gb(v.total),
                sys::format_gb(v.free)
            )
        })
        .collect();
    app.cmb_prep_drive.set_collection(items);
    if !m.volumes.is_empty() {
        app.cmb_prep_drive.set_selection(Some(0));
    }
}

fn update_target_info(app: &Rc<App>) {
    let sel = app.lst_targets.selected_item();
    let m = app.model.borrow();
    let text = match sel.and_then(|i| m.targets.get(i)) {
        Some(TargetEntry::Volume(v)) => {
            let state = match exclusion_reason(&m, v) {
                Some(reason) => format!("LOẠI TRỪ ({})", reason),
                None => format!("Trống {} / {}", sys::format_gb(v.free), sys::format_gb(v.total)),
            };
            format!("{}:   •   {}   •   Serial {}   •   {}", v.letter, state, format_serial(v.serial), v.contents_vi())
        }
        Some(TargetEntry::Disk(d)) => match disk_block_reason(&m, d) {
            Some(reason) => format!("ĐĨA {} BỊ CHẶN   •   {}. Hãy chọn đĩa khác.", d.number, reason),
            None => format!(
                "XÓA TẤT CẢ PHÂN VÙNG   •   Đĩa {}   •   {}   •   Serial {}   •   {}",
                d.number, sys::format_gb(d.size), d.serial, d.model
            ),
        },
        None => "Chưa chọn đích cài.".to_string(),
    };
    app.lbl_target_info.set_text(&text);
}

fn update_edition_info(app: &Rc<App>) {
    let sel = app.lst_editions.selection();
    let m = app.model.borrow();
    let text = match sel.and_then(|i| m.editions.get(i)) {
        Some(e) => format!(
            "Index {}   •   {}   •   Build {}   •   {}   •   {}",
            e.index,
            if e.edition.is_empty() { "—".to_string() } else { e.edition.clone() },
            e.build,
            if e.arch.is_empty() { "—".to_string() } else { e.arch.clone() },
            sys::format_gb(e.size_bytes)
        ),
        None => "Hãy chọn một phiên bản trong danh sách.".to_string(),
    };
    app.lbl_edition_info.set_text(&text);
}

fn render_log(app: &Rc<App>) {
    let (text, total) = {
        let s = app.shared.lock().unwrap();
        (s.log_lines.iter().cloned().collect::<Vec<_>>().join("\r\n"), s.log_lines.len())
    };
    if total != app.model.borrow().log_rendered {
        app.txt_log.set_text(&text);
        // (v0.7.65) Log luôn cuộn tới dòng mới nhất ở đáy.
        if let Some(hwnd) = app.txt_log.handle.hwnd() {
            unsafe {
                SendMessageW(hwnd, 0x00B1, usize::MAX, -1);
                SendMessageW(hwnd, 0x00B7, 0, 0);
            }
        }
        app.model.borrow_mut().log_rendered = total;
    }
}

fn set_busy_ui(app: &Rc<App>) {
    let busy = app.shared.lock().unwrap().busy || app.model.borrow().running;
    diag_log(&format!(
        "set_busy_ui: busy={} → nhóm nút chính {}",
        busy,
        if busy { "KHOÁ" } else { "MỞ" }
    ));
    for c in [
        &app.btn_browse_source,
        &app.btn_load_source,
        &app.btn_check_rights,
        &app.btn_rescue_boot,
        &app.btn_cleanup_boot,
        &app.btn_refresh_vols,
        &app.btn_browse_driver,
        &app.btn_start,
        &app.btn_confirm_format,
        &app.btn_prepare,
        &app.btn_prep_refresh,
    ] {
        c.set_enabled(!busy);
    }
    let succeeded = app.model.borrow().succeeded;
    app.btn_reboot.set_enabled(succeeded && !busy);
}

fn refresh(app: &Rc<App>) {
    diag_log("refresh: VÀO");
    render_log(app);
    // Hộp thoại bị TRÌ HOÃN tới cuối refresh (v0.7.19): trạng
    // thái + nút bấm được cập nhật (set_busy_ui) TRƯỚC khi bất
    // kỳ hộp thoại modal nào hiện — vòng lặp modal của hộp
    // thoại trong WinPE không còn cơ hội nuốt mất lượt cập nhật
    // mở khoá nút như ca thực địa "Không cho bấm nạp".
    let mut pending_dialog: Option<(bool, String)> = None;
    let (volumes, source, progress, status, done) = {
        let mut s = app.shared.lock().unwrap();
        (s.volumes.take(), s.source.take(), s.progress.take(), s.status.take(), s.install_done.take())
    };
    diag_log(&format!(
        "refresh: payload volumes={} source={} progress={} status={} done={}",
        volumes.is_some(),
        source.is_some(),
        progress.is_some(),
        status.is_some(),
        done.is_some()
    ));
    if let Some(st) = status {
        app.lbl_status.set_text(&st);
    }
    if let Some((vols, disks, summary)) = volumes {
        {
            let mut m = app.model.borrow_mut();
            let mut targets: Vec<TargetEntry> = vols
                .iter()
                .filter(|v| v.drive_type != DRIVE_RAMDISK)
                .cloned()
                .map(TargetEntry::Volume)
                .collect();
            // Cuối danh sách: các dòng TOÀN BỘ Ổ ĐĨA (xoá & chia lại)
            targets.extend(disks.into_iter().map(TargetEntry::Disk));
            m.targets = targets;
            m.volumes = vols;
        }
        refill_targets(app);
        refill_prep_drives(app);
        update_target_info(app);
        app.lbl_status.set_text(&format!("Đã liệt kê {} phân vùng. {}", app.model.borrow().volumes.len(), summary));
    }
    if let Some(res) = source {
        match res {
            Ok(loaded) => {
                let info = match loaded.mounted_letter {
                    Some(l) => format!(
                        "ISO trên ổ {}:   •   {} phiên bản",
                        l,
                        loaded.editions.len()
                    ),
                    None => format!(
                        "Đã nạp nguồn   •   {} phiên bản",
                        loaded.editions.len()
                    ),
                };
                {
                    let mut m = app.model.borrow_mut();
                    m.mounted_letter = loaded.mounted_letter;
                    if loaded.mounted_letter.is_some() {
                        m.mounted_iso = m.source_file.clone();
                    } else {
                        m.mounted_iso = None;
                    }
                    m.image_path = Some(loaded.image_path);
                    m.swm_pattern = loaded.swm_pattern;
                    m.editions = loaded.editions;
                }
                let items: Vec<String> = app
                    .model
                    .borrow()
                    .editions
                    .iter()
                    .map(|e| {
                        format!(
                            "{}. {} — {} — build {} — {} — {}",
                            e.index,
                            e.name,
                            e.edition,
                            e.build,
                            e.arch,
                            sys::format_gb(e.size_bytes)
                        )
                    })
                    .collect();
                app.lst_editions.set_collection(items);
                if !app.model.borrow().editions.is_empty() {
                    app.lst_editions.set_selection(Some(0));
                }
                app.lbl_source_info.set_text(&info);
                update_edition_info(app);
                // Nguồn đổi -> tính lại ghi chú loại trừ của danh sách đích
                refill_targets(app);
                update_target_info(app);
            }
            Err(e) => {
                app.lbl_source_info.set_text("Nạp nguồn thất bại — xem thông báo lỗi.");
                pending_dialog = Some((true, e));
            }
        }
    }
    if let Some((pct, label)) = progress {
        app.bar.set_pos(pct);
        app.lbl_progress.set_text(&label);
    }
    if let Some(res) = done {
        app.model.borrow_mut().running = false;
        DIAG_RUNNING.store(false, Ordering::SeqCst);
        match res {
            Ok(msg) => {
                app.model.borrow_mut().succeeded = true;
                app.lbl_status.set_text("Cài đặt hoàn tất — bấm Khởi động lại để vào Windows mới.");
                pending_dialog = Some((false, msg));
            }
            Err(e) => {
                app.lbl_progress.set_text("Đã dừng cài đặt");
                app.lbl_status.set_text(e.lines().next().unwrap_or("Đã dừng cài đặt."));
                pending_dialog = Some((true, e));
            }
        }
    }
    // Mở khoá/cập nhật nút TRƯỚC, hộp thoại SAU (v0.7.19 — xem
    // chú thích đầu hàm). Sau khi hộp thoại đóng, đồng bộ lại
    // trạng thái nút một lần nữa cho chắc.
    set_busy_ui(app);
    if let Some((is_error, text)) = pending_dialog {
        if is_error {
            error_box("Cài Đặt Win = WinPE", &text);
        } else {
            info_box("Cài Đặt Win = WinPE", &text);
        }
        set_busy_ui(app);
    }
    // (v0.7.46) Bảng rect ở cuối mỗi refresh: bố cục sau
    // refresh này là bố cục người dùng đang nhìn khi bấm
    // tiếp — đối chiếu at= của cú bấm với bảng gần nhất
    // trước nó.
    diag_dump_rects(app, "sau refresh");
    diag_log("refresh: RA");
}

// ---------------------------------------------------------------------------
// Hành động: nạp nguồn
// ---------------------------------------------------------------------------
fn start_load_source(app: &Rc<App>, path: PathBuf) {
    diag_log(&format!("start_load_source: VÀO — path={}", path.display()));
    if !path.exists() {
        error_box("Cài Đặt Win = WinPE", &format!("Không thấy file nguồn:\n{}", path.display()));
        return;
    }
    let prev = {
        let mut m = app.model.borrow_mut();
        m.source_file = Some(path.clone());
        match (&m.mounted_iso, &m.mounted_letter) {
            (Some(iso), Some(l)) => Some((iso.clone(), *l)),
            _ => None,
        }
    };
    app.lbl_source_info.set_text(&format!("Đang nạp nguồn {}...", path.display()));
    spawn_load_source(app.shared.clone(), app.notice.sender(), path, prev);
}

// ---------------------------------------------------------------------------
// Hành động: bắt đầu cài (kiểm tra ở UI; thực thi kiểm tra lại)
// ---------------------------------------------------------------------------
fn on_start(app: &Rc<App>) {
    if !app.model.borrow().in_winpe {
        return; // Nút cài chỉ hiện trong WinPE — chốt chặn thêm ở tầng code
    }
    if app.shared.lock().unwrap().busy || app.model.borrow().running {
        return;
    }
    let plan = match build_plan(app, false) {
        Some(p) => p,
        None => return,
    };
    if plan.format || plan.wipe.is_some() {
        // Cần xác nhận bằng serial trước — hiện hàng xác nhận.
        // Format phân vùng: serial của PHÂN VÙNG; wipe đĩa: serial
        // phần cứng của cả ĐĨA ĐÍCH.
        if let Some(w) = &plan.wipe {
            app.lbl_serial.set_text(&format!(
                "XÓA ĐĨA {} — serial {}",
                w.disk_number, w.disk_serial
            ));
            app.lbl_status.set_text(&format!(
                "Đang chờ xác nhận XOÁ TOÀN BỘ ĐĨA {}: nhập serial {} vào ô xác nhận.",
                w.disk_number, w.disk_serial
            ));
        } else {
            app.lbl_serial.set_text(&format!(
                "FORMAT ổ {}: — serial {}",
                plan.target_letter, plan.confirm_display
            ));
            app.lbl_status.set_text(&format!(
                "Đang chờ xác nhận FORMAT: nhập serial {} của ổ {}: vào ô xác nhận.",
                plan.confirm_display, plan.target_letter
            ));
        }
        // Ngữ cảnh FORMAT/XOÁ ĐĨA: Copy serial chép serial của
        // chính ngữ cảnh này (volume khi format phân vùng, đĩa
        // khi wipe) — xoá ngữ cảnh Dọn trùng cũ để không lẫn.
        app.btn_copy_serial.set_text(if plan.wipe.is_some() {
            "Copy serial đĩa"
        } else {
            "Copy serial volume"
        });
        set_ctrl_visible(&app.lbl_serial.handle, true);
        set_ctrl_visible(&app.btn_copy_serial.handle, true);
        set_ctrl_visible(&app.inp_serial.handle, true);
        set_ctrl_visible(&app.btn_paste_serial.handle, true);
        set_ctrl_visible(&app.btn_confirm_format.handle, true);
        app.inp_serial.set_text("");
        app.inp_serial.set_focus();
        app.model.borrow_mut().pending_cleanup = None;
        app.model.borrow_mut().pending_plan = Some(plan);
        return;
    }
    if confirm_install(&plan) {
        begin_install(app, plan);
    }
}

fn on_confirm_format(app: &Rc<App>) {
    // (v0.7.63) Hàng serial dùng chung cho Dọn boot trùng.
    if let Some((letter, serial, _desc)) = app.model.borrow_mut().pending_cleanup.take() {
        let typed = disk::normalize_disk_serial(&app.inp_serial.text());
        if typed != disk::normalize_disk_serial(&serial) {
            error_box("Dọn boot trùng", &format!("Serial vừa nhập không khớp serial đĩa ({}). Kiểm tra lại rồi nhập lại.", serial));
            app.model.borrow_mut().pending_cleanup = Some((letter, serial, _desc));
            return;
        }
        hide_serial_row(app);
        app.btn_confirm_format.set_text("Xác nhận serial và cài");
        let log_dir = match app.model.borrow().exe_letter { Some(l) if l != letter => PathBuf::from(format!("{}:\\QSU-Logs", l)), _ => app.model.borrow().exe_dir.join("QSU-Logs") };
        app.model.borrow_mut().running = true;
        set_busy_ui(app);
        spawn_cleanup_boot(app.shared.clone(), app.notice.sender(), letter, serial, log_dir);
        return;
    }
    let plan = match app.model.borrow_mut().pending_plan.take() {
        Some(p) => p,
        None => return,
    };
    // Chuẩn hoá cả hai phía: bỏ mọi ký tự không phải chữ/số, viết hoa —
    // chấp nhận serial phân vùng dạng XXXX-XXXX lẫn serial đĩa nguyên văn.
    let typed = disk::normalize_disk_serial(&app.inp_serial.text());
    if typed != plan.serial_expect_norm {
        error_box(
            "Cài Đặt Win = WinPE",
            &format!(
                "Serial vừa nhập không khớp serial kỳ vọng ({}).\nKiểm tra cột Serial trong danh sách đích và nhập lại.",
                plan.confirm_display
            ),
        );
        app.model.borrow_mut().pending_plan = Some(plan);
        return;
    }
    hide_serial_row(app);
    if confirm_install(&plan) {
        begin_install(app, plan);
    }
}

fn hide_serial_row(app: &Rc<App>) {
    set_ctrl_visible(&app.lbl_serial.handle, false);
    set_ctrl_visible(&app.btn_copy_serial.handle, false);
    set_ctrl_visible(&app.inp_serial.handle, false);
    set_ctrl_visible(&app.btn_paste_serial.handle, false);
    set_ctrl_visible(&app.btn_confirm_format.handle, false);
}

/// Dựng InstallPlan từ giao diện + mọi kiểm tra an toàn phía UI.
/// `for_format_confirm` không dùng — giữ chữ ký gọn cho hai điểm gọi.
fn build_plan(app: &Rc<App>, _for_format_confirm: bool) -> Option<InstallPlan> {
    let title = "Cài Đặt Win = WinPE";
    let (image_path, swm_pattern, edition) = {
        let m = app.model.borrow();
        let image = match &m.image_path {
            Some(p) => p.clone(),
            None => {
                error_box(title, "Chưa nạp nguồn. Hãy chọn file ISO/WIM ở mục 1 và bấm Nạp nguồn.");
                return None;
            }
        };
        let sel = match app.lst_editions.selection() {
            Some(s) => s,
            None => {
                error_box(title, "Hãy chọn một phiên bản Windows trong danh sách (mục 1).");
                return None;
            }
        };
        let ed = match m.editions.get(sel) {
            Some(e) => e.clone(),
            None => return None,
        };
        (image, m.swm_pattern.clone(), ed)
    };
    let target_entry = {
        let m = app.model.borrow();
        let sel = match app.lst_targets.selected_item() {
            Some(s) => s,
            None => {
                error_box(title, "Hãy chọn một đích cài trong danh sách (mục 2): một phân vùng, hoặc một dòng TOÀN BỘ Ổ ĐĨA.");
                return None;
            }
        };
        match m.targets.get(sel) {
            Some(t) => t.clone(),
            None => return None,
        }
    };
    // Các trị đích dùng chung cho hai nhánh (phân vùng / toàn bộ đĩa)
    let target_letter: char;
    let target_serial: u32;
    let format: bool;
    let wipe: Option<WipeTarget>;
    let serial_expect_norm: String;
    let confirm_display: String;
    let target_desc: String;
    match &target_entry {
        TargetEntry::Volume(target) => {
            // Loại trừ mặc định + ghi đè có cảnh báo
            let override_on = app.chk_override.check_state() == nwg::CheckBoxState::Checked;
            if let Some(reason) = exclusion_reason(&app.model.borrow(), target) {
                if !override_on {
                    error_box(
                        title,
                        &format!(
                            "Phân vùng {}: đang bị loại trừ ({}).\nNếu thật sự muốn cài vào đây, hãy bật ô \"Cho phép chọn cả ổ BỊ LOẠI TRỪ\" ở mục 2 trước.",
                            target.letter, reason
                        ),
                    );
                    return None;
                }
                if !confirm_box(
                    title,
                    &format!(
                        "CẢNH BÁO: bạn đang ghi đè lên phân vùng bị loại trừ — {}: là {}.\n\
                         Cài vào đây có thể phá hỏng chính nguồn cài đặt/công cụ đang chạy.\n\nVẫn tiếp tục?",
                        target.letter, reason
                    ),
                    true,
                ) {
                    return None;
                }
            }
            // --- Tiền kiểm EFI (v0.7.61): đĩa GPT/UEFI chưa có
            // ESP thì tool TỰ tạo như Windows Setup (thu nhỏ
            // chính phân vùng đích 280MB, ESP 260MB + MSR 16MB)
            // trước DISM — không chặn cứng như v0.7.28, không
            // đụng phân vùng data. Chỉ hỏi xác nhận một lần.
            if app.model.borrow().uefi {
                let host_disk = {
                    let m = app.model.borrow();
                    m.targets.iter().find_map(|t| match t {
                        TargetEntry::Disk(d) if d.contains_letter(target.letter) => Some(d.clone()),
                        _ => None,
                    })
                };
                if let Some(d) = host_disk {
                    if !d.from_fallback
                        && d.style == sys::PartitionStyle::Gpt
                        && !d.has_efi_partition()
                    {
                        if !confirm_box(
                            title,
                            &format!(
                                "Đĩa chứa phân vùng đích {}: (đĩa {} — {}) là đĩa GPT nhưng chưa có phân vùng EFI System.\n\n\
                                 Tool sẽ tự tạo như Windows Setup: thu nhỏ chính phân vùng {}: khoảng 280MB để tạo ESP 260MB FAT32 + MSR 16MB trước khi bung ảnh. Các phân vùng khác (data) giữ nguyên.\n\nTiếp tục?",
                                target.letter,
                                d.number,
                                if d.model.is_empty() { "không rõ model".to_string() } else { d.model.clone() },
                                target.letter,
                            ),
                            false,
                        ) {
                            return None;
                        }
                    }
                }
            }
            let fmt = app.chk_format.check_state() == nwg::CheckBoxState::Checked;
            // Kiểm tra dung lượng: format thì tính tổng dung lượng, không format tính phần trống
            let avail = if fmt { target.total } else { target.free };
            if edition.size_bytes > 0 && avail < edition.size_bytes + GB {
                error_box(
                    title,
                    &format!(
                        "Phân vùng {}: không đủ chỗ: cần khoảng {} cho image này, hiện có {}.",
                        target.letter,
                        sys::format_gb(edition.size_bytes + GB),
                        sys::format_gb(avail)
                    ),
                );
                return None;
            }
            if !fmt && (target.has_windows || target.has_users) {
                if !confirm_box(
                    title,
                    &format!(
                        "Phân vùng {}: đang có dữ liệu ({}) và bạn KHÔNG chọn Format.\n\
                         DISM apply đè lên thư mục có sẵn thường thất bại hoặc để lại rác của bản Windows cũ.\n\
                         Khuyến nghị quay lại bật Format. Vẫn tiếp tục không format?",
                        target.letter,
                        target.contents_vi()
                    ),
                    true,
                ) {
                    return None;
                }
            }
            target_letter = target.letter;
            target_serial = target.serial;
            format = fmt;
            wipe = None;
            serial_expect_norm = format!("{:08X}", target.serial);
            confirm_display = format_serial(target.serial);
            target_desc = format!(
                "{}: ({})",
                target.letter,
                if target.label.is_empty() { "không nhãn".to_string() } else { target.label.clone() }
            );
        }
        TargetEntry::Disk(d) => {
            // --- Nhánh TOÀN BỘ Ổ ĐĨA (xoá & chia lại, §6b) ---
            // Cấm tuyệt đối: đĩa chứa ổ của công cụ / ổ chứa nguồn.
            // Ô ghi đè ở mục 2 KHÔNG áp dụng cho đích đĩa.
            if let Some(reason) = disk_block_reason(&app.model.borrow(), d) {
                error_box(
                    title,
                    &format!(
                        "Đĩa {} bị CẤM làm đích xoá: {}.\nWipe đĩa này sẽ phá huỷ chính công cụ/nguồn đang dùng để cài — không có cách ghi đè. Hãy chọn một đĩa khác.",
                        d.number, reason
                    ),
                );
                return None;
            }
            if d.serial.trim().is_empty() {
                error_box(title, "Không đọc được serial phần cứng của đĩa này — không thể xác minh đích wipe an toàn. Hãy chọn đĩa khác.");
                return None;
            }
            if d.size < disk::MIN_WIPE_DISK_BYTES {
                error_box(
                    title,
                    &format!(
                        "Đĩa {} chỉ có {} — quá nhỏ để chia lại (cần tối thiểu {}).",
                        d.number,
                        sys::format_gb(d.size),
                        sys::format_gb(disk::MIN_WIPE_DISK_BYTES)
                    ),
                );
                return None;
            }
            if edition.size_bytes > 0 && d.size < edition.size_bytes + 2 * GB {
                error_box(
                    title,
                    &format!(
                        "Đĩa {} không đủ lớn cho image này: cần khoảng {}, đĩa có {}.",
                        d.number,
                        sys::format_gb(edition.size_bytes + 2 * GB),
                        sys::format_gb(d.size)
                    ),
                );
                return None;
            }
            target_letter = '?'; // ký tự ổ thật có sau khi diskpart chia lại
            target_serial = 0;
            format = false; // diskpart đã format trong script chia lại
            wipe = Some(WipeTarget {
                disk_number: d.number,
                disk_serial: d.serial.clone(),
                disk_parts: d.describe_partitions(),
            });
            serial_expect_norm = disk::normalize_disk_serial(&d.serial);
            confirm_display = d.serial.clone();
            target_desc = d.summary();
        }
    }
    // Thư mục driver
    let drv_text = app.inp_driver.text().trim().to_string();
    let driver_dir = if drv_text.is_empty() {
        None
    } else {
        let p = PathBuf::from(&drv_text);
        if !p.is_dir() {
            error_box(title, &format!("Thư mục driver không tồn tại:\n{}", drv_text));
            return None;
        }
        Some(p)
    };
    // autounattend (kèm tên tài khoản + trạng thái mật khẩu để hộp
    // xác nhận cuối và file log nói rõ — mật khẩu không bao giờ
    // được mang sang InstallPlan, chỉ trạng thái có/không)
    let mut unattend_user = String::new();
    let mut unattend_passwordless = false;
    // Hồ sơ CORE: đọc độc lập với ô autounattend (v0.7.22). Từ
    // v0.7.23, CORE luôn sinh unattend CHỈ-pha-OOBE từ các ô tài
    // khoản (kể cả khi không tick "Tự thiết lập Windows") để ca
    // cài tự qua màn hình thiết lập — tiêu chí của tool là cài
    // TỰ ĐỘNG, không để kỹ thuật viên phải ngồi bấm OOBE.
    let core_profile = app.chk_core.check_state() == nwg::CheckBoxState::Checked;
    let checked = |c: &nwg::CheckBox| c.check_state() == nwg::CheckBoxState::Checked;
    let auto = checked(&app.chk_unattend) || core_profile;
    let desktop = match DesktopOptions::prepare(&app.model.borrow().exe_dir, auto,
        checked(&app.chk_updates), checked(&app.chk_ts), checked(&app.chk_wifi)) {
        Ok(opts) => opts,
        Err(msg) => { error_box(title, &msg); return None; }
    };
    let unattend_xml = if auto {
        let computer = app.inp_computer.text().trim().to_string();
        let user = app.inp_user.text().trim().to_string();
        let pw1 = app.inp_pw1.text();
        let pw2 = app.inp_pw2.text();
        if !valid_computer_name(&computer) {
            error_box(title, "Tên máy tính không hợp lệ: 1–15 ký tự chữ/số/gạch ngang, không toàn số.");
            return None;
        }
        if user.is_empty() || user.chars().any(|c| c.is_whitespace()) {
            error_box(title, "Tài khoản admin không hợp lệ (không được trống, không chứa khoảng trắng).");
            return None;
        }
        // Mật khẩu TUỲ CHỌN (v0.7.2, cùng logic wizard): hai ô lệch
        // nhau thì chặn; cả hai ô trống = tài khoản KHÔNG mật khẩu
        // (hợp lệ — trạng thái này hiện rõ ở hộp xác nhận cuối và
        // ghi vào log, không cần hộp hỏi riêng như trước).
        if pw1 != pw2 {
            error_box(title, "Hai ô mật khẩu không khớp — để trống cả hai nếu không muốn đặt mật khẩu.");
            return None;
        }
        unattend_user = user.clone();
        unattend_passwordless = pw1.is_empty();
        let m = app.model.borrow();
        Some(build_unattend(&m.settings, &computer, &user, &pw1, core_profile, &desktop))
    } else {
        None
    };
    // Thư mục custom cạnh exe (nếu có)
    let custom_dir = {
        let c = app.model.borrow().exe_dir.join("custom");
        if c.is_dir() {
            Some(c)
        } else {
            None
        }
    };
    // Thư mục log: ưu tiên ổ chứa nguồn, rồi ổ chứa exe — tránh ổ đích
    let log_dir = {
        let m = app.model.borrow();
        let mut candidates: Vec<char> = Vec::new();
        if let Some(src) = &m.source_file {
            if let Some(l) = path_letter(src) {
                candidates.push(l);
            }
        }
        if let Some(l) = m.exe_letter {
            candidates.push(l);
        }
        let mut chosen: Option<PathBuf> = None;
        for l in candidates {
            if l != target_letter {
                chosen = Some(PathBuf::from(format!("{}:\\QSU-Logs", l)));
                break;
            }
        }
        chosen.unwrap_or_else(|| std::env::temp_dir().join("QSU-Logs"))
    };
    let forbidden_letters = {
        let m = app.model.borrow();
        let mut v: Vec<char> = Vec::new();
        if let Some(l) = m.exe_letter {
            v.push(l);
        }
        if let Some(src) = &m.source_file {
            if let Some(l) = path_letter(src) {
                v.push(l);
            }
        }
        if let Some(l) = m.mounted_letter {
            v.push(l);
        }
        v
    };
    let uefi = app.model.borrow().uefi;
    Some(InstallPlan {
        desktop,
        image_path,
        swm_pattern,
        index: edition.index,
        edition_name: if edition.name.is_empty() { format!("Index {}", edition.index) } else { edition.name.clone() },
        target_letter,
        target_serial,
        format,
        driver_dir,
        unattend_xml,
        admin_user: unattend_user,
        admin_passwordless: unattend_passwordless,
        core_profile,
        custom_dir,
        log_dir,
        uefi,
        forbidden_letters,
        wipe,
        serial_expect_norm,
        confirm_display,
        target_desc,
    })
}

fn confirm_install(plan: &InstallPlan) -> bool {
    // Dòng trạng thái tài khoản (chỉ khi có autounattend): không
    // đặt mật khẩu phải hiện rõ trong tóm tắt xác nhận (v0.7.2,
    // cùng câu chữ với wizard).
    // Từ v0.7.23: hồ sơ CORE vẫn có unattend thật (chỉ pha OOBE,
    // plan luôn sinh cho CORE) nên dòng tài khoản hiện bình
    // thường; khác biệt của CORE nằm ở dòng tóm tắt riêng bên
    // dưới (không driver/WinRE/tự cài ứng dụng).
    let has_unattend = plan.unattend_xml.is_some();
    let driver_line = if plan.core_profile {
        "Không (hồ sơ CORE bỏ qua)".to_string()
    } else {
        plan.driver_dir.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "Không".to_string())
    };
    let account_line = if has_unattend {
        if plan.admin_passwordless {
            format!(
                "• Tài khoản {}: KHÔNG mật khẩu — người dùng tự đặt mật khẩu sau khi cài\n",
                plan.admin_user
            )
        } else {
            format!("• Tài khoản {}: có đặt mật khẩu (không hiển thị)\n", plan.admin_user)
        }
    } else {
        String::new()
    };
    let account_line = if plan.core_profile {
        format!("{}• Hồ sơ CORE (ảnh rút gọn Tiny11 Core): unattend CHỈ pha OOBE (tự qua màn hình thiết lập + tạo tài khoản + AutoLogon) — KHÔNG inject driver, KHÔNG chép WinRE, tự cài UltraViewer, Chrome, 7-Zip, Notepad++, VLC và SumatraPDF khi đăng nhập lần đầu (cần mạng). Mở UniKey thủ công.\n", account_line)
    } else if has_unattend {
        format!("{}• Tự cài UltraViewer, Chrome, 7-Zip, Notepad++, VLC và SumatraPDF sau đăng nhập (cần Internet). Mở UniKey thủ công.\n", account_line)
    } else { account_line };
    let mut account_line = account_line;
    if plan.desktop.notify_updates { account_line.push_str("• Windows Update hỏi trước khi tải nếu phiên bản hỗ trợ.\n"); }
    if plan.desktop.tailscale { account_line.push_str("• Cài Tailscale. Bạn đăng nhập trên Windows mới.\n"); }
    if !plan.desktop.profiles.is_empty() {
        account_line.push_str(&format!("• Nhập {} hồ sơ Wi-Fi cho mọi người dùng. Bản sao trên USB có thể chứa mật khẩu.\n", plan.desktop.profiles.len()));
    }
    if let Some(w) = &plan.wipe {
        let text = format!(
            "Chuẩn bị cài Windows — CHẾ ĐỘ XOÁ TOÀN BỘ Ổ ĐĨA:\n\n\
             • Phiên bản: {} (index {})\n\
             • Image: {}\n\
             • Đích: TOÀN BỘ ĐĨA {} — serial {}\n\
             • Các phân vùng hiện có trên đĩa đích:\n{}\n\
             • Đĩa sẽ được chia lại: boot (EFI/System Reserved){} + Recovery 1024MB{} + Windows (phần còn lại)\n\
             • Driver offline: {}\n\
             • autounattend: {}\n\
             {}\
             • Thư mục custom: {}\n\n\
             CẢNH BÁO: TOÀN BỘ DỮ LIỆU TRÊN CÁC PHÂN VÙNG NÀY SẼ BỊ XOÁ VĨNH VIỄN.\n\
             Bấm Yes để bắt đầu. Quá trình apply image mất vài phút và không nên ngắt giữa chừng.",
            plan.edition_name,
            plan.index,
            plan.image_path.display(),
            w.disk_number,
            w.disk_serial,
            w.disk_parts,
            if plan.uefi { " + MSR 500MB" } else { "" },
            if plan.core_profile { " (để trống — hồ sơ CORE)" } else { " (kèm WinRE)" },
            driver_line,
            if has_unattend { "Có" } else { "Không" },
            account_line,
            if plan.custom_dir.is_some() { "Có" } else { "Không" },
        );
        return confirm_box("Xác nhận cài đặt", &text, true);
    }
    let text = format!(
        "Chuẩn bị cài Windows:\n\n\
         • Phiên bản: {} (index {})\n\
         • Image: {}\n\
         • Đích: {} — serial {}\n\
         • Format ổ đích: {}\n\
         • Driver offline: {}\n\
         • autounattend: {}\n\
         {}\
         • Thư mục custom: {}\n\n\
         {}Bấm Yes để bắt đầu. Quá trình apply image mất vài phút và không nên ngắt giữa chừng.",
        plan.edition_name,
        plan.index,
        plan.image_path.display(),
        plan.target_desc,
        plan.confirm_display,
        if plan.format { "CÓ — xoá sạch dữ liệu trên ổ đích" } else { "Không" },
        driver_line,
        if has_unattend { "Có" } else { "Không" },
        account_line,
        if plan.custom_dir.is_some() { "Có" } else { "Không" },
        if plan.format { "CẢNH BÁO: toàn bộ dữ liệu trên ổ đích sẽ bị XOÁ.\n" } else { "" },
    );
    confirm_box("Xác nhận cài đặt", &text, plan.format)
}

fn begin_install(app: &Rc<App>, plan: InstallPlan) {
    diag_log("begin_install: bắt đầu cài — running=true");
    hide_serial_row(app);
    app.model.borrow_mut().running = true;
    DIAG_RUNNING.store(true, Ordering::SeqCst);
    app.model.borrow_mut().succeeded = false;
    app.bar.set_pos(0);
    app.lbl_progress.set_text("Đang bắt đầu...");
    app.lbl_status.set_text("Đang cài đặt — đừng tắt máy/ngắt nguồn.");
    set_busy_ui(app);
    spawn_install(app.shared.clone(), app.notice.sender(), plan);
}

// ---------------------------------------------------------------------------
// Hành động: Chuẩn bị (Windows thường) — chép công cụ ra ổ đã chọn
// ---------------------------------------------------------------------------
fn do_prepare(app: &Rc<App>) {
    if app.model.borrow().in_winpe {
        return; // Chuẩn bị chỉ dành cho Windows thường
    }
    let title = "Chuẩn bị công cụ WinPE";
    let sel = match app.cmb_prep_drive.selection() {
        Some(s) => s,
        None => {
            info_box(title, "Hãy chọn một ổ đích trong danh sách trước.");
            return;
        }
    };
    let vol = match app.model.borrow().volumes.get(sel).cloned() {
        Some(v) => v,
        None => return,
    };
    let dest_root = PathBuf::from(format!("{}:\\", vol.letter));
    let exe_path = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("CaiDatWinWinPE.exe"));
    let exe_dir = app.model.borrow().exe_dir.clone();
    let sender = app.notice.sender();
    let mut results: Vec<String> = Vec::new();

    let dest_exe = dest_root.join("CaiDatWinWinPE.exe");
    if exe_path == dest_exe {
        results.push(format!("• CaiDatWinWinPE.exe: đã nằm sẵn ở {} — không cần chép.", dest_root.display()));
        push_log(&app.shared, &sender, "Chuẩn bị: công cụ đã nằm sẵn ở ổ đích.");
    } else {
        match std::fs::copy(&exe_path, &dest_exe) {
            Ok(_) => {
                results.push(format!("• Đã chép CaiDatWinWinPE.exe → {}", dest_exe.display()));
                push_log(&app.shared, &sender, &format!("Chuẩn bị: đã chép {} → {}", exe_path.display(), dest_exe.display()));
            }
            Err(e) => {
                results.push(format!("• LỖI chép CaiDatWinWinPE.exe: {}", e));
                push_log(&app.shared, &sender, &format!("Chuẩn bị: lỗi chép công cụ: {}", e));
            }
        }
    }
    let wp_candidates = [exe_dir.join("install").join("WinPEInstall.exe"), exe_dir.join("WinPEInstall.exe")];
    match wp_candidates.iter().find(|p| p.exists()) {
        Some(p) => {
            let dest = dest_root.join("WinPEInstall.exe");
            match std::fs::copy(p, &dest) {
                Ok(_) => {
                    results.push(format!("• Đã chép WinPEInstall.exe → {}", dest.display()));
                    push_log(&app.shared, &sender, &format!("Chuẩn bị: đã chép {} → {}", p.display(), dest.display()));
                }
                Err(e) => results.push(format!("• LỖI chép WinPEInstall.exe: {}", e)),
            }
        }
        None => {
            results.push(
                "• Không thấy WinPEInstall.exe cạnh công cụ — bỏ qua (engine đó chỉ phục vụ luồng wizard tự động; module này chạy độc lập không cần nó)."
                    .to_string(),
            );
        }
    }
    if let Err(e) = std::fs::create_dir_all(dest_root.join("WifiProfiles")) {
        results.push(format!("• Không tạo được WifiProfiles ({})", e));
    } else {
        results.push(format!("• Xuất hồ sơ bằng Sao Lưu/Quản lý Wifi vào {}WifiProfiles trước khi khởi động WinPE.", dest_root.display()));
    }
    match checked_setup(&exe_dir) {
        Ok(src) => {
            let dst = dest_root.join("custom").join(TS_SETUP);
            if src != dst {
                let copy = std::fs::create_dir_all(dest_root.join("custom")).and_then(|_| std::fs::copy(src, dst));
                if let Err(e) = copy { results.push(format!("• Lỗi chép Tailscale ({})", e)); }
                else { results.push("• Đã chép bộ cài Tailscale.".into()); }
            }
        }
        Err(msg) => results.push(format!("• {}", msg)),
    }
    match qsu_common::post_install::copy_host_telegram_config(&dest_root) {
        Ok(true) => results.push("• Đã chép cấu hình Telegram riêng, giới hạn quyền SYSTEM/Administrators.".to_string()),
        Ok(false) => {},
        Err(e) => results.push(format!("• LỖI chuẩn bị cấu hình Telegram: {}", e)),
    }
    let text = results.join("\n");
    app.lbl_prep_result.set_text(&text);
    app.lbl_status.set_text("Đã chuẩn bị xong — vào WinPE, mở CaiDatWinWinPE.exe từ ổ vừa chép.");
    info_box(title, &text);
}

// ---------------------------------------------------------------------------
// Trình duyệt file TÍCH HỢP (v0.7.19) — thay hộp thoại file của
// Windows (không mở được trong WinPE BHT/Anhdv). Chỉ dùng Win32
// cơ bản: GetLogicalDriveStringsW / GetDriveTypeW /
// GetVolumeInformationW để liệt kê ổ, read_dir để duyệt thư
// mục. File nguồn được lọc *.iso/*.wim/*.esd/*.swm và hiện TÊN
// ĐẦY ĐỦ; đường dẫn chọn được trả NGUYÊN VĂN vào ô nguồn (đúng
// như khi gõ tay — đường đã cứu ca thực địa 2026-11-18).
// ---------------------------------------------------------------------------
fn drive_type_name(t: u32) -> &'static str {
    match t {
        DRIVE_FIXED => "ổ cố định",
        DRIVE_REMOVABLE => "ổ di động/USB",
        DRIVE_CDROM => "ổ CD/DVD",
        DRIVE_REMOTE => "ổ mạng",
        DRIVE_RAMDISK => "ổ RAM (WinPE)",
        _ => "loại khác",
    }
}

/// Mọi ổ đĩa logic hiện có: (ký tự, dòng hiển thị kèm nhãn + loại).
fn browser_list_drives() -> Vec<(char, String)> {
    diag_log("browser_list_drives: bắt đầu");
    let mut buf = vec![0u16; 1024];
    let n = unsafe { GetLogicalDriveStringsW(buf.len() as DWORD, buf.as_mut_ptr()) } as usize;
    let mut out = Vec::new();
    if n == 0 {
        diag_log("browser_list_drives: GetLogicalDriveStringsW trả 0 — rỗng");
        return out;
    }
    buf.truncate(n.min(buf.len()));
    for part in buf.split(|c| *c == 0) {
        if part.len() < 2 {
            continue;
        }
        let letter = (part[0] as u8 as char).to_ascii_uppercase();
        if !letter.is_ascii_alphabetic() {
            continue;
        }
        let root = format!("{}:\\", letter);
        let root_w = sys::wide(&root);
        let dtype = unsafe { GetDriveTypeW(root_w.as_ptr()) };
        let mut label_buf = vec![0u16; 261];
        // (v0.7.44) Mốc quanh TỪNG lời gọi GetVolumeInformationW:
        // hàm này chạy trên luồng giao diện (trong browser_open) —
        // một ổ kẹt là dòng "bắt đầu" của ổ đó thành dòng cuối log.
        diag_log(&format!("browser_list_drives: ổ {}: — GetVolumeInformationW bắt đầu", letter));
        let t0 = Instant::now();
        let ok = unsafe {
            GetVolumeInformationW(
                root_w.as_ptr(),
                label_buf.as_mut_ptr(),
                label_buf.len() as DWORD,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
                0,
            )
        };
        diag_log(&format!(
            "browser_list_drives: ổ {}: — GetVolumeInformationW xong sau {}ms (ok={})",
            letter,
            t0.elapsed().as_millis(),
            ok != 0
        ));
        let label = if ok != 0 {
            sys::from_wide(&label_buf)
        } else {
            String::new()
        };
        out.push((
            letter,
            format!(
                "{}: — {} — {}",
                letter,
                if label.is_empty() { "(không nhãn)".to_string() } else { label },
                drive_type_name(dtype)
            ),
        ));
    }
    diag_log(&format!("browser_list_drives: xong — {} ổ", out.len()));
    out
}

/// Đổ danh sách mục của thư mục đang đứng lên trình duyệt file.
fn browser_fill(app: &Rc<App>) {
    let (mode, dir) = {
        let m = app.model.borrow();
        (m.browser_mode, m.browser_dir.clone())
    };
    diag_log(&format!("browser_fill: bắt đầu — dir={}", dir.display()));
    let mut entries: Vec<(PathBuf, bool)> = Vec::new();
    let mut items: Vec<String> = Vec::new();
    if let Some(parent) = dir.parent() {
        entries.push((parent.to_path_buf(), true));
        items.push("..  (lên một cấp)".to_string());
    }
    let mut folders: Vec<PathBuf> = Vec::new();
    let mut files: Vec<PathBuf> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            let p = e.path();
            let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
            if is_dir {
                folders.push(p);
            } else if mode == BrowserMode::SourceFile {
                let ext = p
                    .extension()
                    .map(|x| x.to_string_lossy().to_ascii_lowercase())
                    .unwrap_or_default();
                if ["iso", "wim", "esd", "swm"].contains(&ext.as_str()) {
                    files.push(p);
                }
            }
        }
    }
    let name_key = |p: &PathBuf| {
        p.file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    };
    folders.sort_by_key(name_key);
    files.sort_by_key(name_key);
    for f in folders {
        items.push(format!(
            "[Thư mục] {}",
            f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
        ));
        entries.push((f, true));
    }
    for f in files {
        items.push(
            f.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
        );
        entries.push((f, false));
    }
    let empty_note = entries.is_empty() || (entries.len() == 1 && dir.parent().is_some());
    app.lst_bentries.set_collection(items);
    app.lbl_bpath.set_text(&format!(
        "Đang ở: {}{}",
        dir.display(),
        if empty_note && mode == BrowserMode::SourceFile {
            "  —  (không có file .iso/.wim/.esd/.swm nào ở đây)"
        } else {
            ""
        }
    ));
    app.btn_bchoose.set_text(if mode == BrowserMode::DriverFolder {
        "Chọn thư mục này"
    } else {
        "Chọn mục đã đánh dấu"
    });
    let entry_count = entries.len();
    app.model.borrow_mut().browser_entries = entries;
    diag_log(&format!("browser_fill: xong — {} mục", entry_count));
}

/// Mở trình duyệt file ở chế độ tương ứng.
fn browser_open(app: &Rc<App>, mode: BrowserMode) {
    diag_log(&format!(
        "browser_open: bắt đầu — mode={}",
        if mode == BrowserMode::DriverFolder { "DriverFolder" } else { "SourceFile" }
    ));
    let drives = browser_list_drives();
    let items: Vec<String> = drives.iter().map(|(_, d)| d.clone()).collect();
    app.lst_bdrives.set_collection(items);
    app.lbl_btitle.set_text(if mode == BrowserMode::DriverFolder {
        "Chọn thư mục driver để inject offline"
    } else {
        "Chọn file nguồn cài đặt (.iso / .wim / .esd / .swm)"
    });
    // (v0.7.47) Panel không còn tiêu đề cửa sổ riêng — nhãn
    // tiêu đề của panel (lbl_btitle, đặt ngay trên) mang
    // luôn nội dung này như trước.
    // Thư mục bắt đầu: thư mục chứa đường dẫn đang có trong ô
    // tương ứng; không có thì thư mục chứa chính module.
    let start = {
        let m = app.model.borrow();
        let cur = if mode == BrowserMode::SourceFile {
            app.inp_source.text()
        } else {
            app.inp_driver.text()
        };
        let p = PathBuf::from(cur.trim());
        let cand = if p.is_dir() {
            Some(p.clone())
        } else {
            p.parent().map(|x| x.to_path_buf())
        };
        cand.filter(|d| d.is_dir())
            .unwrap_or_else(|| m.exe_dir.clone())
    };
    {
        let mut m = app.model.borrow_mut();
        m.browser_mode = mode;
        m.browser_drives = drives.iter().map(|(c, _)| *c).collect();
        m.browser_dir = start;
    }
    browser_fill(app);
    browser_show(app);
    diag_log("browser_open: đã hiện panel trình duyệt trong cửa sổ chính");
    app.lst_bentries.set_focus();
    diag_log("browser_open: xong");
}

/// Kích hoạt một mục trong trình duyệt: thư mục thì đi vào,
/// file thì chọn luôn (gọi từ double-click và nút Chọn).
fn browser_activate(app: &Rc<App>, idx: usize) {
    let entry = {
        let m = app.model.borrow();
        m.browser_entries.get(idx).cloned()
    };
    let Some((path, is_dir)) = entry else { return };
    if is_dir {
        app.model.borrow_mut().browser_dir = path;
        browser_fill(app);
    } else {
        browser_hide(app);
        app.inp_source.set_text(&path.to_string_lossy());
        start_load_source(app, path);
    }
}

/// Thân xử lý sự kiện của panel trình duyệt file. Từ
/// v0.7.47 KHÔNG còn là handler riêng của một cửa sổ thứ
/// hai: handle_event (handler duy nhất của cửa sổ) đã đếm
/// + ghi chẩn đoán ở đầu rồi rẽ nhánh sang đây theo handle
/// — thân match giữ nguyên như thời handler riêng
/// (.19–.46).
fn handle_browser_event(app: &Rc<App>, evt: nwg::Event, _data: &nwg::EventData, handle: nwg::ControlHandle) {
    match evt {
        nwg::Event::OnButtonClick => {
            if handle == app.btn_bcancel.handle {
                diag_log("event: CLICK browser_cancel — handler bắt đầu");
                browser_hide(app);
            } else if handle == app.btn_bup.handle {
                diag_log("event: CLICK browser_up — handler bắt đầu");
                let parent = {
                    let m = app.model.borrow();
                    m.browser_dir.parent().map(|p| p.to_path_buf())
                };
                if let Some(p) = parent {
                    app.model.borrow_mut().browser_dir = p;
                    browser_fill(app);
                }
            } else if handle == app.btn_bchoose.handle {
                diag_log("event: CLICK browser_choose — handler bắt đầu");
                let mode = app.model.borrow().browser_mode;
                if mode == BrowserMode::DriverFolder {
                    // Thư mục đang đánh dấu (nếu là thư mục) thắng;
                    // không thì thư mục đang đứng.
                    let sel = app.lst_bentries.selection();
                    let chosen = {
                        let m = app.model.borrow();
                        match sel.and_then(|i| m.browser_entries.get(i).cloned()) {
                            Some((p, true)) => p,
                            _ => m.browser_dir.clone(),
                        }
                    };
                    app.inp_driver.set_text(&chosen.to_string_lossy());
                    browser_hide(app);
                } else if let Some(i) = app.lst_bentries.selection() {
                    browser_activate(app, i);
                }
            }
        }
        nwg::Event::OnListBoxSelect => {
            if handle == app.lst_bdrives.handle {
                if let Some(i) = app.lst_bdrives.selection() {
                    let letter = {
                        let m = app.model.borrow();
                        m.browser_drives.get(i).copied()
                    };
                    if let Some(l) = letter {
                        app.model.borrow_mut().browser_dir = PathBuf::from(format!("{}:\\", l));
                        browser_fill(app);
                    }
                }
            } else if handle == app.lst_bentries.handle {
                if let Some(i) = app.lst_bentries.selection() {
                    let e = {
                        let m = app.model.borrow();
                        m.browser_entries.get(i).cloned()
                    };
                    if let Some((p, _)) = e {
                        app.lbl_bpath.set_text(&format!("Đã đánh dấu: {}", p.display()));
                    }
                }
            }
        }
        nwg::Event::OnListBoxDoubleClick => {
            if handle == app.lst_bentries.handle {
                if let Some(i) = app.lst_bentries.selection() {
                    browser_activate(app, i);
                }
            }
        }
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// Sự kiện
// ---------------------------------------------------------------------------
fn handle_event(app: &Rc<App>, evt: nwg::Event, data: &nwg::EventData, handle: nwg::ControlHandle) {
    // (v0.7.44) Bộ đếm sự kiện cho nhịp tim: tăng ở MỌI sự kiện
    // handler này nhận — nhịp tim đứng yên trong khi người dùng
    // vẫn thao tác = sự kiện không tới được handler.
    DIAG_EVENTS.fetch_add(1, Ordering::SeqCst);
    // (v0.7.45) Đếm theo LOẠI sự kiện cho bảng đếm của nhịp
    // tim (mọi sự kiện, kể cả di chuột/vẽ lại).
    diag_count_event(&evt);
    // (v0.7.45) Ghi LOẠI sự kiện + control đích danh (chỉ các
    // loại trong danh sách chẩn đoán mới thành dòng log).
    diag_log_event(app, evt, data, handle);
    // (v0.7.47) Panel trình duyệt file dùng chung handler
    // duy nhất này: rẽ nhánh theo handle sang thân xử lý
    // của trình duyệt (trước .47 là handler riêng của cửa
    // sổ top-level thứ hai).
    if is_browser_handle(app, &handle) {
        handle_browser_event(app, evt, data, handle);
        return;
    }
    match evt {
        nwg::Event::OnNotice => {
            if handle == app.notice.handle {
                refresh(app);
            }
        }
        nwg::Event::OnButtonClick => {
            // (v0.7.44) Mỗi nhánh nút đều ghi mốc TRƯỚC khi thân
            // handler chạy — handler kẹt ở đâu thì dòng CLICK của
            // nút đó là dòng mốc cuối.
            if handle == app.btn_close.handle {
                diag_log("event: CLICK close — handler bắt đầu");
                if !app.model.borrow().running {
                    if let Some(iso) = app.model.borrow().mounted_iso.clone() {
                        dismount_iso(&iso);
                    }
                    // Dọn mọi mount VirtDisk còn lại của tiến trình.
                    qsu_common::iso::dismount_all();
                    diag_log("event: close — sắp gọi stop_thread_dispatch");
                    nwg::stop_thread_dispatch();
                }
            } else if handle == app.btn_browse_source.handle {
                diag_log("event: CLICK browse_source — handler bắt đầu");
                // Trình duyệt file TÍCH HỢP (v0.7.19) — hộp thoại
                // file của Windows không mở được trong WinPE này.
                browser_open(app, BrowserMode::SourceFile);
            } else if handle == app.btn_load_source.handle {
                diag_log("event: CLICK load_source — handler bắt đầu");
                let text = app.inp_source.text().trim().to_string();
                if text.is_empty() {
                    error_box("Cài Đặt Win = WinPE", "Hãy nhập đường dẫn hoặc bấm \"Chọn file...\" trước.");
                } else {
                    start_load_source(app, PathBuf::from(text));
                }
            } else if handle == app.btn_check_rights.handle {
                if !app.model.borrow().in_winpe || app.model.borrow().running { return; }
                let log = Arc::new(Logger::new(qsu_common::log::unified_log_path(), None));
                let title = "Kiểm tra quyền DISM";
                log.line(&format!("WinPE: {}", sys::audit_token_privileges()));
                match sys::plan_dism_route(&log) {
                    Ok(sys::DismRoute::Direct) => info_box(title, "Đã xác nhận 5 quyền triển khai trong phiên hiện tại. Chưa chạy DISM hoặc thay đổi phân vùng."),
                    Ok(sys::DismRoute::SystemService) => info_box(title, "Token hiện tại thiếu quyền, nhưng đường service SYSTEM đủ 5/5 — bấm cài sẽ bung ảnh dưới SYSTEM. Chưa thay đổi phân vùng."),
                    Ok(sys::DismRoute::DirectFallback) => info_box(title, "Chưa xác nhận được quyền ở mọi đường kiểm trước — khi cài vẫn thử DISM trực tiếp như bản cũ, không chặn cứng. Chi tiết trong UtilityRebuild.log."),
                    Err(msg) => error_box(title, &format!("{}\nKhông thay đổi phân vùng.\nNhật ký: {}", msg, log.path().display())),
                }
            } else if handle == app.btn_rescue_boot.handle {
                // (v0.7.61) Cứu boot: chọn phân vùng đã có Windows.
                if !app.model.borrow().in_winpe || app.model.borrow().running { return; }
                let title = "Cứu boot EFI";
                let sel = app.lst_targets.selected_item();
                let entry = sel.and_then(|i| app.model.borrow().targets.get(i).cloned());
                match entry {
                    Some(TargetEntry::Volume(v)) => {
                        let winload = Path::new(&format!("{}:\\Windows\\System32\\winload.efi", v.letter)).exists()
                            || Path::new(&format!("{}:\\Windows\\System32\\winload.exe", v.letter)).exists();
                        if !winload {
                            error_box(title, &format!("Phân vùng {}: chưa thấy Windows (\\Windows\\System32\\winload.*). Cứu boot chỉ dành cho phân vùng đã bung Windows xong mà thiếu EFI/bcdboot — hãy cài Windows trước.", v.letter));
                            return;
                        }
                        if confirm_box(title, &format!("Cứu boot cho Windows trên ổ {}:?\n\nTool sẽ kiểm layout đĩa: thiếu ESP thì thu nhỏ chính phân vùng {}: khoảng 280MB để tạo ESP 260MB + MSR 16MB, rồi chạy bcdboot. Không format, không bung lại ảnh, không đụng phân vùng data.", v.letter, v.letter), false) {
                            let uefi = app.model.borrow().uefi;
                            let log_dir = match app.model.borrow().exe_letter { Some(l) if l != v.letter => PathBuf::from(format!("{}:\\QSU-Logs", l)), _ => app.model.borrow().exe_dir.join("QSU-Logs") };
                            app.model.borrow_mut().running = true;
                            set_busy_ui(app);
                            spawn_rescue_boot(app.shared.clone(), app.notice.sender(), v.letter, uefi, log_dir);
                        }
                    }
                    _ => error_box(title, "Hãy chọn một PHÂN VÙNG đã có Windows trong danh sách đích (mục 03), không chọn dòng TOÀN BỘ Ổ ĐĨA."),
                }
            } else if handle == app.btn_cleanup_boot.handle {
                // (v0.7.63) Dọn boot trùng: liệt kê kế hoạch trước,
                // xác nhận serial đĩa ở hàng serial (Copy/Dán).
                if !app.model.borrow().in_winpe || app.model.borrow().running { return; }
                let title = "Dọn boot trùng";
                let sel = app.lst_targets.selected_item();
                let entry = sel.and_then(|i| app.model.borrow().targets.get(i).cloned());
                match entry {
                    Some(TargetEntry::Volume(v)) => {
                        let log = Arc::new(Logger::new(qsu_common::log::unified_log_path(), None));
                        match disk::plan_boot_dup_cleanup(&log, v.letter) {
                            Ok(plan) => {
                                if plan.delete.is_empty() && plan.extra_letters.is_empty() {
                                    info_box(title, &format!("Không có phân vùng boot trùng hay ký tự ổ thừa trên đĩa chứa {}:.\n\n{}", v.letter, plan.describe_vi));
                                    return;
                                }
                                if plan.disk_serial.trim().is_empty() {
                                    error_box(title, "Không đọc được serial đĩa — không chắc chắn, không dọn. Chi tiết trong UtilityRebuild.log.");
                                    return;
                                }
                                // v0.7.69: Dọn trùng đòi serial ĐĨA
                                // (DP-...), không phải serial volume
                                // C (XXXX-XXXX). Nhãn + nút Copy ghi
                                // rõ serial đĩa, xoá ngữ cảnh FORMAT
                                // cũ để Copy không chép nhầm volume.
                                app.lbl_serial.set_text(&format!("DỌN BOOT TRÙNG — nhập serial ĐĨA {}: {}", plan.disk_number, plan.disk_serial));
                                app.lbl_status.set_text(&format!("Kế hoạch dọn:\n{}\nBấm Copy serial đĩa → Dán vào ô xác nhận (serial ĐĨA {}, không phải serial volume {}:) để dọn.", plan.describe_vi, plan.disk_serial, v.letter));
                                app.btn_copy_serial.set_text("Copy serial đĩa");
                                app.btn_confirm_format.set_text("Xác nhận serial đĩa và dọn");
                                app.model.borrow_mut().pending_plan = None;
                                set_ctrl_visible(&app.lbl_serial.handle, true);
                                set_ctrl_visible(&app.btn_copy_serial.handle, true);
                                set_ctrl_visible(&app.inp_serial.handle, true);
                                set_ctrl_visible(&app.btn_paste_serial.handle, true);
                                set_ctrl_visible(&app.btn_confirm_format.handle, true);
                                app.inp_serial.set_text("");
                                app.inp_serial.set_focus();
                                app.model.borrow_mut().pending_cleanup = Some((v.letter, plan.disk_serial.clone(), plan.describe_vi.clone()));
                            }
                            Err(e) => error_box(title, &format!("Không lập được kế hoạch dọn: {}\nKhông thay đổi phân vùng.", e)),
                        }
                    }
                    _ => error_box(title, "Hãy chọn PHÂN VÙNG Windows (ví dụ C:) trong danh sách đích mục 03, không chọn dòng TOÀN BỘ Ổ ĐĨA."),
                }
            } else if handle == app.btn_refresh_vols.handle || handle == app.btn_prep_refresh.handle {
                diag_log(if handle == app.btn_refresh_vols.handle {
                    "event: CLICK refresh_vols — handler bắt đầu"
                } else {
                    "event: CLICK prep_refresh — handler bắt đầu"
                });
                spawn_enumerate(app.shared.clone(), app.notice.sender());
            } else if handle == app.btn_browse_driver.handle {
                diag_log("event: CLICK browse_driver — handler bắt đầu");
                // Cùng trình duyệt tích hợp, chế độ chọn thư mục.
                browser_open(app, BrowserMode::DriverFolder);
            } else if handle == app.btn_start.handle {
                diag_log("event: CLICK start — handler bắt đầu");
                on_start(app);
            } else if handle == app.btn_copy_serial.handle {
                // (v0.7.60) Copy serial đầy đủ của đích đang chờ
                // xác nhận vào clipboard — khỏi gõ tay. v0.7.69:
                // ngữ cảnh Dọn boot trùng ưu tiên TUYỆT ĐỐI serial
                // đĩa DP-...; bản cũ ưu tiên pending_plan nên chép
                // serial volume C (E2F3-CCA0) và xác nhận luôn sai.
                let serial = app.model.borrow().pending_cleanup.as_ref().map(|c| c.1.clone())
                    .or_else(|| app.model.borrow().pending_plan.as_ref().map(|p| p.confirm_display.clone()));
                match serial {
                    Some(s) if qsu_common::ui::copy_text_to_clipboard(&s) => {
                        let cleanup = app.model.borrow().pending_cleanup.is_some();
                        app.lbl_status.set_text(&format!(
                            "Đã copy {} {}. Bấm Dán (hoặc Ctrl+V) vào ô xác nhận rồi {}.",
                            if cleanup { "serial ĐĨA" } else { "serial" },
                            s,
                            if cleanup { "Xác nhận serial đĩa và dọn" } else { "Xác nhận serial và cài" }
                        ));
                    }
                    _ => app.lbl_status.set_text("Không copy được serial vào clipboard — gõ tay serial như cũ."),
                }
                app.inp_serial.set_focus();
            } else if handle == app.btn_paste_serial.handle {
                // (v0.7.60) Dán từ clipboard vào ô xác nhận; chốt
                // so khớp ở on_confirm_format giữ nguyên.
                match qsu_common::ui::paste_text_from_clipboard() {
                    Some(s) => {
                        app.inp_serial.set_text(&s);
                        app.lbl_status.set_text("Đã dán vào ô xác nhận — kiểm tra khớp serial đích rồi bấm Xác nhận serial và cài.");
                    }
                    None => app.lbl_status.set_text("Clipboard trống — bấm Copy serial trước, hoặc gõ tay."),
                }
                app.inp_serial.set_focus();
            } else if handle == app.btn_confirm_format.handle {
                diag_log("event: CLICK confirm_format — handler bắt đầu");
                on_confirm_format(app);
            } else if handle == app.btn_reboot.handle {
                diag_log("event: CLICK reboot — handler bắt đầu");
                if confirm_box(
                    "Khởi động lại",
                    "Khởi động lại máy ngay để vào Windows mới?",
                    false,
                ) {
                    if cmd::run_capture("wpeutil", &["reboot"]).is_err() {
                        let _ = cmd::run_capture("shutdown", &["/r", "/t", "5"]);
                    }
                }
            } else if handle == app.btn_prepare.handle {
                diag_log("event: CLICK prepare — handler bắt đầu");
                do_prepare(app);
            }
        }
        nwg::Event::OnWindowClose => {
            // (v0.7.44) CHỈ ghi mốc — xử lý đóng cửa sổ giữ nguyên
            // mặc định của NWG như các bản trước.
            diag_log("event: OnWindowClose — cửa sổ chính nhận lệnh đóng (nút X)");
        }
        nwg::Event::OnListBoxSelect => {
            if handle == app.lst_editions.handle {
                update_edition_info(app);
            }
        }
        nwg::Event::OnListViewItemChanged => {
            if handle == app.lst_targets.handle {
                let (_row, _col, selected) = data.on_list_view_item_changed();
                if selected {
                    update_target_info(app);
                }
            }
        }
        _ => {}
    }
}

fn main() {
    // (v0.7.59) SCM khởi động exe này làm service SYSTEM tạm để
    // chạy DISM khi token shell bị tước quyền — xử lý trước UI.
    if sys::maybe_run_system_service() {
        return;
    }
    // (v0.7.44) Nhật ký chẩn đoán mở TRƯỚC mọi việc khác để các
    // mốc khởi động đầu tiên cũng có mặt trong file. exe_dir tính
    // một lần ở đây (cùng biểu thức như trước) và dùng lại bên
    // dưới — thứ tự các bước còn lại giữ nguyên.
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));
    diag_init(&exe_dir);
    // (v0.7.57) Panic phải hiện hộp thoại lỗi rõ, không out trắng
    // (log .56: panic image-decoder lúc load icon, anh chỉ thấy
    // bấm không lên gì).
    std::panic::set_hook(Box::new(|info| {
        diag_log(&format!("PANIC module WinPE: {}", info));
        qsu_common::log::unified_line(&format!("PANIC module WinPE: {}", info));
        let text: Vec<u16> = format!(
            "Module Cài Win WinPE gặp lỗi và phải đóng.\n\n{}\n\nChi tiết trong UtilityRebuild.log.",
            info
        )
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
        let title: Vec<u16> = "Utility Rebuild — lỗi khởi động"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                text.as_ptr(),
                title.as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }
    }));
    diag_log("main: tiến trình bắt đầu");
    let in_winpe = detect_winpe();
    diag_log(&format!("main: detect_winpe = {}", in_winpe));
    // (v0.7.51) Kiểm toán token của CHÍNH module lúc khởi động —
    // đối chiếu với dòng kiểm toán của launcher trong cùng file
    // log thống nhất để định vị khâu tước privilege gây Error
    // 1314 khi mở qua launcher (xem start_module của launcher).
    diag_log(&format!("main: {}", sys::audit_token_privileges()));
    // (v0.7.52) Danh tính token + tiến trình cha — đối chiếu
    // giữa các đường khởi động.
    diag_log(&format!("main: {}", sys::token_identity_line()));
    diag_log(&format!("main: {}", sys::parent_process_line()));
    // (v0.7.57) Tự chữa token nằm Ở ĐÂY — lúc người dùng bấm mở
    // module Cài Win WinPE, nơi thật sự cần quyền DISM. Launcher
    // không tự chữa lúc khởi động nữa (mở là hiện cửa sổ ngay).
    // Kể cả đang nhúng trong launcher: token thiếu quyền thì module
    // tự mở lại qua shell, bản mới hiện cửa sổ riêng với token
    // shell, bản nhúng chỉ thoát khi bản mới ĐÃ dựng xong UI và
    // báo sống; fail thì bản nhúng chạy tiếp, preflight dừng
    // trước format kèm thông báo rõ.
    if in_winpe && sys::heal_dism_token_via_explorer() {
        return;
    }
    // WinPE có thể chạy với quyền giới hạn. Preflight check_dism_rights
    // ở chính tiến trình cài đặt dừng trước mọi thao tác ổ đĩa.
    if !in_winpe && !sys::is_admin() {
        diag_log("main: Windows thường + chưa có quyền admin — tự nâng quyền rồi thoát tiến trình này");
        if sys::relaunch_as_admin() {
            return;
        }
        return;
    }
    nwg::init().expect("Không khởi tạo được native-windows-gui");
    diag_log("main: nwg::init xong");
    diag_log("main: build_ui — bắt đầu");
    let (_window, app) = build_ui(exe_dir, in_winpe);
    diag_log("main: build_ui — xong");
    // (v0.7.57) Chỉ báo sống cho bản gốc SAU khi UI dựng xong
    // (icon đã load) — .56 báo sống trước UI nên panic dựng UI
    // kéo cả hai bản cùng mất cửa sổ.
    sys::report_heal_alive();
    // (v0.7.45) Probe trạng thái hiển thị/bật-tắt ngay sau
    // build_ui: cửa sổ chính, từng nút bấm, cửa sổ trình
    // duyệt file — đọc thẳng Win32, chỉ đọc không đổi.
    diag_probe_visibility(&_window, &app);
    // (v0.7.46) DPI của cửa sổ chính + bảng rect đầu tiên —
    // mốc hình học gốc để đối chiếu các cú bấm trong phiên
    // (log .45: 52 cú nhấn chuột, 0 cú khớp nút nào).
    diag_log_dpi(&app);
    diag_dump_rects(&app, "sau build_ui");
    push_log(
        &app.shared,
        &app.notice.sender(),
        if in_winpe {
            "--- Khởi động Cài Đặt Win = WinPE (chế độ WinPE) ---"
        } else {
            "--- Khởi động Cài Đặt Win = WinPE (chế độ Chuẩn bị trên Windows thường) ---"
        },
    );
    diag_spawn_heartbeat(app.shared.clone());
    spawn_enumerate(app.shared.clone(), app.notice.sender());
    diag_log("main: bắt đầu dispatch_thread_events");
    let guard = app.clone();
    qsu_common::ui::dispatch_module(
        &_window,
        move || guard.shared.try_lock().map_or(true, |state| state.busy) || guard.model.try_borrow().map_or(true, |m| m.running),
        Some(&app.btn_close),
    );
    diag_log("main: dispatch_thread_events đã trả về — tiến trình kết thúc");
}

#[test]
fn both_profiles_schedule_apps_at_first_logon() {
    for core in [false, true] {
        let xml = build_unattend(&Settings::default(), "TEST-PC", "Admin", "", core, &DesktopOptions::default());
        let commands = xml.split_once("<FirstLogonCommands>").unwrap().1
            .split_once("</FirstLogonCommands>").unwrap().0;
        assert_eq!(commands.matches(&xml_escape(qsu_common::post_install::FIRST_LOGON_COMMAND)).count(), 1);
        assert!(xml.contains("<AutoLogon>"));
        assert!(xml.contains("<UILanguage>vi-VN</UILanguage>"));
        assert!(xml.contains("<InputLocale>042a:0000042a</InputLocale>"));
        assert!(xml.contains("SE Asia Standard Time"));
        assert!(xml.contains("<HideLocalAccountScreen>true</HideLocalAccountScreen>"));
        assert!(xml.contains("<ProtectYourPC>3</ProtectYourPC>"));
    }
}

#[test]
fn desktop_flags_are_opt_in_and_reach_both_profiles() {
    let dir = std::env::temp_dir().join(format!("qsu-pe-test-{}", std::process::id()));
    let wifi = dir.join("WifiProfiles");
    std::fs::create_dir(&dir).unwrap();
    std::fs::create_dir(&wifi).unwrap();
    assert!(DesktopOptions::prepare(&dir, false, true, false, false).is_err());
    assert!(DesktopOptions::prepare(&dir, true, false, true, false).is_err());
    assert!(DesktopOptions::prepare(&dir, true, false, false, true).is_err());
    std::fs::write(wifi.join("test.XML"), "<WLANProfile/>").unwrap();
    std::fs::write(wifi.join("ignore.txt"), "test").unwrap();
    let mut opts = DesktopOptions::prepare(&dir, true, true, false, true).unwrap();
    assert_eq!(opts.profiles.len(), 1);
    assert!(!opts.command().contains("-InstallTailscale"));
    opts.tailscale = true;
    for core in [true, false] {
        let xml = build_unattend(&Settings::default(), "TEST-PC", "Admin", "", core, &opts);
        assert_eq!(xml.matches(" -NotifyUpdates -InstallTailscale -PeWifi").count(), 1);
        assert!(!xml.contains("test.XML"));
    }
    assert_eq!(DesktopOptions::default().command(), qsu_common::post_install::FIRST_LOGON_COMMAND);
    std::fs::remove_file(wifi.join("test.XML")).unwrap();
    std::fs::remove_file(wifi.join("ignore.txt")).unwrap();
    std::fs::remove_dir(wifi).unwrap();
    std::fs::remove_dir(dir).unwrap();
}
