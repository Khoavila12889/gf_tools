#![windows_subsystem = "windows"]
//! Một cửa sổ điều hướng, mỗi công cụ vẫn chạy trong tiến trình riêng.
mod host;
mod icons;
use native_windows_gui as nwg;
use qsu_common::ui;
use std::{cell::RefCell, env, path::PathBuf, ptr, rc::Rc};
use winapi::shared::minwindef::{DWORD, HKEY};
use winapi::shared::windef::RECT;
use winapi::um::winnt::KEY_READ;
use winapi::um::winreg::{RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY_LOCAL_MACHINE};
use winapi::um::winuser::*;
struct ModuleDef {
    label: &'static str,
    file: &'static str,
}

const MODULES: &[ModuleDef] = &[
    ModuleDef {
        label: "Kho Driver IRST",
        file: "KhoDriverIRST.exe",
    },
    ModuleDef {
        label: "Kho Windows",
        file: "KhoWindows.exe",
    },
    ModuleDef {
        label: "Backup License MS",
        file: "BackupLicenseMS.exe",
    },
    ModuleDef {
        label: "Sao lưu / Khôi phục driver",
        file: "BackupRestoreDriver.exe",
    },
    ModuleDef {
        label: "Tắt Bitlocker",
        file: "TatBitlocker.exe",
    },
    ModuleDef {
        label: "Tạo Boot WinPE",
        file: "TaoBootWinPE.exe",
    },
    ModuleDef {
        label: "Cài Đặt Win Tự Động",
        file: "CaiDatWinTuDong.exe",
    },
    ModuleDef {
        label: "Cài Windows trong WinPE",
        file: "CaiDatWinWinPE.exe",
    },
    ModuleDef {
        label: "Cài Đặt Office Online",
        file: "CaiDatOfficeOnline.exe",
    },
    ModuleDef {
        label: "Cài Đặt Office OFFLINE",
        file: "CaiDatOfficeOffline.exe",
    },
    ModuleDef {
        label: "Kích Hoạt Win/Office",
        file: "KichHoatWinOffice.exe",
    },
    ModuleDef {
        label: "Cài Đặt Phần Mềm",
        file: "CaiDatPhanMem.exe",
    },
    ModuleDef {
        label: "Sao Lưu Dữ Liệu",
        file: "SaoLuuDuLieu.exe",
    },
    ModuleDef {
        label: "Sao Lưu/Quản lý Wifi",
        file: "SaoLuuWifi.exe",
    },
    ModuleDef {
        label: "Sao Lưu Chrome-Edge",
        file: "SaoLuuChromeEdge.exe",
    },
    ModuleDef {
        label: "Backup/Restore Zalo",
        file: "BackupRestoreZalo.exe",
    },
    ModuleDef {
        label: "Xem cấu hình máy tính",
        file: "CheckCauHinh.exe",
    },
    ModuleDef {
        label: "Check / Test",
        file: "CheckTest.exe",
    },
    ModuleDef {
        label: "Phím Tắt BIOS",
        file: "PhimTatBIOS.exe",
    },
    ModuleDef {
        label: "Phân Vùng Ổ Cứng",
        file: "PhanVungOCung.exe",
    },
    ModuleDef {
        label: "Tuỳ Chỉnh Windows",
        file: "TuyChinhWindows.exe",
    },
    ModuleDef {
        label: "Tuỳ Chỉnh Office",
        file: "TuyChinhOffice.exe",
    },
    ModuleDef {
        label: "Windows Security",
        file: "WindowsSecurity.exe",
    },
    ModuleDef {
        label: "Quản Lý Update Windows",
        file: "QuanLyUpdateWindows.exe",
    },
    ModuleDef {
        label: "Dọn Rác Máy Tính",
        file: "DonRacMayTinh.exe",
    },
    ModuleDef {
        label: "Gỡ Bỏ Phần Mềm",
        file: "GoBoPhanMem.exe",
    },
    ModuleDef {
        label: "Fix Lỗi Máy In",
        file: "FixLoiMayIn.exe",
    },
    ModuleDef {
        label: "Quản Lý Máy In",
        file: "QuanLyMayIn.exe",
    },
    ModuleDef {
        label: "Fix Share Mạng LAN",
        file: "FixShareMangLAN.exe",
    },
    ModuleDef {
        label: "Quản lý File/Folder",
        file: "QuanLyFileFolder.exe",
    },
    ModuleDef {
        label: "Chuyển Windows OS",
        file: "ChuyenWindowsOS.exe",
    },
    ModuleDef {
        label: "Multi Zalo PC",
        file: "MultiZaloPC.exe",
    },
];
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Đọc một giá trị REG_SZ trong HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion
fn reg_current_version(value: &str) -> Option<String> {
    unsafe {
        let subkey = wide("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion");
        let mut hkey: HKEY = ptr::null_mut();
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, subkey.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return None;
        }
        let name = wide(value);
        let mut buf = vec![0u16; 512];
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
        let s = String::from_utf16_lossy(&buf[..n]);
        Some(s.trim_end_matches('\0').trim().to_string())
    }
}

