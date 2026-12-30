//! Thông tin hệ thống cho giai đoạn kiểm tra tiền đề (đặc tả §2):
//! quyền admin, nguồn điện, phiên bản OS, boot mode, kiểu phân vùng,
//! danh sách ổ đĩa, key OEM trong BIOS. Tất cả qua Win32 API gốc.

use std::path::PathBuf;
use std::ptr;
use std::sync::Arc;

use winapi::shared::minwindef::{DWORD, FALSE, HKEY, TRUE};
use winapi::um::errhandlingapi::GetLastError;
use winapi::um::fileapi::{
    GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDriveStringsW, GetVolumeInformationW,
};
use winapi::um::handleapi::CloseHandle;
use winapi::um::ioapiset::DeviceIoControl;
use winapi::um::processthreadsapi::{GetCurrentProcess, GetCurrentProcessId, OpenProcessToken};
use winapi::um::securitybaseapi::{AdjustTokenPrivileges, GetTokenInformation};
use winapi::um::shellapi::ShellExecuteW;
use winapi::um::tlhelp32::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
    TH32CS_SNAPPROCESS,
};
use winapi::um::sysinfoapi::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use winapi::um::winbase::{
    GetFirmwareEnvironmentVariableW, GetSystemPowerStatus, LookupPrivilegeValueW, DRIVE_FIXED,
    SYSTEM_POWER_STATUS,
};
use winapi::um::winioctl::IOCTL_DISK_GET_DRIVE_LAYOUT_EX;
use winapi::um::winnt::{
    TokenElevation, TokenElevationType, TokenIntegrityLevel, TokenPrivileges, TokenUser, HANDLE,
    KEY_READ, KEY_WRITE, LUID_AND_ATTRIBUTES, REG_SZ, SE_PRIVILEGE_ENABLED, SE_PRIVILEGE_REMOVED,
    TOKEN_ADJUST_PRIVILEGES, TOKEN_ELEVATION, TOKEN_MANDATORY_LABEL, TOKEN_PRIVILEGES, TOKEN_QUERY,
    TOKEN_USER,
};

use crate::log::Logger;
use winapi::um::winreg::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW,
    RegSetValueExW, HKEY_LOCAL_MACHINE,
};

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

// ---------------------------------------------------------------------------
// Quyền quản trị / nâng quyền
// ---------------------------------------------------------------------------
pub fn is_admin() -> bool {
    unsafe {
        let mut token: HANDLE = ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elev: TOKEN_ELEVATION = std::mem::zeroed();
        let mut ret: DWORD = 0;
        let ok = winapi::um::securitybaseapi::GetTokenInformation(
            token,
            TokenElevation,
            &mut elev as *mut TOKEN_ELEVATION as *mut winapi::ctypes::c_void,
            std::mem::size_of::<TOKEN_ELEVATION>() as DWORD,
            &mut ret,
        );
        CloseHandle(token);
        ok != 0 && elev.TokenIsElevated != 0
    }
}

/// Chạy lại chính tiến trình hiện tại bằng verb "runas". Trả true nếu đã
/// phát lệnh chạy lại (tiến trình hiện tại nên thoát ngay sau đó).
pub fn relaunch_as_admin() -> bool {
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("."));
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg_str = args
        .iter()
        .map(|a| format!("\"{}\"", a.replace('"', "\\\"")))
        .collect::<Vec<_>>()
        .join(" ");
    let op = wide("runas");
    let file = wide(&exe.to_string_lossy());
    let params = wide(&arg_str);
    let dir = wide(&std::env::current_dir().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default());
    let rc = unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            op.as_ptr(),
            file.as_ptr(),
            if arg_str.is_empty() { ptr::null() } else { params.as_ptr() },
            dir.as_ptr(),
            winapi::um::winuser::SW_SHOWNORMAL,
        ) as isize
    };
    rc > 32
}

// ---------------------------------------------------------------------------
// Privilege cho DISM + thông tin bộ nhớ (v0.7.49)
// ---------------------------------------------------------------------------

/// Các privilege DISM /Apply-Image cần trong token tiến trình. DISM
/// tự bật chúng nếu token CÓ sẵn; token không có thì DISM chết ngay
/// ở bước khởi động với Error 1314 "A required privilege is not
/// held by the client" (thực địa 2026-12-08: module CaiDatWinWinPE
/// chạy trong phiên desktop của WinPE Anhdv — không phải tài khoản
/// SYSTEM như WinPE gốc — bị lỗi này, trong khi cùng lệnh DISM
/// chạy từ CMD cùng phiên lại qua được bước quyền và chỉ chết sau
/// đó vì thiếu bộ nhớ).
const DISM_PRIVILEGES: [&str; 5] = [
    "SeBackupPrivilege",
    "SeRestorePrivilege",
    "SeSecurityPrivilege",
    "SeTakeOwnershipPrivilege",
    "SeManageVolumePrivilege",
];

/// Đọc toàn bộ privilege của một token: danh sách
/// (LowPart, HighPart, Attributes) theo LUID.
fn current_token_privileges(token: HANDLE) -> Vec<(u32, i32, u32)> {
    let mut needed: DWORD = 0;
    unsafe {
        GetTokenInformation(token, TokenPrivileges, ptr::null_mut(), 0, &mut needed);
        if needed == 0 {
            return Vec::new();
        }
        let mut buf = vec![0u8; needed as usize];
        if GetTokenInformation(
            token,
            TokenPrivileges,
            buf.as_mut_ptr() as *mut winapi::ctypes::c_void,
            needed,
            &mut needed,
        ) == 0
        {
            return Vec::new();
        }
        let count = *(buf.as_ptr() as *const u32) as usize;
        let base = buf.as_ptr().add(4) as *const LUID_AND_ATTRIBUTES;
        let mut out = Vec::new();
        for i in 0..count {
            let e = &*base.add(i);
            out.push((e.Luid.LowPart, e.Luid.HighPart, e.Attributes));
        }
        out
    }
}

fn enable_dism_privileges(log: &Arc<Logger>) -> Result<(), String> {
    unsafe {
        let mut token: HANDLE = ptr::null_mut();
        if OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &mut token,
        ) == 0
        {
            log.line(&format!(
                "privilege: KHÔNG mở được token tiến trình (lỗi {}) — DISM có thể báo Error 1314",
                GetLastError()
            ));
            return Err("Không mở được token để kiểm tra quyền DISM.".into());
        }
        let current = current_token_privileges(token);
        for name in DISM_PRIVILEGES.iter() {
            let wname = wide(name);
            let mut luid: winapi::um::winnt::LUID = std::mem::zeroed();
            if LookupPrivilegeValueW(ptr::null(), wname.as_ptr(), &mut luid) == 0 {
                log.line(&format!(
                    "privilege {}: không tra được LUID (lỗi {})",
                    name,
                    GetLastError()
                ));
                continue;
            }
            match current
                .iter()
                .find(|(lo, hi, _)| *lo == luid.LowPart && *hi == luid.HighPart)
            {
                None => {
                    log.line(&format!(
                        "privilege {}: KHÔNG CÓ trong token — DISM có thể báo Error 1314",
                        name
                    ));
                }
                Some((_, _, attrs)) if attrs & SE_PRIVILEGE_ENABLED != 0 => {
                    log.line(&format!("privilege {}: đã bật sẵn", name));
                }
                Some(_) => {
                    let mut tp: TOKEN_PRIVILEGES = std::mem::zeroed();
                    tp.PrivilegeCount = 1;
                    tp.Privileges[0].Luid = luid;
                    tp.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
                    let ok = AdjustTokenPrivileges(
                        token,
                        FALSE,
                        &mut tp,
                        0,
                        ptr::null_mut(),
                        ptr::null_mut(),
                    );
                    let gle = GetLastError();
                    if ok != 0 && gle == 0 {
                        log.line(&format!("privilege {}: có sẵn đang tắt — ĐÃ BẬT", name));
                    } else {
                        log.line(&format!(
                            "privilege {}: có sẵn nhưng bật thất bại (AdjustTokenPrivileges ok={}, lỗi {})",
                            name, ok, gle
                        ));
                    }
                }
            }
        }
        CloseHandle(token);
        Ok(())
    }
}

