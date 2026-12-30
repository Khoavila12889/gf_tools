//! ĐĨA VẬT LÝ + chế độ XOÁ TOÀN BỘ Ổ ĐĨA ("Cài mới hoàn toàn").
//!
//! Bổ sung cho `sys.rs` (vốn chỉ liệt kê VOLUME có ký tự ổ): module này
//! liệt kê từng ĐĨA VẬT LÝ (PhysicalDriveN) kèm serial phần cứng, model,
//! dung lượng và danh sách phân vùng ĐẦY ĐỦ (kể cả phân vùng không ký
//! tự như EFI/MSR/Recovery) — toàn bộ bằng IOCTL gốc, không WMI, không
//! phân tích output diskpart (bị bản địa hoá):
//!
//! - Serial/model: IOCTL_STORAGE_QUERY_PROPERTY (STORAGE_DEVICE_DESCRIPTOR
//!   được phân tích theo offset tài liệu vì winapi 0.3 không định nghĩa
//!   struct này).
//! - Dung lượng đĩa: IOCTL_DISK_GET_LENGTH_INFO.
//! - Phân vùng + loại (EFI/MSR/Recovery): IOCTL_DISK_GET_DRIVE_LAYOUT_EX.
//! - Ký tự ổ/nhãn/serial volume: liệt kê mọi volume bằng
//!   FindFirstVolumeW + IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS để gắn
//!   volume vào đúng (đĩa, offset) của phân vùng trong layout.
//!
//! Liệt kê (`enumerate_disks`) có chẩn đoán + dự phòng: tiêu chí tồn
//! tại của đĩa là mở được handle (không còn phụ thuộc một IOCTL
//! dung lượng duy nhất như bản đầu), và khi đường IOCTL thiếu đĩa
//! hoặc thiếu serial thì hợp nhất thêm PowerShell Get-Disk (JSON)
//! và diskpart (list/detail — phân tích theo mẫu, không theo nhãn
//! bản địa hoá). Mọi lỗi đều được ghi vào `DiskEnumeration::diag`.
//!
//! Phần WIPE sinh script diskpart chia lại đĩa từ đầu (GPT: EFI 260MB /
//! MSR 500MB / Recovery 1024MB / Windows — thứ tự và kích thước khớp
//! công thức chia tay đã kiểm chứng thực địa với WinNTSetup, từ
//! v0.7.22; MBR: System Reserved 100MB / Windows / Recovery 1024MB),
//! chạy script, rồi xác minh lại bằng liệt kê thật. Đĩa đích luôn được nhận diện bằng SERIAL
//! PHẦN CỨNG — không bao giờ chỉ bằng số thứ tự hay ký tự ổ.

use std::ptr;
use std::sync::Arc;

use winapi::shared::guiddef::GUID;
use winapi::shared::minwindef::DWORD;
use winapi::um::errhandlingapi::GetLastError;
use winapi::um::fileapi::{
    CreateFileW, FindFirstVolumeW, FindNextVolumeW, FindVolumeClose, GetDriveTypeW,
    GetFileAttributesW, GetLogicalDrives, GetVolumeInformationW,
    GetVolumeNameForVolumeMountPointW, GetVolumePathNamesForVolumeNameW,
    INVALID_FILE_ATTRIBUTES, OPEN_EXISTING,
};
use winapi::um::winbase::SetVolumeMountPointW;

// winapi 0.3 không khai bản W của ba hàm này — khai extern trực tiếp.
extern "system" {
    fn DefineDosDeviceW(flags: DWORD, device_name: *const u16, target_path: *const u16) -> i32;
    fn DeleteVolumeMountPointW(mount_point: *const u16) -> i32;
    fn QueryDosDeviceW(
        device_name: *const u16,
        target_path: *mut u16,
        max: DWORD,
    ) -> DWORD;
}
use winapi::um::handleapi::{CloseHandle, INVALID_HANDLE_VALUE};
use winapi::um::ioapiset::DeviceIoControl;
use winapi::um::winioctl::{
    DRIVE_LAYOUT_INFORMATION_EX, GET_LENGTH_INFORMATION, IOCTL_DISK_GET_DRIVE_LAYOUT_EX,
    IOCTL_DISK_GET_LENGTH_INFO, IOCTL_STORAGE_QUERY_PROPERTY, IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS,
    PARTITION_INFORMATION_EX, VOLUME_DISK_EXTENTS,
};
use winapi::um::winnt::{FILE_SHARE_READ, FILE_SHARE_WRITE, GENERIC_READ, HANDLE};

use crate::cmd;
use crate::log::Logger;
use crate::sys::{self, PartitionStyle};

const GB: u64 = 1_073_741_824;
const MB: u64 = 1_048_576;

/// Dung lượng tối thiểu của đĩa đích wipe (đặc tả §6b): dưới mức này
/// phân vùng Windows sau khi chia sẽ quá chật, từ chối ngay từ đầu.
pub const MIN_WIPE_DISK_BYTES: u64 = 25 * GB;

// GUID loại phân vùng GPT (dạng chuỗi chuẩn hoá để so sánh)
const GPT_EFI: &str = "C12A7328-F81F-11D2-BA4B-00A0C93EC93B";
const GPT_MSR: &str = "E3C9E316-0B5C-4DB8-817D-F92DF00215AE";
const GPT_RECOVERY: &str = "DE94BBA4-06D1-4D40-A16A-BFD50179D6AC";

// ---------------------------------------------------------------------------
// Kiểu dữ liệu
// ---------------------------------------------------------------------------
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PartKind {
    Normal,
    Efi,
    Msr,
    Recovery,
    System, // System Reserved (MBR, có cờ boot)
    Unknown,
}

impl PartKind {
    pub fn label_vi(&self) -> &'static str {
        match self {
            PartKind::Normal => "Phân vùng thường",
            PartKind::Efi => "EFI System",
            PartKind::Msr => "MSR (đệm Microsoft)",
            PartKind::Recovery => "Recovery",
            PartKind::System => "System Reserved",
            PartKind::Unknown => "Không rõ loại",
        }
    }
}

#[derive(Debug, Clone)]
pub struct DiskPartition {
    pub number: u32,
    pub offset: u64,
    pub size: u64,
    pub kind: PartKind,
    /// Ký tự ổ nếu phân vùng đang được gán (EFI/MSR/Recovery thường None)
    pub letter: Option<char>,
    /// MỌI ký tự ổ đang gắn vào volume này (v0.7.63): một ESP bị
    /// gán ký tự nhiều lần qua các lượt cứu boot hiện thành hàng
    /// loạt ổ SYSTEM G:/H:/I:... trong This PC dù chỉ là MỘT phân
    /// vùng — phải biết đủ để dùng lại một ký tự, gỡ phần thừa,
    /// không gán thêm ký tự mới mỗi lượt.
    pub letters: Vec<char>,
    pub label: String,
    pub fs: String,
    /// Serial của volume (0 nếu không đọc được — MSR không có volume)
    pub volume_serial: u32,
    /// GUID DUY NHẤT của phân vùng trên đĩa GPT (PartitionId) — định
    /// danh vật lý ổn định dùng cho chế độ "rebuild" (v0.7.13) để
    /// đối chiếu phân vùng cần xoá mà không phụ thuộc ký tự ổ/nhãn.
    /// Rỗng với đĩa MBR và với phân vùng đến từ đường liệt kê dự
    /// phòng (diskpart không cho thông tin này).
    pub part_guid: String,
}

impl DiskPartition {
    /// Một dòng mô tả phân vùng cho danh sách cảnh báo xoá dữ liệu.
    pub fn describe(&self) -> String {
        format!(
            "{} — {} — {} — {}",
            self.letter.map(|c| format!("{}:", c)).unwrap_or_else(|| "(không ký tự ổ)".to_string()),
            if self.label.is_empty() { "(không nhãn)".to_string() } else { self.label.clone() },
            sys::format_gb(self.size),
            self.kind.label_vi()
        )
    }
}

#[derive(Debug, Clone)]
pub struct PhysicalDisk {
    pub number: u32,
    /// Serial phần cứng của đĩa (đã cắt khoảng trắng đầu/cuối)
    pub serial: String,
    pub model: String,
    pub size: u64,
    pub style: PartitionStyle,
    pub partitions: Vec<DiskPartition>,
    /// true khi định danh của đĩa đến từ đường DỰ PHÒNG (PowerShell
    /// Get-Disk / diskpart) vì đường IOCTL không đọc được — danh sách
    /// phân vùng khi đó có thể không đầy đủ (chỉ gồm các volume có ký
    /// tự ổ đọc được qua diskpart) nên phía gọi phải thận trọng khi
    /// suy luận "đĩa không chứa ổ X" từ danh sách phân vùng rỗng.
    pub from_fallback: bool,
}

impl PhysicalDisk {
    pub fn contains_letter(&self, letter: char) -> bool {
        self.partitions.iter().any(|p| p.letter == Some(letter))
    }
    /// Đĩa có phân vùng EFI System hay không — phán quyết theo
    /// ĐÚNG liệt kê phân vùng (PartKind::Efi theo GUID loại GPT)
    /// mà `finalize_boot` dùng để tìm phân vùng boot. Dùng cho
    /// TIỀN KIỂM trước khi cài theo phân vùng (v0.7.28): đích
    /// preserve trên đĩa GPT không có EFI thì bước chốt boot
    /// chắc chắn thất bại sau khi bung ảnh — chặn từ đầu thay
    /// vì để chết ở bcdboot. Lưu ý: đĩa liệt kê bằng đường dự
    /// phòng (from_fallback) có thể thiếu phân vùng không có
    /// ký tự ổ (đúng là EFI) — phía gọi phải bỏ qua kiểm tra
    /// khi from_fallback để tránh chặn nhầm.
    pub fn has_efi_partition(&self) -> bool {
        self.partitions.iter().any(|p| p.kind == PartKind::Efi)
    }
    /// Danh sách mọi phân vùng trên đĩa (mỗi phân vùng một dòng) — dùng
    /// cho cảnh báo "toàn bộ dữ liệu trên các phân vùng này sẽ bị xoá".
    pub fn describe_partitions(&self) -> String {
        if self.partitions.is_empty() {
            return "(đĩa chưa có phân vùng nào)".to_string();
        }
        self.partitions
            .iter()
            .map(|p| format!("  - {}", p.describe()))
            .collect::<Vec<_>>()
            .join("\n")
    }
    /// Dòng tóm tắt một đĩa cho danh sách chọn (combo/list).
    pub fn summary(&self) -> String {
        format!(
            "Đĩa {} — {} — {} — serial {} — {} ({} phân vùng){}",
            self.number,
            if self.model.is_empty() { "(không rõ model)" } else { self.model.as_str() },
            sys::format_gb(self.size),
            if self.serial.is_empty() { "(không đọc được)" } else { self.serial.as_str() },
            match self.style {
                PartitionStyle::Gpt => "GPT",
                PartitionStyle::Mbr => "MBR",
                PartitionStyle::Unknown => "chưa rõ kiểu",
            },
            self.partitions.len(),
            if self.from_fallback { " — (liệt kê dự phòng)" } else { "" }
        )
    }
}

/// Chuẩn hoá serial đĩa để so sánh (serial người dùng gõ tay, serial
/// trong stage.json, serial đọc trực tiếp): chỉ giữ ký tự chữ/số và
/// viết hoa — bỏ qua khác biệt khoảng trắng/dấu gạch do cách hiển thị.
pub fn normalize_disk_serial(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_uppercase()
}

/// Tìm đĩa theo serial (so sánh đã chuẩn hoá). Chỉ trả về khi khớp
/// ĐÚNG MỘT đĩa — khớp nhiều đĩa (serial trùng bất thường) coi như
/// không xác định được, thà dừng còn hơn wipe nhầm.
pub fn find_disk_by_serial<'a>(disks: &'a [PhysicalDisk], serial: &str) -> Option<&'a PhysicalDisk> {
    let want = normalize_disk_serial(serial);
    if want.is_empty() {
        return None;
    }
    let mut hits = disks
        .iter()
        .filter(|d| normalize_disk_serial(&d.serial) == want);
    let first = hits.next()?;
    if hits.next().is_some() {
        return None;
    }
    Some(first)
}

// ---------------------------------------------------------------------------
// Truy vấn IOCTL mức thấp
// ---------------------------------------------------------------------------
/// Mở handle và giữ lại GetLastError khi thất bại — liệt kê đĩa cần
/// mã lỗi thật để chẩn đoán (bản cũ nuốt hết lỗi nên đĩa "biến mất"
/// khỏi danh sách mà không để lại dấu vết nào).
fn open_path_err(path: &str, access: u32) -> Result<HANDLE, DWORD> {
    unsafe {
        let w = sys::wide(path);
        let h = CreateFileW(
            w.as_ptr(),
            access,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            ptr::null_mut(),
            OPEN_EXISTING,
            0,
            ptr::null_mut(),
        );
        if h == INVALID_HANDLE_VALUE {
            Err(GetLastError())
        } else {
            Ok(h)
        }
    }
}

fn open_path(path: &str, access: u32) -> Option<HANDLE> {
    open_path_err(path, access).ok()
}

/// Như `ioctl` nhưng trả GetLastError (đọc NGAY sau DeviceIoControl,
/// trước khi CloseHandle kịp ghi đè).
fn ioctl_err(handle: HANDLE, code: u32, input: &[u8], output: &mut [u8]) -> Result<usize, DWORD> {
    unsafe {
        let mut returned: DWORD = 0;
        let ok = DeviceIoControl(
            handle,
            code,
            input.as_ptr() as *mut winapi::ctypes::c_void,
            input.len() as DWORD,
            output.as_mut_ptr() as *mut winapi::ctypes::c_void,
            output.len() as DWORD,
            &mut returned,
            ptr::null_mut(),
        );
        if ok == 0 {
            Err(GetLastError())
        } else {
            Ok(returned as usize)
        }
    }
}

fn ioctl(handle: HANDLE, code: u32, input: &[u8], output: &mut [u8]) -> Option<usize> {
    ioctl_err(handle, code, input, output).ok()
}

fn read_c_string(buf: &[u8], offset: usize) -> String {
    if offset == 0 || offset >= buf.len() {
        return String::new();
    }
    let end = buf[offset..]
        .iter()
        .position(|&b| b == 0)
        .map(|p| offset + p)
        .unwrap_or(buf.len());
    String::from_utf8_lossy(&buf[offset..end]).trim().to_string()
}

fn read_u32(buf: &[u8], offset: usize) -> u32 {
    if offset + 4 > buf.len() {
        return 0;
    }
    u32::from_le_bytes([buf[offset], buf[offset + 1], buf[offset + 2], buf[offset + 3]])
}

/// Serial phần cứng + model của PhysicalDriveN qua
/// IOCTL_STORAGE_QUERY_PROPERTY. STORAGE_DEVICE_DESCRIPTOR (offset
/// theo tài liệu Microsoft): VendorIdOffset @12, ProductIdOffset @16,
/// ProductRevisionOffset @20, SerialNumberOffset @24.
/// Như `query_serial_model` nhưng kèm ghi chú chẩn đoán khi không
/// đọc được (mở handle lỗi mã bao nhiêu / IOCTL lỗi mã bao nhiêu /
/// descriptor có offset rỗng) — phục vụ log liệt kê đĩa.
fn query_serial_model_full(number: u32) -> (String, String, Option<String>) {
    let path = format!("\\\\.\\PhysicalDrive{}", number);
    // IOCTL này cần quyền đọc; dự phòng mở không quyền nếu bị chặn.
    let handle = match open_path_err(&path, GENERIC_READ).or_else(|_| open_path_err(&path, 0)) {
        Ok(h) => h,
        Err(e) => {
            return (
                String::new(),
                String::new(),
                Some(format!("mở {} để đọc serial/model thất bại (GetLastError={})", path, e)),
            )
        }
    };
    // STORAGE_PROPERTY_QUERY: PropertyId=0 (StorageDeviceProperty),
    // QueryType=0 (PropertyStandardQuery)
    let query = [0u8; 12];
    let mut buf = vec![0u8; 4096];
    let res = ioctl_err(handle, IOCTL_STORAGE_QUERY_PROPERTY, &query, &mut buf);
    unsafe { CloseHandle(handle) };
    if let Err(e) = res {
        return (
            String::new(),
            String::new(),
            Some(format!("IOCTL_STORAGE_QUERY_PROPERTY lỗi (GetLastError={})", e)),
        );
    }
    let model_off = read_u32(&buf, 16) as usize;
    let serial_off = read_u32(&buf, 24) as usize;
    let model = read_c_string(&buf, model_off);
    let serial = read_c_string(&buf, serial_off);
    let note = if serial.is_empty() && model.is_empty() {
        Some(format!(
            "descriptor không chứa chuỗi serial/model (offset serial={}, model={}) — driver lưu trữ không cung cấp",
            serial_off, model_off
        ))
    } else if serial.is_empty() {
        Some(format!("descriptor có model nhưng offset serial={} (rỗng)", serial_off))
    } else {
        None
    };
    (serial, model, note)
}

/// Dung lượng đĩa + mã lỗi khi không đọc được (None = đọc thành công).
fn query_disk_length(number: u32) -> (u64, Option<DWORD>) {
    let path = format!("\\\\.\\PhysicalDrive{}", number);
    let handle = match open_path_err(&path, 0) {
        Ok(h) => h,
        Err(e) => return (0, Some(e)),
    };
    let mut buf = [0u8; 8];
    let res = ioctl_err(handle, IOCTL_DISK_GET_LENGTH_INFO, &[], &mut buf);
    unsafe { CloseHandle(handle) };
    match res {
        Ok(_) => {
            let info = buf.as_ptr() as *const GET_LENGTH_INFORMATION;
            (unsafe { *(*info).Length.QuadPart() as u64 }, None)
        }
        Err(e) => (0, Some(e)),
    }
}

fn guid_string(g: &GUID) -> String {
    format!(
        "{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}",
        g.Data1, g.Data2, g.Data3, g.Data4[0], g.Data4[1], g.Data4[2], g.Data4[3], g.Data4[4],
        g.Data4[5], g.Data4[6], g.Data4[7]
    )
}

struct RawPart {
    offset: u64,
    size: u64,
    number: u32,
    kind: PartKind,
    /// GUID duy nhất của phân vùng (chỉ GPT; MBR để rỗng)
    part_guid: String,
}

/// Layout phân vùng của PhysicalDriveN qua IOCTL_DISK_GET_DRIVE_LAYOUT_EX
/// (buffer lớn như sys::disk_partition_style — IOCTL này cần buffer đủ
/// cho toàn bộ layout).
fn query_layout(number: u32) -> (PartitionStyle, Vec<RawPart>, Option<DWORD>) {
    let path = format!("\\\\.\\PhysicalDrive{}", number);
    let handle = match open_path_err(&path, 0) {
        Ok(h) => h,
        Err(e) => return (PartitionStyle::Unknown, Vec::new(), Some(e)),
    };
    let mut buf = vec![0u8; 65536];
    let res = ioctl_err(handle, IOCTL_DISK_GET_DRIVE_LAYOUT_EX, &[], &mut buf);
    unsafe { CloseHandle(handle) };
    if let Err(e) = res {
        return (PartitionStyle::Unknown, Vec::new(), Some(e));
    }
    unsafe {
        let layout = buf.as_ptr() as *const DRIVE_LAYOUT_INFORMATION_EX;
        let style = match (*layout).PartitionStyle {
            1 => PartitionStyle::Gpt,
            0 => PartitionStyle::Mbr,
            _ => PartitionStyle::Unknown,
        };
        let count = ((*layout).PartitionCount as usize).min(128);
        let base = &(*layout).PartitionEntry[0] as *const PARTITION_INFORMATION_EX;
        let mut parts = Vec::new();
        for i in 0..count {
            let e = &*base.add(i);
            let (kind, part_guid) = match e.PartitionStyle {
                1 => {
                    // GPT: loại theo GUID loại phân vùng; đồng thời
                    // giữ GUID DUY NHẤT của phân vùng (PartitionId)
                    // cho chế độ rebuild đối chiếu khi xoá.
                    let k = match guid_string(&e.u.Gpt().PartitionType).as_str() {
                        GPT_EFI => PartKind::Efi,
                        GPT_MSR => PartKind::Msr,
                        GPT_RECOVERY => PartKind::Recovery,
                        _ => PartKind::Normal,
                    };
                    (k, guid_string(&e.u.Gpt().PartitionId))
                }
                0 => {
                    // MBR: loại theo partition type + cờ boot
                    let m = e.u.Mbr();
                    let k = if m.PartitionType == 0x27 {
                        PartKind::Recovery
                    } else if m.PartitionType == 0xEF {
                        PartKind::Efi
                    } else if m.BootIndicator != 0 {
                        PartKind::System
                    } else {
                        PartKind::Normal
                    };
                    (k, String::new())
                }
                _ => (PartKind::Unknown, String::new()),
            };
            parts.push(RawPart {
                offset: *e.StartingOffset.QuadPart() as u64,
                size: *e.PartitionLength.QuadPart() as u64,
                number: e.PartitionNumber,
                kind,
                part_guid,
            });
        }
        (style, parts, None)
    }
}

// ---------------------------------------------------------------------------
// Gắn volume (ký tự ổ/nhãn/serial) vào phân vùng theo (đĩa, offset)
// ---------------------------------------------------------------------------
struct VolumeMatch {
    disk: u32,
    offset: u64,
    size: u64,
    letter: Option<char>,
    letters: Vec<char>,
    label: String,
    fs: String,
    serial: u32,
}

/// Extent đầu tiên của một volume path (đĩa + offset + độ dài).
fn volume_extent(volume_path: &str) -> Option<(u32, u64, u64)> {
    let trimmed = volume_path.trim_end_matches('\\');
    let handle = open_path(trimmed, 0)?;
    let mut buf = vec![0u8; 1024];
    let res = ioctl(handle, IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS, &[], &mut buf);
    unsafe { CloseHandle(handle) };
    res?;
    unsafe {
        let ext = buf.as_ptr() as *const VOLUME_DISK_EXTENTS;
        if (*ext).NumberOfDiskExtents == 0 {
            return None;
        }
        let e = &(*ext).Extents[0];
        Some((
            e.DiskNumber,
            *e.StartingOffset.QuadPart() as u64,
            *e.ExtentLength.QuadPart() as u64,
        ))
    }
}

/// Số thứ tự đĩa vật lý chứa một volume theo ký tự ổ (None nếu volume
/// không nằm trên đĩa vật lý đơn lẻ — dynamic/striped...).
pub fn volume_disk_number(letter: char) -> Option<u32> {
    let path = format!("\\\\.\\{}:", letter.to_ascii_uppercase());
    let handle = open_path(&path, 0)?;
    let mut buf = vec![0u8; 1024];
    let res = ioctl(handle, IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS, &[], &mut buf);
    unsafe { CloseHandle(handle) };
    res?;
    unsafe {
        let ext = buf.as_ptr() as *const VOLUME_DISK_EXTENTS;
        if (*ext).NumberOfDiskExtents == 0 {
            None
        } else {
            Some((*ext).Extents[0].DiskNumber)
        }
    }
}

/// Extent vật lý (số đĩa + offset + độ dài) của volume theo ký tự ổ.
/// Chế độ "rebuild" dùng để chứng minh phân vùng chứa staging KHÔNG
/// nằm trong danh sách xoá khi đĩa đích trùng đĩa staging.
pub fn volume_disk_extent(letter: char) -> Option<(u32, u64, u64)> {
    let path = format!("\\\\.\\{}:", letter.to_ascii_uppercase());
    volume_extent(&path)
}

/// Liệt kê mọi volume trong hệ thống (kể cả không ký tự ổ) kèm vị trí
/// vật lý của chúng.
fn enumerate_volume_matches() -> (Vec<VolumeMatch>, Option<String>) {
    let mut out = Vec::new();
    unsafe {
        let mut name_buf = vec![0u16; 1024];
        let find = FindFirstVolumeW(name_buf.as_mut_ptr(), name_buf.len() as DWORD);
        if find == INVALID_HANDLE_VALUE {
            let e = GetLastError();
            return (
                out,
                Some(format!(
                    "FindFirstVolumeW thất bại (GetLastError={}) — không gắn được ký tự ổ vào phân vùng",
                    e
                )),
            );
        }
        loop {
            let volume_path = sys::from_wide(&name_buf);
            // Ký tự ổ (đường dẫn đầu tiên dạng "X:\")
            let mut path_buf = vec![0u16; 1024];
            let mut needed: DWORD = 0;
            let mut letters: Vec<char> = Vec::new();
            if GetVolumePathNamesForVolumeNameW(
                name_buf.as_ptr(),
                path_buf.as_mut_ptr(),
                path_buf.len() as DWORD,
                &mut needed,
            ) != 0
            {
                // Buffer là chuỗi multi-string: mỗi đường dẫn mount
                // kết thúc bằng NUL, cả danh sách kết thúc bằng NUL
                // đôi. Lấy MỌI ký tự ổ (v0.7.63), không chỉ cái đầu.
                let mut start = 0usize;
                for i in 0..path_buf.len() {
                    if path_buf[i] == 0 {
                        if i > start {
                            let one: String = path_buf[start..i]
                                .iter()
                                .map(|&u| u as u8 as char)
                                .collect();
                            let mut chars = one.chars();
                            if let (Some(c), Some(':')) = (chars.next(), chars.next()) {
                                if c.is_ascii_alphabetic() {
                                    let c = c.to_ascii_uppercase();
                                    if !letters.contains(&c) {
                                        letters.push(c);
                                    }
                                }
                            }
                        } else {
                            break;
                        }
                        start = i + 1;
                    }
                }
            }
            let letter = letters.first().copied();
            // Nhãn / serial / hệ file (volume RAW/chưa format sẽ lỗi — bỏ qua phần này)
            let root_w = sys::wide(&volume_path);
            let mut label_buf = vec![0u16; 256];
            let mut serial: DWORD = 0;
            let mut fs_buf = vec![0u16; 64];
            let (mut label, mut fs, mut vol_serial) = (String::new(), String::new(), 0u32);
            if GetVolumeInformationW(
                root_w.as_ptr(),
                label_buf.as_mut_ptr(),
                label_buf.len() as DWORD,
                &mut serial,
                ptr::null_mut(),
                ptr::null_mut(),
                fs_buf.as_mut_ptr(),
                fs_buf.len() as DWORD,
            ) != 0
            {
                label = sys::from_wide(&label_buf);
                fs = sys::from_wide(&fs_buf);
                vol_serial = serial;
            }
            if let Some((disk, offset, size)) = volume_extent(&volume_path) {
                out.push(VolumeMatch {
                    disk,
                    offset,
                    size,
                    letter,
                    letters,
                    label,
                    fs,
                    serial: vol_serial,
                });
            }
            // Sang volume tiếp theo (xoá buffer để tránh sót ký tự)
            for v in name_buf.iter_mut() {
                *v = 0;
            }
            if FindNextVolumeW(find, name_buf.as_mut_ptr(), name_buf.len() as DWORD) == 0 {
                let _ = GetLastError();
                break;
            }
        }
        FindVolumeClose(find);
    }
    (out, None)
}

