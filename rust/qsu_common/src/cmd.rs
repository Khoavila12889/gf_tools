//! Chạy lệnh ngoài (dism, pnputil, bcdedit, manage-bde...) với stdout/stderr
//! được thu lại và ghi vào log. Từ tiến trình GUI dùng CREATE_NO_WINDOW để
//! không nháy cửa sổ console.

use std::io::{BufRead, BufReader};
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;

use crate::log::Logger;

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct CmdOut {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

fn base_cmd(program: &str) -> Command {
    let mut c = Command::new(program);
    c.creation_flags(CREATE_NO_WINDOW);
    c
}

/// Chạy lệnh, chờ kết thúc, trả toàn bộ output. Giải mã output theo
/// trang mã địa phương của Windows (thường là CP1258/CP1252 với tiếng Việt,
/// hoặc UTF-8 khi công cụ hỗ trợ) — dùng from_utf8_lossy để không bao giờ
/// panic vì output lạ.
pub fn run_capture(program: &str, args: &[&str]) -> std::io::Result<CmdOut> {
    let out = base_cmd(program).args(args).output()?;
    Ok(CmdOut {
        code: out.status.code(),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    })
}

/// Như `run_capture` nhưng có GIỚI HẠN THỜI GIAN (v0.7.38): quá hạn
/// thì huỷ tiến trình con và trả `Err` loại TimedOut. Dành cho các
/// lệnh mang tính "best-effort" nằm trên đường liệt kê/khởi động —
/// điển hình là `diskpart`: nó phụ thuộc dịch vụ Virtual Disk,
/// trên các ảnh WinPE rút gọn/mod (dịch vụ bị tắt hoặc không khởi
/// động nổi) diskpart có thể chờ VÔ HẠN, và một lệnh đối chiếu
/// "không đọc được thì bỏ qua" không bao giờ được phép treo cả
/// bước liệt kê phía sau nó (thực địa 2026-12-03: module Cài Đặt
/// Win=WinPE mở lên nhưng liệt kê mở đầu không bao giờ kết thúc,
/// cờ busy không nhả, mọi nút bấm kẹt cứng). stdout/stderr được
/// hút ở hai luồng riêng như `run_streaming` để pipe đầy không
/// tự nó gây deadlock trong lúc chờ.
pub fn run_capture_timeout(
    program: &str,
    args: &[&str],
    timeout: std::time::Duration,
) -> std::io::Result<CmdOut> {
    use std::io::Read;
    let mut child: Child = base_cmd(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut out_pipe = child.stdout.take();
    let out_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(p) = out_pipe.as_mut() {
            let _ = p.read_to_end(&mut buf);
        }
        buf
    });
    let mut err_pipe = child.stderr.take();
    let err_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(p) = err_pipe.as_mut() {
            let _ = p.read_to_end(&mut buf);
        }
        buf
    });
    let deadline = std::time::Instant::now() + timeout;
    let status = loop {
        match child.try_wait()? {
            Some(st) => break st,
            None => {
                if std::time::Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = out_handle.join();
                    let _ = err_handle.join();
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::TimedOut,
                        format!(
                            "{} không kết thúc trong {} giây — đã huỷ tiến trình",
                            program,
                            timeout.as_secs()
                        ),
                    ));
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        }
    };
    let stdout = out_handle.join().unwrap_or_default();
    let stderr = err_handle.join().unwrap_or_default();
    Ok(CmdOut {
        code: status.code(),
        stdout: String::from_utf8_lossy(&stdout).into_owned(),
        stderr: String::from_utf8_lossy(&stderr).into_owned(),
    })
}

/// Ghi output của một lệnh đã chạy xong vào log (dòng stdout, dòng
/// stderr, mã thoát) — dùng chung cho `run_logged` và
/// `run_logged_timeout`.
fn log_cmd_out(log: &Arc<Logger>, out: &CmdOut) {
    for l in out.stdout.lines() {
        if !l.trim().is_empty() {
            log.line(&format!("  | {}", l));
        }
    }
    for l in out.stderr.lines() {
        if !l.trim().is_empty() {
            log.line(&format!("  ! {}", l));
        }
    }
    log.line(&format!("  -> exit {:?}", out.code));
}

