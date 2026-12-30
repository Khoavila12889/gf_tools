//! qsu_common — thư viện dùng chung cho bộ Utility Rebuild (Rust).
//!
//! Gồm: SHA-256 thuần Rust, JSON tối giản, logger có timestamp, chạy
//! lệnh ngoài kèm thu output, tải file WinHTTP có resume, cấu hình
//! settings.json, stage config, và các truy vấn hệ thống Win32.

/// Phiên bản của bộ công cụ — MỘT nguồn sự thật duy nhất cho mọi
/// đóng dấu phiên bản (quy tắc đóng gói §2b, anh chốt 2026-12-04):
/// tiêu đề + dòng log đầu tiên của wizard, chân màn hình tiến
/// trình + dòng log đầu tiên của engine WinPE, tiêu đề launcher.
/// (Log PostInstall là script PowerShell độc lập nên mang chuỗi
/// phiên bản tương ứng trong `post_install.ps1` — sửa ở đây thì
/// sửa cả ở đó cho khớp.)
pub const VERSION: &str = "0.7.70";

pub mod cmd;
pub mod disk;
pub mod http;
pub mod iso;
pub mod json;
pub mod log;
pub mod notify;
pub mod post_install;
pub mod qr;
pub mod reentry;
pub mod settings;
pub mod sha256;
pub mod stage;
pub mod svc;
pub mod sys;
pub mod ui;
pub mod wifi;
pub mod wu;
