//! qr — Bộ tạo mã QR (ISO/IEC 18004, Byte mode, ECC Level L, Version 1..10)
//! thuần Rust 100% + cửa sổ hiển thị mã QR bằng Win32 GDI / NWG (v0.7.29).
//!
//! Không phụ thuộc bất kỳ crate ngoài hay thư viện ảnh nào. Dùng cho:
//! 1. Quét QR đọc README / hướng dẫn cấu hình trên điện thoại.
//! 2. Quét QR liên kết nhanh Bot Telegram (`https://t.me/<bot>?start=<code_phiên>`)
//!    và Zalo Relay (`{relay}/pair?code=<code_phiên>&machine=<tên_máy>`).
//! 3. Quét QR từ điện thoại để bắn nhanh cấu hình thông báo vào Wizard trên
//!    máy khách từ xa mà không cần gõ tay Token/Secret.

use native_windows_gui as nwg;
use winapi::shared::minwindef::LRESULT;
use winapi::shared::windef::{HBRUSH, HDC, RECT};
use winapi::um::wingdi::{CreateSolidBrush, DeleteObject, RGB};
use winapi::um::winuser::{
    BeginPaint, EndPaint, FillRect, GetClientRect, InvalidateRect, SetForegroundWindow,
    UpdateWindow, PAINTSTRUCT, WM_PAINT,
};

/// Ma trận mã QR đã mã hoá xong (true = điểm đen, false = điểm trắng).
#[derive(Clone, Debug)]
pub struct QrMatrix {
    pub version: usize,
    pub size: usize,
    pub modules: Vec<bool>,
}

impl QrMatrix {
    /// Đọc trạng thái điểm tại `(row, col)`. Ngoài biên trả `false` (vùng trắng quiet zone).
    pub fn get(&self, row: isize, col: isize) -> bool {
        if row < 0 || col < 0 {
            return false;
        }
        let (r, c) = (row as usize, col as usize);
        if r >= self.size || c >= self.size {
            return false;
        }
        self.modules[r * self.size + c]
    }
}

/// Thông số cấu hình Version 1..=10 ở mức sửa lỗi L (ECC Level L).
struct VersionSpec {
    version: usize,
    total_data_codewords: usize,
    ecc_per_block: usize,
    group1_blocks: usize,
    group1_data_cw: usize,
    group2_blocks: usize,
    group2_data_cw: usize,
    align_coords: &'static [usize],
}

const VERSION_SPECS: [VersionSpec; 10] = [
    VersionSpec {
        version: 1,
        total_data_codewords: 19,
        ecc_per_block: 7,
        group1_blocks: 1,
        group1_data_cw: 19,
        group2_blocks: 0,
        group2_data_cw: 0,
        align_coords: &[],
    },
    VersionSpec {
        version: 2,
        total_data_codewords: 34,
        ecc_per_block: 10,
        group1_blocks: 1,
        group1_data_cw: 34,
        group2_blocks: 0,
        group2_data_cw: 0,
        align_coords: &[6, 18],
    },
    VersionSpec {
        version: 3,
        total_data_codewords: 55,
        ecc_per_block: 15,
        group1_blocks: 1,
        group1_data_cw: 55,
        group2_blocks: 0,
        group2_data_cw: 0,
        align_coords: &[6, 22],
    },
    VersionSpec {
        version: 4,
        total_data_codewords: 80,
        ecc_per_block: 20,
        group1_blocks: 1,
        group1_data_cw: 80,
        group2_blocks: 0,
        group2_data_cw: 0,
        align_coords: &[6, 26],
    },
    VersionSpec {
        version: 5,
        total_data_codewords: 108,
        ecc_per_block: 26,
        group1_blocks: 1,
        group1_data_cw: 108,
        group2_blocks: 0,
        group2_data_cw: 0,
        align_coords: &[6, 30],
    },
    VersionSpec {
        version: 6,
        total_data_codewords: 136,
        ecc_per_block: 18,
        group1_blocks: 2,
        group1_data_cw: 68,
        group2_blocks: 0,
        group2_data_cw: 0,
        align_coords: &[6, 34],
    },
    VersionSpec {
        version: 7,
        total_data_codewords: 156,
        ecc_per_block: 20,
        group1_blocks: 2,
        group1_data_cw: 78,
        group2_blocks: 0,
        group2_data_cw: 0,
        align_coords: &[6, 22, 38],
    },
    VersionSpec {
        version: 8,
        total_data_codewords: 194,
        ecc_per_block: 24,
        group1_blocks: 2,
        group1_data_cw: 97,
        group2_blocks: 0,
        group2_data_cw: 0,
        align_coords: &[6, 24, 42],
    },
    VersionSpec {
        version: 9,
        total_data_codewords: 232,
        ecc_per_block: 30,
        group1_blocks: 2,
        group1_data_cw: 116,
        group2_blocks: 0,
        group2_data_cw: 0,
        align_coords: &[6, 26, 46],
    },
    VersionSpec {
        version: 10,
        total_data_codewords: 274,
        ecc_per_block: 18,
        group1_blocks: 2,
        group1_data_cw: 68,
        group2_blocks: 2,
        group2_data_cw: 69,
        align_coords: &[6, 28, 50],
    },
];

