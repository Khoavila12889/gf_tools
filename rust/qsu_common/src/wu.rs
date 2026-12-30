//! Windows Update trên bản Windows mới — ghi policy OFFLINE ngay
//! trong WinPE, trước lần boot đầu tiên (v0.7.70, dùng chung
//! engine WinPEInstall + module Cài Đặt Win=WinPE).
//!
//! Vì sao máy mới lên màn hình OOBE "Checking for updates":
//! OOBE của Windows 11 tự kiểm tra cập nhật (ZDP) ngay khi có
//! mạng, TRƯỚC lần đăng nhập đầu — ProtectYourPC=3 và
//! HideOnlineAccountScreens trong unattend không chặn bước này,
//! và AUOptions=2 (hỏi trước khi tải) trước .70 chỉ được đặt ở
//! FirstLogonCommands nên quá muộn. Engine tự động đã tắt hẳn
//! WU offline từ v0.7.42, nhưng module WinPE cài tay chưa từng
//! gọi cơ chế đó — đó là ca thực địa 2026-12-30.
//!
//! Hai chế độ:
//! - `notify = true` (ô "Windows Update hỏi trước khi tải" trên
//!   UI, mặc định tick): offline đặt NoAutoUpdate=1 +
//!   AUOptions=2 + vô hiệu wuauserv/UsoSvc/WaaSMedicSvc để OOBE
//!   không tự check; ở lần đăng nhập đầu PostInstall
//!   (-NotifyUpdates) gỡ NoAutoUpdate, giữ AUOptions=2 và khôi
//!   phục dịch vụ về Manual — từ đó WU hỏi trước khi tải.
//! - `notify = false`: tắt hẳn như v0.7.42, kỹ thuật chủ động
//!   bật lại khi cần (module Quản Lý Update).
//!
//! Kèm BypassNRO=1 trong hive SOFTWARE để OOBE không bắt tài
//! khoản online/mạng (đi cùng HideOnlineAccountScreens).
//! Lỗi bước nào ghi CẢNH BÁO và cài đặt VẪN TIẾP TỤC.

use crate::log::Logger;
use crate::sys;
use std::path::Path;
use std::sync::Arc;

/// Giá trị policy AU ghi offline theo chế độ (thuần, test được):
/// luôn NoAutoUpdate=1 trước boot đầu; notify thì kèm AUOptions=2
/// để PostInstall chuyển sang "hỏi trước khi tải" ở first logon.
pub fn au_policy_values(notify: bool) -> Vec<(&'static str, &'static str)> {
    if notify {
        vec![("NoAutoUpdate", "1"), ("AUOptions", "2")]
    } else {
        vec![("NoAutoUpdate", "1")]
    }
}