/// Chuỗi thông tin hệ điều hành ở header, ví dụ "Windows 11 Pro 24H2 (64-bit)".
/// (Registry ProductName của Windows 11 vẫn ghi "Windows 10" — sửa lại
/// theo số build >= 22000 cho đúng tên thương mại.)
fn os_caption() -> String {
    let mut product = reg_current_version("ProductName").unwrap_or_default();
    if let Some(stripped) = product.strip_prefix("Microsoft ") {
        product = stripped.to_string();
    }
    let build: u32 = reg_current_version("CurrentBuildNumber")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    if build >= 22000 && product.starts_with("Windows 10") {
        product = product.replacen("Windows 10", "Windows 11", 1);
    }
    let ver = reg_current_version("DisplayVersion")
        .filter(|v| !v.is_empty())
        .or_else(|| reg_current_version("ReleaseId"))
        .unwrap_or_default();
    let bits = if cfg!(target_arch = "x86_64") {
        "64-bit"
    } else {
        "32-bit"
    };
    format!("{} {} ({})", product, ver, bits).trim().to_string()
}

/// Thư mục modules\ nằm cạnh file launcher.exe
fn modules_dir() -> PathBuf {
    let exe = env::current_exe().unwrap_or_else(|_| PathBuf::from("."));
    let dir = exe
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    dir.join("modules")
}

const POLL: usize = 0x70521;
struct Dashboard {
    home: nwg::Frame,
    home_height: i32,
    viewport: nwg::Frame,
    back: nwg::Button,
    title: nwg::Label,
    buttons: Vec<(usize, nwg::Button)>,
    _labels: Vec<nwg::Label>,
    _icons: Vec<icons::ButtonIcon>,
    session: RefCell<Option<host::Session>>,
    // (v0.7.55) Trạng thái busy lần tick trước: -1 chưa rõ, 0 rảnh,
    // 1 bận — tránh đọc back.text() (cấp phát String) mỗi 150ms.
    last_busy: std::cell::Cell<i8>,
}

impl Dashboard {
    fn open(&self, index: usize) {
        if self.session.borrow().is_some() {
            return;
        }
        match host::Session::start(index) {
            Ok(session) => {
                self.session.replace(Some(session));
                self.home.set_visible(false);
                self.last_busy.set(-1);
                self.back.set_text("Đang mở…");
                // (v0.7.58) Màn hình chờ rõ ràng trong lúc module
                // tự chữa token qua shell — một lần bấm, không
                // bấm lại; nút quay lại khoá tới khi module hiện.
                self.title.set_text(&format!(
                    "Đang mở {}…",
                    MODULES[index].label
                ));
                self.back.set_enabled(false);
                self.back.set_visible(true);
                self.viewport.set_visible(true);
            }
            Err(e) => ui::error_box(
                "Không mở được công cụ",
                &format!("{}\n{}", MODULES[index].label, e),
            ),
        }
    }
    fn tick(&self) {
        let Ok(mut slot) = self.session.try_borrow_mut() else {
            return;
        };
        let Some(s) = slot.as_mut() else { return };
        let i = s.index;
        match s.poll() {
            host::Poll::Running => {
                if s.view.is_null() && s.attach(self.viewport.handle.hwnd().unwrap()) {
                    self.title.set_text("Bộ công cụ Windows");
                    self.last_busy.set(-1);
                }
                if !s.view.is_null() {
                    let busy = unsafe { GetPropW(s.view, wide(ui::READY).as_ptr()) as usize == 2 };
                    if self.last_busy.get() != busy as i8 {
                        self.last_busy.set(busy as i8);
                        self.back.set_enabled(!busy);
                        self.back.set_text(if busy {
                            "Đang xử lý…"
                        } else {
                            "←  Tất cả công cụ"
                        });
                    }
                }
            }
            host::Poll::Exited(success) => {
                let finished = slot.take();
                drop(slot);
                drop(finished);
                self.viewport.set_visible(false);
                self.back.set_visible(false);
                self.title.set_text("Bộ công cụ Windows");
                host::fit(self.viewport.handle.hwnd().unwrap(), self.home_height);
                self.home.set_visible(true);
                if let Some((_, btn)) = self.buttons.iter().find(|(n, _)| *n == i) {
                    btn.set_focus();
                }
                if !success {
                    ui::error_box("Công cụ đã dừng", "Xem UtilityRebuild.log để kiểm tra lỗi.");
                }
            }
        }
    }
}