fn gf_mul(mut a: u8, mut b: u8) -> u8 {
    let mut p = 0u8;
    for _ in 0..8 {
        if (b & 1) != 0 {
            p ^= a;
        }
        let hi = (a & 0x80) != 0;
        a <<= 1;
        if hi {
            a ^= 0x1D; // x^8 + x^4 + x^3 + x^2 + 1 (0x11D)
        }
        b >>= 1;
    }
    p
}

fn rs_generator_poly(degree: usize) -> Vec<u8> {
    let mut g = vec![0u8; degree];
    g[degree - 1] = 1;
    let mut root = 1u8;
    for _ in 0..degree {
        for j in 0..degree {
            g[j] = gf_mul(g[j], root);
            if j + 1 < degree {
                g[j] ^= g[j + 1];
            }
        }
        root = gf_mul(root, 0x02);
    }
    g
}

fn rs_compute_remainder(data: &[u8], degree: usize) -> Vec<u8> {
    let gen = rs_generator_poly(degree);
    let mut rem = vec![0u8; degree];
    for &b in data {
        let factor = b ^ rem[0];
        rem.remove(0);
        rem.push(0);
        for (r, &g) in rem.iter_mut().zip(gen.iter()) {
            *r ^= gf_mul(g, factor);
        }
    }
    rem
}

fn push_bits(buf: &mut Vec<u8>, bit_len: &mut usize, val: u32, count: usize) {
    for i in (0..count).rev() {
        let bit = ((val >> i) & 1) as u8;
        let byte_idx = *bit_len / 8;
        let bit_idx = 7 - (*bit_len % 8);
        if byte_idx >= buf.len() {
            buf.push(0);
        }
        buf[byte_idx] |= bit << bit_idx;
        *bit_len += 1;
    }
}