// Read the token again. A successful AdjustTokenPrivileges call alone does
// not mean that every privilege requested by this deployment tool is active.
fn missing_dism_rights(mut enabled: impl FnMut(&str) -> bool) -> Vec<&'static str> {
    DISM_PRIVILEGES.iter().copied().filter(|name| !enabled(name)).collect()
}

pub fn check_dism_rights(log: &Arc<Logger>) -> Result<(), String> {
    enable_dism_privileges(log)?;
    let missing = unsafe {
        let mut token: HANDLE = ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err(format!("Không đọc lại được quyền DISM (lỗi {}).", GetLastError()));
        }
        let current = current_token_privileges(token);
        CloseHandle(token);
        if current.is_empty() {
            return Err("Không đọc được danh sách quyền của tiến trình WinPE.".into());
        }
        missing_dism_rights(|name| {
            let mut luid = std::mem::zeroed();
            LookupPrivilegeValueW(ptr::null(), wide(name).as_ptr(), &mut luid) != 0 &&
                current.iter().any(|&(low, high, attrs)| {
                    low == luid.LowPart && high == luid.HighPart &&
                        attrs & SE_PRIVILEGE_ENABLED != 0 && attrs & SE_PRIVILEGE_REMOVED == 0
                })
        })
    };
    let status = format!("DISM: {}/{} quyền sẵn sàng", DISM_PRIVILEGES.len() - missing.len(), DISM_PRIVILEGES.len());
    if missing.is_empty() {
        log.line(&status);
        Ok(())
    } else {
        // (v0.7.55) Nếu đã thử tự chữa qua shell mà vẫn thiếu quyền,
        // thông báo phải nói rõ — tránh anh tưởng bản này chưa tự chữa.
        let healed = if std::env::var_os(HEAL_TRIED_ENV).is_some() {
            " Đã thử tự chữa bằng cách mở lại qua explorer.exe (token của shell) mà vẫn thiếu quyền."
        } else {
            ""
        };
        let msg = format!("{}. Chưa bật được {}.{} Có nguy cơ lỗi 1314. Dùng WinPE chuẩn có đủ quyền triển khai Windows.", status, missing.join(", "), healed);
        log.line(&msg);
        Err(msg)
    }
}

/// Biến môi trường đánh dấu "đã thử tự chữa token qua shell trong
/// phiên này" — launcher đặt trước UI, module nhúng thừa hưởng, để
/// preflight nói rõ đã thử tự chữa (v0.7.55).
pub const HEAL_TRIED_ENV: &str = "QSU_HEAL_TRIED";

/// (v0.7.57) Đánh dấu bản mở lại qua shell đang chờ báo sống —
/// giá trị là stem của exe. Module gọi report_heal_alive() sau
/// khi cửa sổ UI dựng xong; trước đó tuyệt đối không báo sống.
pub const HEAL_ALIVE_PENDING_ENV: &str = "QSU_HEAL_ALIVE_PENDING";

/// Báo cho bản gốc đang chờ rằng bản mở lại qua shell ĐÃ dựng
/// xong giao diện. Gọi ngay sau build_ui. Không có dấu chờ thì
/// không làm gì (mở bình thường).
pub fn report_heal_alive() {
    let Some(stem) = std::env::var_os(HEAL_ALIVE_PENDING_ENV) else {
        return;
    };
    std::env::remove_var(HEAL_ALIVE_PENDING_ENV);
    let alive = std::env::temp_dir().join(format!(
        "qsu_shell_relaunch_{}.alive",
        stem.to_string_lossy()
    ));
    let _ = std::fs::write(&alive, format!("{}", std::process::id()));
    crate::log::unified_line(
        "heal: giao diện đã dựng xong — báo sống cho bản gốc",
    );
}

/// Quyết định tự chữa token (v0.7.56) — tách thuần để unit test:
/// ngoài WinPE không bao giờ tự chữa; tem tươi nghĩa là đây là bản
/// đã mở lại qua shell (chạy tiếp hiện UI, báo sống cho bản gốc);
/// quyền đủ thì mở thẳng; còn lại mới thử mở lại qua shell.
#[derive(Debug, PartialEq, Eq)]
enum HealDecision {
    SkipNotWinPe,
    RelaunchedCopy,
    SkipRightsOk,
    TryRelaunch,
}

fn heal_decision(in_winpe: bool, stamp_fresh: bool, rights_ok: bool) -> HealDecision {
    if !in_winpe {
        HealDecision::SkipNotWinPe
    } else if stamp_fresh {
        HealDecision::RelaunchedCopy
    } else if rights_ok {
        HealDecision::SkipRightsOk
    } else {
        HealDecision::TryRelaunch
    }
}