/// Chạy lệnh và ghi vào log: dòng lệnh, từng dòng stdout/stderr (khi chạy
/// xong), và mã thoát. Dùng cho các lệnh ngắn (bcdedit, manage-bde...).
pub fn run_logged(log: &Arc<Logger>, program: &str, args: &[&str]) -> std::io::Result<CmdOut> {
    log.line(&format!("$ {} {}", program, args.join(" ")));
    let out = run_capture(program, args)?;
    log_cmd_out(log, &out);
    Ok(out)
}

/// Như `run_logged` nhưng có GIỚI HẠN THỜI GIAN (v0.7.48), xây trên
/// `run_capture_timeout`: quá hạn thì tiến trình con bị huỷ và hàm trả
/// `Err` (đồng thời ghi rõ vào log) thay vì chờ vô hạn. Dành cho các
/// lệnh trên ĐƯỜNG CÀI ĐẶT có thể treo vì dịch vụ nền của WinPE —
/// điển hình là bước format bằng diskpart khi dịch vụ Virtual Disk
/// của ảnh PE rút gọn không lên (thực địa 2026-12-08: bước format của
/// module CaiDatWinWinPE đứng im hơn 8 phút vì đường diskpart dự
/// phòng chạy qua `run_logged` không timeout; cùng họ lỗi đã xử lý
/// cho các lệnh diskpart đối chiếu ở v0.7.38).
pub fn run_logged_timeout(
    log: &Arc<Logger>,
    program: &str,
    args: &[&str],
    timeout: std::time::Duration,
) -> std::io::Result<CmdOut> {
    log.line(&format!("$ {} {} (timeout {}s)", program, args.join(" "), timeout.as_secs()));
    // (v0.7.63) Heartbeat mỗi 5s khi chờ lệnh — UI/log luôn thấy
    // đang chờ bước nào, không đứng im giữa chừng.
    let hb_done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let hb = {
        let done = hb_done.clone();
        let log2 = log.clone();
        let prog = program.to_string();
        let t0 = std::time::Instant::now();
        std::thread::spawn(move || {
            while !done.load(std::sync::atomic::Ordering::Relaxed) {
                std::thread::sleep(std::time::Duration::from_secs(5));
                if !done.load(std::sync::atomic::Ordering::Relaxed) {
                    log2.line(&format!(
                        "[Heartbeat] Đang chờ {}… đã {:.0}s",
                        prog,
                        t0.elapsed().as_secs_f32()
                    ));
                }
            }
        })
    };
    let result = run_capture_timeout(program, args, timeout);
    hb_done.store(true, std::sync::atomic::Ordering::Relaxed);
    let _ = hb.join();
    match result {
        Ok(out) => {
            log_cmd_out(log, &out);
            Ok(out)
        }
        Err(e) => {
            log.line(&format!("  ! {}", e));
            Err(e)
        }
    }
}