/// Mã hoá một chuỗi UTF-8/byte sang ma trận QR (Version 1..=10, ECC Level L).
pub fn encode_qr(text: &str) -> Result<QrMatrix, String> {
    let raw = text.as_bytes();
    let spec = VERSION_SPECS
        .iter()
        .find(|s| {
            let cc_bits = if s.version <= 9 { 8 } else { 16 };
            let max_bytes = (s.total_data_codewords * 8 - 4 - cc_bits) / 8;
            raw.len() <= max_bytes
        })
        .ok_or_else(|| {
            format!(
                "Chuỗi QR quá dài ({} byte, tối đa 271 byte cho Version 10-L).",
                raw.len()
            )
        })?;

    // 1. Tạo luồng bit dữ liệu (Byte mode = 0b0100)
    let mut data_cw = Vec::with_capacity(spec.total_data_codewords);
    let mut bit_len = 0usize;
    push_bits(&mut data_cw, &mut bit_len, 0b0100, 4);
    let cc_bits = if spec.version <= 9 { 8 } else { 16 };
    push_bits(&mut data_cw, &mut bit_len, raw.len() as u32, cc_bits);
    for &b in raw {
        push_bits(&mut data_cw, &mut bit_len, b as u32, 8);
    }
    let capacity_bits = spec.total_data_codewords * 8;
    let term = (capacity_bits - bit_len).min(4);
    push_bits(&mut data_cw, &mut bit_len, 0, term);
    while bit_len % 8 != 0 {
        push_bits(&mut data_cw, &mut bit_len, 0, 1);
    }
    let pads = [0xECu8, 0x11u8];
    let mut pad_idx = 0usize;
    while data_cw.len() < spec.total_data_codewords {
        data_cw.push(pads[pad_idx % 2]);
        pad_idx += 1;
    }

    // 2. Chia block và tính Reed-Solomon ECC, sau đó đan xen (interleave)
    let mut data_blocks: Vec<Vec<u8>> = Vec::new();
    let mut ecc_blocks: Vec<Vec<u8>> = Vec::new();
    let mut offset = 0usize;
    for _ in 0..spec.group1_blocks {
        let blk = data_cw[offset..offset + spec.group1_data_cw].to_vec();
        offset += spec.group1_data_cw;
        ecc_blocks.push(rs_compute_remainder(&blk, spec.ecc_per_block));
        data_blocks.push(blk);
    }
    for _ in 0..spec.group2_blocks {
        let blk = data_cw[offset..offset + spec.group2_data_cw].to_vec();
        offset += spec.group2_data_cw;
        ecc_blocks.push(rs_compute_remainder(&blk, spec.ecc_per_block));
        data_blocks.push(blk);
    }

    let max_data_len = spec.group1_data_cw.max(spec.group2_data_cw);
    let mut all_codewords = Vec::new();
    for i in 0..max_data_len {
        for blk in &data_blocks {
            if i < blk.len() {
                all_codewords.push(blk[i]);
            }
        }
    }
    for i in 0..spec.ecc_per_block {
        for blk in &ecc_blocks {
            all_codewords.push(blk[i]);
        }
    }

    // 3. Dựng ma trận cơ sở và đánh dấu các vùng chức năng (is_function)
    let size = 17 + 4 * spec.version;
    let mut modules = vec![false; size * size];
    let mut is_func = vec![false; size * size];

    let mut set_func = |r: usize, c: usize, val: bool| {
        modules[r * size + c] = val;
        is_func[r * size + c] = true;
    };

    // Timing patterns
    for i in 0..size {
        let v = i % 2 == 0;
        set_func(6, i, v);
        set_func(i, 6, v);
    }

    // 3 Finder patterns + separators
    for &(fr, fc) in &[(3isize, 3isize), (3, size as isize - 4), (size as isize - 4, 3)] {
        for dy in -4..=4 {
            for dx in -4..=4 {
                let r = fr + dy;
                let c = fc + dx;
                if r >= 0 && r < size as isize && c >= 0 && c < size as isize {
                    let dist = dy.abs().max(dx.abs());
                    set_func(r as usize, c as usize, dist != 2 && dist != 4);
                }
            }
        }
    }

    // Alignment patterns
    let coords = spec.align_coords;
    for (i, &ar) in coords.iter().enumerate() {
        for (j, &ac) in coords.iter().enumerate() {
            if (i == 0 && j == 0)
                || (i == 0 && j == coords.len() - 1)
                || (i == coords.len() - 1 && j == 0)
            {
                continue;
            }
            for dy in -2isize..=2 {
                for dx in -2isize..=2 {
                    let dist = dy.abs().max(dx.abs());
                    set_func(
                        (ar as isize + dy) as usize,
                        (ac as isize + dx) as usize,
                        dist != 1,
                    );
                }
            }
        }
    }

    // Đặt chỗ cho Format Information + Dark Module
    for i in 0..9 {
        if i != 6 {
            set_func(8, i, false);
            set_func(i, 8, false);
        }
    }
    for i in 0..8 {
        set_func(8, size - 1 - i, false);
        set_func(size - 1 - i, 8, false);
    }
    set_func(4 * spec.version + 9, 8, true); // Dark module

    // Version information cho Version >= 7
    if spec.version >= 7 {
        let mut rem = spec.version as u32;
        for _ in 0..12 {
            rem = (rem << 1) ^ ((rem >> 11) * 0x1F25);
        }
        let ver_bits = ((spec.version as u32) << 12) | (rem & 0xFFF);
        for i in 0..18 {
            let bit = ((ver_bits >> i) & 1) != 0;
            let a = size - 11 + (i % 3);
            let b = i / 3;
            set_func(a, b, bit);
            set_func(b, a, bit);
        }
    }

    // 4. Rải bit dữ liệu theo đường chữ chi (zig-zag) từ phải sang trái
    let mut bit_idx = 0usize;
    let total_bits = all_codewords.len() * 8;
    let mut right = (size - 1) as isize;
    while right >= 1 {
        if right == 6 {
            right = 5;
        }
        let upward = ((right + 1) & 2) == 0;
        for vert in 0..size {
            let r = if upward { size - 1 - vert } else { vert };
            for j in 0..2 {
                let c = (right - j) as usize;
                if !is_func[r * size + c] {
                    let dark = if bit_idx < total_bits {
                        ((all_codewords[bit_idx / 8] >> (7 - (bit_idx % 8))) & 1) != 0
                    } else {
                        false
                    };
                    modules[r * size + c] = dark;
                    bit_idx += 1;
                }
            }
        }
        right -= 2;
    }

    // 5. Chọn mask tốt nhất trong 8 mask chuẩn (0..8)
    let mut best_modules = modules.clone();
    let mut best_penalty = u32::MAX;
    for mask in 0..8u8 {
        let mut trial = modules.clone();
        for r in 0..size {
            for c in 0..size {
                if !is_func[r * size + c] && mask_bit(mask, r, c) {
                    trial[r * size + c] = !trial[r * size + c];
                }
            }
        }
        draw_format_bits(&mut trial, size, mask);
        let pen = compute_penalty(&trial, size);
        if pen < best_penalty {
            best_penalty = pen;
            best_modules = trial;
        }
    }

    Ok(QrMatrix {
        version: spec.version,
        size,
        modules: best_modules,
    })
}