pub fn apply_windows_update_policy_offline(log: &Arc<Logger>, os_root: &str, notify: bool) {
    let reg = {
        let sr = std::env::var("SystemRoot").unwrap_or_else(|_| "X:\\Windows".to_string());
        let p = Path::new(&sr).join("System32").join("reg.exe");
        if p.exists() {
            p.to_string_lossy().into_owned()
        } else {
            "reg".to_string()
        }
    };
    let run = |args: &[&str]| -> bool {
        match sys::run_privileged_logged(log, &reg, args) {
            Ok(out) => out.code == Some(0),
            Err(_) => false,
        }
    };
    let config_dir = Path::new(os_root).join("Windows").join("System32").join("config");
    let mut done: Vec<&str> = Vec::new();
    let mut failed: Vec<&str> = Vec::new();

    // --- Lớp 1: policy AU + BypassNRO trong hive SOFTWARE ---
    let soft = config_dir.join("SOFTWARE").to_string_lossy().into_owned();
    if run(&["load", "HKLM\\QSU_OFF_SOFT", &soft]) {
        let au = "HKLM\\QSU_OFF_SOFT\\Policies\\Microsoft\\Windows\\WindowsUpdate\\AU";
        let mut policy_ok = true;
        for (name, value) in au_policy_values(notify) {
            if !run(&["add", au, "/v", name, "/t", "REG_DWORD", "/d", value, "/f"]) {
                policy_ok = false;
            }
        }
        let verified = policy_ok
            && match sys::run_privileged_logged(log, &reg, &["query", au, "/v", "NoAutoUpdate"]) {
                Ok(out) => out.stdout.contains("0x1"),
                Err(_) => false,
            };
        if verified {
            done.push(if notify {
                "policy NoAutoUpdate=1 + AUOptions=2"
            } else {
                "policy NoAutoUpdate=1"
            });
        } else {
            failed.push("policy Windows Update");
        }
        let oobe = "HKLM\\QSU_OFF_SOFT\\Microsoft\\Windows\\CurrentVersion\\OOBE";
        if run(&["add", oobe, "/v", "BypassNRO", "/t", "REG_DWORD", "/d", "1", "/f"]) {
            done.push("BypassNRO=1");
        } else {
            failed.push("BypassNRO");
        }
        let _ = run(&["unload", "HKLM\\QSU_OFF_SOFT"]);
    } else {
        failed.push("nạp hive SOFTWARE");
    }

    // --- Lớp 2: vô hiệu dịch vụ trong hive SYSTEM ---
    // Medic (WaaSMedicSvc) chuyên tự bật lại WU nên phải tắt cùng;
    // chế độ notify sẽ được PostInstall khôi phục ở first logon.
    let sys_hive = config_dir.join("SYSTEM").to_string_lossy().into_owned();
    if run(&["load", "HKLM\\QSU_OFF_SYS", &sys_hive]) {
        let mut svc_ok = 0usize;
        let mut svc_total = 0usize;
        for cs in ["ControlSet001", "ControlSet002"] {
            let probe = format!("HKLM\\QSU_OFF_SYS\\{}\\Services\\wuauserv", cs);
            let cs_exists = matches!(
                sys::run_privileged_logged(log, &reg, &["query", &probe]),
                Ok(out) if out.code == Some(0)
            );
            if !cs_exists {
                continue;
            }
            for svc in ["wuauserv", "UsoSvc", "WaaSMedicSvc"] {
                svc_total += 1;
                let key = format!("HKLM\\QSU_OFF_SYS\\{}\\Services\\{}", cs, svc);
                if run(&["add", &key, "/v", "Start", "/t", "REG_DWORD", "/d", "4", "/f"]) {
                    svc_ok += 1;
                }
            }
        }
        if svc_total > 0 && svc_ok == svc_total {
            done.push("vô hiệu wuauserv/UsoSvc/WaaSMedicSvc");
        } else {
            failed.push("vô hiệu dịch vụ Update");
        }
        let _ = run(&["unload", "HKLM\\QSU_OFF_SYS"]);
    } else {
        failed.push("nạp hive SYSTEM");
    }

    if failed.is_empty() {
        if notify {
            log.line("[Cơ chế] Windows Update (v0.7.70): đã chặn tự kiểm tra ở OOBE/lần boot đầu (NoAutoUpdate=1 + AUOptions=2 + vô hiệu dịch vụ + BypassNRO) — máy mới không dừng ở 'Checking for updates'; lần đăng nhập đầu PostInstall gỡ NoAutoUpdate, khôi phục dịch vụ, giữ AUOptions=2 (hỏi trước khi tải).");
        } else {
            log.line("[Cơ chế] Windows Update (v0.7.70): đã TẮT HẲN trên bản Windows mới trước lần boot đầu (NoAutoUpdate=1 + vô hiệu wuauserv/UsoSvc/WaaSMedicSvc + BypassNRO) — máy mới không tự kiểm tra/tải/cài update ở bất kỳ pha nào; kỹ thuật chủ động bật lại khi cần.");
        }
    } else {
        log.line(&format!(
            "[Cơ chế] CẢNH BÁO (v0.7.70): chính sách Windows Update offline CHƯA trọn vẹn — xong: [{}]; lỗi: [{}]. Cài đặt vẫn tiếp tục; kiểm tra lại Windows Update trên máy mới sau khi cài.",
            done.join(", "),
            failed.join(", ")
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notify_policy_blocks_oobe_then_asks() {
        assert_eq!(
            au_policy_values(true),
            vec![("NoAutoUpdate", "1"), ("AUOptions", "2")]
        );
    }

    #[test]
    fn off_policy_is_no_auto_update_only() {
        assert_eq!(au_policy_values(false), vec![("NoAutoUpdate", "1")]);
    }
}