/// (v0.7.54, sửa v0.7.56) Tự chữa token thiếu quyền DISM trong WinPE:
/// mở lại chính tiến trình qua explorer.exe (tiến trình do shell tạo,
/// nhận token của shell). Kích hoạt khi BẤT KỲ quyền nào trong 5
/// quyền không bật được. Launcher gọi trước UI nên module nhúng một
/// cửa sổ kế thừa token sạch; module gọi khi chạy độc lập.
///
/// v0.7.55 lỗi thực địa "mở launcher tự out": bản gốc thoát ngay khi
/// ShellExecuteW trả >32, nhưng mã đó chỉ nói explorer.exe nhận
/// lệnh — shell WinPE mod có thể không sinh tiến trình mới nào,
/// thành ra không còn cửa sổ nào. v0.7.56: bản gốc CHỜ tối đa 15
/// giây file báo sống (chỉ ghi sau khi UI dựng xong, v0.7.57) của bản mở lại; xác nhận được bản mới sống
/// mới thoát, không xác nhận được thì bản gốc CHẠY TIẾP hiện UI
/// (không bao giờ out trắng) và preflight dừng trước format.
/// Trả true = bản mới đã sống, tiến trình hiện tại thoát ngay.
pub fn heal_dism_token_via_explorer() -> bool {
    // Tem + file báo sống theo từng exe (v0.7.55): tem launcher
    // không chặn oan module chạy độc lập và ngược lại.
    let stem = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "qsu".into());
    let stamp = std::env::temp_dir().join(format!("qsu_shell_relaunch_{}.stamp", stem));
    let alive = std::env::temp_dir().join(format!("qsu_shell_relaunch_{}.alive", stem));
    let stamp_fresh = std::fs::metadata(&stamp)
        .and_then(|m| m.modified())
        .map(|t| t.elapsed().map(|e| e.as_secs() < 120).unwrap_or(false))
        .unwrap_or(false);
    let in_winpe = running_in_winpe();
    // Chỉ kiểm quyền khi thật sự cần quyết định mở lại: ngoài WinPE
    // và bản đã mở lại đều không kiểm (tránh log nhiễu + chậm mở).
    let rights_ok = if in_winpe && !stamp_fresh {
        let log = Arc::new(Logger::new(crate::log::unified_log_path(), None));
        check_dism_rights(&log).is_ok()
    } else {
        false
    };
    match heal_decision(in_winpe, stamp_fresh, rights_ok) {
        HealDecision::SkipNotWinPe | HealDecision::SkipRightsOk => false,
        HealDecision::RelaunchedCopy => {
            // Đây là bản mở lại qua shell. (v0.7.57) KHÔNG báo sống
            // ở đây: .56 báo sống trước UI, bản mở lại panic lúc
            // dựng UI (thiếu feature image-decoder) mà bản gốc đã
            // thoát theo — mở lên không còn cửa sổ nào. Chỉ đánh
            // dấu chờ báo sống; module gọi report_heal_alive() SAU
            // khi cửa sổ UI dựng xong. Xoá tem ngay để lần mở tay
            // sau thử tự chữa lại, không lặp vô hạn trong phiên
            // này vì bản này không tự mở lại nữa.
            let _ = std::fs::remove_file(&stamp);
            std::env::set_var(HEAL_TRIED_ENV, "1");
            std::env::set_var(HEAL_ALIVE_PENDING_ENV, &stem);
            // (v0.7.58) Bản gốc đang nhúng trong launcher thì để lại
            // dấu .hosted trước khi nhờ shell mở lại (env không qua
            // được explorer.exe). Bản mở lại thấy dấu tươi thì tự
            // nhận vai nhúng: cửa sổ ẩn chờ launcher ghép vào một
            // cửa sổ, thay vì mở cửa sổ riêng sau lưng launcher
            // khiến anh phải bấm 2-3 lần mới thấy module (.57).
            let hosted_mark =
                std::env::temp_dir().join(format!("qsu_shell_relaunch_{}.hosted", stem));
            let hosted_fresh = std::fs::metadata(&hosted_mark)
                .and_then(|m| m.modified())
                .map(|t| t.elapsed().map(|e| e.as_secs() < 120).unwrap_or(false))
                .unwrap_or(false);
            if hosted_fresh {
                let _ = std::fs::remove_file(&hosted_mark);
                std::env::set_var(crate::ui::HOSTED, "1");
                crate::log::unified_line(
                    "heal: bản mở lại nhận vai nhúng trong launcher — chờ launcher ghép cửa sổ",
                );
            }
            crate::log::unified_line(
                "heal: bản mở lại qua shell đang dựng giao diện — chỉ báo sống sau khi cửa sổ hiện",
            );
            false
        }
        HealDecision::TryRelaunch => {
            let _ = std::fs::remove_file(&alive);
            let _ = std::fs::write(&stamp, "qsu");
            // (v0.7.58) Đánh dấu cho bản mở lại biết mình thuộc
            // phiên nhúng của launcher (xem RelaunchedCopy).
            let hosted_mark =
                std::env::temp_dir().join(format!("qsu_shell_relaunch_{}.hosted", stem));
            if std::env::var_os(crate::ui::HOSTED).is_some() {
                let _ = std::fs::write(&hosted_mark, "qsu");
            } else {
                let _ = std::fs::remove_file(&hosted_mark);
            }
            let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("."));
            let explorer = std::env::var("SystemRoot")
                .map(|r| format!("{}\\explorer.exe", r.trim_end_matches('\\')))
                .unwrap_or_else(|_| "explorer.exe".to_string());
            let op = wide("open");
            let file = wide(&explorer);
            let params = wide(&format!("\"{}\"", exe.to_string_lossy()));
            let dir = wide(
                &exe.parent()
                    .map(|d| d.to_string_lossy().into_owned())
                    .unwrap_or_default(),
            );
            let rc = unsafe {
                ShellExecuteW(
                    ptr::null_mut(),
                    op.as_ptr(),
                    file.as_ptr(),
                    params.as_ptr(),
                    dir.as_ptr(),
                    winapi::um::winuser::SW_SHOWNORMAL,
                ) as isize
            };
            if rc <= 32 {
                let _ = std::fs::remove_file(&stamp);
                std::env::set_var(HEAL_TRIED_ENV, "1");
                crate::log::unified_line(&format!(
                    "heal: mở lại qua explorer.exe THẤT BẠI (mã {}) — chạy tiếp hiện giao diện, preflight sẽ dừng trước format",
                    rc
                ));
                return false;
            }
            crate::log::unified_line(
                "heal: token thiếu quyền DISM — đã nhờ explorer.exe mở lại, chờ bản mới dựng xong giao diện, báo sống tối đa 15 giây",
            );
            // Chờ xác nhận bản mới sống. ShellExecuteW > 32 KHÔNG
            // chứng minh tiến trình mới tồn tại (lỗi .55).
            for _ in 0..150 {
                if alive.exists() {
                    crate::log::unified_line(
                        "heal: bản mới đã báo sống — tiến trình gốc thoát, một cửa sổ duy nhất",
                    );
                    return true;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            // Không xác nhận được: KHÔNG out trắng. Xoá tem để lần
            // mở tay sau thử lại, bản gốc hiện UI như thường.
            let _ = std::fs::remove_file(&stamp);
            std::env::set_var(HEAL_TRIED_ENV, "1");
            crate::log::unified_line(
                "heal: bản mới không báo sống sau giao diện trong 15 giây — tiến trình gốc CHẠY TIẾP hiện giao diện, preflight sẽ dừng trước format",
            );
            false
        }
    }
}


// ---------------------------------------------------------------------------
// (v0.7.59) DISM dưới SYSTEM qua service tạm — không phụ thuộc token shell
// ---------------------------------------------------------------------------
// Thực địa PhoenixPE 30/12: token shell cũng bị tước 3 quyền cốt lõi
// (2/5), heal qua explorer.exe vô ích. Service Windows chạy dưới
// LocalSystem, token SYSTEM có đủ 5 quyền DISM. Cơ chế: chính exe
// module/engine tự đăng ký làm service tạm (binPath kèm
// --qsu-system-service), SCM khởi động nó dưới SYSTEM, nó chạy DISM
// ghi output ra file, tiến trình chính đọc file đó như stream rồi
// XOÁ service trong mọi lối ra. Preflight probe bằng đúng đường này
// TRƯỚC format: probe 5/5 mới cho format.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DismRoute {
    /// Token tiến trình hiện tại đủ 5/5 — chạy DISM trực tiếp.
    Direct,
    /// Token thiếu quyền nhưng service SYSTEM probe đủ 5/5.
    SystemService,
    /// Mọi đường kiểm trước đều không xác nhận được — vẫn thử
    /// DISM trực tiếp như bản cũ chạy OK (.49 không preflight
    /// chặn); chỉ dừng khi DISM thật sự trả lỗi.
    DirectFallback,
}

/// Quyết định đường chạy DISM trước mọi thao tác ổ đĩa. Thiếu quyền
/// token hiện tại KHÔNG còn dừng cài nếu đường SYSTEM sẵn sàng; chỉ
/// dừng khi cả hai đường đều không dùng được.
static DEPLOYMENT_ROUTE: std::sync::Mutex<Option<DismRoute>> = std::sync::Mutex::new(None);

pub fn plan_dism_route(log: &Arc<Logger>) -> Result<DismRoute, String> {
    let route = plan_dism_route_inner(log)?;
    *DEPLOYMENT_ROUTE.lock().unwrap() = Some(route);
    Ok(route)
}

fn plan_dism_route_inner(log: &Arc<Logger>) -> Result<DismRoute, String> {
    match check_dism_rights(log) {
        Ok(()) => {
            log.line("[Cơ chế] Đường DISM: trực tiếp (token hiện tại đủ 5/5 quyền).");
            Ok(DismRoute::Direct)
        }
        Err(direct_err) => {
            log.line("[Cơ chế] Token hiện tại thiếu quyền DISM — thử đường service SYSTEM (v0.7.59), chưa format/chia lại đĩa.");
            match probe_system_service(log) {
                Ok(()) => {
                    log.line("[Cơ chế] Đường DISM: service SYSTEM tạm (probe đủ 5/5 quyền dưới LocalSystem).");
                    Ok(DismRoute::SystemService)
                }
                Err(svc_err) => {
                    // (v0.7.59, anh chốt: bản cũ đã chạy OK) Không
                    // chặn cứng: cảnh báo + thử DISM trực tiếp như
                    // .49; DISM thật sự lỗi mới dừng ở bước bung.
                    log.line(&format!(
                        "CẢNH BÁO quyền DISM: {} Đường service SYSTEM: {} Vẫn thử DISM trực tiếp như bản cũ (không chặn cứng preflight).",
                        direct_err, svc_err
                    ));
                    Ok(DismRoute::DirectFallback)
                }
            }
        }
    }
}

fn quote_arg(a: &str) -> String {
    format!("\"{}\"", a.replace('"', "\\\""))
}

