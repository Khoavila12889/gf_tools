use super::*;
use std::process::{Child, Command};
use winapi::shared::windef::HWND;

pub struct Session {
    pub child: Child,
    pub view: HWND,
    pub index: usize,
}
struct Find {
    pid: u32,
    key: Vec<u16>,
    view: HWND,
}

unsafe extern "system" fn find(hwnd: HWND, data: isize) -> i32 {
    let f = &mut *(data as *mut Find);
    let mut pid = 0;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if pid == f.pid && !GetPropW(hwnd, f.key.as_ptr()).is_null() {
        f.view = hwnd;
        return 0;
    }
    1
}

impl Session {
    pub fn start(index: usize) -> std::io::Result<Self> {
        let dir = modules_dir();
        let file = MODULES[index].file;
        qsu_common::log::unified_line(&format!(
            "start_module {}: winpe={} [{}] [{}] [{}]",
            file,
            qsu_common::sys::running_in_winpe(),
            qsu_common::sys::audit_token_privileges(),
            qsu_common::sys::token_identity_line(),
            qsu_common::sys::parent_process_line()
        ));
        // CreateProcessW kế thừa quyền launcher, kể cả trong WinPE.
        let child = Command::new(dir.join(file))
            .current_dir(dir)
            .env(ui::HOSTED, "1")
            .spawn()?;
        Ok(Self { child, view: ptr::null_mut(), index })
    }
    pub fn attach(&mut self, frame: HWND) -> bool {
        let mut f = Find {
            pid: self.child.id(),
            key: wide(ui::READY),
            view: ptr::null_mut(),
        };
        unsafe {
            EnumWindows(Some(find), &mut f as *mut _ as isize);
            let h = f.view;
            if h.is_null() {
                return false;
            }
            let mut r: RECT = std::mem::zeroed();
            GetClientRect(h, &mut r);
            let old = GetWindowLongW(h, GWL_STYLE) as u32;
            let style =
                (old & !(WS_POPUP | WS_OVERLAPPEDWINDOW | WS_VISIBLE)) | WS_CHILD | WS_CLIPSIBLINGS;
            // IsDialogMessageW phải duyệt được cả cây control lồng nhau.
            // Thiếu WS_EX_CONTROLPARENT có thể khiến Tab lặp vô hạn khi
            // rời ô nhập cuối cùng trên trang Thông báo của wizard.
            let ex = GetWindowLongW(h, GWL_EXSTYLE);
            SetWindowLongW(h, GWL_EXSTYLE, ex | WS_EX_CONTROLPARENT as i32);
            SetWindowLongW(h, GWL_STYLE, style as i32);
            SetParent(h, frame);
            if GetParent(h) != frame {
                SetWindowLongW(h, GWL_EXSTYLE, ex);
                SetWindowLongW(h, GWL_STYLE, old as i32);
                ShowWindow(h, SW_SHOW);
                return false;
            }
            self.view = h;
            SetWindowPos(
                h,
                ptr::null_mut(),
                0,
                0,
                r.right,
                r.bottom,
                SWP_FRAMECHANGED | SWP_NOZORDER | SWP_NOACTIVATE,
            );
            fit(frame, r.bottom);
            layout(frame, h, r.right, r.bottom);
            ShowWindow(h, SW_SHOW);
            SetFocus(h);
        }
        true
    }
    pub fn back(&self) {
        unsafe {
            let mut pid = 0;
            if !self.view.is_null()
                && GetWindowThreadProcessId(self.view, &mut pid) != 0
                && pid == self.child.id()
                && IsWindowEnabled(self.view) != 0
            {
                PostMessageW(self.view, WM_CLOSE, 0, 0);
            }
        }
    }
}

unsafe fn scroll_info(frame: HWND, bar: u32) -> SCROLLINFO {
    let mut si: SCROLLINFO = std::mem::zeroed();
    si.cbSize = std::mem::size_of::<SCROLLINFO>() as u32;
    si.fMask = SIF_ALL;
    GetScrollInfo(frame, bar as i32, &mut si);
    si
}
unsafe fn position(frame: HWND, view: HWND) {
    let mut r: RECT = std::mem::zeroed();
    GetClientRect(frame, &mut r);
    let x = scroll_info(frame, SB_HORZ);
    let y = scroll_info(frame, SB_VERT);
    let left = ((r.right - x.nMax - 1) / 2).max(0) - x.nPos;
    SetWindowPos(
        view,
        ptr::null_mut(),
        left,
        -y.nPos,
        0,
        0,
        SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
    );
}
unsafe fn layout(frame: HWND, view: HWND, width: i32, height: i32) {
    // Hai lượt vì thanh cuộn dọc có thể làm thiếu chiều ngang và ngược lại.
    ShowScrollBar(frame, SB_BOTH as i32, 0);
    for _ in 0..2 {
        let mut r: RECT = std::mem::zeroed();
        GetClientRect(frame, &mut r);
        for (bar, size, page) in [(SB_HORZ, width, r.right), (SB_VERT, height, r.bottom)] {
            let mut si = scroll_info(frame, bar);
            si.fMask = SIF_RANGE | SIF_PAGE | SIF_POS;
            si.nMin = 0;
            si.nMax = size - 1;
            si.nPage = page as u32;
            si.nPos = 0;
            SetScrollInfo(frame, bar as i32, &si, 1);
        }
    }
    position(frame, view);
}

pub fn scroll(frame: HWND, view: HWND, msg: u32, w: usize) {
    unsafe {
        let bar = if msg == WM_HSCROLL { SB_HORZ } else { SB_VERT };
        let mut si = scroll_info(frame, bar);
        si.nPos = match w as u16 as isize {
            SB_BOTTOM => si.nMax,
            SB_TOP => 0,
            SB_LINEUP => si.nPos - 32,
            SB_LINEDOWN => si.nPos + 32,
            SB_PAGEUP => si.nPos - si.nPage as i32,
            SB_PAGEDOWN => si.nPos + si.nPage as i32,
            SB_THUMBTRACK | SB_THUMBPOSITION => si.nTrackPos,
            _ => return,
        };
        si.fMask = SIF_POS;
        SetScrollInfo(frame, bar as i32, &si, 1);
        position(frame, view);
    }
}

// Giữ nguyên HWND và vị trí ngang. Chỉ nới chiều cao đủ cho công cụ
// hiện tại, giới hạn trong vùng làm việc của màn hình đang sử dụng.
pub fn fit(frame: HWND, content: i32) {
    unsafe {
        let root = GetParent(frame);
        let mut monitor: MONITORINFO = std::mem::zeroed();
        monitor.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(
            MonitorFromWindow(root, MONITOR_DEFAULTTONEAREST),
            &mut monitor,
        ) == 0
        {
            return;
        }
        let area = monitor.rcWork;
        let mut outer: RECT = std::mem::zeroed();
        let mut client: RECT = std::mem::zeroed();
        GetWindowRect(root, &mut outer);
        GetClientRect(root, &mut client);
        let chrome = outer.bottom - outer.top - client.bottom;
        let height = (content + 54 + chrome).min(area.bottom - area.top);
        let y = ((outer.top + outer.bottom - height) / 2).clamp(area.top, area.bottom - height);
        SetWindowPos(
            root,
            ptr::null_mut(),
            outer.left,
            y,
            outer.right - outer.left,
            height,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
        SetWindowPos(
            frame,
            ptr::null_mut(),
            0,
            54,
            client.right,
            height - chrome - 54,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}