/// Kết quả liệt kê đĩa kèm chẩn đoán: mỗi quyết định (đĩa nào được
/// tính là tồn tại, IOCTL nào lỗi mã bao nhiêu, đường dự phòng nào
/// đã chạy) đều có một dòng trong `diag` để phía gọi ghi vào log —
/// bản cũ nuốt toàn bộ lỗi nên đĩa biến mất không dấu vết.
pub struct DiskEnumeration {
    pub disks: Vec<PhysicalDisk>,
    pub diag: Vec<String>,
}

/// Liệt kê toàn bộ đĩa vật lý (tối đa 16 đĩa đầu) kèm phân vùng đầy
/// đủ. Giữ chữ ký cũ cho engine WinPE + module WinPE; phía cần log
/// chẩn đoán dùng `enumerate_disks`.
pub fn list_physical_disks() -> Vec<PhysicalDisk> {
    enumerate_disks().disks
}

/// Liệt kê đĩa HAI đường, hợp nhất kết quả:
/// 1) IOCTL gốc (nhanh, đầy đủ nhất): tiêu chí tồn tại của một đĩa
///    là MỞ ĐƯỢC handle `\\.\PhysicalDriveN` — bản cũ còn đòi thêm
///    IOCTL_DISK_GET_LENGTH_INFO thành công mới tính là có đĩa, nên
///    một driver lưu trữ từ chối IOCTL đó (RAID/RST, card reader,
///    một số controller USB) là cả đĩa biến mất khỏi danh sách.
///    Nay dung lượng đọc không được thì suy từ tổng phân vùng; mọi
///    lỗi đều ghi vào `diag` kèm GetLastError.
/// 2) Dự phòng khi đường 1 thiếu đĩa hoặc thiếu serial/dung lượng:
///    PowerShell Get-Disk (JSON — tên thuộc tính cố định tiếng Anh,
///    không phụ thuộc ngôn ngữ hiển thị) rồi tới diskpart (phân tích
///    theo MẪU số/đơn vị/GUID, không theo nhãn đã bản địa hoá). Đĩa
///    chỉ thấy qua dự phòng có `from_fallback = true` và serial lấy
///    từ Disk ID của diskpart (tiền tố "DP-") khi không có serial
///    phần cứng — wizard và engine dùng chung hàm này nên định danh
///    hai phía khớp nhau.
pub fn enumerate_disks() -> DiskEnumeration {
    let mut diag: Vec<String> = Vec::new();
    let (matches, vol_note) = enumerate_volume_matches();
    if let Some(n) = vol_note {
        diag.push(format!("Liệt kê đĩa (IOCTL): {}", n));
    }
    let mut disks: Vec<PhysicalDisk> = Vec::new();
    for number in 0..16u32 {
        // Mở được handle = đĩa tồn tại. Không còn vòng dừng sớm theo
        // số lần lỗi liên tiếp: quét đủ 16 số (mở handle lỗi rất rẻ)
        // để một dãy thiết bị "ma" (đầu đọc thẻ rỗng...) ở số thấp
        // không che mất đĩa thật ở số cao hơn.
        let handle = match open_path_err(&format!("\\\\.\\PhysicalDrive{}", number), 0) {
            Ok(h) => h,
            Err(e) => {
                // 2 = ERROR_FILE_NOT_FOUND: số đĩa không tồn tại —
                // chỉ ghi log cho 4 số đầu để log gọn; các mã lỗi
                // khác (5 = Access Denied...) luôn ghi vì bất thường.
                if number < 4 || e != 2 {
                    diag.push(format!(
                        "PhysicalDrive{}: không mở được handle (GetLastError={}) — coi như không có đĩa số này.",
                        number, e
                    ));
                }
                continue;
            }
        };
        unsafe { CloseHandle(handle) };
        let (len, len_err) = query_disk_length(number);
        let (serial, model, sm_note) = query_serial_model_full(number);
        let (style, raw_parts, layout_err) = query_layout(number);
        let mut partitions: Vec<DiskPartition> = raw_parts
            .into_iter()
            .map(|rp| {
                // Gắn volume theo (đĩa, offset); dự phòng khớp theo
                // (đĩa, dung lượng) khi offset lệch nhẹ do làm tròn.
                let m = matches
                    .iter()
                    .find(|m| m.disk == number && m.offset == rp.offset)
                    .or_else(|| {
                        matches.iter().find(|m| {
                            m.disk == number
                                && m.size == rp.size
                                && m.offset.abs_diff(rp.offset) <= MB
                        })
                    });
                DiskPartition {
                    number: rp.number,
                    offset: rp.offset,
                    size: rp.size,
                    kind: rp.kind,
                    letter: m.and_then(|m| m.letter),
                    letters: m.map(|m| m.letters.clone()).unwrap_or_default(),
                    label: m.map(|m| m.label.clone()).unwrap_or_default(),
                    fs: m.map(|m| m.fs.clone()).unwrap_or_default(),
                    volume_serial: m.map(|m| m.serial).unwrap_or(0),
                    part_guid: rp.part_guid.clone(),
                }
            })
            .collect();
        partitions.sort_by_key(|p| p.offset);
        // Dung lượng: ưu tiên GET_LENGTH_INFO; IOCTL đó lỗi thì suy
        // từ tổng dung lượng các phân vùng đọc được.
        let mut size = len;
        if size == 0 {
            size = partitions.iter().map(|p| p.size).sum();
        }
        let mut notes: Vec<String> = Vec::new();
        if let Some(e) = len_err {
            notes.push(format!("IOCTL_DISK_GET_LENGTH_INFO lỗi (GetLastError={})", e));
        }
        if let Some(n) = sm_note {
            notes.push(n);
        }
        if let Some(e) = layout_err {
            notes.push(format!(
                "IOCTL_DISK_GET_DRIVE_LAYOUT_EX lỗi (GetLastError={}) — không đọc được bảng phân vùng",
                e
            ));
        }
        diag.push(format!(
            "Đĩa {} (IOCTL): model '{}' — {} — serial '{}' — {} phân vùng{}",
            number,
            if model.is_empty() { "(trống)" } else { model.as_str() },
            sys::format_gb(size),
            if serial.is_empty() { "(trống)" } else { serial.as_str() },
            partitions.len(),
            if notes.is_empty() {
                String::new()
            } else {
                format!(" [{}]", notes.join("; "))
            }
        ));
        disks.push(PhysicalDisk {
            number,
            serial,
            model,
            size,
            style,
            partitions,
            from_fallback: false,
        });
    }
    // (v0.7.63) Cache định danh đĩa 60s: serial/model không đổi
    // trong một phiên, khỏi chạy lại diskpart dự phòng mỗi lần
    // liệt kê (cứu boot gọi liệt kê nhiều lần).
    {
        use std::collections::HashMap;
        use std::sync::Mutex;
        use std::time::{Duration, Instant};
        static ID_CACHE: Mutex<Option<HashMap<u32, (Instant, String, String)>>> = Mutex::new(None);
        let mut guard = ID_CACHE.lock().unwrap();
        let cache = guard.get_or_insert_with(HashMap::new);
        for d in disks.iter_mut() {
            if d.serial.trim().is_empty() {
                if let Some((at, serial, model)) = cache.get(&d.number) {
                    if at.elapsed() < Duration::from_secs(60) && !serial.is_empty() {
                        d.serial = serial.clone();
                        if d.model.is_empty() {
                            d.model = model.clone();
                        }
                        d.from_fallback = true;
                    }
                }
            }
        }
        for d in &disks {
            if !d.serial.trim().is_empty() {
                cache.insert(d.number, (Instant::now(), d.serial.clone(), d.model.clone()));
            }
        }
    }
    // Đường dự phòng: chỉ chạy khi đường IOCTL thiếu đĩa, hoặc có
    // đĩa thiếu serial/dung lượng (định danh wipe bắt buộc có serial).
    let need_fallback = disks.is_empty()
        || disks
            .iter()
            .any(|d| d.serial.trim().is_empty() || d.size == 0);
    if need_fallback {
        diag.push(
            "Liệt kê IOCTL chưa đủ (thiếu đĩa, hoặc có đĩa thiếu serial/dung lượng) — chạy đường dự phòng PowerShell Get-Disk, sau đó diskpart nếu vẫn thiếu."
                .to_string(),
        );
        merge_powershell_disks(&mut disks, &mut diag);
        merge_diskpart_disks(&mut disks, &mut diag);
    }
    disks.sort_by_key(|d| d.number);
    diag.push(format!(
        "Liệt kê đĩa: tổng {} đĩa vật lý ({} qua IOCTL, {} qua dự phòng).",
        disks.len(),
        disks.iter().filter(|d| !d.from_fallback).count(),
        disks.iter().filter(|d| d.from_fallback).count()
    ));
    DiskEnumeration { disks, diag }
}

// ---------------------------------------------------------------------------
// Dự phòng 1 — PowerShell Get-Disk (JSON)
// ---------------------------------------------------------------------------
/// Bổ sung định danh (serial/model/dung lượng/kiểu) từ
/// `Get-Disk | ConvertTo-Json` — tên thuộc tính là tiếng Anh cố định
/// nên không dính bản địa hoá. Chỉ ĐIỀN CHỖ TRỐNG của đường IOCTL và
/// thêm đĩa mà IOCTL không mở được; không ghi đè dữ liệu IOCTL.
fn merge_powershell_disks(disks: &mut Vec<PhysicalDisk>, diag: &mut Vec<String>) {
    // (v0.7.63) Trong WinPE bỏ qua PowerShell ngay (fail nhanh):
    // PhoenixPE không chạy được PowerShell/Get-Disk, chờ timeout
    // mỗi lần liệt kê là nguyên nhân cứu boot lâu. Nhận diện
    // phân vùng hệ thống đã có đường diskpart detail.
    if sys::running_in_winpe() {
        diag.push("Dự phòng PowerShell Get-Disk: bỏ qua trong WinPE (fail nhanh, không chờ timeout) — dùng IOCTL + diskpart detail.".to_string());
        return;
    }
    let script = "Get-Disk | Select-Object Number,SerialNumber,FriendlyName,Size,PartitionStyle | ConvertTo-Json -Compress";
    let out = match cmd::run_capture_timeout(
        "powershell",
        &["-NoProfile", "-Command", script],
        // (v0.7.38) Có giới hạn: PowerShell là đường dự phòng
        // best-effort của bước liệt kê — không được treo liệt kê.
        std::time::Duration::from_secs(8),
    ) {
        Ok(o) => o,
        Err(e) => {
            diag.push(format!(
                "Dự phòng PowerShell Get-Disk: không chạy được powershell ({}) — bỏ qua đường này.",
                e
            ));
            return;
        }
    };
    if out.code != Some(0) || out.stdout.trim().is_empty() {
        diag.push(format!(
            "Dự phòng PowerShell Get-Disk: thoát mã {:?}, stdout rỗng={} — stderr: {}",
            out.code,
            out.stdout.trim().is_empty(),
            out.stderr.trim().chars().take(200).collect::<String>()
        ));
        return;
    }
    let parsed = match crate::json::parse(out.stdout.trim()) {
        Ok(j) => j,
        Err(e) => {
            diag.push(format!(
                "Dự phòng PowerShell Get-Disk: JSON không phân tích được ({}) — output: {}",
                e,
                out.stdout.trim().chars().take(200).collect::<String>()
            ));
            return;
        }
    };
    let entries: Vec<crate::json::Json> = match &parsed {
        crate::json::Json::Arr(a) => a.clone(),
        other => vec![other.clone()],
    };
    for e in &entries {
        let number = match e.get("Number").and_then(|v| v.as_u64()) {
            Some(n) => n as u32,
            None => continue,
        };
        let serial = e
            .get("SerialNumber")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let model = e
            .get("FriendlyName")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let size = e.get("Size").and_then(|v| v.as_u64()).unwrap_or(0);
        let style = match e.get("PartitionStyle").and_then(|v| v.as_str()).unwrap_or("") {
            "GPT" => PartitionStyle::Gpt,
            "MBR" => PartitionStyle::Mbr,
            _ => PartitionStyle::Unknown,
        };
        if let Some(d) = disks.iter_mut().find(|d| d.number == number) {
            let mut filled: Vec<&str> = Vec::new();
            if d.serial.trim().is_empty() && !serial.is_empty() {
                d.serial = serial;
                filled.push("serial");
            }
            if d.model.is_empty() && !model.is_empty() {
                d.model = model;
                filled.push("model");
            }
            if d.size == 0 && size > 0 {
                d.size = size;
                filled.push("dung lượng");
            }
            if d.style == PartitionStyle::Unknown && style != PartitionStyle::Unknown {
                d.style = style;
                filled.push("kiểu phân vùng");
            }
            if !filled.is_empty() {
                diag.push(format!(
                    "Đĩa {}: Get-Disk bổ sung {} còn thiếu từ IOCTL.",
                    number,
                    filled.join(", ")
                ));
            }
        } else {
            diag.push(format!(
                "Đĩa {}: chỉ thấy qua Get-Disk (IOCTL không mở được) — model '{}', serial '{}', {}.",
                number,
                if model.is_empty() { "(trống)" } else { model.as_str() },
                if serial.is_empty() { "(trống)" } else { serial.as_str() },
                sys::format_gb(size)
            ));
            disks.push(PhysicalDisk {
                number,
                serial,
                model,
                size,
                style,
                partitions: Vec::new(),
                from_fallback: true,
            });
        }
    }
}

// ---------------------------------------------------------------------------
// Dự phòng 2 — diskpart (list disk + detail disk)
// ---------------------------------------------------------------------------
fn dp_unit_mult(u: &str) -> Option<f64> {
    match u.to_ascii_uppercase().as_str() {
        "KB" => Some(1024.0),
        "MB" => Some(1024.0 * 1024.0),
        "GB" => Some(1024.0 * 1024.0 * 1024.0),
        "TB" => Some(1024.0 * 1024.0 * 1024.0 * 1024.0),
        _ => None,
    }
}

/// Cặp (số, đơn vị) dung lượng đầu tiên trong dòng — mẫu không phụ
/// thuộc ngôn ngữ hiển thị (nhãn cột bị bản địa hoá, số thì không).
fn dp_first_size(toks: &[&str]) -> Option<u64> {
    for w in toks.windows(2) {
        if let (Ok(num), Some(m)) = (w[0].replace(',', ".").parse::<f64>(), dp_unit_mult(w[1])) {
            return Some((num * m) as u64);
        }
    }
    None
}

fn run_diskpart_script(script: &str, file_name: &str) -> Result<cmd::CmdOut, String> {
    let path = std::env::temp_dir().join(file_name);
    std::fs::write(&path, script).map_err(|e| format!("không ghi được file script diskpart: {}", e))?;
    let sp = path.to_string_lossy().into_owned();
    // (v0.7.38) Có giới hạn 20 giây: hàm này chỉ phục vụ đường dự
    // phòng của bước liệt kê đĩa (merge_diskpart_disks) — diskpart
    // treo vì dịch vụ Virtual Disk không lên (hay gặp trên WinPE
    // mod) thì liệt kê vẫn phải kết thúc bằng số liệu IOCTL.
    cmd::run_capture_timeout("diskpart", &["/s", &sp], std::time::Duration::from_secs(20))
        .map_err(|e| format!("không chạy được diskpart: {}", e))
}

/// Phân tích `list disk`: mỗi dòng dữ liệu có token[1] là số thứ tự
/// đĩa và một cặp <số> <đơn vị> dung lượng; token "*" đứng riêng =
/// đĩa GPT. Trả (số đĩa, dung lượng, có_dấu_GPT).
fn parse_diskpart_list(out: &str) -> Vec<(u32, u64, bool)> {
    let mut res = Vec::new();
    for line in out.lines() {
        let toks: Vec<&str> = line.split_whitespace().collect();
        if toks.len() < 3 {
            continue;
        }
        let number: u32 = match toks[1].parse() {
            Ok(n) => n,
            Err(_) => continue,
        };
        let size = match dp_first_size(&toks) {
            Some(s) if s > 0 => s,
            _ => continue,
        };
        let gpt = toks.iter().any(|t| *t == "*");
        res.push((number, size, gpt));
    }
    res
}

/// Phân tích `detail disk` theo BỐ CỤC (không theo nhãn bản địa hoá):
/// - Disk ID: token dạng GUID {XXXXXXXX-...} hoặc giá trị sau dấu ':'
///   cuối dòng gồm đúng 8 ký tự hex (chữ ký MBR).
/// - Model: dòng không rỗng NGAY TRƯỚC dòng chứa Disk ID (bố cục cố
///   định của detail disk).
/// - Các volume trên đĩa: dòng có cặp dung lượng + một token ký tự ổ
///   đơn độc đứng ngay sau một token số (số thứ tự volume).
fn parse_diskpart_detail(out: &str) -> (String, String, Vec<DiskPartition>) {
    let lines: Vec<&str> = out.lines().collect();
    let mut id = String::new();
    let mut id_line: Option<usize> = None;
    for (i, line) in lines.iter().enumerate() {
        let t = line.trim();
        for tok in t.split_whitespace() {
            let core = tok.trim_matches(|c| c == '{' || c == '}');
            if core.len() == 36
                && core.chars().filter(|c| *c == '-').count() == 4
                && core.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
            {
                id = core.to_ascii_uppercase();
                id_line = Some(i);
                break;
            }
        }
        if id.is_empty() {
            if let Some(pos) = t.rfind(':') {
                let v = t[pos + 1..].trim();
                if v.len() == 8 && v.chars().all(|c| c.is_ascii_hexdigit()) {
                    id = v.to_ascii_uppercase();
                    id_line = Some(i);
                }
            }
        }
        if !id.is_empty() {
            break;
        }
    }
    let mut model = String::new();
    if let Some(i) = id_line {
        for line in lines[..i].iter().rev() {
            let t = line.trim();
            if t.is_empty()
                || t.starts_with("Microsoft")
                || t.starts_with("Copyright")
                || t.to_ascii_lowercase().starts_with("diskpart")
            {
                continue;
            }
            model = t.to_string();
            break;
        }
    }
    let mut parts = Vec::new();
    for line in &lines {
        let t = line.trim();
        let toks: Vec<&str> = t.split_whitespace().collect();
        let size = match dp_first_size(&toks) {
            Some(s) if s > 0 => s,
            _ => continue,
        };
        for i in 1..toks.len() {
            let tok = toks[i];
            if tok.chars().count() == 1
                && tok.chars().next().map(|c| c.is_ascii_alphabetic()).unwrap_or(false)
                && toks[i - 1].parse::<u32>().is_ok()
            {
                parts.push(DiskPartition {
                    number: 0,
                    offset: 0,
                    size,
                    kind: PartKind::Unknown,
                    letter: Some(tok.chars().next().unwrap().to_ascii_uppercase()),
                    letters: vec![tok.chars().next().unwrap().to_ascii_uppercase()],
                    label: String::new(),
                    fs: String::new(),
                    volume_serial: 0,
                    part_guid: String::new(),
                });
                break;
            }
        }
    }
    (model, id, parts)
}

/// Bổ sung định danh cho các đĩa vẫn thiếu serial sau hai đường
/// trên, bằng diskpart. Serial dự phòng = "DP-" + Disk ID (GUID GPT
/// hoặc chữ ký MBR): không phải serial phần cứng, nhưng wizard và
/// engine dùng CHUNG hàm liệt kê này nên định danh khớp nhau ở cả
/// hai phía; tiền tố DP- giúp người dùng nhận ra khi gõ xác nhận.
fn merge_diskpart_disks(disks: &mut Vec<PhysicalDisk>, diag: &mut Vec<String>) {
    if !disks.iter().any(|d| d.serial.trim().is_empty()) && !disks.is_empty() {
        return;
    }
    let out = match run_diskpart_script("list disk\r\n", "qsu_dp_list.txt") {
        Ok(o) => o,
        Err(e) => {
            diag.push(format!("Dự phòng diskpart: {} — bỏ qua đường này.", e));
            return;
        }
    };
    diag.push("Dự phòng diskpart — output `list disk` (nguyên văn):".to_string());
    for line in out.stdout.lines().take(24) {
        if !line.trim().is_empty() {
            diag.push(format!("  | {}", line.trim_end()));
        }
    }
    let rows = parse_diskpart_list(&out.stdout);
    if rows.is_empty() {
        diag.push("Dự phòng diskpart: không phân tích được dòng đĩa nào từ `list disk`.".to_string());
        return;
    }
    for (number, size, gpt_hint) in rows {
        let needs_identity = match disks.iter().find(|d| d.number == number) {
            Some(d) => d.serial.trim().is_empty(),
            None => true,
        };
        if !needs_identity {
            continue;
        }
        let detail = match run_diskpart_script(
            &format!("select disk {}\r\ndetail disk\r\n", number),
            "qsu_dp_detail.txt",
        ) {
            Ok(o) => o,
            Err(e) => {
                diag.push(format!("Đĩa {}: diskpart detail lỗi ({}) — bỏ qua đĩa này.", number, e));
                continue;
            }
        };
        let (model, id, parts) = parse_diskpart_detail(&detail.stdout);
        if id.is_empty() {
            diag.push(format!(
                "Đĩa {}: không tìm thấy Disk ID trong output `detail disk` — output nguyên văn:",
                number
            ));
            for line in detail.stdout.lines().take(30) {
                if !line.trim().is_empty() {
                    diag.push(format!("  | {}", line.trim_end()));
                }
            }
            continue;
        }
        let serial = format!("DP-{}", id);
        if let Some(d) = disks.iter_mut().find(|d| d.number == number) {
            d.serial = serial.clone();
            if d.model.is_empty() && !model.is_empty() {
                d.model = model.clone();
            }
            if d.size == 0 && size > 0 {
                d.size = size;
            }
            if d.partitions.is_empty() && !parts.is_empty() {
                d.partitions = parts;
            }
            d.from_fallback = true;
            diag.push(format!(
                "Đĩa {}: diskpart bổ sung định danh dự phòng (serial {} — Disk ID, model '{}').",
                number, serial, model
            ));
        } else {
            diag.push(format!(
                "Đĩa {}: chỉ thấy qua diskpart — model '{}', serial {} (Disk ID), {}.",
                number,
                if model.is_empty() { "(trống)" } else { model.as_str() },
                serial,
                sys::format_gb(size)
            ));
            disks.push(PhysicalDisk {
                number,
                serial,
                model,
                size,
                style: if gpt_hint {
                    PartitionStyle::Gpt
                } else {
                    PartitionStyle::Unknown
                },
                partitions: parts,
                from_fallback: true,
            });
        }
    }
}


// ---------------------------------------------------------------------------
// NHẬN DIỆN ESP/MSR/RECOVERY BẰNG DISKPART DETAIL — v0.7.63
//
// Ca thực địa 2026-12-30 14:08 (VM w11 PhoenixPE): This PC hiện
// hàng loạt ổ SYSTEM 256MB ký tự G,H,I,J,K,L,S,T,U + Recovery R:,
// C còn 63,8GB. Tiền kiểm layout log "Liệt kê IOCTL chưa đủ...
// Dự phòng PowerShell Get-Disk: không chạy..." — trong WinPE này
// PowerShell không chạy, và danh sách phân vùng từ đường dự phòng
// (diskpart detail disk) chỉ có volume CÓ ký tự ổ với kind=Unknown,
// nên ESP đã có không được nhận ra là ESP: mỗi lượt cài/cứu boot
// lại phán "chưa có ESP" rồi cắt C tạo thêm, và mỗi lượt gán ký tự
// lại thêm một ký tự mới cho cùng một ESP (ký tự cũ không gỡ).
//
// Đường chắc chắn trong WinPE không cần PowerShell: diskpart
// `detail partition` in "Type    : C12A7328-..." (GUID loại GPT)
// hoặc mã loại MBR (EF/27/07...) + "Active  : Yes/No". Phân tích
// theo mẫu GUID/mã hex, không theo nhãn bản địa hoá. Kết quả hợp
// nhất vào đĩa đích trong disk_and_target — mọi phán quyết layout
// (tiền kiểm, ensure, finalize, dọn trùng) đều qua đó nên cùng
// một nguồn sự thật.
// ---------------------------------------------------------------------------

