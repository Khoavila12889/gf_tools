//! First-logon application setup explicitly requested by the owner.
use std::path::Path;

pub const FIRST_LOGON_COMMAND: &str = r#"cmd.exe /c start "" /b powershell.exe -NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File "%ProgramData%\QSU\PostInstall.ps1""#;

/// Embed the worker in both installation executables; no external file can be
/// forgotten when preparing a client. This writes only to the offline target.
pub fn write_to_windows(root: &Path) -> std::io::Result<()> {
    let destination = root.join("ProgramData").join("QSU");
    std::fs::create_dir_all(&destination)?;
    std::fs::write(destination.join("Telegram.ps1"), include_bytes!("telegram.ps1"))?;
    std::fs::write(destination.join("PostInstall.ps1"), include_bytes!("post_install.ps1"))
}

/// Keep the bot credential external to binaries. SID-based ACLs also work in PE.
pub fn copy_telegram_config(source: &Path, destination: &Path) -> std::io::Result<bool> {
    let source = source.join("Telegram.json");
    if !source.is_file() { return Ok(false); }
    std::fs::create_dir_all(destination)?;
    let target = destination.join("Telegram.json");
    // Restrict the destination before writing any credential bytes.
    if !target.exists() { std::fs::write(&target, b"")?; }
    let path = target.to_string_lossy();
    let output = crate::cmd::run_capture("icacls.exe", &[&path, "/inheritance:r", "/grant:r", "*S-1-5-18:F", "*S-1-5-32-544:F"])?;
    if output.code != Some(0) { return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied,"Cannot protect Telegram configuration")); }
    let bytes = std::fs::read(source)?;
    std::fs::write(target, bytes)?;
    Ok(true)
}

/// Đối chiếu định dạng cấu hình Telegram — CÙNG quy tắc với
/// `telegram.ps1` (token `^\d+:[A-Za-z0-9_-]+$`, chat_id `^-?\d+$`).
/// Hàm thuần để unit test không cần chạm file hay tiến trình ngoài.
pub fn valid_telegram_config(bot_token: &str, chat_id: &str) -> bool {
    let token = bot_token.trim();
    let chat = chat_id.trim();
    let Some((digits, secret)) = token.split_once(':') else {
        return false;
    };
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    if secret.is_empty()
        || !secret
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return false;
    }
    let chat_digits = chat.strip_prefix('-').unwrap_or(chat);
    !chat_digits.is_empty() && chat_digits.chars().all(|c| c.is_ascii_digit())
}

/// Sinh `Telegram.json` (bot_token + chat_id) vào `destination` từ cấu
/// hình thông báo CỦA CHÍNH wizard (v0.7.39). Trước đây chuỗi hậu cài
/// chỉ nhận file này bằng đường SAO CHÉP một file phải tồn tại sẵn
/// (script `configure-telegram.ps1` tạo tay) — wizard chạy từ USB
/// không mang file đó theo, sao chép lặng lẽ bỏ qua, máy mới thiếu
/// Telegram.json nên PostInstall bỏ qua luôn tin hoàn tất cài đặt
/// (ca thực địa khoa-2, 2026-12-04). Nay wizard có sẵn token + chat
/// ID trong settings (chính nó dùng để gửi tin thử / BẮT ĐẦU) thì tự
/// sinh file; ACL khoá SYSTEM + Administrators như đường sao chép.
pub fn write_telegram_config(
    destination: &Path,
    bot_token: &str,
    chat_id: &str,
) -> std::io::Result<bool> {
    if !valid_telegram_config(bot_token, chat_id) {
        return Ok(false);
    }
    std::fs::create_dir_all(destination)?;
    let target = destination.join("Telegram.json");
    // Restrict the destination before writing any credential bytes.
    if !target.exists() {
        std::fs::write(&target, b"")?;
    }
    let path = target.to_string_lossy();
    let output = crate::cmd::run_capture(
        "icacls.exe",
        &[
            &path,
            "/inheritance:r",
            "/grant:r",
            "*S-1-5-18:F",
            "*S-1-5-32-544:F",
        ],
    )?;
    if output.code != Some(0) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "Cannot protect Telegram configuration",
        ));
    }
    let body = crate::json::stringify(&crate::json::obj(vec![
        ("bot_token", crate::json::s(bot_token.trim())),
        ("chat_id", crate::json::s(chat_id.trim())),
    ]));
    std::fs::write(target, body)?;
    Ok(true)
}

pub fn copy_host_telegram_config(destination: &Path) -> std::io::Result<bool> {
    let exe = std::env::current_exe()?;
    if let Some(parent) = exe.parent() {
        if copy_telegram_config(parent, destination)? { return Ok(true); }
    }
    if let Some(data) = std::env::var_os("ProgramData") {
        return copy_telegram_config(&std::path::PathBuf::from(data).join("QSU"), destination);
    }
    Ok(false)
}

