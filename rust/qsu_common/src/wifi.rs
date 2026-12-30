//! wifi — Sao lưu hồ sơ Wi-Fi từ Windows đang chạy vào staging và
//! khôi phục tự động sang Windows mới (v0.7.29).
//!
//! Nguyên tắc an toàn:
//! - Đọc danh sách hồ sơ từ thư mục `C:\ProgramData\Microsoft\Wlansvc\Profiles\Interfaces`
//!   (lấy thẻ `<name>` trong XML — KHÔNG phụ thuộc ngôn ngữ hiển thị Windows);
//!   chỉ khi thư mục không đọc được mới dự phòng bằng `netsh wlan show profiles`.
//! - Dò mạng Wi-Fi đang kết nối (active SSID) bằng cách đối chiếu output của
//!   `netsh wlan show interfaces` với danh sách tên hồ sơ đã lưu trên máy —
//!   không phụ thuộc nhãn bản địa hoá.
//! - Tuyệt đối KHÔNG ghi mật khẩu Wi-Fi vào log hay `stage.json`.
//! - File XML xuất ra (`key=clear`) khi chép vào bản Windows mới tại
//!   `C:\ProgramData\QSU\WifiProfiles` được khoá ACL chỉ cho SYSTEM và
//!   Administrators, bản trong `QSU-Stage` trên ổ Data được xoá ngay trong
//!   WinPE, và bản trong `ProgramData\QSU\WifiProfiles` tự xoá ngay sau khi
//!   `SetupComplete.cmd` (hoặc `PostInstall.ps1`) nạp xong.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::cmd;
use crate::log::Logger;

/// Tên thư mục con chứa các file XML hồ sơ Wi-Fi trong staging và
/// trong `ProgramData\QSU` của bản Windows mới.
pub const WIFI_PROFILES_FOLDER: &str = "WifiProfiles";
/// File lưu tên SSID đang kết nối trước khi cài lại Windows (chỉ chứa
/// tên SSID, không chứa mật khẩu).
pub const ACTIVE_SSID_FILE: &str = "active_ssid.txt";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WifiProfileInfo {
    pub name: String,
    pub xml_path: PathBuf,
}

pub fn xml_unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// Lấy nội dung thẻ XML đầu tiên có tên cho trước (không namespace).
pub fn xml_tag_text(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{}>", tag);
    let close = format!("</{}>", tag);
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&close)? + start;
    Some(xml_unescape(xml[start..end].trim()))
}