/// Phân tích output nhiều `detail partition` liên tiếp: mỗi mục
/// bắt đầu bằng dòng "Partition <n>", theo sau là "Type    : ..."
/// và "Active  : Yes/No". Trả (số phân vùng, loại, chuỗi Type thô).
pub fn parse_diskpart_partition_details(out: &str) -> Vec<(u32, PartKind, String)> {
    let mut res: Vec<(u32, PartKind, String)> = Vec::new();
    let mut current: Option<u32> = None;
    let mut cur_type = String::new();
    let mut cur_active = false;
    let flush = |res: &mut Vec<(u32, PartKind, String)>, n: Option<u32>, t: &str, active: bool| {
        if let Some(n) = n {
            if !t.is_empty() {
                let up = t.trim().trim_matches(|c| c == '{' || c == '}').to_ascii_uppercase();
                let kind = match up.as_str() {
                    GPT_EFI => PartKind::Efi,
                    GPT_MSR => PartKind::Msr,
                    GPT_RECOVERY => PartKind::Recovery,
                    "EF" => PartKind::Efi,
                    "27" => PartKind::Recovery,
                    _ if active => PartKind::System,
                    _ => PartKind::Normal,
                };
                if !res.iter().any(|(x, _, _)| *x == n) {
                    res.push((n, kind, up));
                }
            }
        }
    };
    for line in out.lines() {
        let t = line.trim();
        let toks: Vec<&str> = t.split_whitespace().collect();
        if toks.len() == 2 && toks[0].eq_ignore_ascii_case("Partition") {
            if let Ok(n) = toks[1].parse::<u32>() {
                flush(&mut res, current, &cur_type, cur_active);
                current = Some(n);
                cur_type = String::new();
                cur_active = false;
                continue;
            }
        }
        if current.is_none() {
            continue;
        }
        if let Some(pos) = t.find(':') {
            let key = t[..pos].trim().to_ascii_lowercase();
            let val = t[pos + 1..].trim();
            if key == "type" {
                cur_type = val.to_string();
            } else if key == "active" {
                cur_active = val.eq_ignore_ascii_case("yes");
            }
        }
    }
    flush(&mut res, current, &cur_type, cur_active);
    res
}

/// Hợp nhất loại phân vùng từ diskpart vào danh sách phân vùng:
/// khớp theo SỐ phân vùng; loại hệ thống (EFI/MSR/Recovery/System)
/// từ diskpart thắng kind hiện tại (đường dự phòng để Unknown,
/// IOCTL có thể thiếu). Phân vùng diskpart thấy mà danh sách chưa
/// có thì bổ sung (size/offset chưa biết = 0 — chỉ dùng để phán
/// quyết "đã có ESP", không dùng để xoá khi chưa đối chiếu lại).
pub fn apply_diskpart_kinds(
    partitions: &mut Vec<DiskPartition>,
    kinds: &[(u32, PartKind, String)],
) -> Vec<String> {
    let mut notes = Vec::new();
    for (number, kind, raw) in kinds {
        if *kind == PartKind::Normal || *kind == PartKind::Unknown {
            continue;
        }
        match partitions.iter_mut().find(|p| p.number == *number) {
            Some(p) => {
                if p.kind != *kind {
                    notes.push(format!(
                        "phân vùng #{}: diskpart Type {} → {} (trước đó liệt kê là {})",
                        number,
                        raw,
                        kind.label_vi(),
                        p.kind.label_vi()
                    ));
                    p.kind = *kind;
                }
            }
            None => {
                notes.push(format!(
                    "phân vùng #{}: diskpart Type {} → {} (liệt kê IOCTL/dự phòng chưa thấy, bổ sung)",
                    number,
                    raw,
                    kind.label_vi()
                ));
                partitions.push(DiskPartition {
                    number: *number,
                    offset: 0,
                    size: 0,
                    kind: *kind,
                    letter: None,
                    letters: Vec::new(),
                    label: String::new(),
                    fs: String::new(),
                    volume_serial: 0,
                    part_guid: String::new(),
                });
            }
        }
    }
    partitions.sort_by_key(|p| (p.offset, p.number));
    notes
}

/// Chạy diskpart detail partition cho các số 1..=24 trên một đĩa
/// (số không tồn tại diskpart báo lỗi rồi chạy tiếp) và hợp nhất
/// loại vào đĩa. Có cache 15 giây theo số đĩa vì disk_and_target
/// được gọi nhiều lần trong một lượt cài/cứu boot.
fn merge_diskpart_kinds(disk: &mut PhysicalDisk, diag: &mut Vec<String>) {
    use std::collections::HashMap;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    static CACHE: Mutex<Option<HashMap<u32, (Instant, Vec<(u32, PartKind, String)>)>>> =
        Mutex::new(None);
    let cached = {
        let guard = CACHE.lock().unwrap();
        guard.as_ref().and_then(|m| {
            m.get(&disk.number).and_then(|(at, kinds)| {
                if at.elapsed() < Duration::from_secs(15) {
                    Some(kinds.clone())
                } else {
                    None
                }
            })
        })
    };
    let kinds = match cached {
        Some(k) => k,
        None => {
            let mut script = format!("select disk {}\r\n", disk.number);
            for n in 1..=24u32 {
                script.push_str(&format!("select partition {}\r\ndetail partition\r\n", n));
            }
            script.push_str("exit\r\n");
            let kinds = match run_diskpart_script(&script, "qsu_dp_part_detail.txt") {
                Ok(out) => parse_diskpart_partition_details(&out.stdout),
                Err(e) => {
                    diag.push(format!(
                        "Nhận diện phân vùng hệ thống bằng diskpart detail: {} — giữ nguyên liệt kê hiện có.",
                        e
                    ));
                    Vec::new()
                }
            };
            let mut guard = CACHE.lock().unwrap();
            guard
                .get_or_insert_with(HashMap::new)
                .insert(disk.number, (Instant::now(), kinds.clone()));
            kinds
        }
    };
    if kinds.is_empty() {
        diag.push(format!(
            "Nhận diện phân vùng hệ thống đĩa {}: diskpart detail không cho Type nào — giữ nguyên liệt kê hiện có.",
            disk.number
        ));
        return;
    }
    let notes = apply_diskpart_kinds(&mut disk.partitions, &kinds);
    diag.push(format!(
        "Nhận diện phân vùng hệ thống đĩa {} bằng diskpart detail partition (không cần PowerShell): {} phân vùng có Type{}",
        disk.number,
        kinds.len(),
        if notes.is_empty() {
            " — khớp liệt kê hiện có".to_string()
        } else {
            format!(" — {}", notes.join("; "))
        }
    ));
}

/// Mọi ký tự ổ đang gắn vào volume của một phân vùng (theo tên
/// volume + extent), không chỉ ký tự đầu tiên trong liệt kê.
fn volume_letters(disk_number: u32, part: &DiskPartition) -> Vec<char> {
    let mut letters = part.letters.clone();
    if let Some(l) = part.letter {
        if !letters.contains(&l) {
            letters.push(l);
        }
    }
    if part.offset > 0 {
        if let Some(name) = find_volume_name(disk_number, part.offset) {
            unsafe {
                let name_w = sys::wide(&name);
                let mut buf = vec![0u16; 1024];
                let mut needed: DWORD = 0;
                if GetVolumePathNamesForVolumeNameW(
                    name_w.as_ptr(),
                    buf.as_mut_ptr(),
                    buf.len() as DWORD,
                    &mut needed,
                ) != 0
                {
                    let mut start = 0usize;
                    for i in 0..buf.len() {
                        if buf[i] == 0 {
                            if i > start {
                                let one: String =
                                    buf[start..i].iter().map(|&u| u as u8 as char).collect();
                                let mut chars = one.chars();
                                if let (Some(c), Some(':')) = (chars.next(), chars.next()) {
                                    if c.is_ascii_alphabetic() {
                                        let c = c.to_ascii_uppercase();
                                        if !letters.contains(&c) {
                                            letters.push(c);
                                        }
                                    }
                                }
                            } else {
                                break;
                            }
                            start = i + 1;
                        }
                    }
                }
            }
        }
    }
    letters
}

/// Đích DOS device của một ký tự ổ (QueryDosDeviceW), vd
/// `\Device\HarddiskVolume5`. None = ký tự không còn định nghĩa.
fn dos_device_target(letter: char) -> Option<String> {
    let name = sys::wide(&format!("{}:", letter));
    let mut buf = vec![0u16; 1024];
    let n = unsafe { QueryDosDeviceW(name.as_ptr(), buf.as_mut_ptr(), buf.len() as DWORD) };
    if n == 0 {
        None
    } else {
        let s = sys::from_wide(&buf);
        if s.is_empty() { None } else { Some(s) }
    }
}

/// Ký tự đã biến mất thật chưa: hết định nghĩa DOS device VÀ hết
/// bit trong GetLogicalDrives (Explorer chỉ còn cache hiển thị).
fn drive_letter_gone(letter: char) -> bool {
    let mask = unsafe { GetLogicalDrives() };
    mask & (1u32 << (letter as u32 - 'A' as u32)) == 0 && dos_device_target(letter).is_none()
}

/// Phán quyết gỡ ký tự ổ thừa (thuần, test được) — v0.7.69.
/// Giữ: ký tự Windows đích, A:/B: (ramdisk/floppy), CD/DVD (Y:
/// PhoenixPE), ổ mạng/removable, phân vùng thường (C/D/E data +
/// tool), volume có hệ file + probe gốc đạt (B: Ramdisk, X: Boot).
/// Gỡ: ký tự trỏ phân vùng hệ thống ẩn (ESP/MSR/Recovery/System —
/// mọi ký tự, không giữ lại một cái) hoặc ký tự stale không hệ
/// file / probe gốc fail (hàng Local Disk H:–Z: không dung lượng).
pub fn classify_letter_removal(
    letter: char,
    windows_letter: char,
    drive_type: u32,
    fs: &str,
    label: &str,
    probe_ok: bool,
    kind: Option<PartKind>,
) -> Option<&'static str> {
    if letter == windows_letter || letter == 'A' || letter == 'B' {
        return None;
    }
    // 2=removable, 4=remote, 5=CDROM: không bao giờ là ký tự thừa ESP.
    if matches!(drive_type, 2 | 4 | 5) {
        return None;
    }
    match kind {
        Some(PartKind::Efi) => return Some("trỏ EFI System (ESP ẩn)"),
        Some(PartKind::Msr) => return Some("trỏ MSR ẩn"),
        Some(PartKind::Recovery) => return Some("trỏ Recovery ẩn"),
        Some(PartKind::System) => return Some("trỏ System Reserved ẩn"),
        Some(PartKind::Normal) => return None,
        _ => {}
    }
    if label.eq_ignore_ascii_case("Boot") || label.eq_ignore_ascii_case("Ramdisk") {
        return None;
    }
    if fs.trim().is_empty() || !probe_ok {
        return Some("stale: không hệ file / gốc ổ không truy cập được");
    }
    None
}

/// Thông tin một ký tự ổ đang hiện, để phán quyết + log kế hoạch.
struct LetterScan {
    letter: char,
    drive_type: u32,
    fs: String,
    label: String,
    probe_ok: bool,
    kind: Option<PartKind>,
    target: String,
}

fn scan_drive_letters(windows_letter: char) -> Vec<LetterScan> {
    let disks = list_physical_disks();
    let mask = unsafe { GetLogicalDrives() };
    let mut out = Vec::new();
    for letter in 'A'..='Z' {
        let in_mask = mask & (1u32 << (letter as u32 - 'A' as u32)) != 0;
        let target = dos_device_target(letter);
        if !in_mask && target.is_none() {
            continue;
        }
        let root = format!("{}:\\", letter);
        let root_w = sys::wide(&root);
        let drive_type = unsafe { GetDriveTypeW(root_w.as_ptr()) };
        let mut label_buf = vec![0u16; 256];
        let mut fs_buf = vec![0u16; 64];
        let mut serial: DWORD = 0;
        let (mut label, mut fs) = (String::new(), String::new());
        if unsafe {
            GetVolumeInformationW(
                root_w.as_ptr(),
                label_buf.as_mut_ptr(),
                label_buf.len() as DWORD,
                &mut serial,
                ptr::null_mut(),
                ptr::null_mut(),
                fs_buf.as_mut_ptr(),
                fs_buf.len() as DWORD,
            )
        } != 0
        {
            label = sys::from_wide(&label_buf);
            fs = sys::from_wide(&fs_buf);
        }
        let kind = volume_disk_extent(letter).and_then(|(disk_no, offset, _)| {
            disks
                .iter()
                .find(|d| d.number == disk_no)
                .and_then(|d| {
                    d.partitions
                        .iter()
                        .find(|p| p.offset == offset)
                        .map(|p| p.kind)
                })
        });
        let _ = windows_letter;
        out.push(LetterScan {
            letter,
            drive_type,
            fs,
            label,
            probe_ok: probe_drive_root(letter),
            kind,
            target: target.unwrap_or_default(),
        });
    }
    out
}

/// Gỡ một ký tự ổ thừa bằng nhiều đường, xác minh biến mất thật
/// sau từng đường (v0.7.69). Bản cũ gọi DeleteVolumeMountPointA
/// với chuỗi Rust KHÔNG có NUL kết thúc — API đọc quá chuỗi, gỡ
/// không bao giờ đạt mà vẫn báo đã gỡ theo kế hoạch. Không xoá
/// dữ liệu: chỉ gỡ mount point / định nghĩa ký tự.
fn remove_drive_letter(log: &Arc<Logger>, letter: char) -> bool {
    if drive_letter_gone(letter) {
        log.line(&format!("  gỡ ký tự thừa {}: đã không còn", letter));
        return true;
    }
    let target_before = dos_device_target(letter);
    // Đường 1: DeleteVolumeMountPointW (chuỗi wide có NUL).
    {
        let mount_w = sys::wide(&format!("{}:\\", letter));
        let ok = unsafe { DeleteVolumeMountPointW(mount_w.as_ptr()) } != 0;
        let err = unsafe { GetLastError() };
        log.line(&format!(
            "  gỡ {}: DeleteVolumeMountPointW {}",
            letter,
            if ok { "OK".to_string() } else { format!("fail (GetLastError={})", err) }
        ));
        if drive_letter_gone(letter) {
            return true;
        }
    }
    // Đường 2: mountvol <letter>: /D
    {
        let arg = format!("{}:", letter);
        match cmd::run_logged_timeout(
            log,
            "mountvol",
            &[&arg, "/D"],
            std::time::Duration::from_secs(30),
        ) {
            Ok(out) => log.line(&format!("  gỡ {}: mountvol /D mã {:?}", letter, out.code)),
            Err(e) => log.line(&format!("  gỡ {}: mountvol không chạy được: {}", letter, e)),
        }
        if drive_letter_gone(letter) {
            return true;
        }
    }
    // Đường 3: diskpart remove letter.
    {
        let script = format!(
            "select volume {}\r\nremove letter={}\r\nexit\r\n",
            letter, letter
        );
        match run_diskpart_logged(
            log,
            &script,
            &format!("qsu_remove_letter_{}.txt", letter),
            &format!("gỡ ký tự {}", letter),
        ) {
            Ok(()) => log.line(&format!("  gỡ {}: diskpart remove letter OK", letter)),
            Err(e) => log.line(&format!("  gỡ {}: diskpart remove letter fail: {}", letter, e)),
        }
        if drive_letter_gone(letter) {
            return true;
        }
    }
    // Đường 4: DefineDosDevice xoá định nghĩa (stale DOS device).
    {
        const DDD_REMOVE_DEFINITION: DWORD = 0x0000_0002;
        const DDD_EXACT_MATCH_ON_REMOVE: DWORD = 0x0000_0004;
        let name_w = sys::wide(&format!("{}:", letter));
        if let Some(t) = &target_before {
            let target_w = sys::wide(t);
            let ok = unsafe {
                DefineDosDeviceW(
                    DDD_REMOVE_DEFINITION | DDD_EXACT_MATCH_ON_REMOVE,
                    name_w.as_ptr(),
                    target_w.as_ptr(),
                )
            } != 0;
            log.line(&format!(
                "  gỡ {}: DefineDosDevice exact-remove {}",
                letter,
                if ok { "OK" } else { "fail" }
            ));
            if drive_letter_gone(letter) {
                return true;
            }
        }
        let ok = unsafe {
            DefineDosDeviceW(DDD_REMOVE_DEFINITION, name_w.as_ptr(), ptr::null())
        } != 0;
        log.line(&format!(
            "  gỡ {}: DefineDosDevice remove {}",
            letter,
            if ok { "OK" } else { "fail" }
        ));
    }
    let gone = drive_letter_gone(letter);
    log.line(&format!(
        "  gỡ ký tự thừa {}: {}",
        letter,
        if gone { "OK — đã biến mất" } else { "CHƯA gỡ được sau 4 đường" }
    ));
    gone
}

// ---------------------------------------------------------------------------
// DỌN PHÂN VÙNG BOOT TRÙNG — v0.7.63
// Giữ đúng 1 ESP (ưu tiên ESP có BCD + bootmgfw hợp lệ), 1 MSR,
// 1 Recovery, 1 System; xoá các bản trùng còn lại, trả dung lượng
// về phân vùng Windows nếu liền kề (extend), gỡ ký tự ổ thừa.
// Chốt an toàn: chỉ xoá phân vùng đúng loại hệ thống, dung lượng
// dưới trần (ESP/System ≤1GB, MSR ≤1GB, Recovery ≤4GB), không
// bao giờ là phân vùng Windows đích hay phân vùng thường (data) —
// không chắc thì không xoá, báo rõ.
// ---------------------------------------------------------------------------

pub struct BootDupPlan {
    pub disk_number: u32,
    pub disk_serial: String,
    pub windows_letter: char,
    pub keep: Vec<DiskPartition>,
    pub delete: Vec<DiskPartition>,
    /// Ký tự ổ thừa (gỡ, không xoá): trỏ phân vùng hệ thống ẩn
    /// hoặc stale không hệ file — quét mọi ký tự A–Z (v0.7.69).
    pub extra_letters: Vec<char>,
    /// Lý do gỡ từng ký tự, cùng thứ tự extra_letters.
    pub extra_reasons: Vec<String>,
    pub describe_vi: String,
}

fn dup_size_cap(kind: PartKind) -> u64 {
    match kind {
        PartKind::Recovery => 4 * GB,
        _ => GB,
    }
}

/// Phán quyết giữ/xoá thuần (test được): `preferred` là số phân
/// vùng ưu tiên giữ theo từng loại (ESP có BCD hợp lệ...).
pub fn plan_duplicate_partitions(
    partitions: &[DiskPartition],
    windows_letter: char,
    preferred: &[(PartKind, u32)],
) -> (Vec<DiskPartition>, Vec<DiskPartition>) {
    let mut keep: Vec<DiskPartition> = Vec::new();
    let mut delete: Vec<DiskPartition> = Vec::new();
    for kind in [PartKind::Efi, PartKind::Msr, PartKind::Recovery, PartKind::System] {
        let mut cands: Vec<&DiskPartition> = partitions
            .iter()
            .filter(|p| {
                p.kind == kind
                    && p.number > 0
                    && p.letter != Some(windows_letter)
                    && !p.letters.contains(&windows_letter)
            })
            .collect();
        cands.sort_by_key(|p| (p.offset, p.number));
        if cands.is_empty() {
            continue;
        }
        let keep_part = preferred
            .iter()
            .find(|(k, _)| *k == kind)
            .and_then(|(_, n)| cands.iter().find(|p| p.number == *n).copied())
            .unwrap_or(cands[0]);
        keep.push(keep_part.clone());
        for p in cands {
            if p.number != keep_part.number {
                // Trần dung lượng: phân vùng hệ thống mà to bất
                // thường thì không chắc là bản trùng — không xoá.
                if p.size > 0 && p.size <= dup_size_cap(kind) {
                    delete.push(p.clone());
                }
            }
        }
    }
    (keep, delete)
}

fn boot_files_valid(letter: char) -> bool {
    let bcd = format!("{}:\\EFI\\Microsoft\\Boot\\BCD", letter);
    let bootmgfw = format!("{}:\\EFI\\Microsoft\\Boot\\bootmgfw.efi", letter);
    std::path::Path::new(&bcd).exists() && std::path::Path::new(&bootmgfw).exists()
}

/// Lập kế hoạch dọn trùng cho đĩa chứa phân vùng Windows đích —
/// chỉ liệt kê + phán quyết, KHÔNG đụng đĩa.
pub fn plan_boot_dup_cleanup(
    log: &Arc<Logger>,
    windows_letter: char,
) -> Result<BootDupPlan, String> {
    let (disk, _target, diag) = disk_and_target(windows_letter)?;
    for line in &diag {
        log.line(&format!("  [liệt kê dọn boot trùng] {}", line));
    }
    log.line(&format!(
        "Layout đĩa {} hiện tại:\n{}",
        disk.number,
        disk.describe_partitions()
    ));
    // Ưu tiên giữ ESP có BCD/bootmgfw hợp lệ; Recovery có WinRE.
    let mut preferred: Vec<(PartKind, u32)> = Vec::new();
    for p in &disk.partitions {
        let letters = volume_letters(disk.number, p);
        if p.kind == PartKind::Efi
            && letters.iter().any(|&l| boot_files_valid(l))
            && !preferred.iter().any(|(k, _)| *k == PartKind::Efi)
        {
            preferred.push((PartKind::Efi, p.number));
        }
        if p.kind == PartKind::Recovery
            && letters.iter().any(|&l| {
                std::path::Path::new(&format!("{}:\\Recovery\\WindowsRE\\winre.wim", l)).exists()
            })
            && !preferred.iter().any(|(k, _)| *k == PartKind::Recovery)
        {
            preferred.push((PartKind::Recovery, p.number));
        }
    }
    let (keep, delete) = plan_duplicate_partitions(&disk.partitions, windows_letter, &preferred);
    // v0.7.69: quét MỌI ký tự A–Z đang hiện (GetLogicalDrives +
    // QueryDosDevice) và phán quyết từng ký tự. Bản cũ chỉ lấy
    // ký tự thứ 2 trở đi của phân vùng giữ lại qua
    // GetVolumePathNames — ESP ẩn không trả đủ ký tự nên hàng
    // Local Disk H:–Z: không bao giờ vào kế hoạch, bấm Dọn trùng
    // báo không có gì / gỡ không đạt.
    let mut extra_letters: Vec<char> = Vec::new();
    let mut extra_reasons: Vec<String> = Vec::new();
    for s in scan_drive_letters(windows_letter) {
        let verdict = classify_letter_removal(
            s.letter,
            windows_letter,
            s.drive_type,
            &s.fs,
            &s.label,
            s.probe_ok,
            s.kind,
        );
        log.line(&format!(
            "  [quét ký tự] {}: type={} fs='{}' nhãn='{}' probe={} loại={} đích='{}' -> {}",
            s.letter,
            s.drive_type,
            s.fs,
            s.label,
            if s.probe_ok { "đạt" } else { "fail" },
            s.kind.map(|k| k.label_vi()).unwrap_or("không khớp phân vùng"),
            s.target,
            verdict.unwrap_or("giữ")
        ));
        if let Some(reason) = verdict {
            if !extra_letters.contains(&s.letter) {
                extra_letters.push(s.letter);
                extra_reasons.push(format!("{}: {}", s.letter, reason));
            }
        }
    }
    let fmt_parts = |v: &[DiskPartition]| -> String {
        if v.is_empty() {
            "(không có)".to_string()
        } else {
            v.iter()
                .map(|p| {
                    format!(
                        "#{} {} {} {}",
                        p.number,
                        p.kind.label_vi(),
                        sys::format_gb(p.size),
                        if p.letters.is_empty() {
                            p.letter.map(|c| format!("{}:", c)).unwrap_or_default()
                        } else {
                            p.letters.iter().map(|c| format!("{}:", c)).collect::<Vec<_>>().join(" ")
                        }
                    )
                })
                .collect::<Vec<_>>()
                .join("; ")
        }
    };
    let describe_vi = format!(
        "Đĩa {} (serial {}) chứa Windows {}:\nGiữ lại: {}\nXoá trùng: {}\nGỡ ký tự ổ thừa: {}\nPhân vùng Windows {}: và mọi phân vùng thường (data) không bị đụng.",
        disk.number,
        if disk.serial.is_empty() { "(không đọc được)" } else { disk.serial.as_str() },
        windows_letter,
        fmt_parts(&keep),
        fmt_parts(&delete),
        if extra_reasons.is_empty() {
            "(không có)".to_string()
        } else {
            extra_reasons.join("; ")
        },
        windows_letter
    );
    log.line(&format!("[Dọn boot trùng] Kế hoạch:\n{}", describe_vi));
    Ok(BootDupPlan {
        disk_number: disk.number,
        disk_serial: disk.serial.clone(),
        windows_letter,
        keep,
        delete,
        extra_letters,
        extra_reasons,
        describe_vi,
    })
}