/// Chạy một job qua service SYSTEM tạm, stream từng segment output
/// qua callback như run_streaming_progress. Job file: dòng 1 mode
/// (probe|run), dòng 2 program, các dòng sau là từng arg.
fn run_via_system_service<F: FnMut(&str)>(
    log: &Arc<Logger>,
    mode: &str,
    program: &str,
    args: &[&str],
    timeout: std::time::Duration,
    mut on_segment: F,
) -> Result<Option<i32>, String> {
    use std::io::{Read, Seek, SeekFrom};
    let stamp = format!(
        "{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    );
    let dir = std::env::temp_dir();
    let job = dir.join(format!("qsu_dism_{}.job", stamp));
    let out = dir.join(format!("qsu_dism_{}.out", stamp));
    let done = dir.join(format!("qsu_dism_{}.done", stamp));
    let svc_name = format!("QsuDismTmp{}", std::process::id());
    let cleanup_files = |job: &std::path::Path, out: &std::path::Path, done: &std::path::Path| {
        let _ = std::fs::remove_file(job);
        let _ = std::fs::remove_file(out);
        let _ = std::fs::remove_file(done);
    };
    let mut job_text = format!("{}\n{}\n{}\n", mode, program, timeout.as_secs());
    for a in args {
        job_text.push_str(a);
        job_text.push('\n');
    }
    std::fs::write(&job, &job_text).map_err(|e| format!("không ghi được job file service: {}", e))?;
    let _ = std::fs::remove_file(&out);
    let _ = std::fs::remove_file(&done);

    let exe = std::env::current_exe().map_err(|e| format!("không xác định được exe hiện tại: {}", e))?;
    let bin_path = format!(
        "{} --qsu-system-service {} {} {} {}",
        quote_arg(&exe.to_string_lossy()),
        quote_arg(&svc_name),
        quote_arg(&job.to_string_lossy()),
        quote_arg(&out.to_string_lossy()),
        quote_arg(&done.to_string_lossy())
    );
    log.line(&format!(
        "service SYSTEM tạm '{}': tạo + khởi động (binPath là chính exe này, xoá ngay sau job)",
        svc_name
    ));

    // Guard xoá service trong MỌI lối ra.
    struct SvcGuard {
        scm: winapi::um::winsvc::SC_HANDLE,
        svc: winapi::um::winsvc::SC_HANDLE,
    }
    impl Drop for SvcGuard {
        fn drop(&mut self) {
            unsafe {
                if !self.svc.is_null() {
                    // Dừng nếu còn chạy rồi xoá — không để lại service.
                    let mut st: winapi::um::winsvc::SERVICE_STATUS = std::mem::zeroed();
                    winapi::um::winsvc::ControlService(
                        self.svc,
                        winapi::um::winsvc::SERVICE_CONTROL_STOP,
                        &mut st,
                    );
                    winapi::um::winsvc::DeleteService(self.svc);
                    winapi::um::winsvc::CloseServiceHandle(self.svc);
                }
                if !self.scm.is_null() {
                    winapi::um::winsvc::CloseServiceHandle(self.scm);
                }
            }
        }
    }

    let result = (|| -> Result<Option<i32>, String> {
        unsafe {
            use winapi::um::winsvc::*;
            let scm = OpenSCManagerW(ptr::null(), ptr::null(), SC_MANAGER_CREATE_SERVICE);
            if scm.is_null() {
                return Err(format!("OpenSCManager thất bại (lỗi {})", GetLastError()));
            }
            let mut guard = SvcGuard { scm, svc: ptr::null_mut() };
            // Xoá service cùng tên sót từ lần chạy trước (nếu có).
            let wname = wide(&svc_name);
            let old = OpenServiceW(scm, wname.as_ptr(), SERVICE_ALL_ACCESS);
            if !old.is_null() {
                let mut st: SERVICE_STATUS = std::mem::zeroed();
                ControlService(old, SERVICE_CONTROL_STOP, &mut st);
                DeleteService(old);
                CloseServiceHandle(old);
                std::thread::sleep(std::time::Duration::from_millis(300));
            }
            let wbin = wide(&bin_path);
            let svc = CreateServiceW(
                scm,
                wname.as_ptr(),
                wname.as_ptr(),
                SERVICE_ALL_ACCESS,
                winapi::um::winnt::SERVICE_WIN32_OWN_PROCESS,
                winapi::um::winnt::SERVICE_DEMAND_START,
                winapi::um::winnt::SERVICE_ERROR_NORMAL,
                wbin.as_ptr(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null(),
                ptr::null(), // LocalSystem
                ptr::null(),
            );
            if svc.is_null() {
                return Err(format!("CreateService thất bại (lỗi {})", GetLastError()));
            }
            guard.svc = svc;
            if StartServiceW(svc, 0, ptr::null_mut()) == 0 {
                return Err(format!("StartService thất bại (lỗi {})", GetLastError()));
            }
            // Đọc output file tăng dần + chờ done file.
            let deadline = std::time::Instant::now() + timeout;
            let started = std::time::Instant::now();
            let mut last_heartbeat = std::time::Instant::now();
            let mut offset: u64 = 0;
            let mut pending: Vec<u8> = Vec::new();
            loop {
                if let Ok(mut f) = std::fs::File::open(&out) {
                    if f.seek(SeekFrom::Start(offset)).is_ok() {
                        let mut buf = Vec::new();
                        if let Ok(n) = f.read_to_end(&mut buf) {
                            if n > 0 {
                                offset += n as u64;
                                pending.extend_from_slice(&buf);
                                let mut start = 0usize;
                                let mut i = 0usize;
                                while i < pending.len() {
                                    if pending[i] == b'\r' || pending[i] == b'\n' {
                                        let seg = String::from_utf8_lossy(&pending[start..i]).into_owned();
                                        on_segment(&seg);
                                        if pending[i] == b'\r' && i + 1 < pending.len() && pending[i + 1] == b'\n' {
                                            i += 1;
                                        }
                                        i += 1;
                                        start = i;
                                    } else {
                                        i += 1;
                                    }
                                }
                                pending.drain(..start);
                            }
                        }
                    }
                }
                if let Ok(text) = std::fs::read_to_string(&done) {
                    if !pending.is_empty() {
                        let seg = String::from_utf8_lossy(&pending).into_owned();
                        on_segment(&seg);
                    }
                    let code = text.trim().parse::<i32>().ok();
                    log.line(&format!(
                        "service SYSTEM tạm '{}': job xong, mã {:?} — xoá service",
                        svc_name, code
                    ));
                    return Ok(code);
                }
                if last_heartbeat.elapsed() >= std::time::Duration::from_secs(5) {
                    last_heartbeat = std::time::Instant::now();
                    log.line(&format!(
                        "[Heartbeat] Đang chờ service SYSTEM chạy {}… đã {:.0}s (timeout {}s)",
                        if program.is_empty() { "probe" } else { program },
                        started.elapsed().as_secs_f32(),
                        timeout.as_secs()
                    ));
                }
                if std::time::Instant::now() >= deadline {
                    return Err(format!(
                        "service SYSTEM không xong trong {} giây — đã dừng + xoá service",
                        timeout.as_secs()
                    ));
                }
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
        }
    })();
    cleanup_files(&job, &out, &done);
    result
}

/// Probe đường SYSTEM: service tạm tự kiểm 5 quyền dưới LocalSystem.
/// Ok chỉ khi probe báo đủ 5/5.
fn probe_system_service(log: &Arc<Logger>) -> Result<(), String> {
    let mut lines: Vec<String> = Vec::new();
    let code = run_via_system_service(
        log,
        "probe",
        "",
        &[],
        std::time::Duration::from_secs(60),
        |seg| {
            let t = seg.trim();
            if !t.is_empty() {
                lines.push(t.to_string());
            }
        },
    )?;
    for l in &lines {
        log.line(&format!("  [SYSTEM probe] {}", l));
    }
    if code == Some(0) {
        Ok(())
    } else {
        Err(format!(
            "probe dưới SYSTEM trả mã {:?}: {}",
            code,
            lines.join(" | ")
        ))
    }
}

/// Chạy DISM theo đường đã chọn ở preflight. Direct = như cũ;
/// SystemService = qua service tạm, output stream về callback.
pub fn run_dism<F: FnMut(&str)>(
    log: &Arc<Logger>,
    route: DismRoute,
    dism: &str,
    args: &[&str],
    on_segment: F,
) -> std::io::Result<Option<i32>> {
    match route {
        DismRoute::Direct | DismRoute::DirectFallback => crate::cmd::run_streaming_progress(dism, args, on_segment),
        DismRoute::SystemService => {
            log.line("[Cơ chế] DISM chạy dưới SYSTEM qua service tạm (token hiện tại thiếu quyền).");
            run_via_system_service(
                log,
                "run",
                dism,
                args,
                std::time::Duration::from_secs(4 * 3600),
                on_segment,
            )
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))
        }
    }
}

/// (v0.7.62) Mọi lệnh cần quyền triển khai (bcdboot, bcdedit,
/// reagentc, diskpart thao tác phân vùng, format, reg load hive)
/// đi CÙNG đường với DISM: token đủ 5/5 chạy trực tiếp như cũ;
/// token bị tước (PhoenixPE 2/5 — bcdboot chết 1314
/// "Could not open the BCD template store" c0000061 dù DISM đã
/// bung xong qua SYSTEM) thì chạy qua service SYSTEM tạm.
/// Ngoài WinPE luôn trực tiếp (wizard Windows không đăng ký
/// service; exe wizard cũng không có handler service).
fn use_system_for_privileged(in_winpe: bool, route: DismRoute) -> bool {
    in_winpe && route == DismRoute::SystemService
}

pub fn run_privileged_logged(
    log: &Arc<Logger>,
    program: &str,
    args: &[&str],
) -> std::io::Result<crate::cmd::CmdOut> {
    run_privileged_logged_timeout(log, program, args, std::time::Duration::from_secs(1800))
}

pub fn run_privileged_logged_timeout(
    log: &Arc<Logger>,
    program: &str,
    args: &[&str],
    timeout: std::time::Duration,
) -> std::io::Result<crate::cmd::CmdOut> {
    if !running_in_winpe() {
        return crate::cmd::run_logged_timeout(log, program, args, timeout);
    }
    let route = match *DEPLOYMENT_ROUTE.lock().unwrap() {
        Some(r) => r,
        None => plan_dism_route(log)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?,
    };
    if !use_system_for_privileged(true, route) {
        return crate::cmd::run_logged_timeout(log, program, args, timeout);
    }
    log.line(&format!(
        "[Cơ chế] {} chạy dưới SYSTEM qua service tạm (token hiện tại thiếu quyền triển khai).",
        program
    ));
    log.line(&format!("$ {} {}", program, args.join(" ")));
    let mut lines: Vec<String> = Vec::new();
    let code = run_via_system_service(log, "run", program, args, timeout, |seg| {
        let t = seg.trim_end().to_string();
        if !t.trim().is_empty() {
            lines.push(t);
        }
    })
    .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
    for l in &lines {
        log.line(&format!("  | {}", l));
    }
    log.line(&format!("  -> exit {:?}", code));
    Ok(crate::cmd::CmdOut {
        code,
        stdout: lines.join("\n"),
        stderr: String::new(),
    })
}


/// (v0.7.64) Chạy TRỰC TIẾP token hiện tại, timeout cứng.
pub fn run_direct_logged_timeout(log: &Arc<Logger>, program: &str, args: &[&str], timeout: std::time::Duration) -> std::io::Result<crate::cmd::CmdOut> {
    crate::cmd::run_logged_timeout(log, program, args, timeout)
}

/// (v0.7.64) Ép đường SYSTEM service (WinPE), timeout ngắn +
/// kill thật ở cả service lẫn tiến trình con. Ngoài WinPE trực tiếp.
pub fn run_system_logged_timeout(log: &Arc<Logger>, program: &str, args: &[&str], timeout: std::time::Duration) -> std::io::Result<crate::cmd::CmdOut> {
    if !running_in_winpe() {
        return crate::cmd::run_logged_timeout(log, program, args, timeout);
    }
    log.line(&format!("[Cơ chế] {} chạy dưới SYSTEM qua service tạm (timeout {}s, kill thật khi quá hạn).", program, timeout.as_secs()));
    log.line(&format!("$ {} {}", program, args.join(" ")));
    let mut lines: Vec<String> = Vec::new();
    let code = run_via_system_service(log, "run", program, args, timeout, |seg| {
        let t = seg.trim_end().to_string();
        if !t.trim().is_empty() { lines.push(t); }
    }).map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
    for l in &lines { log.line(&format!("  | {}", l)); }
    log.line(&format!("  -> exit {:?}", code));
    Ok(crate::cmd::CmdOut { code, stdout: lines.join("\n"), stderr: String::new() })
}

static SVC_JOB: std::sync::Mutex<Option<(String, String, String)>> = std::sync::Mutex::new(None);
static SVC_STATUS_HANDLE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

unsafe extern "system" fn svc_ctrl_handler(
    _ctrl: DWORD,
    _event_type: DWORD,
    _event_data: *mut winapi::ctypes::c_void,
    _ctx: *mut winapi::ctypes::c_void,
) -> DWORD {
    0
}

fn svc_set_status(state: DWORD) {
    let h = SVC_STATUS_HANDLE.load(std::sync::atomic::Ordering::SeqCst);
    if h == 0 {
        return;
    }
    unsafe {
        let mut st: winapi::um::winsvc::SERVICE_STATUS = std::mem::zeroed();
        st.dwServiceType = winapi::um::winnt::SERVICE_WIN32_OWN_PROCESS;
        st.dwCurrentState = state;
        st.dwControlsAccepted = if state == winapi::um::winsvc::SERVICE_RUNNING {
            winapi::um::winsvc::SERVICE_ACCEPT_STOP
        } else {
            0
        };
        st.dwWaitHint = 5000;
        winapi::um::winsvc::SetServiceStatus(
            h as winapi::um::winsvc::SERVICE_STATUS_HANDLE,
            &mut st,
        );
    }
}

unsafe extern "system" fn svc_main(_argc: DWORD, _argv: *mut *mut u16) {
    let (name, job, out, done) = {
        let g = SVC_JOB.lock().unwrap();
        match g.as_ref() {
            Some((j, o, d)) => (String::new(), j.clone(), o.clone(), d.clone()),
            None => return,
        }
    };
    let _ = name;
    // Tên service lấy từ argv của SCM nếu có, không thì tên mặc định.
    let svc_name = if _argc > 0 && !_argv.is_null() && !(*_argv).is_null() {
        let mut len = 0usize;
        while *(*_argv).add(len) != 0 {
            len += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(*_argv, len))
    } else {
        "QsuDismTmp".to_string()
    };
    let wname = wide(&svc_name);
    let h = winapi::um::winsvc::RegisterServiceCtrlHandlerExW(
        wname.as_ptr(),
        Some(svc_ctrl_handler),
        ptr::null_mut(),
    );
    SVC_STATUS_HANDLE.store(h as usize, std::sync::atomic::Ordering::SeqCst);
    svc_set_status(winapi::um::winsvc::SERVICE_RUNNING);

    let code: i32 = (|| {
        let text = match std::fs::read_to_string(&job) {
            Ok(t) => t,
            Err(e) => {
                let _ = std::fs::write(&out, format!("không đọc được job file: {}\n", e));
                return 2;
            }
        };
        let mut lines = text.lines();
        let mode = lines.next().unwrap_or("").trim().to_string();
        let program = lines.next().unwrap_or("").trim().to_string();
        let job_timeout = lines.next().and_then(|v| v.trim().parse::<u64>().ok()).unwrap_or(120);
        let args: Vec<String> = lines.map(|s| s.to_string()).collect();
        if mode == "probe" {
            let log = Arc::new(Logger::new(std::path::PathBuf::from(&out), None));
            log.line(&format!("probe SYSTEM: {}", audit_token_privileges()));
            match check_dism_rights(&log) {
                Ok(()) => 0,
                Err(e) => {
                    log.line(&e);
                    1314
                }
            }
        } else {
            // Chạy DISM, ghi output thô (giữ \r tiến độ) ra out file.
            use std::io::Write as _;
            let out_file = std::sync::Mutex::new(
                std::fs::OpenOptions::new().create(true).append(true).open(&out).ok(),
            );
            let arg_refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
            // Bật quyền trong token SYSTEM trước khi DISM kế thừa.
            let log = Arc::new(Logger::new(std::path::PathBuf::from(&out), None));
            let _ = check_dism_rights(&log);
            match crate::cmd::run_streaming_progress_timeout(&program, &arg_refs, std::time::Duration::from_secs(job_timeout), |seg| {
                if let Ok(mut g) = out_file.lock() {
                    if let Some(f) = g.as_mut() {
                        let _ = writeln!(f, "{}", seg);
                        let _ = f.flush();
                    }
                }
            }) {
                Ok(Some(c)) => c,
                Ok(None) => 3,
                Err(e) => {
                    let _ = std::fs::write(&out, format!("không chạy được DISM dưới SYSTEM: {}\n", e));
                    4
                }
            }
        }
    })();
    let _ = std::fs::write(&done, format!("{}", code));
    svc_set_status(winapi::um::winsvc::SERVICE_STOPPED);
}

/// Gọi ĐẦU main của module WinPE + engine: nếu tiến trình này được
/// SCM khởi động làm service tạm thì chạy job rồi trả true (main
/// thoát ngay). Mở bình thường trả false.
pub fn maybe_run_system_service() -> bool {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 6 || args[1] != "--qsu-system-service" {
        return false;
    }
    // args: [exe, --qsu-system-service, name, job, out, done]
    *SVC_JOB.lock().unwrap() = Some((args[3].clone(), args[4].clone(), args[5].clone()));
    let wname = wide(&args[2]);
    unsafe {
        let table = [
            winapi::um::winsvc::SERVICE_TABLE_ENTRYW {
                lpServiceName: wname.as_ptr() as *mut u16,
                lpServiceProc: Some(svc_main),
            },
            winapi::um::winsvc::SERVICE_TABLE_ENTRYW {
                lpServiceName: ptr::null_mut(),
                lpServiceProc: None,
            },
        ];
        winapi::um::winsvc::StartServiceCtrlDispatcherW(table.as_ptr());
    }
    true
}

pub fn dism_apply_error(result: std::io::Result<Option<i32>>) -> String {
    match result {
        Ok(Some(code)) if code == 1314 || code as u32 == 0x80070522 => "DISM 1314 (0x80070522) — tiến trình thiếu quyền cần thiết. Ổ đích có thể đã bị định dạng. Không format lại để thử. Kiểm tra quyền WinPE và lưu nhật ký trước khi khởi động lại.".into(),
        Ok(Some(code)) => format!("DISM trả mã {} (0x{:08X}).", code, code as u32),
        Ok(None) => "DISM kết thúc mà không trả mã thoát.".into(),
        Err(e) => format!("Không chạy được DISM: {}", e),
    }
}

/// (v0.7.51) Kiểm toán CHỈ ĐỌC token của tiến trình hiện tại cho
/// 5 privilege DISM cần — trả một dòng tóm tắt dạng
/// "SeBackupPrivilege=VẮNG MẶT, ..., SeSecurityPrivilege=có
/// (đang bật)". Dùng chẩn đoán đường khởi động launcher →
/// module khi DISM báo Error 1314: launcher và module đều ghi
/// dòng này lúc khởi động, đối chiếu hai dòng là thấy token bị
/// tước privilege ở khâu nào (thực địa 08/12/2026 10:18: bản
/// .50 mở qua launcher bằng verb "open" VẪN 1314 với đúng mẫu
/// 2/5 như "runas", nên phải đo thay vì đoán tiếp).
pub fn audit_token_privileges() -> String {
    unsafe {
        let mut token: HANDLE = ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return format!(
                "token audit: không mở được token (lỗi {})",
                GetLastError()
            );
        }
        let current = current_token_privileges(token);
        CloseHandle(token);
        let mut parts = Vec::new();
        for name in DISM_PRIVILEGES.iter() {
            let wname = wide(name);
            let mut luid: winapi::um::winnt::LUID = std::mem::zeroed();
            if LookupPrivilegeValueW(ptr::null(), wname.as_ptr(), &mut luid) == 0 {
                parts.push(format!("{}=không tra được LUID", name));
                continue;
            }
            match current
                .iter()
                .find(|(lo, hi, _)| *lo == luid.LowPart && *hi == luid.HighPart)
            {
                None => parts.push(format!("{}=VẮNG MẶT", name)),
                Some((_, _, attrs)) => {
                    let state = if attrs & SE_PRIVILEGE_ENABLED != 0 {
                        "có (đang bật)"
                    } else {
                        "có (đang tắt)"
                    };
                    let removed = if attrs & SE_PRIVILEGE_REMOVED != 0 {
                        " [ĐÃ TƯỚC]"
                    } else {
                        ""
                    };
                    parts.push(format!("{}={} attrs=0x{:08X}{}", name, state, attrs, removed))
                }
            }
        }
        format!("token audit: {}", parts.join(", "))
    }
}