fn build_ui() -> (nwg::Window, Rc<Dashboard>) {
    let mut window = Default::default();
    let mut area: RECT = unsafe { std::mem::zeroed() };
    unsafe {
        if SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut area as *mut _ as _, 0) == 0 {
            area.right = 1024;
            area.bottom = 740;
        }
    }
    let width = (area.right - area.left - 16).min(1100);
    let height = (area.bottom - area.top - 40).min(674);
    nwg::Window::builder()
        .size((width, height))
        .position((
            (area.left + area.right - width) / 2,
            (area.top + area.bottom - height) / 2,
        ))
        .title(&format!("Utility Rebuild v{}", qsu_common::VERSION))
        .flags(
            nwg::WindowFlags::WINDOW | nwg::WindowFlags::VISIBLE | nwg::WindowFlags::MINIMIZE_BOX,
        )
        .build(&mut window)
        .unwrap();
    ui::set_window_icon(&window);
    let (w, h) = window.size();
    let w = w as i32;
    let h = h as i32;
    let mut title = Default::default();
    nwg::Label::builder()
        .parent(&window)
        .text("Bộ công cụ Windows")
        .font(Some(ui::font_title()))
        .position((22, 14))
        .size((w - 210, 34))
        .build(&mut title)
        .unwrap();
    let mut back = Default::default();
    nwg::Button::builder()
        .parent(&window)
        .text("←  Tất cả công cụ")
        .font(Some(ui::font_button()))
        .position((w - 184, 10))
        .size((164, 36))
        .build(&mut back)
        .unwrap();
    back.set_visible(false);
    let mut home = Default::default();
    let mut viewport = Default::default();
    for frame in [&mut home, &mut viewport] {
        nwg::Frame::builder()
            .parent(&window)
            .position((0, 54))
            .size((w, h - 54))
            .flags(nwg::FrameFlags::VISIBLE)
            .build(frame)
            .unwrap();
    }
    viewport.set_visible(false);
    let mut labels = Vec::new();
    let mut label = |text: &str, y: i32, font: &nwg::Font| {
        let mut l = Default::default();
        nwg::Label::builder()
            .text(text)
            .font(Some(font))
            .parent(&home)
            .position((24, y))
            .size((w - 48, 26))
            .build(&mut l)
            .unwrap();
        labels.push(l);
    };
    let mode = if qsu_common::sys::running_in_winpe() {
        "WinPE"
    } else {
        "Quản trị viên"
    };
    label(
        &format!(
            "{}    •    {}    •    {}",
            os_caption(),
            env::var("COMPUTERNAME").unwrap_or_default(),
            mode
        ),
        0,
        ui::font_normal(),
    );
    let mut buttons = Vec::new();
    let mut icons = Vec::new();
    let dir = modules_dir();
    let mut add = |index: usize, x: i32, y: i32, width: i32, height: i32, description: &str| {
        let m = &MODULES[index];
        let exists = dir.join(m.file).is_file();
        let text = if !exists {
            format!("{}\r\nThiếu tệp", m.label)
        } else if description.is_empty() {
            m.label.to_string()
        } else {
            format!("{}\r\n{}", m.label, description)
        };
        let mut b = Default::default();
        nwg::Button::builder()
            .parent(&home)
            .text(&text)
            .position((x, y))
            .size((width, height))
            .font(Some(if description.is_empty() {
                ui::font_normal()
            } else {
                ui::font_section()
            }))
            .build(&mut b)
            .unwrap();
        unsafe {
            let h = b.handle.hwnd().unwrap();
            SetWindowLongW(
                h,
                GWL_STYLE,
                GetWindowLongW(h, GWL_STYLE) | BS_MULTILINE as i32,
            );
        }
        b.set_enabled(exists);
        if let Some(icon) = icons::attach(&b, m.file) {
            icons.push(icon);
        }
        if index == 6 {
            ui::make_primary(&b);
        }
        buttons.push((index, b));
    };
    let row = ((h - 54 - 244) / 4).clamp(48, 140);
    label("Cài đặt Windows", 44, ui::font_section());
    let half = (w - 60) / 2;
    add(6, 24, 78, half, row + 24, "Chuẩn bị từ Windows đang dùng");
    add(
        7,
        36 + half,
        78,
        half,
        row + 24,
        "Chuẩn bị USB hoặc cài trong WinPE",
    );
    let y = 126 + row;
    label("Sao lưu và khôi phục", y, ui::font_section());
    add(3, 24, y + 32, half, row, "");
    add(13, 36 + half, y + 32, half, row, "");
    let y = y + row + 52;
    label("Hệ thống và bảo trì", y, ui::font_section());
    for (n, i) in [4, 20, 23, 24, 18].into_iter().enumerate() {
        let cols = if n < 3 { 3 } else { 2 };
        let cell = (w - 48 - 12 * (cols - 1)) / cols;
        let col = if n < 3 { n } else { n - 3 } as i32;
        add(
            i,
            24 + col * (cell + 12),
            y + 32 + if n < 3 { 0 } else { row + 10 },
            cell,
            row,
            "",
        );
    }
    let state = Rc::new(Dashboard {
        home,
        home_height: h - 54,
        viewport,
        back,
        title,
        buttons,
        _labels: labels,
        _icons: icons,
        session: RefCell::new(None),
        last_busy: std::cell::Cell::new(-1),
    });
    let s = state.clone();
    nwg::full_bind_event_handler(&window.handle, move |evt, _, handle| {
        if let nwg::Event::OnButtonClick = evt {
            if handle == s.back.handle {
                if let Some(session) = s.session.borrow().as_ref() {
                    session.back();
                }
            } else if let Some((i, _)) = s.buttons.iter().find(|(_, b)| b.handle == handle) {
                s.open(*i);
            }
        }
    });
    let s = state.clone();
    nwg::bind_raw_event_handler(&window.handle, POLL, move |_, msg, w, _| match msg {
        WM_TIMER if w == POLL => {
            s.tick();
            Some(0)
        }
        WM_CLOSE => {
            if let Ok(slot) = s.session.try_borrow() {
                if let Some(session) = slot.as_ref() {
                    session.back();
                } else {
                    nwg::stop_thread_dispatch();
                }
            }
            Some(0)
        }
        _ => None,
    })
    .unwrap();
    let s = state.clone();
    nwg::bind_raw_event_handler(&state.viewport.handle, POLL, move |frame, msg, w, l| {
        if (msg == WM_HSCROLL || msg == WM_VSCROLL) && l == 0 {
            if let Ok(slot) = s.session.try_borrow() {
                if let Some(session) = slot.as_ref() {
                    if !session.view.is_null() {
                        host::scroll(frame, session.view, msg, w);
                    }
                }
            }
            return Some(0);
        }
        None
    })
    .unwrap();
    unsafe {
        assert_ne!(SetTimer(window.handle.hwnd().unwrap(), POLL, 150, None), 0);
    }
    state.buttons[0].1.set_focus();
    (window, state)
}