/// Liệt kê hồ sơ từ thư mục Wlansvc (nguồn chính, không phụ thuộc ngôn ngữ).
pub fn list_profiles_from_wlansvc() -> Vec<WifiProfileInfo> {
    let base = PathBuf::from(r"C:\ProgramData\Microsoft\Wlansvc\Profiles\Interfaces");
    let mut out = Vec::new();
    if let Ok(ifaces) = std::fs::read_dir(&base) {
        for iface in ifaces.flatten() {
            let dir = iface.path();
            if !dir.is_dir() {
                continue;
            }
            if let Ok(files) = std::fs::read_dir(&dir) {
                for f in files.flatten() {
                    let p = f.path();
                    let is_xml = p
                        .extension()
                        .map(|e| e.eq_ignore_ascii_case("xml"))
                        .unwrap_or(false);
                    if !is_xml {
                        continue;
                    }
                    if let Ok(content) = std::fs::read_to_string(&p) {
                        if let Some(name) = xml_tag_text(&content, "name") {
                            if !name.is_empty() {
                                out.push(WifiProfileInfo { name, xml_path: p });
                            }
                        }
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out.dedup_by(|a, b| a.name == b.name);
    out
}

/// Dự phòng: phân tích `netsh wlan show profiles` (lấy phần sau " : ").
pub fn list_profiles_from_netsh() -> Vec<WifiProfileInfo> {
    let mut out = Vec::new();
    if let Ok(res) = cmd::run_capture("netsh.exe", &["wlan", "show", "profiles"]) {
        for line in res.stdout.lines() {
            if let Some(pos) = line.find(" : ") {
                let name = line[pos + 3..].trim().to_string();
                if !name.is_empty()
                    && name != "<None>"
                    && !out.iter().any(|p: &WifiProfileInfo| p.name == name)
                {
                    out.push(WifiProfileInfo {
                        name,
                        xml_path: PathBuf::new(),
                    });
                }
            }
        }
    }
    out
}

/// Liệt kê toàn bộ hồ sơ Wi-Fi đã lưu trên máy hiện tại.
pub fn list_saved_profiles() -> Vec<WifiProfileInfo> {
    let v = list_profiles_from_wlansvc();
    if v.is_empty() {
        list_profiles_from_netsh()
    } else {
        v
    }
}

/// Xác định SSID của mạng Wi-Fi đang kết nối từ output của
/// `netsh wlan show interfaces` bằng cách đối chiếu giá trị sau dấu ":"
/// với danh sách các hồ sơ đã lưu `known_profiles` (hoặc dòng có nhãn
/// `SSID` không phải `BSSID`). Cách này hoàn toàn không phụ thuộc ngôn
/// ngữ Windows.
pub fn parse_active_ssid_from_interfaces(
    stdout: &str,
    known_profiles: &[WifiProfileInfo],
) -> Option<String> {
    // Ưu tiên 1: dòng có nhãn "SSID" (không phải "BSSID") khớp với một
    // hồ sơ đã lưu, hoặc dòng bất kỳ có phần sau " : " trùng khít tên
    // một hồ sơ đã lưu.
    for line in stdout.lines() {
        if let Some(pos) = line.find(':') {
            let key = line[..pos].trim();
            let val = line[pos + 1..].trim();
            if val.is_empty() {
                continue;
            }
            let key_upper = key.to_ascii_uppercase();
            if key_upper == "SSID" && !val.eq_ignore_ascii_case("<None>") {
                return Some(val.to_string());
            }
        }
    }
    for line in stdout.lines() {
        if let Some(pos) = line.find(':') {
            let val = line[pos + 1..].trim();
            if !val.is_empty() && known_profiles.iter().any(|p| p.name == val) {
                return Some(val.to_string());
            }
        }
    }
    None
}

/// Dò SSID của mạng Wi-Fi đang kết nối trên máy hiện tại (nếu có).
pub fn detect_active_ssid(known_profiles: &[WifiProfileInfo]) -> Option<String> {
    let res = cmd::run_capture("netsh.exe", &["wlan", "show", "interfaces"]).ok()?;
    if res.code != Some(0) {
        return None;
    }
    parse_active_ssid_from_interfaces(&res.stdout, known_profiles)
}

/// Sao lưu toàn bộ hồ sơ Wi-Fi đã lưu trên Windows hiện tại vào
/// `<stage_dir>\WifiProfiles` để mang sang bản Windows mới.
///
/// Trả về số lượng hồ sơ đã xuất thành công. Không ghi mật khẩu Wi-Fi
/// vào log (dùng `cmd::run_capture` thay vì `run_logged` để tránh in
/// bất kỳ thông tin nhạy cảm nào).
pub fn export_profiles_to_stage(log: &Arc<Logger>, stage_dir: &Path) -> usize {
    let profiles = list_saved_profiles();
    if profiles.is_empty() {
        log.line("[Cơ chế] Ghi nhớ mạng cũ (v0.7.29): máy hiện tại không có hồ sơ Wi-Fi nào đã lưu (máy dùng dây LAN hoặc chưa kết nối Wi-Fi) — bỏ qua bước sao lưu Wi-Fi.");
        return 0;
    }
    let dest = stage_dir.join(WIFI_PROFILES_FOLDER);
    let _ = std::fs::remove_dir_all(&dest);
    if let Err(e) = std::fs::create_dir_all(&dest) {
        log.line(&format!(
            "CẢNH BÁO: không tạo được thư mục sao lưu Wi-Fi {}: {}",
            dest.display(),
            e
        ));
        return 0;
    }
    let folder_arg = format!("folder={}", dest.display());
    let mut ok_count = 0usize;
    for p in &profiles {
        let name_arg = format!("name={}", p.name);
        if let Ok(out) = cmd::run_capture(
            "netsh.exe",
            &[
                "wlan",
                "export",
                "profile",
                &name_arg,
                &folder_arg,
                "key=clear",
            ],
        ) {
            if out.code == Some(0) {
                ok_count += 1;
            }
        }
    }
    // Đếm lại số file .xml thực tế đã xuất ra thư mục đích.
    let xml_count = count_xml_files(&dest);
    if xml_count == 0 {
        let _ = std::fs::remove_dir_all(&dest);
        log.line("CẢNH BÁO: thấy hồ sơ Wi-Fi nhưng không xuất được file XML nào (dịch vụ wlansvc có thể đang tắt).");
        return 0;
    }
    let active = detect_active_ssid(&profiles);
    if let Some(ref ssid) = active {
        let _ = std::fs::write(dest.join(ACTIVE_SSID_FILE), format!("{}\r\n", ssid));
    }
    log.line(&format!(
        "[Cơ chế] Ghi nhớ mạng cũ (v0.7.29): đã sao lưu {} hồ sơ Wi-Fi (xuất thành công {}/{}) vào staging\\{}{} — mật khẩu không ghi vào log hay stage.json; bản Windows mới sẽ tự nạp lại các mạng này ở cuối pha cài đặt rồi xoá sạch file XML.",
        xml_count,
        ok_count,
        profiles.len(),
        WIFI_PROFILES_FOLDER,
        match active {
            Some(ref s) => format!(" (mạng đang kết nối: '{}')", s),
            None => String::new(),
        }
    ));
    xml_count
}

fn count_xml_files(dir: &Path) -> usize {
    let mut n = 0usize;
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_file()
                && p.extension()
                    .map(|x| x.eq_ignore_ascii_case("xml"))
                    .unwrap_or(false)
            {
                n += 1;
            }
        }
    }
    n
}

/// Trong WinPE (`WinPEInstall.exe`): chuyển thư mục `WifiProfiles` từ
/// `stage_dir` sang `<os_root>\ProgramData\QSU\WifiProfiles`, khoá ACL
/// chỉ cho `SYSTEM` và `Administrators`, rồi xoá ngay bản trên ổ Data
/// (`stage_dir\WifiProfiles`) để trên ổ Data không bao giờ còn sót
/// file XML chứa `key=clear`.
///
/// Trả về số lượng file hồ sơ `.xml` đã chuyển sang bản Windows mới.
pub fn stage_to_offline_windows(
    log: &Arc<Logger>,
    stage_dir: &Path,
    os_root: &Path,
) -> usize {
    let src_dir = stage_dir.join(WIFI_PROFILES_FOLDER);
    if !src_dir.is_dir() {
        return 0;
    }
    let xml_count = count_xml_files(&src_dir);
    if xml_count == 0 {
        let _ = std::fs::remove_dir_all(&src_dir);
        return 0;
    }
    let dst_dir = os_root
        .join("ProgramData")
        .join("QSU")
        .join(WIFI_PROFILES_FOLDER);
    let _ = std::fs::remove_dir_all(&dst_dir);
    if let Err(e) = std::fs::create_dir_all(&dst_dir) {
        log.line(&format!(
            "CẢNH BÁO: không tạo được thư mục đích Wi-Fi {}: {}",
            dst_dir.display(),
            e
        ));
        return 0;
    }
    // Đặt ACL bảo vệ thư mục đích trước khi chép các file XML có key=clear:
    // chỉ SYSTEM (*S-1-5-18) và Administrators (*S-1-5-32-544) có quyền đọc/ghi.
    let dst_s = dst_dir.to_string_lossy();
    let _ = cmd::run_capture(
        "icacls.exe",
        &[
            &dst_s,
            "/inheritance:r",
            "/grant:r",
            "*S-1-5-18:(OI)(CI)F",
            "*S-1-5-32-544:(OI)(CI)F",
        ],
    );
    let mut copied_xml = 0usize;
    if let Ok(rd) = std::fs::read_dir(&src_dir) {
        for e in rd.flatten() {
            let p = e.path();
            if !p.is_file() {
                continue;
            }
            let fname = match p.file_name() {
                Some(n) => n,
                None => continue,
            };
            let is_xml = p
                .extension()
                .map(|x| x.eq_ignore_ascii_case("xml"))
                .unwrap_or(false);
            let is_active = fname.eq_ignore_ascii_case(ACTIVE_SSID_FILE);
            if !is_xml && !is_active {
                continue;
            }
            let target = dst_dir.join(fname);
            if std::fs::copy(&p, &target).is_ok() && is_xml {
                copied_xml += 1;
            }
            // Ghi đè rỗng trước khi xoá bản nguồn trên ổ Data.
            let _ = std::fs::write(&p, b"");
            let _ = std::fs::remove_file(&p);
        }
    }
    let _ = std::fs::remove_dir_all(&src_dir);
    log.line(&format!(
        "[Cơ chế] Ghi nhớ mạng cũ (v0.7.29): đã chuyển {} hồ sơ Wi-Fi vào ProgramData\\QSU\\{} của bản Windows mới (ACL chỉ SYSTEM/Administrators) và xoá sạch bản tạm trong staging trên ổ Data.",
        copied_xml, WIFI_PROFILES_FOLDER
    ));
    copied_xml
}

/// Khối lệnh batch gắn vào `Windows\Setup\Scripts\SetupComplete.cmd`
/// (dùng chung cho cả hồ sơ CORE và STANDARD):
/// 1. Đảm bảo dịch vụ `wlansvc` khởi động.
/// 2. Nạp từng file `.xml` bằng `netsh wlan add profile filename="..." user=all`.
/// 3. Nếu nạp thành công file nào, xoá ngay file `.xml` đó.
/// 4. Kết nối lại mạng trong `active_ssid.txt` (nếu có).
/// 5. Xoá thư mục `WifiProfiles` khi đã nạp hết (hoặc ở hồ sơ CORE).
pub fn setup_complete_wifi_commands(core_profile: bool) -> String {
    let mut lines = Vec::new();
    lines.push(r#"if exist "%ProgramData%\QSU\WifiProfiles\*.xml" ("#.to_string());
    lines.push(r#"    net start wlansvc >nul 2>&1"#.to_string());
    lines.push(r#"    for %%F in ("%ProgramData%\QSU\WifiProfiles\*.xml") do ("#.to_string());
    lines.push(r#"        netsh wlan add profile filename="%%~fF" user=all >nul 2>&1 && del /f /q "%%~fF" >nul 2>&1"#.to_string());
    lines.push(r#"    )"#.to_string());
    lines.push(r#"    if exist "%ProgramData%\QSU\WifiProfiles\active_ssid.txt" ("#.to_string());
    lines.push(r#"        for /f "usebackq delims=" %%S in ("%ProgramData%\QSU\WifiProfiles\active_ssid.txt") do netsh wlan connect name="%%S" >nul 2>&1"#.to_string());
    lines.push(r#"    )"#.to_string());
    if core_profile {
        // Hồ sơ CORE không có PostInstall.ps1 chạy sau đăng nhập, nên
        // dọn sạch toàn bộ thư mục WifiProfiles ngay tại SetupComplete.cmd.
        lines.push(r#"    del /f /q "%ProgramData%\QSU\WifiProfiles\*" >nul 2>&1"#.to_string());
        lines.push(r#"    rmdir /s /q "%ProgramData%\QSU\WifiProfiles" >nul 2>&1"#.to_string());
    } else {
        // Hồ sơ STANDARD: nếu mọi file .xml đã nạp xong (&& del thành công),
        // xoá luôn active_ssid.txt và thư mục; nếu card Wi-Fi nhận driver
        // muộn làm còn sót file .xml, PostInstall.ps1 ở FirstLogonCommands
        // sẽ nạp vét một lần nữa rồi xoá sạch 100% thư mục.
        lines.push(r#"    if not exist "%ProgramData%\QSU\WifiProfiles\*.xml" ("#.to_string());
        lines.push(r#"        del /f /q "%ProgramData%\QSU\WifiProfiles\*" >nul 2>&1"#.to_string());
        lines.push(r#"        rmdir /s /q "%ProgramData%\QSU\WifiProfiles" >nul 2>&1"#.to_string());
        lines.push(r#"    )"#.to_string());
    }
    lines.push(r#")"#.to_string());
    lines.join("\r\n")
}

/// Ghi hoặc nối các dòng lệnh vào `<os_root>\Windows\Setup\Scripts\SetupComplete.cmd`
/// mà không làm mất nội dung sẵn có của ảnh Windows (nếu ảnh đã có sẵn
/// `SetupComplete.cmd`).
pub fn append_setup_complete_lines(os_root: &Path, lines_to_add: &[String]) -> std::io::Result<()> {
    let scripts = os_root.join("Windows").join("Setup").join("Scripts");
    std::fs::create_dir_all(&scripts)?;
    let sc = scripts.join("SetupComplete.cmd");
    let mut cur = if sc.exists() {
        std::fs::read_to_string(&sc).unwrap_or_default()
    } else {
        "@echo off\r\n".to_string()
    };
    if !cur.ends_with('\n') {
        cur.push_str("\r\n");
    }
    for line in lines_to_add {
        if !line.trim().is_empty() && !cur.contains(line.trim()) {
            cur.push_str(line);
            if !line.ends_with('\n') {
                cur.push_str("\r\n");
            }
        }
    }
    std::fs::write(&sc, cur)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_active_ssid_independently_of_language() {
        let profiles = vec![
            WifiProfileInfo {
                name: "GoldenFarm_5G".to_string(),
                xml_path: PathBuf::new(),
            },
            WifiProfileInfo {
                name: "Cafe_Test".to_string(),
                xml_path: PathBuf::new(),
            },
        ];
        let en_out = "    Name                   : Wi-Fi\r\n    State                  : connected\r\n    SSID                   : GoldenFarm_5G\r\n    BSSID                  : aa:bb:cc:dd:ee:ff\r\n";
        assert_eq!(
            parse_active_ssid_from_interfaces(en_out, &profiles),
            Some("GoldenFarm_5G".to_string())
        );

        let localized_out = "    Ten                    : Wi-Fi\r\n    Trang thai             : da ket noi\r\n    Ho so                  : Cafe_Test\r\n";
        assert_eq!(
            parse_active_ssid_from_interfaces(localized_out, &profiles),
            Some("Cafe_Test".to_string())
        );
    }

    #[test]
    fn setup_complete_commands_clean_up_xml_files() {
        let core_cmd = setup_complete_wifi_commands(true);
        assert!(core_cmd.contains("netsh wlan add profile"));
        assert!(core_cmd.contains(r#"rmdir /s /q "%ProgramData%\QSU\WifiProfiles""#));

        let std_cmd = setup_complete_wifi_commands(false);
        assert!(std_cmd.contains("netsh wlan add profile"));
        assert!(std_cmd.contains("if not exist"));
    }
}