/// Ghi `RelayNotify.json` (chỉ chứa `relay_url` và `once_token` dùng một lần,
/// tuyệt đối không chứa secret dài hạn) vào `<os_root>\ProgramData\QSU` để
/// `PostInstall.ps1` gửi tin thứ 3 ("ĐÃ LÊN DESKTOP & CÀI XONG ULTRAVIEWER")
/// ngay sau khi cài và mở xong UltraViewer (v0.7.29).
pub fn write_relay_notify_config(
    destination: &Path,
    relay_url: &str,
    once_token: &str,
) -> std::io::Result<bool> {
    let url = relay_url.trim();
    let tok = once_token.trim();
    if url.is_empty() || tok.is_empty() {
        return Ok(false);
    }
    std::fs::create_dir_all(destination)?;
    let target = destination.join("RelayNotify.json");
    if !target.exists() {
        std::fs::write(&target, b"")?;
    }
    let path = target.to_string_lossy();
    let _ = crate::cmd::run_capture(
        "icacls.exe",
        &[
            &path,
            "/inheritance:r",
            "/grant:r",
            "*S-1-5-18:F",
            "*S-1-5-32-544:F",
        ],
    );
    let body = crate::json::stringify(&crate::json::obj(vec![
        ("relay_url", crate::json::s(url)),
        ("once_token", crate::json::s(tok)),
    ]));
    std::fs::write(target, body)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    /// v0.7.34: mọi `Hash='...'` trong danh mục ứng dụng của
    /// `post_install.ps1` phải là SHA256 đầy đủ (đúng 64 ký tự hex)
    /// hoặc rỗng (ứng dụng kiểm bằng chữ ký số thay vì hash). Ca thực
    /// địa 2026-12-03: hash VLC sai 1 ký tự và hash UniKey thiếu 1 ký
    /// tự khiến file chính hãng bị chặn ở bước đối chiếu.
    #[test]
    fn catalogue_hashes_are_full_sha256_or_empty() {
        let ps1 = include_str!("post_install.ps1");
        let mut checked = 0usize;
        let mut rest = ps1;
        while let Some(pos) = rest.find("Hash='") {
            let after = &rest[pos + "Hash='".len()..];
            let end = after.find('\'').expect("unterminated Hash value");
            let hash = &after[..end];
            if !hash.is_empty() {
                assert_eq!(
                    hash.len(),
                    64,
                    "catalogue hash must be 64 hex chars, got {}: {hash}",
                    hash.len()
                );
                assert!(
                    hash.chars().all(|c| c.is_ascii_hexdigit()),
                    "catalogue hash is not hex: {hash}"
                );
                checked += 1;
            }
            rest = &after[end..];
        }
        // Chống test chạy rỗng: danh mục hiện có 5 mục ghim hash.
        assert_eq!(checked, 5, "expected 5 pinned catalogue hashes");
    }

    /// v0.7.39: `valid_telegram_config` phải khớp đúng quy tắc mà
    /// `telegram.ps1` áp khi đọc Telegram.json — wizard chỉ sinh file
    /// khi cấu hình qua được cùng một bộ lọc, tránh sinh file mà phía
    /// PowerShell sẽ phán "configuration invalid".
    #[test]
    fn telegram_config_validation_matches_ps1_rules() {
        use super::valid_telegram_config;
        // Hợp lệ: token chuẩn BotFather + chat cá nhân / chat nhóm âm.
        assert!(valid_telegram_config("123456789:AAEaaAA11aaAA11aaAA11aaAA11aaAA", "123456789"));
        assert!(valid_telegram_config("123456789:AAEaaAA11aaAA11aaAA11aaAA11aaAA", "-1001234567890"));
        // Khoảng trắng hai đầu được trim như phía ps1 (Get-Content + ép chuỗi).
        assert!(valid_telegram_config(" 123456789:AAEaaAA11aaAA11aaAA11aaAA11aaAA ", " 123456789 "));
        // Không hợp lệ: trống, thiếu dấu ':', phần số trống, ký tự lạ.
        assert!(!valid_telegram_config("", "123456789"));
        assert!(!valid_telegram_config("123456789", "123456789"));
        assert!(!valid_telegram_config(":AAEaaAA11", "123456789"));
        assert!(!valid_telegram_config("123456789:AAE aaAA", "123456789"));
        assert!(!valid_telegram_config("123456789:AAEaaAA11", ""));
        assert!(!valid_telegram_config("123456789:AAEaaAA11", "abc"));
        assert!(!valid_telegram_config("123456789:AAEaaAA11", "-"));
    }

    #[test]
    fn stages_worker_into_offline_windows_without_running_it() {
        let root = std::env::temp_dir().join(format!("qsu-post-test-{}",std::process::id()));
        super::write_to_windows(&root).unwrap();
        assert_eq!(std::fs::read(root.join("ProgramData/QSU/PostInstall.ps1")).unwrap(),include_bytes!("post_install.ps1"));
        std::fs::remove_file(root.join("ProgramData/QSU/PostInstall.ps1")).unwrap();
        std::fs::remove_file(root.join("ProgramData/QSU/Telegram.ps1")).unwrap();
        std::fs::remove_dir(root.join("ProgramData/QSU")).unwrap();
        std::fs::remove_dir(root.join("ProgramData")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}