/// (v0.7.52) Đổi SID dạng nhị phân sang chuỗi "S-1-5-...".
fn sid_bytes_to_string(b: &[u8]) -> String {
    if b.len() < 8 {
        return String::new();
    }
    let rev = b[0];
    let count = b[1] as usize;
    let auth = (2..8).fold(0u64, |a, i| (a << 8) | b[i] as u64);
    let mut s = format!("S-{}-{}", rev, auth);
    for i in 0..count {
        let off = 8 + i * 4;
        if off + 4 > b.len() {
            break;
        }
        let v = u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]]);
        s.push_str(&format!("-{}", v));
    }
    s
}

/// (v0.7.52) Sao chép bytes của một SID từ con trỏ PSID.
unsafe fn copy_sid(sid: *const winapi::ctypes::c_void) -> Vec<u8> {
    if sid.is_null() {
        return Vec::new();
    }
    let p = sid as *const u8;
    let count = *p.add(1) as usize;
    let len = 8 + count * 4;
    std::slice::from_raw_parts(p, len).to_vec()
}

/// (v0.7.52) Một dòng danh tính token: user (SID + tên quen
/// thuộc nếu là SID hệ thống), loại elevation, mức integrity.
/// Đối chiếu dòng này giữa các đường khởi động (qua launcher /
/// mở trực tiếp / CMD) cho thấy token thuộc "giống" nào.
pub fn token_identity_line() -> String {
    unsafe {
        let mut token: HANDLE = ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return format!("token id: không mở được token (lỗi {})", GetLastError());
        }
        // User
        let mut needed: DWORD = 0;
        GetTokenInformation(token, TokenUser, ptr::null_mut(), 0, &mut needed);
        let mut ubuf = vec![0u8; needed.max(1) as usize];
        let user_sid = if needed > 0
            && GetTokenInformation(
                token,
                TokenUser,
                ubuf.as_mut_ptr() as *mut winapi::ctypes::c_void,
                needed,
                &mut needed,
            ) != 0
        {
            let tu = &*(ubuf.as_ptr() as *const TOKEN_USER);
            sid_bytes_to_string(&copy_sid(tu.User.Sid))
        } else {
            String::new()
        };
        let user_name = match user_sid.as_str() {
            "S-1-5-18" => "SYSTEM",
            "S-1-5-19" => "LOCAL SERVICE",
            "S-1-5-20" => "NETWORK SERVICE",
            _ if user_sid.ends_with("-500") => "Administrator (RID 500)",
            _ => "",
        };
        // Elevation type
        let mut etype: DWORD = 0;
        let mut ret: DWORD = 0;
        let et = if GetTokenInformation(
            token,
            TokenElevationType,
            &mut etype as *mut DWORD as *mut winapi::ctypes::c_void,
            4,
            &mut ret,
        ) != 0
        {
            match etype {
                1 => "Default",
                2 => "Full",
                3 => "Limited",
                _ => "?",
            }
        } else {
            "?"
        };
        // Integrity level
        let mut needed2: DWORD = 0;
        GetTokenInformation(token, TokenIntegrityLevel, ptr::null_mut(), 0, &mut needed2);
        let mut ibuf = vec![0u8; needed2.max(1) as usize];
        let il = if needed2 > 0
            && GetTokenInformation(
                token,
                TokenIntegrityLevel,
                ibuf.as_mut_ptr() as *mut winapi::ctypes::c_void,
                needed2,
                &mut needed2,
            ) != 0
        {
            let tml = &*(ibuf.as_ptr() as *const TOKEN_MANDATORY_LABEL);
            let b = copy_sid(tml.Label.Sid);
            if b.len() >= 8 {
                let count = b[1] as usize;
                let off = 8 + (count - 1) * 4;
                let v = u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]]);
                let name = match v {
                    0x0000 => "Untrusted",
                    0x1000 => "Low",
                    0x2000 => "Medium",
                    0x2100 => "Medium+",
                    0x3000 => "High",
                    0x4000 => "System",
                    0x5000 => "Protected",
                    _ => "?",
                };
                format!("{} (0x{:04X})", name, v)
            } else {
                "?".to_string()
            }
        } else {
            "?".to_string()
        };
        CloseHandle(token);
        format!(
            "token id: user={}{} [{}] elevationType={} integrity={}",
            if user_name.is_empty() { "" } else { user_name },
            if user_name.is_empty() { "" } else { " " },
            user_sid,
            et,
            il
        )
    }
}

