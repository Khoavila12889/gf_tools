//! Đường vào sau cài (v0.7.30) — cơ chế "vào lại máy khách
//! sau khi cài mới" cho ca cài mà kỹ thuật viên KHÔNG có mặt
//! cạnh máy: engine sinh một script duy nhất `Reentry.cmd`
//! vào `ProgramData\QSU` của Windows mới và nối một dòng
//! `call` vào `SetupComplete.cmd` (cùng bề mặt hợp nhất với
//! khối Wi-Fi và hồ sơ Core — KHÔNG thay thế chúng), để ở cuối
//! giai đoạn setup (tài khoản SYSTEM) script:
//!   1. Bật Remote Desktop (giữ nguyên NLA) + mở nhóm tường
//!      lửa Remote Desktop — CHỈ khi wizard đã xác nhận bản
//!      Windows đích hỗ trợ RDP host và tài khoản admin có
//!      mật khẩu (cờ `reentry_rdp` trong stage.json).
//!   2. Cài Tailscale im lặng từ thư mục `custom` đã được đưa
//!      vào ProgramData\QSU của Windows mới, rồi chạy
//!      `tailscale up --authkey ... --hostname <tên máy>` —
//!      CHỈ khi có auth key (cờ `reentry_tailscale`).
//!   3. Ghi hai dòng trạng thái vào báo cáo hoàn tất trên ổ
//!      Data (và một bản trong ProgramData\QSU).
//!   4. TỰ XOÁ chính nó (script chứa auth key) dù các bước
//!      trên thành công hay thất bại.
//!
//! BÍ MẬT: auth key Tailscale KHÔNG nằm trong stage.json,
//! KHÔNG vào log, KHÔNG vào báo cáo. Wizard ghi key vào file
//! riêng `reentry.key` trong thư mục staging; engine đọc
//! file đó khi áp image, nhúng key DUY NHẤT vào script này
//! rồi xoá file staging (ghi đè rỗng trước khi xoá — cùng
//! cách xử lý file Wi-Fi XML chứa mật khẩu). Mật khẩu admin
//! không liên quan tới module này (đi đường unattend như cũ).
//!
//! Mọi lỗi trong các bước RDP/Tailscale chỉ được ghi nhận
//! vào báo cáo trạng thái — KHÔNG được làm hỏng quá trình
//! cài: script luôn kết thúc bình thường và tự xoá.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::log::Logger;

/// Tên file chứa auth key trong thư mục staging (wizard ghi,
/// engine đọc một lần rồi xoá). File này không bao giờ được
/// chép nguyên trạng vào Windows mới — key chỉ được nhúng
/// vào script Reentry.cmd.
pub const KEY_FILE_NAME: &str = "reentry.key";
/// Tên script trong ProgramData\QSU của Windows mới.
pub const SCRIPT_FILE_NAME: &str = "Reentry.cmd";
/// Tên file báo cáo trạng thái (bản trên ổ Data lẫn bản
/// trong ProgramData\QSU của Windows mới).
pub const REPORT_FILE_NAME: &str = "ReentryReport.txt";

/// Auth key Tailscale hợp lệ để nhúng an toàn vào script
/// batch: không rỗng, tối đa 512 ký tự, chỉ gồm chữ/số và
/// `-_.:` (định dạng tskey-auth-... / tskey-client-...).
/// Mọi ký tự điều khiển của cmd (% & | < > ^ " ' khoảng
/// trắng, xuống dòng) đều bị loại — key không đạt thì engine
/// bỏ qua Tailscale thay vì sinh script nguy hiểm.
pub fn valid_auth_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 512
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':'))
}

/// Tên máy đưa vào `--hostname` của Tailscale: chỉ giữ
/// chữ/số và dấu gạch ngang, tối đa 63 ký tự; rỗng sau khi
/// lọc thì dùng tên dự phòng. (Tên máy wizard đặt đã qua
/// kiểm tra riêng; hàm này chỉ là lớp phòng thủ cuối.)
pub fn sanitize_hostname(name: &str) -> String {
    let mut out: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect();
    while out.contains("--") {
        out = out.replace("--", "-");
    }
    let out: String = out.trim_matches('-').chars().take(63).collect();
    if out.is_empty() {
        "QSU-PC".to_string()
    } else {
        out
    }
}

/// Tên thư mục log trên ổ Data đưa vào script (ở tầng
/// settings đã qua `valid_folder_name`): lọc lại mọi ký tự
/// có thể phá cú pháp batch cho chắc chắn.
fn sanitize_folder(name: &str) -> String {
    let out: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        .collect();
    if out.is_empty() {
        "QSU-Logs".to_string()
    } else {
        out
    }
}

