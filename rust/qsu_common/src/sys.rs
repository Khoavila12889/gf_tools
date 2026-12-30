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
        let msg = format!("{}. Chưa bật được {}. Có nguy cơ lỗi 1314. Dùng WinPE chuẩn có đủ quyền triển khai Windows.", status, missing.join(", "));
        log.line(&msg);
        Err(msg)
    }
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
    fn diagnose_both_forms_of_1314() {
        for code in [1314, 0x80070522u32 as i32] {
            let msg = dism_apply_error(Ok(Some(code)));
            assert!(msg.contains("1314") && !msg.contains("Some"));
        }
        assert!(dism_apply_error(Ok(Some(14))).contains("0x0000000E"));
        assert!(dism_apply_error(Err(std::io::Error::other("fixture"))).contains("fixture"));
    }
}