/// Thực thi dọn trùng sau khi người dùng xác nhận đúng serial đĩa.
/// Mỗi phân vùng xoá đều đối chiếu lại ngay trước khi xoá (số +
/// loại + trần dung lượng + không phải đích); lệch là dừng, không
/// xoá mò. Xong extend phân vùng Windows vào khoảng trống liền kề
/// phía sau nếu có bản trùng nằm sau nó.
pub fn cleanup_boot_dups(
    log: &Arc<Logger>,
    windows_letter: char,
    confirmed_serial: &str,
) -> Result<String, String> {
    let plan = plan_boot_dup_cleanup(log, windows_letter)?;
    if plan.disk_serial.trim().is_empty() {
        return Err(
            "không đọc được serial đĩa đích — không chắc chắn, không xoá phân vùng nào.".to_string(),
        );
    }
    if normalize_disk_serial(confirmed_serial) != normalize_disk_serial(&plan.disk_serial) {
        return Err(format!(
            "serial xác nhận không khớp serial đĩa {} ({}) — không xoá phân vùng nào.",
            plan.disk_number, plan.disk_serial
        ));
    }
    // Gỡ ký tự thừa trước, đếm theo xác minh biến mất thật.
    let mut removed_letters = 0usize;
    let mut failed_letters: Vec<char> = Vec::new();
    for &l in &plan.extra_letters {
        if remove_drive_letter(log, l) {
            removed_letters += 1;
        } else {
            failed_letters.push(l);
        }
    }
    let (_, target_before, _) = disk_and_target(windows_letter)?;
    let mut deleted_after_target = false;
    let mut deleted = 0usize;
    for victim in &plan.delete {
        // Đối chiếu lại ngay trước khi xoá.
        let (disk, _t, _) = disk_and_target(windows_letter)?;
        if disk.number != plan.disk_number
            || normalize_disk_serial(&disk.serial) != normalize_disk_serial(&plan.disk_serial)
        {
            return Err("đĩa đích thay đổi giữa chừng — dừng dọn, không xoá thêm.".to_string());
        }
        let now = disk.partitions.iter().find(|p| p.number == victim.number);
        match now {
            Some(p)
                if p.kind == victim.kind
                    && p.size > 0
                    && p.size <= dup_size_cap(p.kind)
                    && p.letter != Some(windows_letter)
                    && !p.letters.contains(&windows_letter) =>
            {
                if p.offset > target_before.offset {
                    deleted_after_target = true;
                }
            }
            _ => {
                return Err(format!(
                    "phân vùng #{} không còn khớp kế hoạch (loại/dung lượng đã đổi) — dừng, không xoá mò. Layout:\n{}",
                    victim.number,
                    disk.describe_partitions()
                ));
            }
        }
        log.line(&format!(
            "[Dọn boot trùng] Xoá phân vùng trùng #{} {} {} trên đĩa {}.",
            victim.number,
            victim.kind.label_vi(),
            sys::format_gb(victim.size),
            plan.disk_number
        ));
        let script = format!(
            "select disk {}\r\nselect partition {}\r\ndelete partition override\r\nexit\r\n",
            plan.disk_number, victim.number
        );
        run_diskpart_logged(log, &script, "qsu_delete_dup.txt", "xoá phân vùng boot trùng")?;
        deleted += 1;
    }
    // Trả dung lượng về phân vùng Windows nếu khoảng trống liền
    // kề phía sau nó (extend chỉ ăn khoảng trống ngay sau).
    let mut extended = String::new();
    if deleted_after_target {
        let (disk, target, _) = disk_and_target(windows_letter)?;
        let script = format!(
            "select disk {}\r\nselect partition {}\r\nextend\r\nexit\r\n",
            disk.number, target.number
        );
        match run_diskpart_logged(log, &script, "qsu_extend_target.txt", "extend phân vùng Windows") {
            Ok(()) => {
                let (_, target2, _) = disk_and_target(windows_letter)?;
                if target2.size > target_before.size {
                    extended = format!(
                        " Đã trả dung lượng về {}: {} → {}.",
                        windows_letter,
                        sys::format_gb(target_before.size),
                        sys::format_gb(target2.size)
                    );
                } else {
                    extended = " Khoảng trống không liền kề sau phân vùng Windows nên chưa extend được (để nguyên Unallocated).".to_string();
                }
            }
            Err(e) => {
                extended = format!(" Extend {}: không đạt ({}) — khoảng trống để nguyên Unallocated.", windows_letter, e);
            }
        }
    }
    let (disk, _t, _) = disk_and_target(windows_letter)?;
    log.line(&format!(
        "[Dọn boot trùng] Xong: xoá {} phân vùng trùng, gỡ {}/{} ký tự thừa (chưa gỡ được: {}). Layout đĩa {}:\n{}",
        deleted,
        removed_letters,
        plan.extra_letters.len(),
        if failed_letters.is_empty() {
            "(không có)".to_string()
        } else {
            failed_letters.iter().map(|c| format!("{}:", c)).collect::<Vec<_>>().join(" ")
        },
        disk.number,
        disk.describe_partitions()
    ));
    Ok(format!(
        "Đã dọn phân vùng boot trùng trên đĩa {}: xoá {} bản trùng, gỡ {}/{} ký tự ổ thừa{}, giữ đúng 1 ESP/1 MSR/1 Recovery.{}",
        plan.disk_number,
        deleted,
        removed_letters,
        plan.extra_letters.len(),
        if failed_letters.is_empty() {
            String::new()
        } else {
            format!(
                " (CHƯA gỡ được: {} — xem log từng đường gỡ)",
                failed_letters.iter().map(|c| format!("{}:", c)).collect::<Vec<_>>().join(" ")
            )
        },
        extended
    ))
}

#[cfg(test)]
mod dup_cleanup_tests {
    use super::*;

    fn part(number: u32, kind: PartKind, size_mb: u64, letter: Option<char>) -> DiskPartition {
        DiskPartition {
            number,
            offset: number as u64 * GB,
            size: size_mb * MB,
            kind,
            letter,
            letters: letter.into_iter().collect(),
            label: String::new(),
            fs: String::new(),
            volume_serial: 0,
            part_guid: String::new(),
        }
    }

    #[test]
    fn parse_detail_partition_guid_loai() {
        let out = "Partition 1\nType    : E3C9E316-0B5C-4DB8-817D-F92DF00215AE\nHidden  : Yes\nActive  : No\nOffset in Bytes: 1048576\n\nPartition 2\nType    : C12A7328-F81F-11D2-BA4B-00A0C93EC93B\nHidden  : No\nActive  : No\n\nPartition 3\nType    : DE94BBA4-06D1-4D40-A16A-BFD50179D6AC\nActive  : No\n\nPartition 4\nType    : EBD0A0A2-B9E5-4433-87C0-68B6B72699C7\nActive  : No\n";
        let kinds = parse_diskpart_partition_details(out);
        assert_eq!(kinds.len(), 4);
        assert_eq!(kinds[0].1, PartKind::Msr);
        assert_eq!(kinds[1].1, PartKind::Efi);
        assert_eq!(kinds[2].1, PartKind::Recovery);
        assert_eq!(kinds[3].1, PartKind::Normal);
    }

    #[test]
    fn apply_kinds_nhan_ra_esp_co_san() {
        // Ca 14:08: liệt kê dự phòng để ESP là Unknown — diskpart
        // detail phải sửa thành Efi để không tạo thêm ESP mới.
        let mut parts = vec![
            part(1, PartKind::Normal, 65_000, Some('C')),
            part(2, PartKind::Unknown, 260, Some('U')),
            part(3, PartKind::Normal, 61_000, Some('D')),
        ];
        let kinds = vec![(2, PartKind::Efi, GPT_EFI.to_string())];
        apply_diskpart_kinds(&mut parts, &kinds);
        assert!(parts.iter().any(|p| p.kind == PartKind::Efi));
    }

    #[test]
    fn nhieu_esp_giu_bcd_xoa_trung_khong_dung_data() {
        let parts = vec![
            part(1, PartKind::Normal, 65_000, Some('C')),
            part(2, PartKind::Efi, 260, Some('G')),
            part(3, PartKind::Efi, 260, Some('H')),
            part(4, PartKind::Efi, 260, Some('U')),
            part(5, PartKind::Msr, 16, None),
            part(6, PartKind::Msr, 16, None),
            part(7, PartKind::Recovery, 1024, Some('R')),
            part(8, PartKind::Normal, 61_000, Some('D')),
        ];
        // ESP #4 có BCD hợp lệ → giữ #4, xoá #2 #3 + MSR trùng #6.
        let (keep, delete) =
            plan_duplicate_partitions(&parts, 'C', &[(PartKind::Efi, 4)]);
        assert!(keep.iter().any(|p| p.number == 4));
        let del: Vec<u32> = delete.iter().map(|p| p.number).collect();
        assert_eq!(del, vec![2, 3, 6]);
        assert!(!del.contains(&1) && !del.contains(&8));
    }

    #[test]
    fn phan_quyet_ky_tu_thua_h_z_giu_cde_bxy() {
        // Ca 15:41: H:–Z: Local Disk không dung lượng -> gỡ;
        // C Windows, D data, E tool, B Ramdisk, X Boot, Y DVD giữ.
        let rm = |l, t, fs, label, probe, kind| {
            classify_letter_removal(l, 'C', t, fs, label, probe, kind).is_some()
        };
        assert!(rm('H', 3, "", "", false, None));
        assert!(rm('Z', 3, "", "", false, Some(PartKind::Efi)));
        assert!(rm('S', 3, "FAT32", "SYSTEM", true, Some(PartKind::Efi)));
        assert!(rm('R', 3, "NTFS", "Recovery", true, Some(PartKind::Recovery)));
        assert!(!rm('C', 3, "NTFS", "Windows", true, Some(PartKind::Normal)));
        assert!(!rm('D', 3, "NTFS", "data", true, Some(PartKind::Normal)));
        assert!(!rm('E', 3, "NTFS", "New Volume", true, Some(PartKind::Normal)));
        assert!(!rm('B', 3, "NTFS", "Ramdisk", true, None));
        assert!(!rm('X', 3, "NTFS", "Boot", true, None));
        assert!(!rm('Y', 5, "UDF", "PhoenixPE", true, None));
    }

    #[test]
    fn esp_to_bat_thuong_khong_xoa() {
        let parts = vec![
            part(1, PartKind::Normal, 65_000, Some('C')),
            part(2, PartKind::Efi, 260, Some('S')),
            part(3, PartKind::Efi, 20_000, Some('E')),
        ];
        let (_keep, delete) = plan_duplicate_partitions(&parts, 'C', &[]);
        assert!(delete.is_empty());
    }
}

// ---------------------------------------------------------------------------
// WIPE — xoá toàn bộ ổ đĩa, chia lại từ đầu
// ---------------------------------------------------------------------------
#[derive(Debug, Clone, Copy)]
pub struct WipeLayout {
    /// Phân vùng khởi động: EFI (GPT, FAT32) hoặc System Reserved (MBR)
    pub boot_mb: u64,
    pub msr_mb: u64,
    pub windows_mb: u64,
    pub recovery_mb: u64,
}

/// Tính layout chia đĩa. Từ v0.7.22, kích thước khớp công thức
/// chia tay đã kiểm chứng thực địa (MiniTool + WinNTSetup trên
/// DESKTOP-704R89L): MSR 500MB và Recovery 1024MB — Recovery
/// 600MB của các bản trước không đủ chỗ chép Winre.wim (log
/// winpe-20261119-1909: lỗi os error 112). Trả None nếu đĩa quá
/// nhỏ (phân vùng Windows còn lại < 20 GB).
pub fn wipe_layout(disk_size: u64, uefi: bool) -> Option<WipeLayout> {
    if disk_size < MIN_WIPE_DISK_BYTES {
        return None;
    }
    let total_mb = disk_size / MB;
    let (boot_mb, msr_mb) = if uefi { (260, 500) } else { (100, 0) };
    let recovery_mb = 1024;
    // Chừa ~4MB cho cấu trúc GPT/MBR + căn lề cuối đĩa
    let windows_mb = total_mb.checked_sub(boot_mb + msr_mb + recovery_mb + 4)?;
    if windows_mb < 20 * 1024 {
        return None;
    }
    Some(WipeLayout {
        boot_mb,
        msr_mb,
        windows_mb,
        recovery_mb,
    })
}

/// Sinh script diskpart cho wipe (ký tự ổ tạm: S = boot, W = Windows,
/// R = Recovery — sau khi chạy sẽ xác minh lại bằng liệt kê thật,
/// không tin tuyệt đối vào các ký tự này).
pub fn wipe_script(disk_number: u32, layout: &WipeLayout, uefi: bool) -> String {
    if uefi {
        format!(
            "select disk {n}\r\n\
             clean\r\n\
             convert gpt\r\n\
             create partition efi size={boot}\r\n\
             format quick fs=fat32 label=\"System\"\r\n\
             assign letter=S\r\n\
             create partition msr size={msr}\r\n\
             create partition primary size={rec}\r\n\
             format quick fs=ntfs label=\"Recovery\"\r\n\
             assign letter=R\r\n\
             set id=\"de94bba4-06d1-4d40-a16a-bfd50179d6ac\"\r\n\
             gpt attributes=0x8000000000000001\r\n\
             create partition primary size={win}\r\n\
             format quick fs=ntfs label=\"Windows\"\r\n\
             assign letter=W\r\n\
             exit\r\n",
            n = disk_number,
            boot = layout.boot_mb,
            msr = layout.msr_mb,
            win = layout.windows_mb,
            rec = layout.recovery_mb
        )
    } else {
        format!(
            "select disk {n}\r\n\
             clean\r\n\
             convert mbr\r\n\
             create partition primary size={boot}\r\n\
             format quick fs=ntfs label=\"System Reserved\"\r\n\
             active\r\n\
             assign letter=S\r\n\
             create partition primary size={win}\r\n\
             format quick fs=ntfs label=\"Windows\"\r\n\
             assign letter=W\r\n\
             create partition primary size={rec}\r\n\
             format quick fs=ntfs label=\"Recovery\"\r\n\
             assign letter=R\r\n\
             set id=27\r\n\
             exit\r\n",
            n = disk_number,
            boot = layout.boot_mb,
            win = layout.windows_mb,
            rec = layout.recovery_mb
        )
    }
}

/// ---------------------------------------------------------------------------
/// Tự gán ký tự ổ cho phân vùng boot sau khi chia lại (v0.7.16)
///
/// Bài học thực địa (winpe-20261117-1811.log, ca wipe trên
/// DESKTOP-704R89L): script diskpart chạy thành công MỌI bước, kể cả
/// dòng "assign letter=S" — DiskPart báo "successfully assigned the
/// drive letter", exit 0. Nhưng liệt kê sau wipe bằng IOCTL cho thấy
/// phân vùng EFI "SYSTEM" KHÔNG có ký tự ổ (hai phân vùng Windows/
/// Recovery thì có). Bước xác minh cũ đòi phân vùng boot phải có ký
/// tự ổ nên huỷ TOÀN BỘ ca cài — ngay sau bước phá huỷ (đĩa đã xoá
/// trắng, chia layout mới) và trước khi bung ảnh: máy mất Windows cũ,
/// không có Windows mới, không boot được gì.
///
/// Nguyên tắc rút ra: một bước kiểm tra nằm SAU thao tác phá huỷ
/// phải TỰ CHỮA được lỗi nó phát hiện, không chỉ báo lỗi rồi dừng.
/// Từ v0.7.16, khi phân vùng boot đã đối chiếu được trong layout
/// mới mà thiếu ký tự ổ (hoặc ký tự liệt kê báo có nhưng probe
/// không truy cập được), engine tự gán ký tự rồi PROBE THẬT đường
/// dẫn gốc "X:\" — chỉ dừng khi phân vùng boot vắng mặt hẳn trong
/// layout, hoặc gán + probe đều thất bại sau khi thử lại.
/// ---------------------------------------------------------------------------

/// Probe THẬT một ký tự ổ: GetFileAttributesW trên đường dẫn gốc
/// "X:\". Đây là tiêu chí thành công duy nhất khi gán ký tự — việc
/// ký tự có/không xuất hiện trong liệt kê volume không chứng minh
/// được volume đã mount truy cập được thật (đúng ca lỗi 1811).
fn probe_drive_root(letter: char) -> bool {
    let root = format!("{}:\\", letter);
    let w = sys::wide(&root);
    unsafe { GetFileAttributesW(w.as_ptr()) != INVALID_FILE_ATTRIBUTES }
}

/// Ký tự ổ có đang bị chiếm không: danh sách `reserved` của lần chạy
/// (ký tự đã chốt cho phân vùng khác), bitmask GetLogicalDrives,
/// và probe thực tế (bitmask trong WinPE có thể trễ — probe là
/// chốt cuối).
fn drive_letter_taken(letter: char, reserved: &[char]) -> bool {
    if reserved.contains(&letter) {
        return true;
    }
    let mask = unsafe { GetLogicalDrives() };
    if mask & (1u32 << (letter as u32 - 'A' as u32)) != 0 {
        return true;
    }
    probe_drive_root(letter)
}

/// Chọn ký tự ổ trống: ưu tiên ký tự script diskpart đã định gán
/// ('S' cho phân vùng boot), sau đó quét T..Z rồi D..R.
fn pick_free_letter(preferred: char, reserved: &[char]) -> Option<char> {
    if !drive_letter_taken(preferred, reserved) {
        return Some(preferred);
    }
    let mut candidates: Vec<char> = ('T'..='Z').collect();
    candidates.extend('D'..='R');
    candidates.into_iter().find(|c| !drive_letter_taken(*c, reserved))
}

/// Cơ chế gán 1: script diskpart phụ (select disk / select
/// partition / assign letter) — cùng mẫu ghi log nguyên văn với
/// các script chia đĩa. `part_ordinal` là số thứ tự phân vùng mà
/// diskpart nhìn thấy (PartitionNumber của layout IOCTL).
fn assign_letter_diskpart(log: &Arc<Logger>, disk_number: u32, part_ordinal: u32, letter: char) -> bool {
    let script = format!(
        "select disk {}\r\nselect partition {}\r\nassign letter={}\r\nexit\r\n",
        disk_number, part_ordinal, letter
    );
    log.line("  --- diskpart script gán ký tự (nguyên văn) ---");
    for line in script.lines() {
        log.line(&format!("  | {}", line));
    }
    log.line("  --- hết script ---");
    let script_path = std::env::temp_dir().join("qsu_assign_letter.txt");
    if let Err(e) = std::fs::write(&script_path, &script) {
        log.line(&format!("  gán ký tự (diskpart): không ghi được file script: {}", e));
        return false;
    }
    let sp = script_path.to_string_lossy().into_owned();
    match cmd::run_logged_timeout(log, "diskpart", &["/s", &sp], std::time::Duration::from_secs(180)) {
        Ok(out) => out.code == Some(0),
        Err(e) => {
            log.line(&format!("  gán ký tự (diskpart): không chạy được diskpart: {}", e));
            false
        }
    }
}

/// Tên volume (\\?\Volume{GUID}\) của phân vùng tại (số đĩa,
/// offset) — quét FindFirstVolumeW + extent, cùng cách
/// enumerate_volume_matches gắn volume vào phân vùng. Dùng cho cơ
/// chế gán dự phòng qua SetVolumeMountPointW.
fn find_volume_name(disk_number: u32, offset: u64) -> Option<String> {
    unsafe {
        let mut name_buf = vec![0u16; 1024];
        let find = FindFirstVolumeW(name_buf.as_mut_ptr(), name_buf.len() as DWORD);
        if find == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut found = None;
        loop {
            let volume_path = sys::from_wide(&name_buf);
            if let Some((d, off, _)) = volume_extent(&volume_path) {
                if d == disk_number && off == offset {
                    found = Some(volume_path);
                    break;
                }
            }
            for v in name_buf.iter_mut() {
                *v = 0;
            }
            if FindNextVolumeW(find, name_buf.as_mut_ptr(), name_buf.len() as DWORD) == 0 {
                break;
            }
        }
        FindVolumeClose(find);
        found
    }
}

/// Cơ chế gán 2 (dự phòng): SetVolumeMountPointW trực tiếp trên
/// volume của phân vùng — bỏ qua diskpart khi diskpart báo thành
/// công mà mount không hiệu lực (đúng ca lỗi 1811).
fn assign_letter_mountpoint(log: &Arc<Logger>, disk_number: u32, part: &DiskPartition, letter: char) -> bool {
    let name = match find_volume_name(disk_number, part.offset) {
        Some(n) => n,
        None => {
            log.line(&format!(
                "  gán ký tự (mountpoint): không tìm thấy tên volume của phân vùng tại đĩa {} offset {}",
                disk_number, part.offset
            ));
            return false;
        }
    };
    let mount = sys::wide(&format!("{}:\\", letter));
    let vol = sys::wide(&name);
    let ok = unsafe { SetVolumeMountPointW(mount.as_ptr(), vol.as_ptr()) } != 0;
    if ok {
        log.line(&format!(
            "  gán ký tự (mountpoint): SetVolumeMountPointW {}:\\ ← {} — OK",
            letter, name
        ));
    } else {
        log.line(&format!(
            "  gán ký tự (mountpoint): SetVolumeMountPointW {}:\\ ← {} thất bại (GetLastError={})",
            letter,
            name,
            unsafe { GetLastError() }
        ));
    }
    ok
}

/// Bảo đảm phân vùng boot ĐÃ ĐỐI CHIẾU ĐƯỢC trên đĩa đích có một
/// ký tự ổ DÙNG ĐƯỢC THẬT (v0.7.16 — xem khối chú thích ở trên).
/// - Phân vùng có sẵn ký tự và probe đạt → trả ký tự đó.
/// - Thiếu ký tự (hoặc có mà probe không đạt) → tự gán: ký tự ưu
///   tiên 'S', loại trừ `reserved`; mỗi lần thử chạy cả hai cơ chế
///   (diskpart, rồi SetVolumeMountPointW) và chốt bằng probe thật;
///   thử tối đa 2 lần.
/// - Err chỉ khi không còn ký tự trống, hoặc cả 2 lần thử đều
///   không cho đường dẫn truy cập được.
/// (v0.7.65) Xác minh ký tự ổ THẬT SỰ trỏ đúng phân vùng boot:
/// extent của volume tại ký tự phải khớp (đĩa, offset) của phân
/// vùng, hệ file đúng loại (ESP=FAT32, System/Recovery=NTFS) và
/// GHI THỬ được. Ca thật 14:53: ESP được gán ký tự F: nhưng F: là
/// DVD ISO tiny191126 — probe gốc "F:\\" đạt (DVD tồn tại) nên
/// bản cũ dùng lại F:, bcdboot/chép tay chết "device is not
/// ready" (21). Probe gốc không đủ; extent + ghi thử mới là chốt.
fn verify_boot_letter(
    log: &Arc<Logger>,
    disk_number: u32,
    part: &DiskPartition,
    letter: char,
) -> bool {
    verify_boot_letter_v(log, disk_number, part, letter, true)
}

fn verify_boot_letter_v(
    log: &Arc<Logger>,
    disk_number: u32,
    part: &DiskPartition,
    letter: char,
    verbose: bool,
) -> bool {
    macro_rules! vlog {
        ($($t:tt)*) => { if verbose { log.line(&format!($($t)*)); } };
    }
    let mount = sys::wide(&format!("{}:\\", letter));
    let mut name_buf = vec![0u16; 1024];
    let ok = unsafe {
        GetVolumeNameForVolumeMountPointW(
            mount.as_ptr(),
            name_buf.as_mut_ptr(),
            name_buf.len() as DWORD,
        )
    };
    if ok == 0 {
        vlog!(
            "  xác minh ký tự {}: không lấy được tên volume (GetLastError={}) — không dùng.",
            letter,
            unsafe { GetLastError() }
        );
        return false;
    }
    let volume_name = sys::from_wide(&name_buf);
    match volume_extent(&volume_name) {
        Some((d, off, _)) if d == disk_number && off == part.offset => {}
        other => {
            vlog!(
                "  xác minh ký tự {}: volume tại ký tự này thuộc {:?}, không phải phân vùng boot (đĩa {}, offset {}) — ký tự xung đột/stale (DVD/ISO/ổ khác), không dùng, không gỡ ký tự của ổ khác.",
                letter, other, disk_number, part.offset
            );
            return false;
        }
    }
    // Hệ file đúng loại phân vùng.
    let mut fs_buf = vec![0u16; 64];
    let fs_ok = unsafe {
        GetVolumeInformationW(
            mount.as_ptr(),
            ptr::null_mut(),
            0,
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            fs_buf.as_mut_ptr(),
            fs_buf.len() as DWORD,
        )
    } != 0;
    let fs = if fs_ok { sys::from_wide(&fs_buf) } else { String::new() };
    let want = match part.kind {
        PartKind::Efi => Some("FAT32"),
        PartKind::System | PartKind::Recovery => Some("NTFS"),
        _ => None,
    };
    if let Some(want) = want {
        if !fs.eq_ignore_ascii_case(want) {
            vlog!(
                "  xác minh ký tự {}: hệ file '{}' không phải {} của phân vùng {} — không dùng.",
                letter, fs, want, part.kind.label_vi()
            );
            return false;
        }
    }
    // Ghi thử thật (ESP FAT32 ghi được; DVD/ISO thì không).
    let probe = format!("{}:\\.qsu_probe_{}", letter, std::process::id());
    let probe_dir = format!("{}:\\.qsu_probe_dir_{}", letter, std::process::id());
    let deep_ok = std::fs::create_dir(&probe_dir).is_ok();
    if deep_ok { let _ = std::fs::remove_dir(&probe_dir); }
    match std::fs::write(&probe, b"qsu") {
        Ok(()) if deep_ok => {
            let _ = std::fs::remove_file(&probe);
            vlog!(
                "  xác minh ký tự {}: đúng phân vùng boot (đĩa {}, offset {}), {} ghi được — dùng ký tự này.",
                letter, disk_number, part.offset, fs
            );
            true
        }
        Ok(()) => {
            let _ = std::fs::remove_file(&probe);
            vlog!(
                "  xác minh ký tự {}: đúng phân vùng, ghi file gốc được nhưng tạo thư mục con thất bại — hệ file ESP hỏng, không dùng.",
                letter
            );
            false
        }
        Err(e) => {
            vlog!(
                "  xác minh ký tự {}: đúng phân vùng nhưng ghi thử thất bại ({}) — không dùng.",
                letter, e
            );
            false
        }
    }
}