/// (v0.7.52) Tiến trình cha của tiến trình hiện tại — cho thấy
/// tiến trình do AI mở (explorer.exe, launcher, menu của PE…)
/// trong log chẩn đoán đường khởi động.
pub fn parent_process_line() -> String {
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap.is_null() || snap as isize == -1 {
            return "parent: không chụp được danh sách tiến trình".to_string();
        }
        let me = GetCurrentProcessId();
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as DWORD;
        let mut parent_pid: DWORD = 0;
        let mut parent_name = String::new();
        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                if entry.th32ProcessID == me {
                    parent_pid = entry.th32ParentProcessID;
                }
                if entry.th32ProcessID == parent_pid && parent_pid != 0 {
                    parent_name = from_wide(&entry.szExeFile);
                }
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
        if parent_pid == 0 {
            "parent: không rõ".to_string()
        } else {
            format!("parent: {} (pid {})", parent_name, parent_pid)
        }
    }
}

/// Ghi dung lượng RAM vào log. DISM bung ảnh ESD lớn trong WinPE
/// chết với Error 14 "Not enough memory resources are available"
/// khi RAM máy ít và vùng scratch mặc định nằm trên ramdisk X:
/// (thực địa 2026-12-08, máy ảo RAM nhỏ) — có dòng này trong log
/// thì lần sau nhìn là thấy ngay nguyên nhân nhóm bộ nhớ.
pub fn log_memory(log: &Arc<Logger>) {
    unsafe {
        let mut ms: MEMORYSTATUSEX = std::mem::zeroed();
        ms.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as DWORD;
        if GlobalMemoryStatusEx(&mut ms) != 0 {
            let gb = |b: u64| b as f64 / 1_073_741_824.0;
            log.line(&format!(
                "RAM: tổng {:.1} GB, khả dụng {:.1} GB (đang dùng {}%)",
                gb(ms.ullTotalPhys),
                gb(ms.ullAvailPhys),
                ms.dwMemoryLoad
            ));
        } else {
            log.line("RAM: không đọc được (GlobalMemoryStatusEx lỗi)");
        }
    }
}