fn mask_bit(mask: u8, r: usize, c: usize) -> bool {
    match mask {
        0 => (r + c) % 2 == 0,
        1 => r % 2 == 0,
        2 => c % 3 == 0,
        3 => (r + c) % 3 == 0,
        4 => (r / 2 + c / 3) % 2 == 0,
        5 => (r * c) % 2 + (r * c) % 3 == 0,
        6 => ((r * c) % 2 + (r * c) % 3) % 2 == 0,
        _ => ((r + c) % 2 + (r * c) % 3) % 2 == 0,
    }
}

fn draw_format_bits(modules: &mut [bool], size: usize, mask: u8) {
    // ECC Level L = 0b01
    let data = (0b01u32 << 3) | (mask as u32);
    let mut rem = data;
    for _ in 0..10 {
        rem = (rem << 1) ^ ((rem >> 9) * 0x537);
    }
    let bits = ((data << 10) | (rem & 0x3FF)) ^ 0x5412;
    let get_bit = |i: usize| -> bool { ((bits >> i) & 1) != 0 };

    // Top-left
    for i in 0..=5 {
        modules[i * size + 8] = get_bit(i);
    }
    modules[7 * size + 8] = get_bit(6);
    modules[8 * size + 8] = get_bit(7);
    modules[8 * size + 7] = get_bit(8);
    for i in 9..15 {
        modules[8 * size + (14 - i)] = get_bit(i);
    }
    // Top-right & Bottom-left
    for i in 0..8 {
        modules[8 * size + (size - 1 - i)] = get_bit(i);
    }
    for i in 8..15 {
        modules[(size - 15 + i) * size + 8] = get_bit(i);
    }
    modules[(size - 8) * size + 8] = true; // Dark module
}