pub fn ensure_boot_letter(
    log: &Arc<Logger>,
    disk_number: u32,
    part: &DiskPartition,
    part_ordinal: u32,
    preferred: char,
    reserved: &[char],
) -> Result<char, String> {
    log.line(&format!(
        "Phân vùng boot khớp trên đĩa {}: phân vùng #{} (số thứ tự diskpart {}) — {} — {} — ký tự theo liệt kê: {}",
        disk_number,
        part.number,
        part_ordinal,
        part.kind.label_vi(),
        sys::format_gb(part.size),
        part.letter
            .map(|c| format!("{}:", c))
            .unwrap_or_else(|| "(chưa có)".to_string())
    ));
    // (v0.7.65) Chỉ dùng lại ký tự đã có khi XÁC MINH extent +
    // hệ file + ghi thử đều đạt. Ký tự xung đột DVD/ISO/stale
    // (F:/W: ca 14:49-14:53) bị bỏ qua, không gỡ ký tự ổ khác.
    let existing = volume_letters(disk_number, part);
    for &l in &existing {
        if reserved.contains(&l) {
            continue;
        }
        if verify_boot_letter(log, disk_number, part, l) {
            for &extra in existing.iter().filter(|&&x| x != l) {
                // Chỉ gỡ ký tự thừa thật sự thuộc phân vùng này.
                if verify_boot_letter(log, disk_number, part, extra) {
                    remove_drive_letter(log, extra);
                }
            }
            return Ok(l);
        }
    }
    // (v0.7.68) Liệt kê không thấy ký tự của ESP ẩn (log 15:12:
    // diskpart thấy Volume 4 = F: SYSTEM, liệt kê báo chưa có) nên
    // lượt trước gán L:, lượt sau lại gán M:, ký tự thừa chồng chất.
    // Quét im lặng mọi ký tự: ký tự nào extent khớp đúng phân vùng
    // + ghi thử đạt thì dùng lại, không gán thêm.
    for l in 'D'..='Z' {
        if reserved.contains(&l) || existing.contains(&l) { continue; }
        if verify_boot_letter_v(log, disk_number, part, l, false) {
            log.line(&format!("  dùng lại ký tự {}: đã gán sẵn cho phân vùng boot (quét extent khớp) — không gán thêm.", l));
            return Ok(l);
        }
    }
    if !existing.is_empty() {
        log.line(&format!(
            "  CẢNH BÁO: ký tự liệt kê {} đều không xác minh được là phân vùng boot — gán ký tự trống thật khác.",
            existing.iter().map(|c| format!("{}:", c)).collect::<Vec<_>>().join(" ")
        ));
    }
    // Ứng viên ký tự trống thật: ưu tiên, T..Z, D..R; loại trừ
    // reserved + mọi ký tự đang bị chiếm (DVD/ISO/ramdisk/tool/
    // data đều hiện trong GetLogicalDrives/probe nên bị loại).
    let mut candidates: Vec<char> = vec![preferred];
    candidates.extend('T'..='Z');
    candidates.extend('D'..='R');
    candidates.dedup();
    let mut tried: Vec<char> = Vec::new();
    for letter in candidates {
        if tried.len() >= 6 {
            break;
        }
        if drive_letter_taken(letter, reserved) {
            continue;
        }
        tried.push(letter);
        log.line(&format!(
            "  gán ký tự trống thật {}: cho phân vùng boot (ứng viên {}/6)...",
            letter,
            tried.len()
        ));
        let via_diskpart = assign_letter_diskpart(log, disk_number, part_ordinal, letter);
        let via_mountpoint = if verify_boot_letter(log, disk_number, part, letter) {
            false
        } else {
            assign_letter_mountpoint(log, disk_number, part, letter)
        };
        if verify_boot_letter(log, disk_number, part, letter) {
            log.line(&format!(
                "  ✓ phân vùng boot = {}: (diskpart={}, mountpoint={}, đã xác minh extent+hệ file+ghi thử)",
                letter, via_diskpart, via_mountpoint
            ));
            return Ok(letter);
        }
        log.line(&format!(
            "  ký tự {}: gán xong vẫn không xác minh được — gỡ ký tự vừa gán, thử ký tự khác.",
            letter
        ));
        remove_drive_letter(log, letter);
    }
    Err(format!(
        "phân vùng boot trên đĩa {} (phân vùng #{}) không gán được ký tự trống thật nào xác minh được (đã thử: {})",
        disk_number,
        part.number,
        tried.iter().map(|c| format!("{}:", c)).collect::<Vec<_>>().join(" ")
    ))
}


/// (v0.7.66) Sửa volume ESP không mount/ghi được ("device is
/// not ready" os error 21 ở mọi ký tự F:/J:/W:/K: ca 14:49-15:01,
/// dù ký tự đã xác minh extent+FAT32+ghi thử): online volume,
/// xoá readonly/hidden, và khi BCD/bootmgfw chưa có thì format
/// lại FAT32 quick (ESP trống, format an toàn) + gán lại ký tự.
/// Log detail partition/volume để lần sau đọc rõ GUID/FS/mount.
fn repair_boot_volume(log: &Arc<Logger>, disk_number: u32, part: &DiskPartition, ordinal: u32, letter: char, uefi: bool) -> bool {
    log.line(&format!(
        "[Sửa ESP] Phân vùng #{} đĩa {} kind={} size={} offset={} ký tự {}:{}...",
        part.number, disk_number, part.kind.label_vi(), sys::format_gb(part.size), part.offset, letter,
        if uefi { ", format lại FAT32 quick (BCD/bootmgfw chưa có)" } else { "" }
    ));
    let fmt = if uefi {
        "format quick fs=fat32 label=\"SYSTEM\"\r\n"
    } else { "" };
    // (v0.7.68) KHÔNG online volume / attributes volume clear:
    // diskpart từ chối hai lệnh đó trên ESP ("This command does
    // not operate on OEM, ESP, or recovery partitions") và HỦY
    // TOÀN BỘ script tại đó — format/assign phía sau không bao
    // giờ chạy (log winpe-rescue-boot-20261230-1512). Script chỉ
    // còn select + detail + format + assign.
    let script = format!(
        "select disk {d}\r\nselect partition {o}\r\ndetail partition\r\ndetail volume\r\n{f}assign letter={l}\r\ndetail volume\r\nexit\r\n",
        d = disk_number, o = ordinal, f = fmt, l = letter
    );
    log.line("  --- diskpart script sửa ESP (nguyên văn) ---");
    for line in script.lines() { log.line(&format!("  | {}", line)); }
    log.line("  --- hết script ---");
    let script_path = std::env::temp_dir().join("qsu_repair_esp.txt");
    if std::fs::write(&script_path, &script).is_err() { return false; }
    let sp = script_path.to_string_lossy().into_owned();
    match cmd::run_logged_timeout(log, "diskpart", &["/s", &sp], std::time::Duration::from_secs(60)) {
        Ok(out) => {
            for line in out.stdout.lines().chain(out.stderr.lines()) {
                let t = line.trim();
                if !t.is_empty() { log.line(&format!("  [diskpart ESP] {}", t)); }
            }
            std::thread::sleep(std::time::Duration::from_millis(800));
            let formatted = !uefi || out.stdout.to_lowercase().contains("successfully formatted");
            if uefi && !formatted {
                log.line("[Sửa ESP] CẢNH BÁO: diskpart không báo format thành công — ESP chưa được format lại.");
            }
            formatted && verify_boot_letter(log, disk_number, part, letter)
        }
        Err(e) => { log.line(&format!("[Sửa ESP] diskpart không chạy được: {}", e)); false }
    }
}

// ---------------------------------------------------------------------------
// CHỐT BOOT CHO CÀI THEO PHÂN VÙNG (preserve) — v0.7.19
//
// Bối cảnh thực địa (2026-11-18, DESKTOP-704R89L, WinPE USB
// BHT/Anhdv): CaiDatWinWinPE bung ảnh gốc đạt 100% lên phân vùng
// C: có sẵn, nhưng bước bcdboot THẤT BẠI — kỹ thuật viên phải tự
// gán ký tự S: cho phân vùng EFI bằng diskpart rồi chạy bcdboot
// tay mới boot được. Nguyên nhân nằm ở hàm find_efi_letter() (bản
// sao độc lập ở cả engine lẫn module WinPE — rủi ro R1 trong tài
// liệu rà soát UEFI): nó chỉ quét các ổ ĐÃ CÓ ký tự để tìm thư
// mục \EFI ở gốc, không thấy thì mountvol /s. Phân vùng EFI của
// SSD hôm đó KHÔNG có ký tự ổ → vô hình với cách tìm đó;
// mountvol /s lại không phân biệt đĩa (máy có HAI phân vùng EFI,
// mỗi đĩa một cái) và có thể trỏ nhầm đĩa. Đường tự gán ký tự
// ensure_boot_letter của v0.7.16 chỉ được nối vào wipe/rebuild,
// không vào đường preserve — đúng đường vừa gãy.
//
// finalize_boot() là đường chốt boot DÙNG CHUNG cho mọi ca cài
// theo phân vùng (engine preserve + module WinPE theo phân
// vùng): định vị phân vùng boot TRÊN CÙNG ĐĨA VẬT LÝ với phân
// vùng Windows đích bằng liệt kê IOCTL của chính crate này
// (GPT: loại phân vùng EFI System theo GUID; MBR: System
// Reserved có cờ active, không có thì chính phân vùng Windows),
// thiếu ký tự thì tự gán bằng ensure_boot_letter, chạy bcdboot
// thu trọn output, và chỉ tính là thành công khi KIỂM CHỨNG
// ĐƯỢC file boot thật trên phân vùng boot — mã thoát 0 của
// bcdboot chưa đủ. Thất bại lần đầu thì chạy lại một lần; thất
// bại hẳn thì Err mang theo output của bcdboot để hộp thoại/log
// đọc được đúng lý do. KHÔNG tồn tại đường nào bỏ qua bước boot
// lặng lẽ.
// ---------------------------------------------------------------------------

/// Kết quả chốt boot thành công cho ca cài theo phân vùng.
#[derive(Debug, Clone)]
pub struct BootFinalize {
    /// Ký tự ổ đã chốt của phân vùng boot (bcdboot đã trỏ vào đây).
    pub boot_letter: char,
    /// Số đĩa vật lý chứa cả phân vùng Windows lẫn phân vùng boot.
    pub disk_number: u32,
    /// Số phân vùng (PartitionNumber) của phân vùng boot trên đĩa.
    pub boot_partition_number: u32,
    /// true khi chạy theo nhánh UEFI/GPT (/f UEFI).
    pub uefi: bool,
    /// true khi phân vùng boot CHÍNH LÀ phân vùng Windows (MBR
    /// không có System Reserved riêng — boot files nằm trên ổ
    /// Windows, phân vùng đó phải đang active mới boot được).
    pub self_boot: bool,
}

/// Kiểm chứng file boot THẬT trên phân vùng boot sau bcdboot:
/// UEFI cần bootmgfw.efi + kho BCD dưới EFI\Microsoft\Boot;
/// BIOS cần bootmgr + Boot\BCD. Trả về danh sách file còn thiếu
/// (rỗng = đạt).
fn verify_boot_files(boot_letter: char, uefi: bool) -> Vec<String> {
    let root = format!("{}:\\", boot_letter);
    let need: Vec<String> = if uefi {
        vec![
            format!("{}EFI\\Microsoft\\Boot\\bootmgfw.efi", root),
            format!("{}EFI\\Microsoft\\Boot\\BCD", root),
        ]
    } else {
        vec![format!("{}bootmgr", root), format!("{}Boot\\BCD", root)]
    };
    need.into_iter()
        .filter(|p| !std::path::Path::new(p).exists())
        .collect()
}

/// Gộp output của một lần chạy bcdboot thành đoạn lỗi đọc được
/// cho hộp thoại (giữ phần cuối, tối đa ~800 ký tự — bcdboot in
/// ngắn, lỗi luôn nằm ở cuối).
fn bcdboot_output_text(out: &cmd::CmdOut) -> String {
    let mut detail = out.stdout.trim().to_string();
    let err = out.stderr.trim();
    if !err.is_empty() {
        if !detail.is_empty() {
            detail.push_str(" | ");
        }
        detail.push_str(err);
    }
    let chars: Vec<char> = detail.chars().collect();
    if chars.len() > 800 {
        detail = chars[chars.len() - 800..].iter().collect();
    }
    if detail.is_empty() {
        detail = "(bcdboot không in thêm chi tiết nào)".to_string();
    }
    detail
}


/// (v0.7.64) bcdedit: trực tiếp 8s trước, fail mới SYSTEM 8s.
/// Không còn 60s x nhiều lệnh làm chốt boot đứng im.
fn run_bcdedit(log: &Arc<Logger>, args: &[&str]) -> std::io::Result<cmd::CmdOut> {
    match sys::run_direct_logged_timeout(log, "bcdedit", args, std::time::Duration::from_secs(8)) {
        Ok(o) if o.code == Some(0) => Ok(o),
        direct => {
            if sys::running_in_winpe() {
                log.line("[Chốt boot] bcdedit trực tiếp chưa đạt — thử SYSTEM (8s).");
                sys::run_system_logged_timeout(log, "bcdedit", args, std::time::Duration::from_secs(8))
            } else { direct }
        }
    }
}

fn parse_bcd_guid(text: &str) -> Option<String> {
    let b = text.as_bytes();
    for i in 0..b.len().saturating_sub(37) {
        if b[i] == b'{' && b[i + 37] == b'}' {
            let g = &text[i..=i + 37];
            if g[1..37].chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
                return Some(g.to_string());
            }
        }
    }
    None
}

fn copy_boot_file(log: &Arc<Logger>, src: &str, dst: &str) -> Result<(), String> {
    if let Some(parent) = std::path::Path::new(dst).parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("tạo {}: {}", parent.display(), e))?;
    }
    std::fs::copy(src, dst).map(|_| ()).map_err(|e| format!("chép {} -> {}: {}", src, dst, e))?;
    log.line(&format!("[Chốt boot thủ công] Đã chép {} -> {}", src, dst));
    Ok(())
}

/// (v0.7.64) Fallback KHÔNG cần bcdboot: chép bootmgfw/bootx64
/// (UEFI) hoặc bootmgr (BIOS) từ Windows đích vào phân vùng boot,
/// tạo BCD mới bằng bcdedit /createstore + osloader trỏ đúng
/// phân vùng Windows. BCD cũ (hỏng/thiếu entry) được đổi tên
/// .qsu-bak, không xoá. bcdedit trực tiếp trước; createstore
/// trực tiếp fail (c0000061) thì toàn bộ qua SYSTEM.
fn manual_boot_fallback(log: &Arc<Logger>, windows_letter: char, boot_letter: char, uefi: bool) -> Result<(), String> {
    log.line("[Chốt boot] Đường 3/3 thủ công: chép file boot + tạo BCD bằng bcdedit (không cần bcdboot).");
    let root = format!("{}:", boot_letter);
    match manual_boot_fallback_root(log, windows_letter, boot_letter, &root, uefi) {
        Ok(()) => Ok(()),
        Err(e) => {
            // (v0.7.68) Ký tự ổ ESP ẩn trong PhoenixPE không tin
            // được (device not ready dù probe gốc đạt): thử lại
            // qua đường dẫn volume GUID, không qua ký tự ổ.
            let mount = sys::wide(&format!("{}:\\", boot_letter));
            let mut buf = vec![0u16; 1024];
            let ok = unsafe { GetVolumeNameForVolumeMountPointW(mount.as_ptr(), buf.as_mut_ptr(), buf.len() as DWORD) };
            if ok == 0 { return Err(e); }
            let vol = sys::from_wide(&buf);
            let guid_root = vol.trim_end_matches('\\').to_string();
            log.line(&format!("[Chốt boot thủ công] Qua ký tự {}: fail ({}) — thử lại qua volume GUID {}.", boot_letter, e, guid_root));
            manual_boot_fallback_root(log, windows_letter, boot_letter, &guid_root, uefi)
                .map_err(|e2| format!("{} | qua volume GUID: {}", e, e2))
        }
    }
}

fn manual_boot_fallback_root(log: &Arc<Logger>, windows_letter: char, boot_letter: char, boot_root: &str, uefi: bool) -> Result<(), String> {
    let (store, loader_path) = if uefi {
        let src = format!("{}:\\Windows\\Boot\\EFI\\bootmgfw.efi", windows_letter);
        copy_boot_file(log, &src, &format!("{}\\EFI\\Microsoft\\Boot\\bootmgfw.efi", boot_root))?;
        copy_boot_file(log, &src, &format!("{}\\EFI\\Boot\\bootx64.efi", boot_root))?;
        // Fonts/Resources nếu ảnh có (bootmgfw dùng khi hiện menu).
        for sub in ["Fonts", "Resources"] {
            let from = format!("{}:\\Windows\\Boot\\EFI\\{}", windows_letter, sub);
            let to = format!("{}\\EFI\\Microsoft\\Boot\\{}", boot_root, sub);
            if std::path::Path::new(&from).is_dir() {
                let _ = std::fs::create_dir_all(&to);
                if let Ok(rd) = std::fs::read_dir(&from) {
                    for e in rd.flatten() {
                        if e.path().is_file() {
                            let _ = std::fs::copy(e.path(), format!("{}\\{}", to, e.file_name().to_string_lossy()));
                        }
                    }
                }
            }
        }
        (format!("{}\\EFI\\Microsoft\\Boot\\BCD", boot_root), "\\Windows\\system32\\winload.efi")
    } else {
        copy_boot_file(log, &format!("{}:\\Windows\\Boot\\PCAT\\bootmgr", windows_letter),
                       &format!("{}\\bootmgr", boot_root))?;
        (format!("{}\\Boot\\BCD", boot_root), "\\Windows\\system32\\winload.exe")
    };
    if std::path::Path::new(&store).exists() {
        let bak = format!("{}.qsu-bak-{}", store, crate::log::log_stamp());
        std::fs::rename(&store, &bak).map_err(|e| format!("đổi tên BCD cũ {}: {}", store, e))?;
        log.line(&format!("[Chốt boot thủ công] BCD cũ đổi tên -> {}", bak));
    }
    // (v0.7.65) Token thiếu quyền: SYSTEM ngay, không thử trực
    // tiếp treo/fail thừa. Đủ quyền: trực tiếp, fail mới SYSTEM.
    let mut use_system = sys::running_in_winpe() && sys::check_dism_rights(log).is_err();
    if use_system {
        let o = sys::run_system_logged_timeout(log, "bcdedit", &["/createstore", &store], std::time::Duration::from_secs(8))
            .map_err(|e| format!("bcdedit /createstore SYSTEM: {}", e))?;
        if o.code != Some(0) { return Err(format!("bcdedit /createstore trả mã {:?}", o.code)); }
    } else {
    let create = sys::run_direct_logged_timeout(log, "bcdedit", &["/createstore", &store], std::time::Duration::from_secs(8));
    match create {
        Ok(o) if o.code == Some(0) => {}
        _ if sys::running_in_winpe() => {
            use_system = true;
            log.line("[Chốt boot thủ công] bcdedit /createstore trực tiếp fail — chuyển SYSTEM.");
            let o = sys::run_system_logged_timeout(log, "bcdedit", &["/createstore", &store], std::time::Duration::from_secs(8))
                .map_err(|e| format!("bcdedit /createstore SYSTEM: {}", e))?;
            if o.code != Some(0) { return Err(format!("bcdedit /createstore trả mã {:?}", o.code)); }
        }
        Ok(o) => return Err(format!("bcdedit /createstore trả mã {:?}", o.code)),
        Err(e) => return Err(format!("bcdedit /createstore: {}", e)),
    }
    }
    let run = |log: &Arc<Logger>, args: &[&str]| -> Result<cmd::CmdOut, String> {
        let r = if use_system {
            sys::run_system_logged_timeout(log, "bcdedit", args, std::time::Duration::from_secs(8))
        } else {
            sys::run_direct_logged_timeout(log, "bcdedit", args, std::time::Duration::from_secs(8))
        };
        let o = r.map_err(|e| format!("bcdedit {}: {}", args.join(" "), e))?;
        if o.code != Some(0) {
            return Err(format!("bcdedit {} trả mã {:?}: {}", args.join(" "), o.code, bcdboot_output_text(&o)));
        }
        Ok(o)
    };
    run(log, &["/store", &store, "/create", "{bootmgr}", "/d", "Windows Boot Manager"])?;
    let boot_dev = format!("partition={}:", boot_letter);
    let win_dev = format!("partition={}:", windows_letter);
    run(log, &["/store", &store, "/set", "{bootmgr}", "device", &boot_dev])?;
    let created = run(log, &["/store", &store, "/create", "/d", "Windows", "/application", "osloader"])?;
    let guid = parse_bcd_guid(&format!("{}\n{}", created.stdout, created.stderr))
        .ok_or_else(|| "không đọc được GUID osloader từ bcdedit /create".to_string())?;
    log.line(&format!("[Chốt boot thủ công] osloader GUID {}", guid));
    for (elem, val) in [
        ("device", win_dev.as_str()), ("osdevice", win_dev.as_str()),
        ("path", loader_path), ("systemroot", "\\Windows"),
        ("description", "Windows"), ("nx", "OptIn"), ("detecthal", "Yes"),
    ] {
        run(log, &["/store", &store, "/set", &guid, elem, val])?;
    }
    run(log, &["/store", &store, "/set", "{bootmgr}", "default", &guid])?;
    run(log, &["/store", &store, "/displayorder", &guid])?;
    run(log, &["/store", &store, "/timeout", "5"])?;
    let missing: Vec<String> = if uefi {
        vec![format!("{}\\EFI\\Microsoft\\Boot\\bootmgfw.efi", boot_root),
             format!("{}\\EFI\\Microsoft\\Boot\\BCD", boot_root)]
    } else {
        vec![format!("{}\\bootmgr", boot_root), format!("{}\\Boot\\BCD", boot_root)]
    }.into_iter().filter(|p| !std::path::Path::new(p).exists()).collect();
    if !missing.is_empty() {
        return Err(format!("thủ công xong vẫn thiếu: {}", missing.join(", ")));
    }
    log.line("[Chốt boot thủ công] BCD + file boot đã kiểm chứng thật.");
    Ok(())
}

/// (v0.7.64) Chốt boot 3 đường, tổng dưới ~60s, không treo:
/// 1) bcdboot trực tiếp 15s; 2) bcdboot SYSTEM 20s (kill thật);
/// 3) thủ công chép bootmgfw + bcdedit createstore.
/// Mỗi đường log rõ + kiểm chứng file thật mới tính đạt.
pub fn finalize_boot_files(log: &Arc<Logger>, windows_letter: char, boot_letter: char, uefi: bool) -> Result<String, String> {
    let bcdboot_path = format!("{}:\\Windows\\System32\\bcdboot.exe", windows_letter);
    let bcdboot_s = if std::path::Path::new(&bcdboot_path).exists() { bcdboot_path } else { "bcdboot".to_string() };
    let win_arg = format!("{}:\\Windows", windows_letter);
    let s_arg = format!("{}:", boot_letter);
    let fw = if uefi { "UEFI" } else { "BIOS" };
    let args: Vec<&str> = vec![&win_arg, "/s", &s_arg, "/f", fw, "/l", "en-us"];
    let mut errors: Vec<String> = Vec::new();
    let t0 = std::time::Instant::now();
    // (v0.7.65) Token thiếu quyền DISM trong WinPE: bcdboot trực
    // tiếp treo đủ 15s (ca 14:53 PhoenixPE) — bỏ đường trực tiếp,
    // đi SYSTEM trước rồi thủ công. Token đủ quyền: trực tiếp
    // trước như cũ.
    let deficient = sys::running_in_winpe() && sys::check_dism_rights(log).is_err();
    let routes: Vec<(&str, u64, bool)> = if deficient {
        log.line("[Chốt boot] Token thiếu quyền — bỏ bcdboot trực tiếp (treo trong PhoenixPE), đi SYSTEM trước.");
        vec![("bcdboot SYSTEM", 20, true)]
    } else if sys::running_in_winpe() {
        vec![("bcdboot trực tiếp", 15, false), ("bcdboot SYSTEM", 20, true)]
    } else {
        vec![("bcdboot trực tiếp", 15, false)]
    };
    for (idx, (name, secs, system)) in routes.iter().enumerate() {
        log.line(&format!("[Chốt boot] Đường {}/{}: {} (timeout {}s)…", idx + 1, routes.len() + 1, name, secs));
        let r = if *system {
            sys::run_system_logged_timeout(log, &bcdboot_s, &args, std::time::Duration::from_secs(*secs))
        } else {
            sys::run_direct_logged_timeout(log, &bcdboot_s, &args, std::time::Duration::from_secs(*secs))
        };
        match r {
            Ok(o) => {
                let missing = verify_boot_files(boot_letter, uefi);
                if o.code == Some(0) && missing.is_empty() {
                    log.line(&format!("[Chốt boot] Đường {} đạt sau {:.0}s — file boot thật đã kiểm chứng.", name, t0.elapsed().as_secs_f32()));
                    return Ok(name.to_string());
                }
                errors.push(format!("{}: mã {:?}, thiếu [{}], output: {}", name, o.code, missing.join(", "), bcdboot_output_text(&o)));
            }
            Err(e) => errors.push(format!("{}: {}", name, e)),
        }
        log.line(&format!("[Chốt boot] Đường {} chưa đạt ({:.0}s) — chuyển đường kế.", name, t0.elapsed().as_secs_f32()));
    }
    match manual_boot_fallback(log, windows_letter, boot_letter, uefi) {
        Ok(()) => {
            log.line(&format!("[Chốt boot] Đường thủ công đạt sau {:.0}s.", t0.elapsed().as_secs_f32()));
            Ok("thủ công bcdedit".to_string())
        }
        Err(e) => Err(format!("chốt boot thất bại sau {:.0}s. {} | thủ công: {}",
            t0.elapsed().as_secs_f32(), errors.join(" | "), e)),
    }
}

