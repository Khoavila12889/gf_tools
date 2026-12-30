//! Logger dùng chung: ghi file có timestamp + đẩy dòng log qua callback
//! (để giao diện wizard hiển thị trực tiếp). Mọi lệnh ngoài đều được ghi
//! kèm stdout/stderr vào cùng file log này (đặc tả §8).

use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Instant;

pub struct Logger {
    file: Mutex<Option<std::fs::File>>,
    path: PathBuf,
    sink: Option<Box<dyn Fn(&str) + Send + Sync>>,
}

pub fn now_string() -> String {
    unsafe {
        let mut st: winapi::um::minwinbase::SYSTEMTIME = std::mem::zeroed();
        winapi::um::sysinfoapi::GetLocalTime(&mut st);
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond
        )
    }
}

/// Tên file log theo mẫu đặc tả: install-<yyyyMMdd-HHmm>.log
pub fn log_stamp() -> String {
    unsafe {
        let mut st: winapi::um::minwinbase::SYSTEMTIME = std::mem::zeroed();
        winapi::um::sysinfoapi::GetLocalTime(&mut st);
        format!(
            "{:04}{:02}{:02}-{:02}{:02}",
            st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute
        )
    }
}

impl Logger {
    pub fn new(path: PathBuf, sink: Option<Box<dyn Fn(&str) + Send + Sync>>) -> Logger {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let file = OpenOptions::new().create(true).append(true).open(&path).ok();
        Logger { file: Mutex::new(file), path, sink }
    }

    pub fn path(&self) -> &PathBuf {
        &self.path
    }

    pub fn line(&self, msg: &str) {
        let full = format!("[{}] {}", now_string(), msg);
        if let Ok(mut guard) = self.file.lock() {
            if let Some(f) = guard.as_mut() {
                let _ = writeln!(f, "{}", full);
                let _ = f.flush();
            }
        }
        if let Some(sink) = &self.sink {
            sink(&full);
        }
    }
}

// ---------------------------------------------------------------------------
// Nhật ký THỐNG NHẤT của cả bộ công cụ (quy định của anh, 2026-12-05:
// "tất cả module đều ra 1 log"; có từ v0.7.47).
//
// MỘT file duy nhất `UtilityRebuild.log` ở thư mục GỐC của bộ công
// cụ — mọi module (launcher ở gốc, các module trong modules\, engine
// trong modules\install\) đều ghi vào đúng file đó. Mỗi dòng mang
// tiền tố "[HH:MM:SS.mmm +<ms từ lúc tiến trình bắt đầu>] [TÊN
// MODULE]" — cùng định dạng với nhật ký chẩn đoán của module WinPE
// ở các bản v0.7.44–v0.7.46 (vốn ghi ra file riêng CaiDatWinWinPE.log
// cạnh exe; từ v0.7.47 module đó cũng ghi qua logger này).
//
// Kỷ luật: append + flush sau từng dòng (tiến trình treo cứng thì
// phần đã ghi vẫn đọc được); MỌI lỗi mở/ghi file đều bị nuốt — log
// không bao giờ được phép làm hỏng hay chặn module chủ.
// ---------------------------------------------------------------------------

struct UnifiedState {
    file: std::fs::File,
    module: &'static str,
    t0: Instant,
}

static UNIFIED: Mutex<Option<UnifiedState>> = Mutex::new(None);

/// Đường dẫn file log thống nhất: thư mục gốc của bộ công cụ.
/// Quy tắc: đi lên từ thư mục chứa exe hiện tại — nếu gặp một thư
/// mục tên "modules" thì gốc là thư mục CHA của nó; không gặp thì
/// chính thư mục chứa exe (launcher nằm ở gốc).
pub fn unified_log_path() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("."));
    let dir = exe
        .parent()
        .map(|d| d.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    for anc in dir.ancestors() {
        if anc.file_name().map(|n| n == "modules").unwrap_or(false) {
            if let Some(root) = anc.parent() {
                return root.join("UtilityRebuild.log");
            }
        }
    }
    dir.join("UtilityRebuild.log")
}

/// Giờ hệ thống dạng HH:MM:SS.mmm (GetLocalTime — cùng nguồn với
/// `now_string`, thêm phần mili-giây).
pub fn now_string_ms() -> String {
    unsafe {
        let mut st: winapi::um::minwinbase::SYSTEMTIME = std::mem::zeroed();
        winapi::um::sysinfoapi::GetLocalTime(&mut st);
        format!(
            "{:02}:{:02}:{:02}.{:03}",
            st.wHour, st.wMinute, st.wSecond, st.wMilliseconds
        )
    }
}

/// Khởi tạo log thống nhất cho tiến trình này và ghi dòng tiêu đề
/// phiên (tên module + phiên bản chung + pid + đường dẫn file).
/// Gọi MỘT lần, càng sớm trong `main()` càng tốt. Gọi lại là no-op.
/// Mở file lỗi thì logger im lặng vô hiệu — module vẫn chạy bình
/// thường, `unified_line` thành no-op.
pub fn unified_init(module: &'static str) {
    let already = match UNIFIED.lock() {
        Ok(mut g) => {
            if g.is_some() {
                true
            } else {
                let path = unified_log_path();
                if let Ok(f) = OpenOptions::new().create(true).append(true).open(&path) {
                    *g = Some(UnifiedState { file: f, module, t0: Instant::now() });
                }
                g.is_none()
            }
        }
        Err(_) => true,
    };
    if already {
        return;
    }
    unified_line(&format!(
        "===== {} v{} — PHIÊN MỚI (pid {}) — log: {} =====",
        module,
        crate::VERSION,
        std::process::id(),
        unified_log_path().display()
    ));
}

/// Ghi một dòng vào log thống nhất + flush ngay. Chưa khởi tạo
/// (hoặc khởi tạo lỗi) thì im lặng bỏ qua.
pub fn unified_line(msg: &str) {
    if let Ok(mut g) = UNIFIED.lock() {
        if let Some(st) = g.as_mut() {
            let line = format!(
                "[{} +{}ms] [{}] {}",
                now_string_ms(),
                st.t0.elapsed().as_millis(),
                st.module,
                msg
            );
            let _ = writeln!(st.file, "{}", line);
            let _ = st.file.flush();
        }
    }
}