fn compute_penalty(modules: &[bool], size: usize) -> u32 {
    let mut penalty = 0u32;
    // Rule 1: runs of >= 5 same-color modules in rows/cols
    for r in 0..size {
        let mut run_color = modules[r * size];
        let mut run_len = 1u32;
        for c in 1..size {
            let cur = modules[r * size + c];
            if cur == run_color {
                run_len += 1;
                if run_len == 5 {
                    penalty += 3;
                } else if run_len > 5 {
                    penalty += 1;
                }
            } else {
                run_color = cur;
                run_len = 1;
            }
        }
    }
    for c in 0..size {
        let mut run_color = modules[c];
        let mut run_len = 1u32;
        for r in 1..size {
            let cur = modules[r * size + c];
            if cur == run_color {
                run_len += 1;
                if run_len == 5 {
                    penalty += 3;
                } else if run_len > 5 {
                    penalty += 1;
                }
            } else {
                run_color = cur;
                run_len = 1;
            }
        }
    }
    // Rule 2: 2x2 blocks
    for r in 0..size - 1 {
        for c in 0..size - 1 {
            let v = modules[r * size + c];
            if modules[r * size + c + 1] == v
                && modules[(r + 1) * size + c] == v
                && modules[(r + 1) * size + c + 1] == v
            {
                penalty += 3;
            }
        }
    }
    penalty
}

/// Vẽ ma trận QR lên một vùng chữ nhật `(x, y, box_size, box_size)` trên `hdc`.
pub unsafe fn paint_qr_on_hdc(hdc: HDC, qr: &QrMatrix, x: i32, y: i32, box_size: i32) {
    let white: HBRUSH = CreateSolidBrush(RGB(255, 255, 255));
    let black: HBRUSH = CreateSolidBrush(RGB(0, 0, 0));
    let border: HBRUSH = CreateSolidBrush(RGB(210, 218, 226));

    let outer = RECT {
        left: x - 1,
        top: y - 1,
        right: x + box_size + 1,
        bottom: y + box_size + 1,
    };
    FillRect(hdc, &outer, border);

    let bg = RECT {
        left: x,
        top: y,
        right: x + box_size,
        bottom: y + box_size,
    };
    FillRect(hdc, &bg, white);

    // Quiet zone chuẩn = 4 module mỗi bên
    let quiet = 4usize;
    let total_mods = qr.size + quiet * 2;
    let scale = (box_size / total_mods as i32).max(2);
    let drawn_px = scale * total_mods as i32;
    let start_x = x + (box_size - drawn_px) / 2;
    let start_y = y + (box_size - drawn_px) / 2;

    for r in 0..qr.size {
        for c in 0..qr.size {
            if qr.modules[r * qr.size + c] {
                let mx = start_x + ((c + quiet) as i32) * scale;
                let my = start_y + ((r + quiet) as i32) * scale;
                let rc = RECT {
                    left: mx,
                    top: my,
                    right: mx + scale,
                    bottom: my + scale,
                };
                FillRect(hdc, &rc, black);
            }
        }
    }

    DeleteObject(white as *mut _);
    DeleteObject(black as *mut _);
    DeleteObject(border as *mut _);
}

/// Ngắt dòng thủ công bằng `\r\n` cho nhãn Static của NWG để hướng dẫn
/// nhiều dòng không bị cắt ngang ở mép phải cửa sổ popup QR.
fn wrap_qr_hint(text: &str, max_chars: usize) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    for (li, raw_line) in text.split('\n').enumerate() {
        if li > 0 {
            out.push_str("\r\n");
        }
        let line = raw_line.trim_end_matches('\r');
        let mut line_len = 0usize;
        for word in line.split_whitespace() {
            let wlen = word.chars().count();
            if line_len == 0 {
                out.push_str(word);
                line_len = wlen;
            } else if line_len + 1 + wlen <= max_chars {
                out.push(' ');
                out.push_str(word);
                line_len += 1 + wlen;
            } else {
                out.push_str("\r\n");
                out.push_str(word);
                line_len = wlen;
            }
        }
    }
    out
}