/// (v0.7.64) Chốt boot khi đã biết ký tự phân vùng boot (wipe/
/// rebuild) — cùng 3 đường + chuẩn hoá entry như finalize_boot.
pub fn finalize_boot_on_letter(log: &Arc<Logger>, windows_letter: char, boot_letter: char, uefi: bool) -> Result<String, String> {
    let route = finalize_boot_files(log, windows_letter, boot_letter, uefi)?;
    normalize_boot_entry(log, boot_letter, uefi);
    Ok(route)
}

/// Chuẩn hoá entry boot NGAY SAU bcdboot (v0.7.25) — sửa lỗi
/// 0xEF (CRITICAL_PROCESS_DIED) ở lần boot đầu của ảnh rút gọn.
///
/// Chẩn đoán thực địa 2026-11-20 (DESKTOP-704R89L, ảnh Tiny11
/// Core build 26300.9457): cùng một bản Windows do WinNTSetup
/// bung lên đúng layout phân vùng của tool — entry boot của
/// WinNTSetup boot lên desktop bình thường, entry boot do
/// bcdboot tạo (chọn lại từ menu boot) thì 0xEF. Đối chiếu
/// `bcdedit /enum all`: hai entry chỉ khác nhau ở `path` và
/// `systemroot` — entry của bcdboot mang
/// `\\Windows\system32\winload.efi` và `\\Windows` (HAI dấu
/// gạch chéo ở đầu; bcdboot dựng entry theo BCD-Template
/// trong ảnh, mà template của ảnh rút gọn này đã bị sửa
/// thành dạng đó), entry chuẩn là
/// `\Windows\system32\winload.efi` và `\Windows`.
///
/// Hàm này: (1) đọc entry {default} trong BCD store trên
/// phân vùng boot và ghi log nguyên trạng hai dòng
/// path/systemroot TRƯỚC khi sửa (bằng chứng trong log thực
/// địa); (2) đặt lại path (winload.efi cho UEFI / winload.exe
/// cho BIOS) và systemroot về dạng chuẩn bằng
/// `bcdedit /store`. Lỗi ở bước này chỉ ghi CẢNH BÁO — không
/// đổi kết quả thành bại của bcdboot.
pub fn normalize_boot_entry(log: &Arc<Logger>, boot_letter: char, uefi: bool) {
    let store = if uefi {
        format!("{}:\\EFI\\Microsoft\\Boot\\BCD", boot_letter)
    } else {
        format!("{}:\\Boot\\BCD", boot_letter)
    };
    match run_bcdedit(log, &["/store", &store, "/enum", "{default}"]) {
        Ok(out) => {
            let mut seen = false;
            for line in out.stdout.lines() {
                let t = line.trim_start();
                if t.starts_with("path") || t.starts_with("systemroot") {
                    seen = true;
                    log.line(&format!(
                        "[Cơ chế] Entry boot sau bcdboot, TRƯỚC chuẩn hoá (v0.7.25): {}",
                        line.trim()
                    ));
                }
            }
            if !seen {
                log.line(
                    "CẢNH BÁO: đọc được BCD store nhưng không thấy dòng path/systemroot trong entry {default} — vẫn thử chuẩn hoá.",
                );
            }
        }
        Err(e) => {
            log.line(&format!(
                "CẢNH BÁO: không đọc được entry boot trong {} để kiểm tra ({}).",
                store, e
            ));
        }
    }
    let loader = if uefi {
        "\\Windows\\system32\\winload.efi"
    } else {
        "\\Windows\\system32\\winload.exe"
    };
    for (elem, val) in [("path", loader), ("systemroot", "\\Windows")] {
        match run_bcdedit(log, &["/store", &store, "/set", "{default}", elem, val]) {
            Ok(o) if o.code == Some(0) => {
                log.line(&format!(
                    "[Cơ chế] Đã chuẩn hoá entry boot (v0.7.25): {} = {}",
                    elem, val
                ));
            }
            Ok(o) => {
                log.line(&format!(
                    "CẢNH BÁO: chuẩn hoá entry boot — bcdedit /set {} trả mã {:?}; xem output phía trên.",
                    elem, o.code
                ));
            }
            Err(e) => {
                log.line(&format!(
                    "CẢNH BÁO: không chạy được bcdedit /set {}: {}",
                    elem, e
                ));
            }
        }
    }
}


// ---------------------------------------------------------------------------
// TỰ TẠO PHÂN VÙNG BOOT KHI CÀI THEO PHÂN VÙNG — v0.7.61
//
// Ca thực địa 2026-12-30 (VM w11, PhoenixPE): đĩa GPT chỉ có
// C: Windows 65,1GB + D: data 61,9GB, KHÔNG có ESP. DISM bung
// 100% rồi finalize_boot chết ở bcdboot vì không có phân vùng
// EFI System. Windows Setup khi cài vào phân vùng trên đĩa
// như vậy tự thu nhỏ phân vùng đích để tạo ESP/MSR — tool
// nay làm đúng vậy, và kiểm layout TRƯỚC format/DISM:
//
// - GPT + UEFI, thiếu ESP: thu nhỏ CHÍNH phân vùng đích
//   280MB (ESP 260MB FAT32 đúng GUID loại + MSR 16MB nếu
//   chưa có), hoặc dùng khoảng Unallocated sẵn có trên cùng
//   đĩa nếu đủ lớn. Tuyệt đối không đụng phân vùng khác
//   (D data giữ nguyên offset/dung lượng).
// - MBR + BIOS, thiếu System Reserved: thu nhỏ đích 104MB
//   tạo System Reserved 100MB NTFS active (nếu còn slot
//   primary); hết slot thì boot từ chính phân vùng Windows
//   và đặt active cho nó.
// - Có ESP/System rồi: dùng lại (chỉ format lại khi hệ file
//   không phải FAT32/NTFS tương ứng — phân vùng boot hỏng).
// - finalize_boot gọi ensure_boot_partition trước, nên ca
//   "Windows đã bung xong chỉ thiếu ESP" cứu được bằng nút
//   Cứu boot mà không cài lại từ đầu.
// ---------------------------------------------------------------------------

pub const EFI_PART_MB: u64 = 260;
pub const MSR_PART_MB: u64 = 16;
pub const SYSTEM_PART_MB: u64 = 100;
pub const RECOVERY_PART_MB: u64 = 1024;

#[derive(Debug, Clone, PartialEq)]
pub enum BootLayoutAction {
    /// Đã có phân vùng boot dùng lại được.
    Existing,
    /// GPT/UEFI thiếu ESP: tạo ESP (+MSR nếu need_msr), thu
    /// nhỏ phân vùng đích shrink_mb (0 = dùng Unallocated sẵn).
    CreateEfi { shrink_mb: u64, need_msr: bool, need_recovery: bool },
    /// Đã có ESP/System nhưng thiếu Recovery: cắt từ đích tạo
    /// Recovery 1024MB như Setup, không đụng data (v0.7.62).
    CreateRecovery { shrink_mb: u64 },
    /// MBR/BIOS thiếu System Reserved: tạo mới, thu nhỏ đích.
    CreateSystem { shrink_mb: u64, need_recovery: bool },
    /// MBR hết slot primary: boot từ chính phân vùng Windows.
    SelfBootActive,
}

#[derive(Debug, Clone)]
pub struct BootLayoutPlan {
    pub disk_number: u32,
    pub action: BootLayoutAction,
    pub describe_vi: String,
}

/// Phán quyết layout thuần (test được không cần đĩa thật).
pub fn plan_boot_layout(
    style: PartitionStyle,
    uefi: bool,
    has_efi: bool,
    has_msr: bool,
    has_system: bool,
    has_recovery: bool,
    partition_count: usize,
    largest_gap_mb: u64,
) -> Result<BootLayoutAction, String> {
    if uefi {
        match style {
            PartitionStyle::Gpt => {
                if has_efi && has_recovery {
                    Ok(BootLayoutAction::Existing)
                } else if has_efi {
                    let need = RECOVERY_PART_MB;
                    let shrink_mb = if largest_gap_mb >= need + 4 { 0 } else { need + 4 };
                    Ok(BootLayoutAction::CreateRecovery { shrink_mb })
                } else {
                    let need = EFI_PART_MB
                        + if has_msr { 0 } else { MSR_PART_MB }
                        + if has_recovery { 0 } else { RECOVERY_PART_MB };
                    let shrink_mb = if largest_gap_mb >= need + 4 {
                        0
                    } else {
                        need + 4
                    };
                    Ok(BootLayoutAction::CreateEfi {
                        shrink_mb,
                        need_msr: !has_msr,
                        need_recovery: !has_recovery,
                    })
                }
            }
            PartitionStyle::Mbr => Err(
                "đĩa đích là MBR nhưng máy đang boot UEFI — không tạo được ESP trên đĩa MBR. \
                 Hãy chọn chế độ TOÀN BỘ Ổ ĐĨA (xoá & chia lại GPT, mất mọi phân vùng trên đĩa) \
                 hoặc đổi firmware sang BIOS/Legacy rồi cài lại."
                    .to_string(),
            ),
            PartitionStyle::Unknown => Err(
                "không xác định được kiểu đĩa đích (GPT/MBR) — không phán quyết được layout boot. Dừng trước khi format."
                    .to_string(),
            ),
        }
    } else {
        match style {
            PartitionStyle::Mbr => {
                if has_system && (has_recovery || partition_count >= 4) {
                    Ok(BootLayoutAction::Existing)
                } else if has_system {
                    let need = RECOVERY_PART_MB;
                    let shrink_mb = if largest_gap_mb >= need + 4 { 0 } else { need + 4 };
                    Ok(BootLayoutAction::CreateRecovery { shrink_mb })
                } else if partition_count >= 4 {
                    Ok(BootLayoutAction::SelfBootActive)
                } else {
                    let need_recovery = !has_recovery && partition_count <= 2;
                    let need = SYSTEM_PART_MB + if need_recovery { RECOVERY_PART_MB } else { 0 };
                    let shrink_mb = if largest_gap_mb >= need + 4 { 0 } else { need + 4 };
                    Ok(BootLayoutAction::CreateSystem { shrink_mb, need_recovery })
                }
            }
            PartitionStyle::Gpt => Err(
                "đĩa đích là GPT nhưng máy đang boot BIOS/Legacy — Windows BIOS không boot từ đĩa GPT. \
                 Hãy bật UEFI trong firmware, hoặc chọn TOÀN BỘ Ổ ĐĨA để chia lại MBR."
                    .to_string(),
            ),
            PartitionStyle::Unknown => Err(
                "không xác định được kiểu đĩa đích (GPT/MBR) — không phán quyết được layout boot. Dừng trước khi format."
                    .to_string(),
            ),
        }
    }
}

/// Khoảng Unallocated lớn nhất (MB) trên đĩa theo layout phân
/// vùng — dùng để khỏi thu nhỏ đích nếu đã có chỗ trống.
fn largest_gap_mb(disk: &PhysicalDisk) -> u64 {
    let mut parts: Vec<&DiskPartition> = disk.partitions.iter().collect();
    parts.sort_by_key(|p| p.offset);
    let mut cursor: u64 = 0;
    let mut best: u64 = 0;
    for p in &parts {
        if p.offset > cursor {
            best = best.max((p.offset - cursor) / MB);
        }
        cursor = cursor.max(p.offset + p.size);
    }
    if disk.size > cursor {
        best = best.max((disk.size - cursor) / MB);
    }
    best
}

fn disk_and_target(
    windows_letter: char,
) -> Result<(PhysicalDisk, DiskPartition, Vec<String>), String> {
    let disk_number = volume_disk_number(windows_letter).ok_or_else(|| {
        format!(
            "không xác định được phân vùng {}: nằm trên đĩa vật lý nào — không kiểm layout boot được. Dừng.",
            windows_letter
        )
    })?;
    let enumeration = enumerate_disks();
    let mut diag = enumeration.diag.clone();
    let mut disk = enumeration
        .disks
        .iter()
        .find(|d| d.number == disk_number)
        .cloned()
        .ok_or_else(|| {
            format!(
                "không liệt kê lại được đĩa {} (đĩa chứa phân vùng {}:). Dừng.",
                disk_number, windows_letter
            )
        })?;
    // (v0.7.63) Nhận diện ESP/MSR/Recovery bằng diskpart detail
    // partition — đường chắc chắn trong WinPE không PowerShell,
    // để ESP đã có không bị phán "chưa có" rồi tạo trùng.
    merge_diskpart_kinds(&mut disk, &mut diag);
    let target = disk
        .partitions
        .iter()
        .find(|p| p.letter == Some(windows_letter))
        .cloned()
        .ok_or_else(|| {
            format!(
                "không thấy phân vùng {}: trong layout đĩa {}. Layout:\n{}",
                windows_letter,
                disk_number,
                disk.describe_partitions()
            )
        })?;
    Ok((disk, target, diag))
}

/// Tiền kiểm layout boot TRƯỚC format/DISM (v0.7.61): thiếu
/// ESP/System mà tạo được thì ghi kế hoạch; không tạo được
/// thì Err ngay — không bung ảnh xong mới chết ở bcdboot.
/// `will_format`: đích sắp format nên không đòi chỗ trống
/// hiện tại cho bước thu nhỏ (thu nhỏ sau format, ổ rỗng).
pub fn preflight_boot_layout(
    log: &Arc<Logger>,
    windows_letter: char,
    uefi: bool,
    will_format: bool,
) -> Result<BootLayoutPlan, String> {
    let t0 = std::time::Instant::now();
    let (disk, target, diag) = disk_and_target(windows_letter)?;
    for line in &diag {
        log.line(&format!("  [liệt kê tiền kiểm layout] {}", line));
    }
    log.line(&format!("[Thời gian] Tiền kiểm layout liệt kê: {:.1}s", t0.elapsed().as_secs_f32()));
    if disk.from_fallback {
        log.line("CẢNH BÁO tiền kiểm layout: đĩa liệt kê bằng đường dự phòng, danh sách phân vùng có thể thiếu ESP không ký tự ổ — vẫn phán quyết theo dữ liệu hiện có, bước tạo ESP sẽ đối chiếu lại bằng liệt kê thật trước khi đụng đĩa.");
    }
    let action = plan_boot_layout(
        disk.style,
        uefi,
        disk.has_efi_partition(),
        disk.partitions.iter().any(|p| p.kind == PartKind::Msr),
        disk.partitions.iter().any(|p| p.kind == PartKind::System),
        disk.partitions.iter().any(|p| p.kind == PartKind::Recovery),
        disk.partitions.len(),
        largest_gap_mb(&disk),
    )?;
    let shrink_mb = match &action {
        BootLayoutAction::CreateEfi { shrink_mb, .. } => *shrink_mb,
        BootLayoutAction::CreateRecovery { shrink_mb } => *shrink_mb,
        BootLayoutAction::CreateSystem { shrink_mb, .. } => *shrink_mb,
        _ => 0,
    };
    if shrink_mb > 0 {
        if target.size < 20 * GB + shrink_mb * MB {
            return Err(format!(
                "phân vùng đích {}: chỉ có {} — thu nhỏ {}MB để tạo phân vùng boot sẽ làm phân vùng Windows quá chật. Dừng trước khi format.",
                windows_letter,
                sys::format_gb(target.size),
                shrink_mb
            ));
        }
        if !will_format {
            let free = sys::list_fixed_drives()
                .into_iter()
                .find(|d| d.letter == windows_letter)
                .map(|d| d.free)
                .unwrap_or(0);
            if free < (shrink_mb + 512) * MB {
                return Err(format!(
                    "phân vùng đích {}: còn trống {} — không đủ để thu nhỏ {}MB tạo phân vùng boot mà không format. \
                     Hãy tick Format phân vùng đích, hoặc dọn trống thêm rồi thử lại. Dừng trước khi bung ảnh.",
                    windows_letter,
                    sys::format_gb(free),
                    shrink_mb
                ));
            }
        }
    }
    let describe_vi = match &action {
        BootLayoutAction::Existing => format!(
            "đĩa {} đã có phân vùng boot — dùng lại, không đụng layout",
            disk.number
        ),
        BootLayoutAction::CreateRecovery { shrink_mb } => format!(
            "đĩa {} đã có phân vùng boot nhưng thiếu Recovery — sẽ {}tạo Recovery {}MB NTFS như Windows Setup; phân vùng data giữ nguyên",
            disk.number,
            if *shrink_mb > 0 {
                format!("thu nhỏ chính phân vùng {}: {}MB để ", windows_letter, shrink_mb)
            } else {
                String::new()
            },
            RECOVERY_PART_MB
        ),
        BootLayoutAction::CreateEfi { shrink_mb, need_msr, need_recovery } => {
            if *shrink_mb > 0 {
                format!(
                    "đĩa {} GPT chưa có ESP — sẽ thu nhỏ chính phân vùng {}: {}MB để tạo ESP {}MB FAT32{}; các phân vùng khác giữ nguyên",
                    disk.number,
                    windows_letter,
                    shrink_mb,
                    EFI_PART_MB,
                    &format!("{}{}", if *need_msr { " + MSR 16MB" } else { "" }, if *need_recovery { " + Recovery 1024MB" } else { "" })
                )
            } else {
                format!(
                    "đĩa {} GPT chưa có ESP — sẽ tạo ESP {}MB FAT32{} trong khoảng Unallocated sẵn có; các phân vùng khác giữ nguyên",
                    disk.number,
                    EFI_PART_MB,
                    &format!("{}{}", if *need_msr { " + MSR 16MB" } else { "" }, if *need_recovery { " + Recovery 1024MB" } else { "" })
                )
            }
        }
        BootLayoutAction::CreateSystem { shrink_mb, need_recovery } => format!(
            "đĩa {} MBR chưa có System Reserved — sẽ {}tạo System Reserved {}MB NTFS active{}; các phân vùng khác giữ nguyên",
            disk.number,
            if *shrink_mb > 0 {
                format!("thu nhỏ chính phân vùng {}: {}MB để ", windows_letter, shrink_mb)
            } else {
                String::new()
            },
            SYSTEM_PART_MB,
            if *need_recovery { " + Recovery 1024MB" } else { "" }
        ),
        BootLayoutAction::SelfBootActive => format!(
            "đĩa {} MBR đã đủ 4 phân vùng primary — boot từ chính phân vùng {}: (đặt active)",
            disk.number, windows_letter
        ),
    };
    log.line(&format!("[Cơ chế] Tiền kiểm layout boot (v0.7.61): {}.", describe_vi));
    log.line(&format!(
        "Layout đĩa {} hiện tại:\n{}",
        disk.number,
        disk.describe_partitions()
    ));
    Ok(BootLayoutPlan {
        disk_number: disk.number,
        action,
        describe_vi,
    })
}

fn run_diskpart_logged(
    log: &Arc<Logger>,
    script: &str,
    file_name: &str,
    what: &str,
) -> Result<(), String> {
    log.line(&format!("--- diskpart script {} (nguyên văn) ---", what));
    for line in script.lines() {
        log.line(&format!("  | {}", line));
    }
    log.line("--- hết script ---");
    let script_path = std::env::temp_dir().join(file_name);
    std::fs::write(&script_path, script)
        .map_err(|e| format!("không ghi được file script diskpart ({}): {}", what, e))?;
    let sp = script_path.to_string_lossy().into_owned();
    match cmd::run_logged_timeout(log, "diskpart", &["/s", &sp], std::time::Duration::from_secs(120)) {
        Ok(out) if out.code == Some(0) => Ok(()),
        Ok(out) => Err(format!(
            "diskpart ({}) trả mã {:?} — xem output phía trên trong log",
            what, out.code
        )),
        Err(e) => Err(format!("không chạy được diskpart ({}): {}", what, e)),
    }
}

/// Thu nhỏ CHÍNH phân vùng đích lấy chỗ tạo phân vùng hệ thống
/// (v0.7.62) — xác minh giảm thật, fail thì dừng, không đụng data.
fn shrink_target(
    log: &Arc<Logger>,
    disk: &PhysicalDisk,
    target: &DiskPartition,
    windows_letter: char,
    shrink_mb: u64,
    what: &str,
) -> Result<(), String> {
    if shrink_mb == 0 {
        return Ok(());
    }
    log.line(&format!(
        "[Bước layout] Thu nhỏ chính phân vùng {}: {}MB để tạo {} — phân vùng data không đụng.",
        windows_letter, shrink_mb, what
    ));
    let script = format!(
        "select disk {}\r\nselect partition {}\r\nshrink desired={} minimum={}\r\nexit\r\n",
        disk.number, target.number, shrink_mb, shrink_mb
    );
    run_diskpart_logged(log, &script, "qsu_shrink_target.txt", "thu nhỏ phân vùng đích")?;
    let (_, target2, _) = disk_and_target(windows_letter)?;
    if target2.size + 8 * MB > target.size {
        return Err(format!(
            "thu nhỏ phân vùng {}: không đạt (trước {}, sau {}) — không tạo phân vùng hệ thống mò. Hãy dọn trống/tắt hibernation rồi thử lại. Phân vùng data chưa bị đụng.",
            windows_letter,
            sys::format_gb(target.size),
            sys::format_gb(target2.size)
        ));
    }
    log.line(&format!(
        "[Bước layout] Đã thu nhỏ {}: {} → {}.",
        windows_letter,
        sys::format_gb(target.size),
        sys::format_gb(target2.size)
    ));
    Ok(())
}

/// Tạo Recovery 1024MB NTFS đúng loại (GPT GUID WinRE + attrs,
/// MBR id 27) trong khoảng trống vừa cắt từ đích (v0.7.62).
fn create_recovery_partition(
    log: &Arc<Logger>,
    disk: &PhysicalDisk,
    windows_letter: char,
    uefi: bool,
) -> Result<char, String> {
    let letter = pick_free_letter('R', &[windows_letter])
        .ok_or_else(|| "không còn ký tự ổ trống để gán cho Recovery mới".to_string())?;
    log.line(&format!(
        "[Bước layout] Tạo Recovery {}MB NTFS trên đĩa {} (ký tự tạm {}:) như Windows Setup.",
        RECOVERY_PART_MB, disk.number, letter
    ));
    let mut script = format!(
        "select disk {}\r\ncreate partition primary size={}\r\nformat quick fs=ntfs label=\"Recovery\"\r\nassign letter={}\r\n",
        disk.number, RECOVERY_PART_MB, letter
    );
    if uefi {
        script.push_str("set id=\"de94bba4-06d1-4d40-a16a-bfd50179d6ac\"\r\ngpt attributes=0x8000000000000001\r\n");
    } else {
        script.push_str("set id=27\r\n");
    }
    script.push_str("exit\r\n");
    run_diskpart_logged(log, &script, "qsu_create_recovery.txt", "tạo Recovery")?;
    let (disk2, _, _) = disk_and_target(windows_letter)?;
    if !disk2.partitions.iter().any(|p| p.kind == PartKind::Recovery) {
        return Err(format!(
            "diskpart báo xong nhưng liệt kê lại không thấy Recovery trên đĩa {}. Layout:\n{}",
            disk.number,
            disk2.describe_partitions()
        ));
    }
    log.line("[Bước layout] Đã tạo Recovery đúng loại phân vùng, xác minh bằng liệt kê thật.");
    Ok(letter)
}

/// Ký tự phân vùng boot ĐÃ CÓ (ESP/System), format lại ESP hỏng.
fn existing_boot_letter(
    log: &Arc<Logger>,
    disk: &PhysicalDisk,
    windows_letter: char,
    uefi: bool,
) -> Result<char, String> {
    let boot = disk
        .partitions
        .iter()
        .filter(|p| if uefi { p.kind == PartKind::Efi } else { p.kind == PartKind::System })
        .max_by_key(|p| {
            // Ưu tiên ESP có BCD/bootmgfw hợp lệ khi có nhiều ESP.
            volume_letters(disk.number, p)
                .iter()
                .any(|&l| boot_files_valid(l)) as u8
        })
        .cloned()
        .ok_or_else(|| "phân vùng boot biến mất giữa hai lần liệt kê".to_string())?;
    log.line(&format!(
        "[Bước layout] Đã có {} #{} trên đĩa {} — dùng lại, không tạo thêm.",
        boot.kind.label_vi(),
        boot.number,
        disk.number
    ));
    if uefi && !boot.fs.is_empty() && !boot.fs.eq_ignore_ascii_case("FAT32") {
        log.line(&format!(
            "CẢNH BÁO: ESP trên đĩa {} có hệ file '{}' (không phải FAT32) — format lại FAT32 trước khi bcdboot.",
            disk.number, boot.fs
        ));
        let script = format!(
            "select disk {}\r\nselect partition {}\r\nformat quick fs=fat32 label=\"System\"\r\nexit\r\n",
            disk.number, boot.number
        );
        run_diskpart_logged(log, &script, "qsu_esp_format.txt", "format lại ESP")?;
    }
    let ordinal = if boot.number > 0 { boot.number } else { 1 };
    ensure_boot_letter(log, disk.number, &boot, ordinal, 'S', &[windows_letter])
}