/// Như `run_streaming` nhưng cắt output theo CẢ `\r` lẫn `\n` và đọc theo
/// từng khúc byte ngay khi tiến trình con xả ra pipe. Lý do (v0.7.18):
/// thanh tiến độ của DISM /Apply-Image được ghi bằng ký tự `\r` (về đầu
/// dòng) chứ KHÔNG kèm `\n` — bộ đọc theo dòng (`BufRead::lines`) chỉ
/// nhả dữ liệu khi gặp `\n`, nên toàn bộ phần trăm bung ảnh bị giữ trong
/// buffer tới khi DISM kết thúc mới tới được callback (thực địa
/// winpe-20261117-1852.log: DISM chạy tới 82% nhưng không một dòng tiến
/// độ nào tới được engine kịp lúc). Mỗi đoạn cắt ra (segment) được giải
/// mã lossy như các hàm khác trong module này. stderr vẫn được thu ở
/// luồng riêng và đẩy qua callback sau khi tiến trình kết thúc.
pub fn run_streaming_progress<F: FnMut(&str)>(
    program: &str,
    args: &[&str],
    mut on_segment: F,
) -> std::io::Result<Option<i32>> {
    use std::io::Read;
    let mut child: Child = base_cmd(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let stderr_handle = child.stderr.take().map(|err| {
        std::thread::spawn(move || {
            let reader = BufReader::new(err);
            let mut collected = Vec::new();
            for line in reader.lines() {
                match line {
                    Ok(l) => collected.push(l),
                    Err(_) => break,
                }
            }
            collected
        })
    });
    if let Some(mut out) = child.stdout.take() {
        let mut pending: Vec<u8> = Vec::new();
        let mut chunk = [0u8; 4096];
        loop {
            match out.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => {
                    pending.extend_from_slice(&chunk[..n]);
                    // Nhả mọi segment đã đủ (kết thúc bằng \r hoặc \n;
                    // cặp \r\n tính là MỘT dấu kết thúc).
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
                Err(_) => break,
            }
        }
        if !pending.is_empty() {
            let seg = String::from_utf8_lossy(&pending).into_owned();
            on_segment(&seg);
        }
    }
    let status = child.wait()?;
    if let Some(h) = stderr_handle {
        if let Ok(lines) = h.join() {
            for l in lines {
                on_segment(&l);
            }
        }
    }
    Ok(status.code())
}


/// (v0.7.64) Như run_streaming_progress nhưng timeout cứng + kill
/// thật tiến trình con. Service SYSTEM dùng đường này: bcdboot
/// treo trong session 0 không còn giữ service/UI vô hạn.
pub fn run_streaming_progress_timeout<F: FnMut(&str)>(
    program: &str,
    args: &[&str],
    timeout: std::time::Duration,
    mut on_segment: F,
) -> std::io::Result<Option<i32>> {
    use std::io::Read;
    use std::sync::mpsc;
    let mut child: Child = base_cmd(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let (tx, rx) = mpsc::channel::<String>();
    if let Some(mut out) = child.stdout.take() {
        let tx2 = tx.clone();
        std::thread::spawn(move || {
            let mut pending: Vec<u8> = Vec::new();
            let mut chunk = [0u8; 4096];
            loop {
                match out.read(&mut chunk) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        pending.extend_from_slice(&chunk[..n]);
                        let mut start = 0usize;
                        let mut i = 0usize;
                        while i < pending.len() {
                            if pending[i] == b'\r' || pending[i] == b'\n' {
                                let _ = tx2.send(String::from_utf8_lossy(&pending[start..i]).into_owned());
                                if pending[i] == b'\r' && i + 1 < pending.len() && pending[i + 1] == b'\n' { i += 1; }
                                i += 1; start = i;
                            } else { i += 1; }
                        }
                        pending.drain(..start);
                    }
                }
            }
            if !pending.is_empty() { let _ = tx2.send(String::from_utf8_lossy(&pending).into_owned()); }
        });
    }
    if let Some(err) = child.stderr.take() {
        std::thread::spawn(move || {
            let reader = BufReader::new(err);
            for line in reader.lines() {
                match line { Ok(l) => { let _ = tx.send(l); } Err(_) => break }
            }
        });
    }
    let deadline = std::time::Instant::now() + timeout;
    loop {
        while let Ok(seg) = rx.try_recv() { on_segment(&seg); }
        match child.try_wait()? {
            Some(st) => {
                while let Ok(seg) = rx.try_recv() { on_segment(&seg); }
                return Ok(st.code());
            }
            None => {
                if std::time::Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(std::io::Error::new(std::io::ErrorKind::TimedOut,
                        format!("{} không kết thúc trong {} giây — đã kill tiến trình con", program, timeout.as_secs())));
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        }
    }
}

/// Chạy lệnh dài (DISM apply-image, pnputil export...) và chuyển từng dòng
/// output vào callback NGAY khi nó xuất hiện (phân tích tăng dần, cập nhật
/// tiến độ giao diện). Trả mã thoát khi tiến trình kết thúc.
pub fn run_streaming<F: FnMut(&str)>(program: &str, args: &[&str], mut on_line: F) -> std::io::Result<Option<i32>> {
    let mut child: Child = base_cmd(program)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    // stderr đọc ở luồng riêng để tránh deadlock khi buffer đầy
    let stderr_handle = child.stderr.take().map(|err| {
        std::thread::spawn(move || {
            let reader = BufReader::new(err);
            let mut collected = Vec::new();
            for line in reader.lines() {
                match line {
                    Ok(l) => collected.push(l),
                    Err(_) => break,
                }
            }
            collected
        })
    });
    if let Some(out) = child.stdout.take() {
        let reader = BufReader::new(out);
        for line in reader.lines() {
            match line {
                Ok(l) => on_line(&l),
                Err(_) => break,
            }
        }
    }
    let status = child.wait()?;
    if let Some(h) = stderr_handle {
        if let Ok(lines) = h.join() {
            for l in lines {
                on_line(&l);
            }
        }
    }
    Ok(status.code())
}