/// Giữ sống cửa sổ QR và các control/handler con; khi dọn cửa sổ cũ đã đóng,
/// gỡ subclass handler trước khi huỷ control và cửa sổ cha để tránh panic NWG.
struct ActiveQrWindow {
    raw_handler: Option<nwg::RawEventHandler>,
    evt_handler: Option<nwg::EventHandler>,
    #[allow(dead_code)]
    labels: Vec<nwg::Label>,
    #[allow(dead_code)]
    inp_payload: nwg::TextInput,
    #[allow(dead_code)]
    btn_open: nwg::Button,
    #[allow(dead_code)]
    btn_close: nwg::Button,
    win: std::rc::Rc<nwg::Window>,
}

impl Drop for ActiveQrWindow {
    fn drop(&mut self) {
        if let Some(ref rh) = self.raw_handler.take() {
            let _ = nwg::unbind_raw_event_handler(rh);
        }
        if let Some(eh) = self.evt_handler.take() {
            nwg::unbind_event_handler(&eh);
        }
    }
}

thread_local! {
    static ACTIVE_QR_WINDOWS: std::cell::RefCell<Vec<ActiveQrWindow>> =
        std::cell::RefCell::new(Vec::new());
}

pub fn hide_pair_popup(url: &str) {
    ACTIVE_QR_WINDOWS.with(|cell| {
        for item in cell.borrow().iter() {
            if item.inp_payload.text() == url {
                item.win.set_visible(false);
            }
        }
    });
}