/// Bảo đảm đĩa chứa phân vùng Windows đích có phân vùng boot
/// dùng được (v0.7.61): thiếu thì tự tạo như Windows Setup
/// (thu nhỏ chính phân vùng đích), có rồi thì dùng lại.
/// Trả về ký tự ổ của phân vùng boot (None khi self-boot MBR
/// — boot nằm trên chính phân vùng Windows).
pub fn ensure_boot_partition(
    log: &Arc<Logger>,
    windows_letter: char,
    uefi: bool,
) -> Result<Option<char>, String> {
    let t0 = std::time::Instant::now();
    let (disk, target, diag) = disk_and_target(windows_letter)?;
    for line in &diag {
        log.line(&format!("  [liệt kê tạo phân vùng boot] {}", line));
    }
    log.line(&format!("[Thời gian] Ensure phân vùng boot liệt kê: {:.1}s", t0.elapsed().as_secs_f32()));
    let action = plan_boot_layout(
        disk.style,
        uefi,
        disk.has_efi_partition(),
        disk.partitions.iter().any(|p| p.kind == PartKind::Msr),
        disk.partitions.iter().any(|p| p.kind == PartKind::System),
        disk.partitions.iter().any(|p| p.kind == PartKind::Recovery),
        disk.partitions.len(),
        largest_gap_mb(&disk),
    )?;
    match action {
        BootLayoutAction::Existing => {
            Ok(Some(existing_boot_letter(log, &disk, windows_letter, uefi)?))
        }
        BootLayoutAction::CreateRecovery { shrink_mb } => {
            shrink_target(log, &disk, &target, windows_letter, shrink_mb, "Recovery")?;
            create_recovery_partition(log, &disk, windows_letter, uefi)?;
            let (disk2, _, _) = disk_and_target(windows_letter)?;
            Ok(Some(existing_boot_letter(log, &disk2, windows_letter, uefi)?))
        }
        BootLayoutAction::SelfBootActive => {
            let script = format!(
                "select disk {}\r\nselect partition {}\r\nactive\r\nexit\r\n",
                disk.number, target.number
            );
            run_diskpart_logged(log, &script, "qsu_set_active.txt", "đặt active phân vùng Windows")?;
            log.line(&format!(
                "[Cơ chế] Đã đặt active cho chính phân vùng Windows {}: trên đĩa {} (MBR hết slot primary).",
                windows_letter, disk.number
            ));
            Ok(None)
        }
        BootLayoutAction::CreateEfi { shrink_mb, need_msr, need_recovery } => {
            shrink_target(log, &disk, &target, windows_letter, shrink_mb, "ESP/MSR/Recovery")?;
            let boot_letter = pick_free_letter('S', &[windows_letter])
                .ok_or_else(|| "không còn ký tự ổ trống để gán cho ESP mới".to_string())?;
            let mut script = format!(
                "select disk {}\r\ncreate partition efi size={}\r\nformat quick fs=fat32 label=\"System\"\r\nassign letter={}\r\n",
                disk.number, EFI_PART_MB, boot_letter
            );
            if need_msr {
                script.push_str(&format!("create partition msr size={}\r\n", MSR_PART_MB));
            }
            script.push_str("exit\r\n");
            run_diskpart_logged(log, &script, "qsu_create_esp.txt", "tạo ESP/MSR")?;
            // Xác minh bằng liệt kê thật: ESP phải xuất hiện
            // đúng GUID loại trên cùng đĩa.
            let (disk3, _, _) = disk_and_target(windows_letter)?;
            let esp = disk3
                .partitions
                .iter()
                .find(|p| p.kind == PartKind::Efi)
                .cloned()
                .ok_or_else(|| {
                    format!(
                        "diskpart báo xong nhưng liệt kê lại không thấy ESP trên đĩa {}. Layout:\n{}",
                        disk.number,
                        disk3.describe_partitions()
                    )
                })?;
            log.line(&format!(
                "[Cơ chế] Đã tạo ESP {}MB FAT32 trên đĩa {} (phân vùng #{}){} — như Windows Setup, không đụng phân vùng data.",
                EFI_PART_MB,
                disk.number,
                esp.number,
                if need_msr { " + MSR 16MB" } else { "" }
            ));
            if need_recovery {
                create_recovery_partition(log, &disk, windows_letter, true)?;
            }
            let ordinal = if esp.number > 0 { esp.number } else { 1 };
            let letter = ensure_boot_letter(log, disk.number, &esp, ordinal, boot_letter, &[windows_letter])?;
            Ok(Some(letter))
        }
        BootLayoutAction::CreateSystem { shrink_mb, need_recovery } => {
            shrink_target(log, &disk, &target, windows_letter, shrink_mb, "System Reserved/Recovery")?;
            let boot_letter = pick_free_letter('S', &[windows_letter])
                .ok_or_else(|| "không còn ký tự ổ trống để gán cho System Reserved mới".to_string())?;
            let script = format!(
                "select disk {}\r\ncreate partition primary size={}\r\nformat quick fs=ntfs label=\"System Reserved\"\r\nactive\r\nassign letter={}\r\nexit\r\n",
                disk.number, SYSTEM_PART_MB, boot_letter
            );
            run_diskpart_logged(log, &script, "qsu_create_system.txt", "tạo System Reserved")?;
            let (disk3, _, _) = disk_and_target(windows_letter)?;
            let sys_part = disk3
                .partitions
                .iter()
                .find(|p| p.kind == PartKind::System)
                .cloned()
                .ok_or_else(|| {
                    format!(
                        "diskpart báo xong nhưng liệt kê lại không thấy System Reserved active trên đĩa {}. Layout:\n{}",
                        disk.number,
                        disk3.describe_partitions()
                    )
                })?;
            log.line(&format!(
                "[Cơ chế] Đã tạo System Reserved {}MB NTFS active trên đĩa {} (phân vùng #{}).",
                SYSTEM_PART_MB, disk.number, sys_part.number
            ));
            if need_recovery {
                create_recovery_partition(log, &disk, windows_letter, false)?;
            }
            let ordinal = if sys_part.number > 0 { sys_part.number } else { 1 };
            let letter = ensure_boot_letter(log, disk.number, &sys_part, ordinal, boot_letter, &[windows_letter])?;
            Ok(Some(letter))
        }
    }
}

#[cfg(test)]
mod boot_layout_tests {
    use super::*;

    #[test]
    fn gpt_uefi_thieu_esp_tao_esp_msr_thu_nho_dich() {
        // Ca thật 30/12: GPT chỉ C + D data, không ESP/MSR.
        let a = plan_boot_layout(PartitionStyle::Gpt, true, false, false, false, false, 2, 0).unwrap();
        assert_eq!(a, BootLayoutAction::CreateEfi { shrink_mb: 1304, need_msr: true, need_recovery: true });
    }

    #[test]
    fn gpt_uefi_co_esp_dung_lai() {
        let a = plan_boot_layout(PartitionStyle::Gpt, true, true, true, false, true, 4, 0).unwrap();
        assert_eq!(a, BootLayoutAction::Existing);
    }

    #[test]
    fn gpt_uefi_thieu_esp_co_unallocated_khong_thu_nho() {
        let a = plan_boot_layout(PartitionStyle::Gpt, true, false, true, false, false, 3, 2048).unwrap();
        assert_eq!(a, BootLayoutAction::CreateEfi { shrink_mb: 0, need_msr: false, need_recovery: true });
    }

    #[test]
    fn gpt_co_esp_thieu_recovery_cat_tu_dich() {
        let a = plan_boot_layout(PartitionStyle::Gpt, true, true, true, false, false, 4, 0).unwrap();
        assert_eq!(a, BootLayoutAction::CreateRecovery { shrink_mb: 1028 });
    }

    #[test]
    fn mbr_uefi_dung_som() {
        assert!(plan_boot_layout(PartitionStyle::Mbr, true, false, false, false, false, 2, 0).is_err());
    }

    #[test]
    fn mbr_bios_thieu_system_tao_moi() {
        let a = plan_boot_layout(PartitionStyle::Mbr, false, false, false, false, false, 2, 0).unwrap();
        assert_eq!(a, BootLayoutAction::CreateSystem { shrink_mb: 1128, need_recovery: true });
    }

    #[test]
    fn mbr_bios_het_slot_self_boot() {
        let a = plan_boot_layout(PartitionStyle::Mbr, false, false, false, false, false, 4, 0).unwrap();
        assert_eq!(a, BootLayoutAction::SelfBootActive);
    }

    #[test]
    fn gpt_bios_dung_som() {
        assert!(plan_boot_layout(PartitionStyle::Gpt, false, true, true, false, true, 4, 0).is_err());
    }
}

/// Chốt boot cho ca cài THEO PHÂN VÙNG: xem khối chú thích ở
/// trên. `windows_letter` là ký tự ổ của phân vùng Windows VỪA
/// bung ảnh xong; `uefi` là chế độ firmware của ca cài.
pub fn finalize_boot(
    log: &Arc<Logger>,
    windows_letter: char,
    uefi: bool,
) -> Result<BootFinalize, String> {
    finalize_boot_ex(log, windows_letter, uefi, true)
}

/// Như finalize_boot; `with_winre=false` cho hồ sơ Tiny11 Core
/// (bỏ WinRE theo tuỳ chọn hiện có — Recovery vẫn tạo, để trống).
pub fn finalize_boot_ex(
    log: &Arc<Logger>,
    windows_letter: char,
    uefi: bool,
    with_winre: bool,
) -> Result<BootFinalize, String> {
    // (v0.7.61) Thiếu ESP/System thì tự tạo như Windows Setup
    // ngay tại chốt boot — cứu ca Windows đã bung xong chỉ
    // thiếu phân vùng boot, không cài lại từ đầu.
    ensure_boot_partition(log, windows_letter, uefi)
        .map_err(|e| format!("tạo/kiểm phân vùng boot: {}", e))?;
    log.line("[Cơ chế] Chốt boot (v0.7.19): phân vùng boot được tìm TRÊN CÙNG ĐĨA VẬT LÝ với phân vùng Windows đích — GPT theo GUID loại phân vùng EFI System, MBR theo System Reserved đang active — thiếu ký tự ổ thì tự gán bằng cơ chế tự chữa của v0.7.16; bcdboot chỉ được tính là xong khi kiểm chứng được file boot thật trên phân vùng boot, và lỗi (nếu có) mang theo nguyên văn output của bcdboot.");
    let disk_number = volume_disk_number(windows_letter).ok_or_else(|| {
        format!(
            "không xác định được phân vùng Windows {}: nằm trên đĩa vật lý nào — không chốt boot mò được. Dừng.",
            windows_letter
        )
    })?;
    let enumeration = enumerate_disks();
    for line in &enumeration.diag {
        log.line(&format!("  [liệt kê trước chốt boot] {}", line));
    }
    let mut disk = enumeration
        .disks
        .iter()
        .find(|d| d.number == disk_number)
        .cloned()
        .ok_or_else(|| {
            format!(
                "không liệt kê lại được đĩa {} (đĩa chứa phân vùng Windows {}:) tại bước chốt boot. Dừng.",
                disk_number, windows_letter
            )
        })?;
    // (v0.7.63) Cùng nguồn nhận diện ESP như tiền kiểm/ensure.
    let mut merge_diag: Vec<String> = Vec::new();
    merge_diskpart_kinds(&mut disk, &mut merge_diag);
    for line in &merge_diag {
        log.line(&format!("  [liệt kê trước chốt boot] {}", line));
    }
    let disk = &disk;
    log.line(&format!(
        "Đĩa của phân vùng Windows {}:: {}",
        windows_letter,
        disk.summary()
    ));

    // --- Định vị phân vùng boot TRÊN CHÍNH ĐĨA NÀY ---
    let mut self_boot = false;
    let boot_part: DiskPartition = if uefi {
        match disk
            .partitions
            .iter()
            .filter(|p| p.kind == PartKind::Efi)
            .max_by_key(|p| {
                volume_letters(disk.number, p)
                    .iter()
                    .any(|&l| boot_files_valid(l)) as u8
            }) {
            Some(p) => p.clone(),
            None => {
                return Err(format!(
                    "không tìm thấy phân vùng EFI System (GUID loại C12A7328-F81F-11D2-BA4B-00A0C93EC93B) trên đĩa {} — đĩa chứa phân vùng Windows {}:. Layout trên đĩa:\n{}",
                    disk_number,
                    windows_letter,
                    disk.describe_partitions()
                ))
            }
        }
    } else {
        match disk.partitions.iter().find(|p| p.kind == PartKind::System) {
            Some(p) => p.clone(),
            None => match disk.partitions.iter().find(|p| p.letter == Some(windows_letter)) {
                Some(p) => {
                    self_boot = true;
                    log.line(
                        "Đĩa đích không có phân vùng System Reserved riêng — bcdboot sẽ trỏ vào CHÍNH phân vùng Windows (phân vùng này phải đang active mới boot được).",
                    );
                    p.clone()
                }
                None => {
                    return Err(format!(
                        "không tìm thấy phân vùng System Reserved (active) lẫn chính phân vùng Windows {}: trong liệt kê của đĩa {}. Layout trên đĩa:\n{}",
                        windows_letter,
                        disk_number,
                        disk.describe_partitions()
                    ))
                }
            },
        }
    };
    log.line(&format!(
        "Phân vùng boot trên đĩa {}: phân vùng #{} — {} — {} — ký tự theo liệt kê: {}",
        disk_number,
        boot_part.number,
        boot_part.kind.label_vi(),
        sys::format_gb(boot_part.size),
        boot_part
            .letter
            .map(|c| format!("{}:", c))
            .unwrap_or_else(|| "(chưa có)".to_string())
    ));

    // --- Bảo đảm ký tự ổ dùng được cho phân vùng boot ---
    let boot_letter = if self_boot {
        windows_letter
    } else {
        let idx = disk
            .partitions
            .iter()
            .position(|p| p.number == boot_part.number && p.offset == boot_part.offset)
            .unwrap_or(0);
        let ordinal = if boot_part.number > 0 { boot_part.number } else { idx as u32 + 1 };
        ensure_boot_letter(log, disk_number, &boot_part, ordinal, 'S', &[windows_letter])
            .map_err(|e| format!("chốt boot: {}", e))?
    };

    // (v0.7.66) ESP chưa có BCD/bootmgfw mà volume không mount
    // được thật (device not ready mọi ký tự): sửa volume +
    // format lại FAT32 TRƯỚC chốt boot, không chờ fail 40s.
    let boot_letter = if !self_boot && uefi && !verify_boot_files(boot_letter, uefi).is_empty() {
        let ordinal = if boot_part.number > 0 { boot_part.number } else { 1 };
        if repair_boot_volume(log, disk_number, &boot_part, ordinal, boot_letter, uefi) {
            boot_letter
        } else {
            ensure_boot_letter(log, disk_number, &boot_part, ordinal, 'S', &[windows_letter])
                .unwrap_or(boot_letter)
        }
    } else { boot_letter };
    // --- Chốt boot 3 đường .64 (trực tiếp/SYSTEM/thủ công) ---
    let boot_result = finalize_boot_files(log, windows_letter, boot_letter, uefi);
    let boot_result = match boot_result {
        Err(e) if !self_boot && (e.contains("device is not ready") || e.contains("os error 21") || e.contains("Some(4)")) => {
            log.line("[Sửa ESP] Chốt boot fail device-not-ready — sửa volume/format ESP rồi thử lại một lần.");
            let ordinal = if boot_part.number > 0 { boot_part.number } else { 1 };
            let letter2 = if repair_boot_volume(log, disk_number, &boot_part, ordinal, boot_letter, uefi) {
                boot_letter
            } else {
                ensure_boot_letter(log, disk_number, &boot_part, ordinal, 'S', &[windows_letter]).unwrap_or(boot_letter)
            };
            finalize_boot_files(log, windows_letter, letter2, uefi)
                .map_err(|e2| format!("{} | sau sửa ESP: {}", e, e2))
        }
        other => other,
    };
    match boot_result {
        Ok(route) => {
            log.line(&format!(
                "[Cơ chế] Chốt boot xong: đĩa {} — phân vùng boot #{} = {}: — đường {} đạt, đã kiểm chứng file boot thật trên {}: ({}).",
                disk_number, boot_part.number, boot_letter, route, boot_letter,
                if uefi { "EFI\\Microsoft\\Boot\\bootmgfw.efi + BCD" } else { "bootmgr + Boot\\BCD" }
            ));
            normalize_boot_entry(log, boot_letter, uefi);
            if with_winre {
                let rec = disk.partitions.iter().find(|p| p.kind == PartKind::Recovery).cloned()
                    .or_else(|| enumerate_disks().disks.iter().find(|d| d.number == disk_number)
                        .and_then(|d| d.partitions.iter().find(|p| p.kind == PartKind::Recovery).cloned()));
                if let Some(rec) = rec {
                    let ordinal = if rec.number > 0 { rec.number } else { 1 };
                    match ensure_boot_letter(log, disk_number, &rec, ordinal, 'R', &[windows_letter, boot_letter]) {
                        Ok(rec_letter) => {
                            log.line(&format!("[Bước WinRE] Chép Winre.wim vào Recovery {}: + đăng ký reagentc.", rec_letter));
                            copy_winre(log, windows_letter, rec_letter);
                        }
                        Err(e) => log.line(&format!("CẢNH BÁO: không gán được ký tự cho Recovery để chép WinRE: {}", e)),
                    }
                }
            }
            // (v0.7.63) Gỡ ký tự ổ tạm của ESP/Recovery sau khi
            // chốt xong — không để SYSTEM/Recovery sót ký tự
            // G-U trong This PC như ca 14:08.
            if !self_boot {
                for l in volume_letters(disk_number, &boot_part) {
                    if l != windows_letter {
                        remove_drive_letter(log, l);
                    }
                }
                if let Some(rec) = disk.partitions.iter().find(|p| p.kind == PartKind::Recovery) {
                    for l in volume_letters(disk_number, rec) {
                        if l != windows_letter {
                            remove_drive_letter(log, l);
                        }
                    }
                }
            }
            return Ok(BootFinalize {
                boot_letter,
                disk_number,
                boot_partition_number: boot_part.number,
                uefi,
                self_boot,
            });
        }
        Err(e) => Err(format!(
            "chốt boot thất bại (đích boot: phân vùng #{} trên đĩa {}, ký tự {}:). {}",
            boot_part.number, disk_number, boot_letter, e
        )),
    }
}

/// Kết quả sau wipe/rebuild: ký tự ổ THẬT của các phân vùng mới
/// trên đĩa đích — phân vùng Windows/Recovery xác minh bằng liệt
/// kê, phân vùng boot chốt bằng probe đường dẫn thật sau khi tự
/// gán ký tự nếu thiếu (v0.7.16, xem ensure_boot_letter).
#[derive(Debug, Clone)]
pub struct WipeResult {
    pub windows_letter: char,
    pub boot_letter: char,
    pub recovery_letter: Option<char>,
}

/// Thực thi wipe một đĩa vật lý: TỰ đối chiếu lại serial phần cứng của
/// đúng số đĩa đó ngay trước khi chạy diskpart (không tin caller),
/// sinh script + ghi log nguyên văn, chạy diskpart, rồi xác minh các
/// phân vùng mới bằng liệt kê thật.
pub fn execute_wipe(
    log: &Arc<Logger>,
    disk_number: u32,
    expected_serial: &str,
    disk_size: u64,
    uefi: bool,
) -> Result<WipeResult, String> {
    // Đối chiếu serial tại thời điểm thực thi — qua CHUNG hàm liệt
    // kê với phía chọn đích (enumerate_disks, có cả đường dự phòng):
    // bản cũ chỉ hỏi IOCTL_STORAGE_QUERY_PROPERTY tại chỗ, đĩa nào
    // được định danh qua dự phòng (serial DP-...) sẽ luôn "không
    // khớp" và wipe bị chặn oan.
    let enumeration = enumerate_disks();
    for line in &enumeration.diag {
        log.line(&format!("  [liệt kê lại trước wipe] {}", line));
    }
    let live_disk = enumeration
        .disks
        .iter()
        .find(|d| d.number == disk_number)
        .ok_or_else(|| {
            format!(
                "không liệt kê lại được đĩa {} tại thời điểm thực thi. Dừng, không đụng vào đĩa.",
                disk_number
            )
        })?;
    let live_serial = live_disk.serial.clone();
    let live_model = live_disk.model.clone();
    if normalize_disk_serial(&live_serial) != normalize_disk_serial(expected_serial) {
        return Err(format!(
            "serial đĩa {} tại thời điểm thực thi là '{}' — KHÔNG khớp serial kỳ vọng '{}'. Dừng, không đụng vào đĩa.",
            disk_number, live_serial, expected_serial
        ));
    }
    let layout = wipe_layout(disk_size, uefi)
        .ok_or_else(|| format!("đĩa {} quá nhỏ để chia lại ({}).", disk_number, sys::format_gb(disk_size)))?;
    log.line(&format!(
        "WIPE đĩa {} ({} — {} — serial {}): layout {} = boot {}MB{} + Windows {}MB + Recovery {}MB",
        disk_number,
        live_model,
        sys::format_gb(disk_size),
        live_serial,
        if uefi { "GPT" } else { "MBR" },
        layout.boot_mb,
        if uefi { format!(" + MSR {}MB", layout.msr_mb) } else { String::new() },
        layout.windows_mb,
        layout.recovery_mb
    ));
    let script = wipe_script(disk_number, &layout, uefi);
    log.line("--- diskpart script (nguyên văn) ---");
    for line in script.lines() {
        log.line(&format!("  | {}", line));
    }
    log.line("--- hết script ---");
    let script_path = std::env::temp_dir().join("qsu_wipe_diskpart.txt");
    std::fs::write(&script_path, &script)
        .map_err(|e| format!("không ghi được file script diskpart: {}", e))?;
    let sp = script_path.to_string_lossy().into_owned();
    let out = cmd::run_logged_timeout(log, "diskpart", &["/s", &sp], std::time::Duration::from_secs(180))
        .map_err(|e| format!("không chạy được diskpart: {}", e))?;
    if out.code != Some(0) {
        return Err(format!("diskpart trả mã {:?} — kiểm tra log.", out.code));
    }
    // Xác minh bằng liệt kê thật trên chính đĩa đích
    let disks = list_physical_disks();
    let disk = disks
        .iter()
        .find(|d| d.number == disk_number)
        .ok_or_else(|| format!("sau diskpart không liệt kê lại được đĩa {}", disk_number))?;
    log.line(&format!("Đĩa {} sau wipe:\n{}", disk_number, disk.describe_partitions()));
    let mut windows: Option<char> = None;
    let mut boot_part: Option<(usize, DiskPartition)> = None;
    let mut recovery: Option<char> = None;
    for (idx, p) in disk.partitions.iter().enumerate() {
        if p.label.eq_ignore_ascii_case("Windows") {
            // Đối chiếu thêm dung lượng cho chắc (sai lệch < 10%)
            let expect = layout.windows_mb * MB;
            if p.size.abs_diff(expect) <= expect / 10 {
                windows = p.letter;
            }
        }
        if uefi {
            if p.kind == PartKind::Efi {
                boot_part = Some((idx, p.clone()));
            }
        } else if p.label.eq_ignore_ascii_case("System Reserved") || p.kind == PartKind::System {
            boot_part = Some((idx, p.clone()));
        }
        if p.label.eq_ignore_ascii_case("Recovery") || p.kind == PartKind::Recovery {
            recovery = p.letter;
        }
    }
    let windows_letter = windows.ok_or_else(|| {
        "sau wipe không tìm thấy phân vùng Windows (nhãn 'Windows') có ký tự ổ trên đĩa đích".to_string()
    })?;
    // Phân vùng boot: chỉ vắng mặt hẳn trong layout mới mới là lỗi
    // cứng; có mặt mà thiếu ký tự ổ thì TỰ GÁN (v0.7.16 — ca lỗi
    // winpe-20261117-1811: diskpart báo assign thành công nhưng EFI
    // vẫn không có ký tự, bản cũ dừng ngay sau bước phá huỷ).
    let boot_letter = match boot_part {
        None => {
            return Err(
                "sau wipe không tìm thấy phân vùng boot (EFI/System Reserved) trên đĩa đích".to_string(),
            )
        }
        Some((idx, p)) => {
            let ordinal = if p.number > 0 { p.number } else { idx as u32 + 1 };
            let mut reserved: Vec<char> = vec![windows_letter];
            if let Some(r) = recovery {
                reserved.push(r);
            }
            ensure_boot_letter(log, disk_number, &p, ordinal, 'S', &reserved)
                .map_err(|e| format!("sau wipe: {}", e))?
        }
    };
    log.line(&format!(
        "Xác minh sau wipe: Windows = {}:, Boot = {}:, Recovery = {}",
        windows_letter,
        boot_letter,
        recovery.map(|c| format!("{}:", c)).unwrap_or_else(|| "(không có ký tự)".to_string())
    ));
    Ok(WipeResult {
        windows_letter,
        boot_letter,
        recovery_letter: recovery,
    })
}

// ---------------------------------------------------------------------------
// REBUILD — chỉ xoá các phân vùng hệ thống đã chọn trên đĩa đích, chia
// lại layout mới trong đúng vùng trống của chúng, GIỮ NGUYÊN mọi phân
// vùng data trên cùng đĩa (v0.7.13 — sinh ra cho máy CHỈ CÓ 1 ĐĨA:
// EFI+MSR+C: Windows cũ+D: data → cài lại hệ thống, D: nguyên vẹn).
// Khác wipe ở ba điểm cốt lõi: (1) đĩa đích ĐƯỢC PHÉP trùng đĩa chứa
// staging/data — phân vùng staging được bảo vệ bằng kiểm tra extent;
// (2) không `clean`, không đổi kiểu đĩa — chỉ xoá đúng các phân vùng
// đã đối chiếu được bằng GUID (GPT) hoặc offset+size (MBR); (3) mọi
// kiểm tra (đối chiếu, liên tục, đủ chỗ) đều chạy TRƯỚC khi xoá bất
// cứ thứ gì — lệch là Err, đĩa không bị đụng vào.
// ---------------------------------------------------------------------------