/// Sinh nội dung `Reentry.cmd` (xuống dòng CRLF cho cmd.exe).
/// `rdp` — có bật Remote Desktop hay không; `tailscale_key`
/// — auth key đã qua `valid_auth_key` (None = bỏ Tailscale);
/// `hostname` — tên máy wizard đặt (đi qua sanitize);
/// `logs_folder` — tên thư mục log trên ổ Data để thả báo
/// cáo. Script KHÔNG in auth key ra màn hình/log: mọi lệnh
/// đều nuốt output, báo cáo chỉ chứa hai dòng trạng thái.
pub fn build_script(
    rdp: bool,
    tailscale_key: Option<&str>,
    hostname: &str,
    logs_folder: &str,
) -> String {
    let host = sanitize_hostname(hostname);
    let logs = sanitize_folder(logs_folder);
    let mut l: Vec<String> = Vec::new();
    l.push("@echo off".to_string());
    l.push("rem QSU - Duong vao sau cai (v0.7.30). Script chay mot lan o cuoi setup (SYSTEM),".to_string());
    l.push("rem ghi bao cao trang thai roi TU XOA chinh no (script co the chua auth key Tailscale).".to_string());
    l.push("setlocal EnableExtensions".to_string());
    l.push(format!("set \"QSU_HOST={}\"", host));
    l.push("set \"RDP_STATUS=khong ap dung (wizard khong cho phep: ban Home hoac mat khau admin trong)\"".to_string());
    l.push("set \"TS_STATUS=khong ap dung (khong co auth key)\"".to_string());
    if rdp {
        l.push("rem --- 1. Bat Remote Desktop (giu nguyen NLA) + nhom tuong lua + dich vu ---".to_string());
        l.push("reg add \"HKLM\\SYSTEM\\CurrentControlSet\\Control\\Terminal Server\" /v fDenyTSConnections /t REG_DWORD /d 0 /f >nul 2>&1".to_string());
        l.push("reg add \"HKLM\\SYSTEM\\CurrentControlSet\\Control\\Terminal Server\\WinStations\\RDP-Tcp\" /v UserAuthentication /t REG_DWORD /d 1 /f >nul 2>&1".to_string());
        l.push("sc config TermService start= auto >nul 2>&1".to_string());
        l.push("powershell -NoProfile -ExecutionPolicy Bypass -Command \"Enable-NetFirewallRule -Name 'RemoteDesktop*' -ErrorAction SilentlyContinue\" >nul 2>&1".to_string());
        l.push("net start TermService >nul 2>&1".to_string());
        l.push("set \"RDP_STATUS=da bat Remote Desktop (NLA giu nguyen, nhom tuong lua Remote Desktop da mo)\"".to_string());
    }
    if let Some(key) = tailscale_key {
        l.push("rem --- 2. Cai Tailscale tu ProgramData\\QSU\\custom (neu co bo cai) + join tailnet ---".to_string());
        l.push("set \"TS_EXE=%ProgramFiles%\\Tailscale\\tailscale.exe\"".to_string());
        l.push("if not exist \"%TS_EXE%\" (".to_string());
        l.push("  for %%F in (\"%ProgramData%\\QSU\\custom\\*tailscale*.msi\") do msiexec /i \"%%~fF\" /quiet /norestart >nul 2>&1".to_string());
        l.push(")".to_string());
        l.push("if not exist \"%TS_EXE%\" (".to_string());
        l.push("  for %%F in (\"%ProgramData%\\QSU\\custom\\*tailscale*.exe\") do \"%%~fF\" /quiet >nul 2>&1".to_string());
        l.push(")".to_string());
        l.push("if exist \"%TS_EXE%\" (".to_string());
        l.push("  sc config Tailscale start= auto >nul 2>&1".to_string());
        l.push("  net start Tailscale >nul 2>&1".to_string());
        l.push("  set \"TS_OK=\"".to_string());
        l.push("  for /l %%I in (1,1,10) do (".to_string());
        l.push("    if not defined TS_OK (".to_string());
        l.push(format!(
            "      \"%TS_EXE%\" up --authkey {} --hostname %QSU_HOST% --unattended >nul 2>&1 && set \"TS_OK=1\"",
            key
        ));
        l.push("      if not defined TS_OK ping -n 11 127.0.0.1 >nul 2>&1".to_string());
        l.push("    )".to_string());
        l.push("  )".to_string());
        l.push("  if defined TS_OK (set \"TS_STATUS=da join tailnet voi ten may %QSU_HOST%\") else (set \"TS_STATUS=JOIN THAT BAI - kiem tra auth key con han va mang Internet\")".to_string());
        l.push(") else (".to_string());
        l.push("  set \"TS_STATUS=bo qua - khong tim thay bo cai Tailscale trong ProgramData\\QSU\\custom\"".to_string());
        l.push(")".to_string());
    }
    l.push("rem --- 3. Bao cao trang thai: mot ban trong ProgramData\\QSU, mot ban tren o Data ---".to_string());
    l.push(format!(
        "> \"%ProgramData%\\QSU\\{}\" echo [QSU] Duong vao sau cai (v0.7.30) - may %QSU_HOST%",
        REPORT_FILE_NAME
    ));
    l.push(format!(
        ">> \"%ProgramData%\\QSU\\{}\" echo RDP: %RDP_STATUS%",
        REPORT_FILE_NAME
    ));
    l.push(format!(
        ">> \"%ProgramData%\\QSU\\{}\" echo Tailscale: %TS_STATUS%",
        REPORT_FILE_NAME
    ));
    l.push("for %%D in (C D E F G H I J K L M N O P Q R S T U V W X Y Z) do (".to_string());
    l.push("  if exist \"%%D:\\.qsu_data_drive\" (".to_string());
    l.push(format!(
        "    if not exist \"%%D:\\{}\" mkdir \"%%D:\\{}\" >nul 2>&1",
        logs, logs
    ));
    l.push(format!(
        "    >> \"%%D:\\{}\\{}\" echo [QSU] Duong vao sau cai (v0.7.30) - may %QSU_HOST%",
        logs, REPORT_FILE_NAME
    ));
    l.push(format!(
        "    >> \"%%D:\\{}\\{}\" echo RDP: %RDP_STATUS%",
        logs, REPORT_FILE_NAME
    ));
    l.push(format!(
        "    >> \"%%D:\\{}\\{}\" echo Tailscale: %TS_STATUS%",
        logs, REPORT_FILE_NAME
    ));
    l.push("  )".to_string());
    l.push(")".to_string());
    l.push("rem --- 4. Tu xoa (script chua auth key) du cac buoc tren thanh cong hay that bai ---".to_string());
    l.push("del /f /q \"%~f0\" >nul 2>&1".to_string());
    l.push("exit /b 0".to_string());
    let mut s = l.join("\r\n");
    s.push_str("\r\n");
    s
}