/// Mở một cửa sổ popup hiển thị mã QR kèm tiêu đề, hướng dẫn và ô liên kết
/// có thể copy (không chặn luồng chính của wizard).
pub fn show_qr_popup(title: &str, heading: &str, hint: &str, payload: &str) {
    static NEXT_QR_HANDLER_ID: std::sync::atomic::AtomicUsize =
        std::sync::atomic::AtomicUsize::new(0x20001);

    let qr = match encode_qr(payload) {
        Ok(q) => q,
        Err(e) => {
            crate::ui::error_box(title, &e);
            return;
        }
    };

    let f_sec = crate::ui::font_section();
    let f_norm = crate::ui::font_normal();
    let f_small = crate::ui::font_small();
    let f_mono = crate::ui::font_mono();
    let f_btn = crate::ui::font_button();

    const DESIGN_W: i32 = 540;
    const DESIGN_H: i32 = 560;
    const QR_TOP: i32 = 104;
    const QR_BOT: i32 = 424;

    let mut win = Default::default();
    if nwg::Window::builder()
        .size((DESIGN_W, DESIGN_H))
        .position((280, 120))
        .title(title)
        .flags(nwg::WindowFlags::WINDOW)
        .build(&mut win)
        .is_err()
    {
        return;
    }
    crate::ui::set_window_icon(&win);

    let lbl_head = crate::ui::add_label(&win, heading, f_sec, (16, 12), (508, 26));
    let hint_wrapped = wrap_qr_hint(hint, 68);
    let lbl_hint = crate::ui::add_label(&win, &hint_wrapped, f_small, (16, 40), (508, 58));

    // Khung hiển thị nội dung chuỗi QR bên dưới hình vẽ
    let lbl_link =
        crate::ui::add_label(&win, "Nội dung / Liên kết QR:", f_norm, (16, 432), (240, 22));
    let mut inp_payload = Default::default();
    let _ = nwg::TextInput::builder()
        .text(payload)
        .font(Some(f_mono))
        .readonly(true)
        .parent(&win)
        .build(&mut inp_payload);
    inp_payload.set_position(16, 456);
    inp_payload.set_size(508, 28);

    let mut btn_open = Default::default();
    let is_url = payload.starts_with("http://") || payload.starts_with("https://");
    if is_url {
        let _ = nwg::Button::builder()
            .text("Mở trên trình duyệt")
            .font(Some(f_btn))
            .parent(&win)
            .build(&mut btn_open);
        btn_open.set_position(16, 500);
        btn_open.set_size(190, 34);
    }

    let mut btn_close = Default::default();
    let _ = nwg::Button::builder()
        .text("Đóng cửa sổ QR")
        .font(Some(f_btn))
        .parent(&win)
        .build(&mut btn_close);
    btn_close.set_position(364, 500);
    btn_close.set_size(160, 34);
    crate::ui::make_primary(&btn_close);

    // Gắn raw handler với ID > 0xFFFF (NWG dành riêng <= 0xFFFF).
    // Tính toạ độ vẽ theo tỉ lệ kích thước client thực tế để tương thích mọi mức DPI.
    let qr_paint = qr.clone();
    let raw_id = NEXT_QR_HANDLER_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let raw_handler = nwg::bind_raw_event_handler(&win.handle, raw_id, move |hwnd, msg, w, l| {
        if msg == WM_PAINT {
            unsafe {
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let hdc = BeginPaint(hwnd, &mut ps);
                let mut rc: RECT = std::mem::zeroed();
                GetClientRect(hwnd, &mut rc);
                let top_y = rc.bottom * QR_TOP / DESIGN_H;
                let bot_y = rc.bottom * QR_BOT / DESIGN_H;
                let avail_h = (bot_y - top_y).max(160);
                let pad_x = (rc.right * 32 / DESIGN_W).max(24);
                let avail_w = (rc.right - pad_x).max(160);
                let box_sz = avail_h.min(avail_w);
                let x = ((rc.right - box_sz) / 2).max(8);
                let y = top_y + (avail_h - box_sz) / 2;
                paint_qr_on_hdc(hdc, &qr_paint, x, y, box_sz);
                EndPaint(hwnd, &ps);
            }
            return Some(0 as LRESULT);
        }
        let _ = (w, l);
        None
    });

    let win_handle = win.handle;
    let close_handle = btn_close.handle;
    let open_handle = btn_open.handle;
    let payload_owned = payload.to_string();
    let win_clone = std::rc::Rc::new(win);
    let win_for_evt = win_clone.clone();

    let evt_handler = nwg::full_bind_event_handler(&win_handle, move |evt, _data, handle| {
        match evt {
            nwg::Event::OnButtonClick => {
                if handle == close_handle {
                    win_for_evt.set_visible(false);
                } else if is_url && handle == open_handle {
                    let _ = crate::cmd::run_capture("cmd.exe", &["/C", "start", "", &payload_owned]);
                }
            }
            nwg::Event::OnWindowClose => {
                if handle == win_handle {
                    win_for_evt.set_visible(false);
                }
            }
            _ => {}
        }
    });

    win_clone.set_visible(true);
    if let Some(hwnd) = win_handle.hwnd() {
        unsafe {
            SetForegroundWindow(hwnd);
            InvalidateRect(hwnd, std::ptr::null(), 1);
            UpdateWindow(hwnd);
        }
    }

    // Giữ cửa sổ và các control/handler sống trong thread-local của luồng giao diện.
    ACTIVE_QR_WINDOWS.with(|cell| {
        let mut list = cell.borrow_mut();
        list.retain(|item| item.win.visible());
        list.push(ActiveQrWindow {
            raw_handler: raw_handler.ok(),
            evt_handler: Some(evt_handler),
            labels: vec![lbl_head, lbl_hint, lbl_link],
            inp_payload,
            btn_open,
            btn_close,
            win: win_clone,
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_urls_into_valid_qr_matrices() {
        let m1 = encode_qr("https://t.me/gfwin_bot?start=QSU_8F3A").expect("qr v3");
        assert_eq!(m1.size, 17 + 4 * m1.version);
        // Ba góc Finder Pattern luôn có tâm đen tại (3,3), (3, size-4), (size-4, 3)
        assert!(m1.get(3, 3));
        assert!(m1.get(3, (m1.size - 4) as isize));
        assert!(m1.get((m1.size - 4) as isize, 3));

        let m2 = encode_qr("https://github.com/Khoavila12889/gf_tools#readme").expect("qr readme");
        assert!(m2.version >= 3 && m2.version <= 10);
        assert_eq!(m2.modules.len(), m2.size * m2.size);
    }
}