/// Layout cho vùng trống của rebuild. Trả None nếu vùng không đủ:
/// (boot + MSR + Recovery) + phân vùng Windows tối thiểu 10 GB.
pub fn rebuild_layout(region_size: u64, uefi: bool) -> Option<WipeLayout> {
    let total_mb = region_size / MB;
    let (boot_mb, msr_mb) = if uefi { (260, 500) } else { (100, 0) };
    let recovery_mb = 1024;
    let windows_mb = total_mb.checked_sub(boot_mb + msr_mb + recovery_mb)?;
    if windows_mb < 10 * 1024 {
        return None;
    }
    Some(WipeLayout {
        boot_mb,
        msr_mb,
        windows_mb,
        recovery_mb,
    })
}

/// Chuẩn hoá GUID phân vùng để so sánh (bỏ ngoặc nhọn, viết hoa).
fn normalize_part_guid(s: &str) -> String {
    s.trim().trim_matches(|c| c == '{' || c == '}').to_ascii_uppercase()
}

/// Script diskpart cho rebuild: xoá đúng các phân vùng đã đối chiếu
/// (theo số thứ tự LIVE, thứ tự offset giảm dần), rồi tạo layout mới
/// GHIM offset vào đúng vùng vừa trống (offset tính bằng KB như
/// diskpart yêu cầu) để không bao giờ lấn sang phân vùng data kề bên.
/// Ký tự ổ tạm: S = boot, W = Windows, R = Recovery (xác minh lại
/// bằng liệt kê sau khi chạy, như wipe).
fn rebuild_script(
    disk_number: u32,
    delete_numbers_desc: &[u32],
    region_start: u64,
    layout: &WipeLayout,
    uefi: bool,
) -> String {
    let mut s = format!("select disk {}\r\n", disk_number);
    for n in delete_numbers_desc {
        s += &format!("select partition {}\r\ndelete partition override\r\n", n);
    }
    let kb = |byte_off: u64| byte_off.div_ceil(1024);
    let mb_kb = |mb: u64| mb * 1024;
    let start_kb = kb(region_start);
    if uefi {
        s += &format!(
            "create partition efi size={boot} offset={o0}\r\n\
             format quick fs=fat32 label=\"System\"\r\n\
             assign letter=S\r\n\
             create partition msr size={msr} offset={o1}\r\n\
             create partition primary size={rec} offset={o2}\r\n\
             format quick fs=ntfs label=\"Recovery\"\r\n\
             assign letter=R\r\n\
             set id=\"de94bba4-06d1-4d40-a16a-bfd50179d6ac\"\r\n\
             gpt attributes=0x8000000000000001\r\n\
             create partition primary size={win} offset={o3}\r\n\
             format quick fs=ntfs label=\"Windows\"\r\n\
             assign letter=W\r\n\
             exit\r\n",
            boot = layout.boot_mb,
            msr = layout.msr_mb,
            win = layout.windows_mb,
            rec = layout.recovery_mb,
            o0 = start_kb,
            o1 = start_kb + mb_kb(layout.boot_mb),
            o2 = start_kb + mb_kb(layout.boot_mb + layout.msr_mb),
            o3 = start_kb + mb_kb(layout.boot_mb + layout.msr_mb + layout.recovery_mb),
        );
    } else {
        s += &format!(
            "create partition primary size={boot} offset={o0}\r\n\
             format quick fs=ntfs label=\"System Reserved\"\r\n\
             active\r\n\
             assign letter=S\r\n\
             create partition primary size={win} offset={o2}\r\n\
             format quick fs=ntfs label=\"Windows\"\r\n\
             assign letter=W\r\n\
             create partition primary size={rec} offset={o3}\r\n\
             format quick fs=ntfs label=\"Recovery\"\r\n\
             assign letter=R\r\n\
             set id=27\r\n\
             exit\r\n",
            boot = layout.boot_mb,
            win = layout.windows_mb,
            rec = layout.recovery_mb,
            o0 = start_kb,
            o2 = start_kb + mb_kb(layout.boot_mb),
            o3 = start_kb + mb_kb(layout.boot_mb + layout.windows_mb),
        );
    }
    s
}

/// Thực thi rebuild trên đĩa `disk_number`: tự liệt kê lại đĩa, đối
/// chiếu serial + từng phân vùng trong `spec` (GPT theo GUID duy
/// nhất; MBR theo offset+size ±1MB), kiểm tra phân vùng staging
/// không nằm trong danh sách xoá, kiểm tra các phân vùng cần xoá
/// tạo thành MỘT vùng liên tục và vùng đó đủ lớn — TẤT CẢ trước khi
/// xoá. Chỉ khi mọi kiểm tra đạt mới chạy diskpart (xoá + chia lại),
/// rồi xác minh: phân vùng mới có đủ, phân vùng giữ lại còn nguyên
/// vị trí/kích thước. Bất kỳ lệch nào → Err, phía gọi dừng cứng.
///
/// `staging_extent`: (offset, size) của volume chứa staging NẾU nó
/// nằm trên chính đĩa này; None = staging ở đĩa khác (kiểm tra bảo
/// vệ khi đó hiển nhiên đạt). Phía gọi PHẢI truyền Some khi đĩa
/// staging trùng đĩa đích — không xác định được extent thì dừng ở
/// phía gọi, không gọi hàm này.
pub fn execute_rebuild(
    log: &Arc<Logger>,
    disk_number: u32,
    expected_serial: &str,
    uefi: bool,
    spec: &[crate::stage::RebuildPart],
    staging_extent: Option<(u64, u64)>,
) -> Result<WipeResult, String> {
    if spec.is_empty() {
        return Err("stage.json không có danh sách phân vùng cần xoá (rebuildPartitions rỗng). Dừng, không đụng vào đĩa.".to_string());
    }
    let win_count = spec.iter().filter(|e| e.kind.eq_ignore_ascii_case("Windows")).count();
    if win_count != 1 {
        return Err(format!(
            "danh sách rebuildPartitions phải có đúng 1 mục loại Windows (đang có {}). Dừng, không đụng vào đĩa.",
            win_count
        ));
    }
    let enumeration = enumerate_disks();
    for line in &enumeration.diag {
        log.line(&format!("  [liệt kê lại trước rebuild] {}", line));
    }
    let live_disk = enumeration
        .disks
        .iter()
        .find(|d| d.number == disk_number)
        .ok_or_else(|| {
            format!(
                "không liệt kê lại được đĩa {} tại thời điểm thực thi. Dừng, không đụng vào đĩa.",
                disk_number
            )
        })?;
    let live_serial = live_disk.serial.clone();
    let live_model = live_disk.model.clone();
    if normalize_disk_serial(&live_serial) != normalize_disk_serial(expected_serial) {
        return Err(format!(
            "serial đĩa {} tại thời điểm thực thi là '{}' — KHÔNG khớp serial kỳ vọng '{}'. Dừng, không đụng vào đĩa.",
            disk_number, live_serial, expected_serial
        ));
    }
    let is_gpt = live_disk.style == PartitionStyle::Gpt;
    log.line(&format!(
        "REBUILD đĩa {} ({} — {} — serial {} — {}): đối chiếu {} phân vùng hệ thống cần xoá...",
        disk_number,
        live_model,
        sys::format_gb(live_disk.size),
        live_serial,
        if is_gpt { "GPT" } else { "MBR" },
        spec.len()
    ));

    // --- Đối chiếu từng mục spec với phân vùng LIVE ---
    let mut claimed: Vec<u32> = Vec::new(); // số thứ tự phân vùng đã khớp
    let mut matched: Vec<DiskPartition> = Vec::new();
    for e in spec {
        let hits: Vec<&DiskPartition> = live_disk
            .partitions
            .iter()
            .filter(|p| !claimed.contains(&p.number))
            .filter(|p| {
                if is_gpt && !e.gpt_guid.trim().is_empty() {
                    normalize_part_guid(&p.part_guid) == normalize_part_guid(&e.gpt_guid)
                } else {
                    p.offset.abs_diff(e.offset_bytes) <= MB
                        && p.size.abs_diff(e.size_bytes) <= MB
                }
            })
            .collect();
        if hits.len() != 1 {
            return Err(format!(
                "đối chiếu phân vùng {} (offset {}, {}) trên đĩa {}: tìm thấy {} phân vùng khớp (cần đúng 1). Đĩa có thể đã thay đổi từ lúc wizard chạy. Dừng, KHÔNG xoá gì.",
                e.kind,
                e.offset_bytes,
                sys::format_gb(e.size_bytes),
                disk_number,
                hits.len()
            ));
        }
        let p = hits[0].clone();
        claimed.push(p.number);
        log.line(&format!(
            "  ✓ {} → phân vùng #{} (offset {}, {}, {})",
            e.kind,
            p.number,
            p.offset,
            sys::format_gb(p.size),
            p.describe()
        ));
        matched.push(p);
    }

    // --- Bảo vệ phân vùng staging ---
    if let Some((s_off, s_size)) = staging_extent {
        let s_end = s_off.saturating_add(s_size);
        for p in &matched {
            let p_end = p.offset.saturating_add(p.size);
            if s_off < p_end && p.offset < s_end {
                return Err(format!(
                    "NGUY HIỂM: phân vùng chứa bộ cài/staging (offset {}) TRÙNG với phân vùng #{} nằm trong danh sách xoá. Dừng, KHÔNG xoá gì.",
                    s_off, p.number
                ));
            }
        }
        log.line("  ✓ phân vùng chứa staging không nằm trong danh sách xoá.");
    }

    // --- Liên tục: các phân vùng cần xoá phải là MỘT vùng liền nhau ---
    matched.sort_by_key(|p| p.offset);
    for w in matched.windows(2) {
        let prev_end = w[0].offset.saturating_add(w[0].size);
        let gap = w[1].offset as i128 - prev_end as i128;
        if gap.abs() > MB as i128 {
            return Err(format!(
                "các phân vùng cần xoá KHÔNG tạo thành một vùng liên tục: phân vùng #{} kết thúc tại {} nhưng phân vùng #{} bắt đầu tại {} (lệch {} byte). Dừng, KHÔNG xoá gì.",
                w[0].number, prev_end, w[1].number, w[1].offset, gap
            ));
        }
    }
    let region_start = matched.first().map(|p| p.offset).unwrap_or(0);
    let region_end = matched
        .iter()
        .map(|p| p.offset.saturating_add(p.size))
        .max()
        .unwrap_or(region_start);
    let region_size = region_end.saturating_sub(region_start);

    // --- Đủ chỗ: kiểm tra TRƯỚC khi xoá bất cứ thứ gì ---
    let layout = rebuild_layout(region_size, uefi).ok_or_else(|| {
        format!(
            "vùng hệ thống cũ ({}) quá nhỏ cho layout mới: cần tối thiểu {} (boot {}MB{} + Recovery 1024MB + Windows tối thiểu 10GB). Dừng, KHÔNG xoá gì.",
            sys::format_gb(region_size),
            sys::format_gb((if uefi { 1784 } else { 1124 }) * MB + 10 * GB),
            if uefi { 260 } else { 100 },
            if uefi { " + MSR 500MB" } else { "" },
        )
    })?;
    log.line(&format!(
        "Vùng hệ thống cũ: offset {} → {} ({}). Layout mới {}: boot {}MB{}, Windows {}MB, Recovery {}MB.",
        region_start,
        region_end,
        sys::format_gb(region_size),
        if uefi { "GPT" } else { "MBR" },
        layout.boot_mb,
        if uefi { format!(" + MSR {}MB", layout.msr_mb) } else { String::new() },
        layout.windows_mb,
        layout.recovery_mb
    ));

    // Ảnh chụp các phân vùng GIỮ LẠI để xác minh sau khi chia
    let kept: Vec<(u64, u64)> = live_disk
        .partitions
        .iter()
        .filter(|p| !claimed.contains(&p.number))
        .map(|p| (p.offset, p.size))
        .collect();
    log.line(&format!(
        "Phân vùng giữ nguyên trên đĩa {}: {} phân vùng (sẽ đối chiếu lại sau khi chia).",
        disk_number,
        kept.len()
    ));

    // --- Xoá + chia lại bằng MỘT script diskpart ---
    let mut delete_numbers: Vec<u32> = matched.iter().map(|p| p.number).collect();
    delete_numbers.sort_unstable_by(|a, b| {
        let oa = matched.iter().find(|p| &p.number == a).map(|p| p.offset).unwrap_or(0);
        let ob = matched.iter().find(|p| &p.number == b).map(|p| p.offset).unwrap_or(0);
        ob.cmp(&oa) // offset giảm dần
    });
    let script = rebuild_script(disk_number, &delete_numbers, region_start, &layout, uefi);
    log.line("--- diskpart script rebuild (nguyên văn) ---");
    for line in script.lines() {
        log.line(&format!("  | {}", line));
    }
    log.line("--- hết script ---");
    let script_path = std::env::temp_dir().join("qsu_rebuild_diskpart.txt");
    std::fs::write(&script_path, &script)
        .map_err(|e| format!("không ghi được file script diskpart: {}", e))?;
    let sp = script_path.to_string_lossy().into_owned();
    let out = cmd::run_logged_timeout(log, "diskpart", &["/s", &sp], std::time::Duration::from_secs(180))
        .map_err(|e| format!("không chạy được diskpart: {}", e))?;
    if out.code != Some(0) {
        return Err(format!("diskpart trả mã {:?} — kiểm tra log.", out.code));
    }

    // --- Xác minh sau khi chia: phân vùng mới + phân vùng giữ lại ---
    let disks = list_physical_disks();
    let disk = disks
        .iter()
        .find(|d| d.number == disk_number)
        .ok_or_else(|| format!("sau diskpart không liệt kê lại được đĩa {}", disk_number))?;
    log.line(&format!("Đĩa {} sau rebuild:\n{}", disk_number, disk.describe_partitions()));
    for (off, size) in &kept {
        let still = disk
            .partitions
            .iter()
            .any(|p| p.offset.abs_diff(*off) <= MB && p.size.abs_diff(*size) <= MB);
        if !still {
            return Err(format!(
                "SAU KHI CHIA: không còn thấy phân vùng giữ lại tại offset {} ({}) trên đĩa {} — bất thường nghiêm trọng, dừng lại để kiểm tra thủ công.",
                off,
                sys::format_gb(*size),
                disk_number
            ));
        }
    }
    log.line("  ✓ mọi phân vùng giữ lại vẫn nguyên vị trí và kích thước.");
    let in_region = |p: &DiskPartition| {
        p.offset + MB >= region_start && p.offset < region_end.saturating_add(MB)
    };
    let mut windows: Option<char> = None;
    let mut boot_part: Option<(usize, DiskPartition)> = None;
    let mut recovery: Option<char> = None;
    for (idx, p) in disk.partitions.iter().enumerate().filter(|(_, p)| in_region(p)) {
        if p.label.eq_ignore_ascii_case("Windows") {
            let expect = layout.windows_mb * MB;
            if p.size.abs_diff(expect) <= expect / 10 {
                windows = p.letter;
            }
        }
        if uefi {
            if p.kind == PartKind::Efi {
                boot_part = Some((idx, p.clone()));
            }
        } else if p.label.eq_ignore_ascii_case("System Reserved") || p.kind == PartKind::System {
            boot_part = Some((idx, p.clone()));
        }
        if p.label.eq_ignore_ascii_case("Recovery") || p.kind == PartKind::Recovery {
            recovery = p.letter;
        }
    }
    let windows_letter = windows.ok_or_else(|| {
        "sau rebuild không tìm thấy phân vùng Windows mới (nhãn 'Windows') có ký tự ổ trong vùng vừa chia".to_string()
    })?;
    // Phân vùng boot mới: vắng mặt hẳn trong vùng vừa chia mới là
    // lỗi cứng; có mặt mà thiếu ký tự ổ thì TỰ GÁN (v0.7.16 — cùng
    // cơ chế tự chữa như wipe, xem ensure_boot_letter).
    let boot_letter = match boot_part {
        None => {
            return Err(
                "sau rebuild không tìm thấy phân vùng boot mới (EFI/System Reserved) trong vùng vừa chia".to_string(),
            )
        }
        Some((idx, p)) => {
            let ordinal = if p.number > 0 { p.number } else { idx as u32 + 1 };
            let mut reserved: Vec<char> = vec![windows_letter];
            if let Some(r) = recovery {
                reserved.push(r);
            }
            ensure_boot_letter(log, disk_number, &p, ordinal, 'S', &reserved)
                .map_err(|e| format!("sau rebuild: {}", e))?
        }
    };
    log.line(&format!(
        "Xác minh sau rebuild: Windows = {}:, Boot = {}:, Recovery = {}",
        windows_letter,
        boot_letter,
        recovery.map(|c| format!("{}:", c)).unwrap_or_else(|| "(không có ký tự)".to_string())
    ));
    Ok(WipeResult {
        windows_letter,
        boot_letter,
        recovery_letter: recovery,
    })
}

/// Format nhanh một phân vùng thành NTFS với nhãn "Windows" (v0.7.48).
///
/// CƠ CHẾ DÙNG CHUNG cho engine WinPEInstall (đường preserve) và
/// module CaiDatWinWinPE. Trước v0.7.48 mỗi nơi giữ một bản sao y hệt
/// chạy format.com rồi diskpart bằng `run_logged` KHÔNG giới hạn
/// thời gian. Thực địa 2026-12-08 (máy ảo w11, WinPE Anhdv): ảnh PE
/// không có format.com, đường dự phòng diskpart chờ dịch vụ Virtual
/// Disk vô hạn — bước format đứng im hơn 8 phút, log không thêm dòng
/// nào, người dùng chỉ thấy "chờ lâu". Nay:
///   1. format.com gọi theo ĐƯỜNG DẪN TUYỆT ĐỐI trong SystemRoot
///      (không phụ thuộc PATH), giới hạn 120 giây;
///   2. diskpart dự phòng cũng giới hạn 120 giây và script có dòng
///      `exit` chốt cuối;
///   3. đường nào báo thành công cũng phải qua PROBE ghi-xoá một
///      file tạm ngay trên phân vùng mới tính là xong — tiến trình
///      con thoát 0 mà ổ không ghi được vẫn tính là thất bại.
/// Quá hạn thì tiến trình con bị huỷ (qua `run_capture_timeout`) và
/// hàm trả false kèm dòng log rõ ràng: bước format DỪNG CÓ BÁO thay
/// vì treo vô hạn.
pub fn format_volume_ntfs(log: &Arc<Logger>, letter: char) -> bool {
    let target = format!("{}:", letter);
    // Đường 1: format.com theo đường dẫn tuyệt đối
    let system_root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_string());
    let fmt_abs = format!("{}\\System32\\format.com", system_root.trim_end_matches('\\'));
    let fmt_prog: &str = if std::path::Path::new(&fmt_abs).exists() {
        &fmt_abs
    } else {
        "format"
    };
    match cmd::run_logged_timeout(
        log,
        fmt_prog,
        &[&target, "/fs:NTFS", "/q", "/y", "/v:Windows"],
        std::time::Duration::from_secs(120),
    ) {
        Ok(out) if out.code == Some(0) => {
            if probe_volume_writable(log, letter) {
                return true;
            }
            log.line("format.com báo xong nhưng probe ghi lên ổ đích thất bại — thử diskpart");
        }
        Ok(out) => log.line(&format!("format.com trả mã {:?} — thử diskpart", out.code)),
        Err(e) => log.line(&format!("không chạy được format.com: {} — thử diskpart", e)),
    }
    // Đường 2: diskpart theo ký tự ổ đĩa (có giới hạn thời gian)
    let script = format!(
        "select volume {}\nformat fs=ntfs quick label=\"Windows\"\nexit\n",
        letter
    );
    let script_path = std::env::temp_dir().join("qsu_diskpart_fmt.txt");
    if std::fs::write(&script_path, &script).is_err() {
        log.line("không ghi được file script diskpart — format thất bại");
        return false;
    }
    let sp = script_path.to_string_lossy().into_owned();
    match cmd::run_logged_timeout(log, "diskpart", &["/s", &sp], std::time::Duration::from_secs(120)) {
        Ok(out) if out.code == Some(0) => {
            if probe_volume_writable(log, letter) {
                true
            } else {
                log.line("diskpart báo xong nhưng probe ghi lên ổ đích thất bại — format thất bại");
                false
            }
        }
        Ok(out) => {
            log.line(&format!("diskpart trả mã {:?} — format thất bại", out.code));
            false
        }
        Err(e) => {
            log.line(&format!("diskpart không hoàn thành: {} — format thất bại", e));
            false
        }
    }
}

/// Tạo thư mục scratch cho DISM trên một ổ đĩa THẬT (v0.7.49):
/// `<ký tự>:\QSU-Scratch`. Scratch mặc định của DISM nằm trên
/// ramdisk X: của WinPE — dung lượng nhỏ, là một đầu mối của
/// Error 14 "Not enough memory resources" khi bung ảnh ESD lớn
/// (thực địa 2026-12-08). Trả về đường dẫn khi tạo được; None thì
/// nơi gọi cứ chạy DISM không kèm /ScratchDir như trước.
pub fn prepare_scratch_dir(log: &Arc<Logger>, letter: char) -> Option<String> {
    let dir = format!("{}:\\QSU-Scratch", letter);
    match std::fs::create_dir_all(&dir) {
        Ok(()) => {
            log.line(&format!("DISM scratch: {}", dir));
            Some(dir)
        }
        Err(e) => {
            log.line(&format!(
                "không tạo được thư mục scratch {} ({}) — DISM dùng scratch mặc định",
                dir, e
            ));
            None
        }
    }
}

/// Probe sau format: ghi rồi xoá một file tạm ở gốc phân vùng. Volume
/// còn RAW/chưa sẵn sàng thì ghi sẽ thất bại — bắt trường hợp công
/// cụ format thoát mã 0 nhưng phân vùng vẫn không dùng được.
fn probe_volume_writable(log: &Arc<Logger>, letter: char) -> bool {
    let probe = format!("{}:\\.qsu_fmt_probe", letter);
    match std::fs::write(&probe, b"qsu") {
        Ok(()) => {
            let _ = std::fs::remove_file(&probe);
            log.line(&format!("probe: ổ {}: ghi được sau format", letter));
            true
        }
        Err(e) => {
            log.line(&format!("probe: ổ {}: KHÔNG ghi được sau format ({})", letter, e));
            false
        }
    }
}

/// Copy WinRE từ bản Windows đã apply vào phân vùng Recovery mới
/// (`<R>:\Recovery\WindowsRE\Winre.wim`) + đăng ký bằng reagentc ở chế
/// độ offline (best-effort — lỗi chỉ ghi log, không chặn cài đặt).
pub fn copy_winre(log: &Arc<Logger>, windows_letter: char, recovery_letter: char) -> bool {
    let src = std::path::PathBuf::from(format!(
        "{}:\\Windows\\System32\\Recovery\\Winre.wim",
        windows_letter
    ));
    if !src.exists() {
        log.line(&format!(
            "CẢNH BÁO: không thấy Winre.wim tại {} — bỏ qua bước WinRE.",
            src.display()
        ));
        return false;
    }
    let dst_dir = std::path::PathBuf::from(format!("{}:\\Recovery\\WindowsRE", recovery_letter));
    if let Err(e) = std::fs::create_dir_all(&dst_dir) {
        log.line(&format!("CẢNH BÁO: không tạo được thư mục {}: {}", dst_dir.display(), e));
        return false;
    }
    if let Err(e) = std::fs::copy(&src, dst_dir.join("Winre.wim")) {
        log.line(&format!("CẢNH BÁO: copy Winre.wim thất bại: {}", e));
        return false;
    }
    log.line(&format!(
        "Đã copy Winre.wim vào {}:\\Recovery\\WindowsRE.",
        recovery_letter
    ));
    // ReAgent.xml đi kèm (nếu ảnh có) — Setup thường sinh file này khi
    // đăng ký WinRE; copy theo để cấu hình đầy đủ hơn.
    let agent_src = std::path::PathBuf::from(format!(
        "{}:\\Windows\\System32\\Recovery\\ReAgent.xml",
        windows_letter
    ));
    if agent_src.exists() {
        let _ = std::fs::copy(&agent_src, dst_dir.join("ReAgent.xml"));
    }
    // Đăng ký WinRE offline (best-effort)
    let path_arg = format!("{}:\\Recovery\\WindowsRE", recovery_letter);
    let target_arg = format!("{}:\\Windows", windows_letter);
    match sys::run_privileged_logged_timeout(
        log,
        "reagentc",
        &["/setreimage", "/path", &path_arg, "/target", &target_arg],
        std::time::Duration::from_secs(120),
    ) {
        Ok(out) if out.code == Some(0) => log.line("reagentc /setreimage: OK."),
        Ok(out) => log.line(&format!(
            "CẢNH BÁO: reagentc /setreimage trả mã {:?} — WinRE đã copy nhưng chưa đăng ký, Windows sẽ tự xử lý ở lần boot đầu hoặc chạy lại reagentc sau.",
            out.code
        )),
        Err(e) => log.line(&format!(
            "CẢNH BÁO: không chạy được reagentc ({} ) — WinRE đã copy nhưng chưa đăng ký.",
            e
        )),
    }
    true
}

#[cfg(test)]
mod boot64_tests {
    use super::parse_bcd_guid;
    #[test]
    fn parse_guid_osloader() {
        assert_eq!(parse_bcd_guid("The entry {12345678-1234-1234-1234-123456789abc} was successfully created.").as_deref(),
            Some("{12345678-1234-1234-1234-123456789abc}"));
        assert_eq!(parse_bcd_guid("no guid {bootmgr}"), None);
    }
}