/// Ghi script vào `<os_root>\ProgramData\QSU\Reentry.cmd`
/// của Windows mới (offline, từ WinPE) và siết ACL chỉ còn
/// SYSTEM + Administrators (script chứa auth key) — cùng
/// mẫu với file Telegram của cơ chế hậu cài. Việc đăng ký
/// chạy thuộc về engine (nối dòng `call` vào SetupComplete
/// bằng `wifi::append_setup_complete_lines`).
pub fn write_script_to_windows(
    log: &Arc<Logger>,
    os_root: &Path,
    script: &str,
) -> std::io::Result<PathBuf> {
    let dir = os_root.join("ProgramData").join("QSU");
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(SCRIPT_FILE_NAME);
    std::fs::write(&path, script)?;
    let ps = format!(
        "$ErrorActionPreference='SilentlyContinue'; $p='{}'; icacls $p /inheritance:r /grant:r 'SYSTEM:(F)' 'Administrators:(F)' | Out-Null",
        path.display().to_string().replace('\'', "''")
    );
    let _ = crate::cmd::run_capture(
        "powershell",
        &["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps],
    );
    log.line("[Cơ chế] Đường vào sau cài (v0.7.30): đã ghi Reentry.cmd vào ProgramData\\QSU của Windows mới (ACL chỉ SYSTEM + Administrators).");
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_validation() {
        assert!(valid_auth_key("tskey-auth-k1AbC23-xYz"));
        assert!(valid_auth_key("tskey-client-abc123:def456"));
        assert!(!valid_auth_key(""));
        assert!(!valid_auth_key("key with space"));
        assert!(!valid_auth_key("a&b"));
        assert!(!valid_auth_key("a%b"));
        assert!(!valid_auth_key("a\"b"));
        assert!(!valid_auth_key("a\nb"));
    }

    #[test]
    fn hostname_sanitized() {
        assert_eq!(sanitize_hostname("DESKTOP-ABC"), "DESKTOP-ABC");
        assert_eq!(sanitize_hostname("MAY 01"), "MAY-01");
        assert_eq!(sanitize_hostname(""), "QSU-PC");
    }

    #[test]
    fn script_full() {
        let s = build_script(true, Some("tskey-auth-TESTKEY123"), "DESKTOP-ABC", "QSU-Logs");
        assert!(s.contains("fDenyTSConnections"));
        assert!(s.contains("UserAuthentication"));
        assert!(s.contains("--authkey tskey-auth-TESTKEY123"));
        assert!(s.contains("--hostname %QSU_HOST%"));
        assert!(s.contains("DESKTOP-ABC"));
        assert!(s.contains("del /f /q \"%~f0\""));
        assert!(s.contains(REPORT_FILE_NAME));
        assert!(s.contains(".qsu_data_drive"));
    }

    #[test]
    fn script_minimal() {
        let s = build_script(false, None, "MAY 01", "QSU-Logs");
        assert!(!s.contains("--authkey"));
        assert!(!s.contains("fDenyTSConnections"));
        assert!(s.contains("MAY-01"));
        // Dù không áp dụng bước nào, script vẫn ghi báo cáo
        // và tự xoá.
        assert!(s.contains(REPORT_FILE_NAME));
        assert!(s.contains("del /f /q \"%~f0\""));
    }
}