fn main() {
    qsu_common::log::unified_init("UtilityRebuild");
    // (v0.7.57) Panic lúc khởi động phải HIỆN hộp thoại lỗi rõ,
    // không out trắng: log thật .56 là panic "Loading icons from
    // memory require the image-decoder feature" — GUI subsystem
    // không console nên anh chỉ thấy bấm không lên gì.
    std::panic::set_hook(Box::new(|info| {
        let msg = format!("PANIC launcher: {}", info);
        qsu_common::log::unified_line(&msg);
        unsafe {
            MessageBoxW(
                ptr::null_mut(),
                wide(&format!(
                    "Launcher gặp lỗi và phải đóng.\n\n{}\n\nChi tiết trong UtilityRebuild.log cạnh file chương trình.",
                    info
                ))
                .as_ptr(),
                wide("Utility Rebuild — lỗi khởi động").as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }
    }));
    if !qsu_common::sys::running_in_winpe() && !qsu_common::sys::is_admin() {
        // Nâng quyền thất bại/bị huỷ UAC thì CHẠY TIẾP hiện cửa
        // sổ, không thoát trắng.
        if qsu_common::sys::relaunch_as_admin() {
            return;
        }
        qsu_common::log::unified_line(
            "launcher: nâng quyền admin thất bại/bị huỷ — chạy tiếp hiện giao diện",
        );
    }
    // (v0.7.57) LOGIC MỚI: launcher mở là HIỆN CỬA SỔ NGAY —
    // tuyệt đối không tự chữa token/tự thoát/mở lại ở khởi động
    // launcher (.54-.56 làm vậy, thực địa bấm không lên cửa sổ).
    // Tự chữa token chuyển sang module Cài Win WinPE lúc người
    // dùng bấm mở module đó — nơi thật sự cần quyền DISM.
    let result = std::panic::catch_unwind(|| {
        nwg::init().expect("Không khởi tạo được native-windows-gui");
        let (_window, _state) = build_ui();
        nwg::dispatch_thread_events();
    });
    if result.is_err() {
        qsu_common::log::unified_line(
            "launcher: đã hiện hộp thoại lỗi khởi động, đóng chương trình",
        );
    }
}