// ---------------------------------------------------------------------------
// Registry (chỉ đọc/ghi các khóa của chính bộ công cụ + đọc thông tin OS)
// ---------------------------------------------------------------------------
pub fn reg_get_sz(root: HKEY, subkey: &str, value: &str) -> Option<String> {
    unsafe {
        let sk = wide(subkey);
        let mut hkey: HKEY = ptr::null_mut();
        if RegOpenKeyExW(root, sk.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return None;
        }
        let name = wide(value);
        let mut buf = vec![0u16; 1024];
        let mut len: DWORD = (buf.len() * 2) as DWORD;
        let mut typ: DWORD = 0;
        let rc = RegQueryValueExW(
            hkey,
            name.as_ptr(),
            ptr::null_mut(),
            &mut typ,
            buf.as_mut_ptr() as *mut u8,
            &mut len,
        );
        RegCloseKey(hkey);
        if rc != 0 {
            return None;
        }
        let n = (len as usize / 2).min(buf.len());
        Some(from_wide(&buf[..n]).trim().to_string())
    }
}

pub fn reg_set_sz(root: HKEY, subkey: &str, value: &str, data: &str) -> bool {
    unsafe {
        let sk = wide(subkey);
        let mut hkey: HKEY = ptr::null_mut();
        let mut disp: DWORD = 0;
        if RegCreateKeyExW(
            root,
            sk.as_ptr(),
            0,
            ptr::null_mut(),
            0,
            KEY_WRITE,
            ptr::null_mut(),
            &mut hkey,
            &mut disp,
        ) != 0
        {
            return false;
        }
        let name = wide(value);
        let val = wide(data);
        let rc = RegSetValueExW(
            hkey,
            name.as_ptr(),
            0,
            REG_SZ,
            val.as_ptr() as *const u8,
            (val.len() * 2) as DWORD,
        );
        RegCloseKey(hkey);
        rc == 0
    }
}

pub fn reg_delete_value(root: HKEY, subkey: &str, value: &str) -> bool {
    unsafe {
        let sk = wide(subkey);
        let mut hkey: HKEY = ptr::null_mut();
        if RegOpenKeyExW(root, sk.as_ptr(), 0, KEY_WRITE, &mut hkey) != 0 {
            return false;
        }
        let name = wide(value);
        let rc = RegDeleteValueW(hkey, name.as_ptr());
        RegCloseKey(hkey);
        rc == 0
    }
}

pub fn hklm() -> HKEY {
    HKEY_LOCAL_MACHINE
}

// ---------------------------------------------------------------------------
// Thông tin OS hiện tại
// ---------------------------------------------------------------------------
#[derive(Debug, Clone, Default)]
pub struct OsInfo {
    pub product_name: String,
    pub edition_id: String,
    pub build: u32,
    pub display_version: String,
}

pub fn os_info() -> OsInfo {
    let key = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion";
    let mut info = OsInfo {
        product_name: reg_get_sz(hklm(), key, "ProductName").unwrap_or_default(),
        edition_id: reg_get_sz(hklm(), key, "EditionID").unwrap_or_default(),
        build: reg_get_sz(hklm(), key, "CurrentBuildNumber")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0),
        display_version: reg_get_sz(hklm(), key, "DisplayVersion").unwrap_or_default(),
    };
    if info.build >= 22000 && info.product_name.starts_with("Windows 10") {
        info.product_name = info.product_name.replacen("Windows 10", "Windows 11", 1);
    }
    info
}

pub fn computer_name() -> String {
    std::env::var("COMPUTERNAME").unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Boot mode + kiểu phân vùng đĩa hệ thống
// ---------------------------------------------------------------------------
/// UEFI nếu firmware cho gọi GetFirmwareEnvironmentVariableW; trên máy
/// BIOS thuần tuý API này trả ERROR_INVALID_FUNCTION.
pub fn firmware_is_uefi() -> bool {
    unsafe {
        let name = wide("");
        let guid = wide("{00000000-0000-0000-0000-000000000000}");
        let mut buf = [0u8; 1];
        let rc = GetFirmwareEnvironmentVariableW(
            name.as_ptr(),
            guid.as_ptr(),
            buf.as_mut_ptr() as *mut winapi::ctypes::c_void,
            0,
        );
        !(rc == 0 && GetLastError() == 1) // 1 = ERROR_INVALID_FUNCTION -> Legacy BIOS
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PartitionStyle {
    Gpt,
    Mbr,
    Unknown,
}

/// Kiểu phân vùng của PhysicalDriveN (0 = đĩa hệ thống thông thường).
pub fn disk_partition_style(drive_number: u32) -> PartitionStyle {
    unsafe {
        let path = wide(&format!("\\\\.\\PhysicalDrive{}", drive_number));
        let handle = winapi::um::fileapi::CreateFileW(
            path.as_ptr(),
            0, // chỉ cần metadata
            3, // FILE_SHARE_READ | FILE_SHARE_WRITE
            ptr::null_mut(),
            winapi::um::fileapi::OPEN_EXISTING,
            0,
            ptr::null_mut(),
        );
        if handle == winapi::um::handleapi::INVALID_HANDLE_VALUE {
            return PartitionStyle::Unknown;
        }
        // DRIVE_LAYOUT_INFORMATION_EX bắt đầu bằng PartitionStyle (DWORD).
        // IOCTL này đòi buffer đủ chứa TOÀN BỘ layout (mọi phân vùng),
        // nên phải cấp buffer lớn — buffer nhỏ khiến lệnh thất bại trên
        // hầu hết đĩa thật (nhiều phân vùng) và trả về Unknown oan.
        let mut buf = vec![0u8; 65536];
        let mut returned: DWORD = 0;
        let ok = DeviceIoControl(
            handle,
            IOCTL_DISK_GET_DRIVE_LAYOUT_EX,
            ptr::null_mut(),
            0,
            buf.as_mut_ptr() as *mut winapi::ctypes::c_void,
            buf.len() as DWORD,
            &mut returned,
            ptr::null_mut(),
        );
        CloseHandle(handle);
        if ok == 0 || returned < 4 {
            return PartitionStyle::Unknown;
        }
        match u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]) {
            1 => PartitionStyle::Gpt,
            0 => PartitionStyle::Mbr,
            _ => PartitionStyle::Unknown,
        }
    }
}

// ---------------------------------------------------------------------------
// Nguồn điện
// ---------------------------------------------------------------------------
#[derive(Debug, Clone, Copy)]
pub struct PowerStatus {
    pub ac_online: bool,
    pub has_battery: bool,
    pub percent: u8, // 255 = không rõ
}

pub fn power_status() -> PowerStatus {
    unsafe {
        let mut st: SYSTEM_POWER_STATUS = std::mem::zeroed();
        if GetSystemPowerStatus(&mut st) == 0 {
            return PowerStatus { ac_online: true, has_battery: false, percent: 255 };
        }
        PowerStatus {
            ac_online: st.ACLineStatus == 1,
            // BatteryFlag 128 = không có pin hệ thống
            has_battery: st.BatteryFlag != 128 && st.BatteryFlag != 255,
            percent: st.BatteryLifePercent,
        }
    }
}

// ---------------------------------------------------------------------------
// Ổ đĩa / phân vùng
// ---------------------------------------------------------------------------
#[derive(Debug, Clone)]
pub struct DriveInfo {
    pub letter: char,
    pub label: String,
    pub serial: u32,
    pub total: u64,
    pub free: u64,
}

pub fn list_fixed_drives() -> Vec<DriveInfo> {
    unsafe {
        let mut buf = vec![0u16; 512];
        let n = GetLogicalDriveStringsW(buf.len() as DWORD, buf.as_mut_ptr());
        if n == 0 {
            return Vec::new();
        }
        let mut drives = Vec::new();
        let mut i = 0usize;
        while i < buf.len() && buf[i] != 0 {
            let start = i;
            while i < buf.len() && buf[i] != 0 {
                i += 1;
            }
            let root = from_wide(&buf[start..i]);
            i += 1; // qua ký tự NUL ngăn cách
            if root.len() < 2 {
                continue;
            }
            let root_w = wide(&root);
            if GetDriveTypeW(root_w.as_ptr()) != DRIVE_FIXED {
                continue;
            }
            let letter = root.chars().next().unwrap_or('?');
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
                continue;
            }
            let mut free: u64 = 0;
            let mut total: u64 = 0;
            GetDiskFreeSpaceExW(
                root_w.as_ptr(),
                &mut free as *mut u64 as *mut _,
                &mut total as *mut u64 as *mut _,
                ptr::null_mut(),
            );
            drives.push(DriveInfo {
                letter,
                label: from_wide(&label_buf),
                serial,
                total,
                free,
            });
        }
        drives
    }
}

pub fn os_drive_letter() -> char {
    let mut buf = vec![0u16; 260];
    unsafe {
        let n = winapi::um::sysinfoapi::GetWindowsDirectoryW(buf.as_mut_ptr(), buf.len() as DWORD);
        if n > 0 {
            let s = from_wide(&buf);
            if let Some(c) = s.chars().next() {
                return c.to_ascii_uppercase();
            }
        }
    }
    'C'
}

/// Đang chạy trong WinPE (Windows Preinstallation Environment) hay
/// không (v0.7.37). Tín hiệu dùng: khoá registry
/// `HKLM\SYSTEM\CurrentControlSet\Control\MiniNT` — khoá này do chính
/// nhân WinPE tạo khi nạp registry hệ thống của ảnh boot, KHÔNG tồn
/// tại trên bất kỳ bản Windows đã cài nào (kể cả khi boot vào WinRE
/// của máy thật thì cũng đúng là môi trường tiền cài đặt). Đây là
/// dấu hiệu chuẩn mà các công cụ triển khai dùng để phân biệt WinPE
/// với Windows thật. KHÔNG dùng heuristic ký tự ổ X:: ổ hệ thống
/// của WinPE thường là X: nhưng có thể bị ánh xạ khác, và ngược lại
/// một bản Windows thật vẫn có thể nằm trên ổ X: — cả hai chiều đều
/// có thể sai, trong khi khoá MiniNT thì không.
pub fn running_in_winpe() -> bool {
    unsafe {
        let sk = wide("SYSTEM\\CurrentControlSet\\Control\\MiniNT");
        let mut hkey: HKEY = ptr::null_mut();
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, sk.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return false;
        }
        RegCloseKey(hkey);
        true
    }
}

/// Kiểm tra key OEM (bảng MSDM trong ACPI firmware) — chỉ trả Có/Không,
/// không đọc/không ghi lại giá trị key.
pub fn oem_key_present() -> bool {
    fn sig(s: &str) -> u32 {
        let b = s.as_bytes();
        (b[0] as u32) | ((b[1] as u32) << 8) | ((b[2] as u32) << 16) | ((b[3] as u32) << 24)
    }
    unsafe {
        let size = winapi::um::sysinfoapi::GetSystemFirmwareTable(
            sig("ACPI"),
            sig("MSDM"),
            ptr::null_mut(),
            0,
        );
        size > 0
    }
}

pub fn format_gb(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / 1_073_741_824.0)
}

pub const TRUE_: i32 = TRUE;
pub const FALSE_: i32 = FALSE;

#[cfg(test)]
mod dism_preflight_tests {
    use super::*;

    #[test]
    fn missing_rights_are_named() {
        assert!(missing_dism_rights(|_| true).is_empty());
        assert_eq!(missing_dism_rights(|_| false).len(), DISM_PRIVILEGES.len());
        assert_eq!(missing_dism_rights(|p| !matches!(p, "SeBackupPrivilege" | "SeRestorePrivilege" | "SeTakeOwnershipPrivilege")),
            vec!["SeBackupPrivilege", "SeRestorePrivilege", "SeTakeOwnershipPrivilege"]);
    }

    #[test]
    fn heal_never_triggers_outside_winpe() {
        // Windows thường: token user/admin thiếu quyền DISM cũng
        // không tự chữa — mở thẳng UI (lỗi .55 mở launcher tự out).
        assert_eq!(heal_decision(false, false, false), HealDecision::SkipNotWinPe);
        assert_eq!(heal_decision(false, true, false), HealDecision::SkipNotWinPe);
    }

    #[test]
    fn heal_relaunched_copy_always_shows_ui() {
        assert_eq!(heal_decision(true, true, false), HealDecision::RelaunchedCopy);
        assert_eq!(heal_decision(true, true, true), HealDecision::RelaunchedCopy);
        assert_eq!(heal_decision(true, false, true), HealDecision::SkipRightsOk);
        assert_eq!(heal_decision(true, false, false), HealDecision::TryRelaunch);
    }

    #[test]
    fn diagnose_both_forms_of_1314() {
        for code in [1314, 0x80070522u32 as i32] {
            let msg = dism_apply_error(Ok(Some(code)));
            assert!(msg.contains("1314") && !msg.contains("Some"));
        }
        assert!(dism_apply_error(Ok(Some(14))).contains("0x0000000E"));
        assert!(dism_apply_error(Err(std::io::Error::other("fixture"))).contains("fixture"));
    }
}
