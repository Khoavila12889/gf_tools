# HƯỚNG DẪN SỬ DỤNG — Utility Rebuild (cho kỹ thuật viên)

Tài liệu này dành cho **kỹ thuật viên vận hành**: cài Windows từ xa cho
máy khách bằng bộ công cụ, sao cho **người ở máy khách không phải làm
gì** — máy cài xong tự mở đường remote, tự cài ứng dụng cơ bản, và tự
giữ kết nối để kỹ thuật viên vào kiểm tra.

Áp dụng cho bản **v0.7.53** trở đi. Chi tiết kỹ thuật từng phiên bản:
[../BUILD_NOTES.md](../BUILD_NOTES.md).

---

## 1. Chuẩn bị (làm một lần, trên máy của kỹ thuật viên)

1. **Gói công cụ mới nhất** (`UtilityRebuild-vX.Y.Z.zip`) — giải nén ra
   một thư mục cố định, ví dụ `D:\softs\UtilityRebuild-v0.7.53`.
   Trong gói đã có sẵn bộ cài Tailscale chính hãng ở
   `modules\custom\tailscale-setup-1.104.7.exe` — **không cần chuẩn bị
   thêm gì**.
2. **File ISO Windows** của khách (hoặc ảnh rút gọn kiểu Tiny11).
   Yêu cầu duy nhất: trong ISO phải có `sources\install.wim` (hoặc
   `.esd` / `.swm`) — công cụ dò đúng ba dạng này; ISO không có sẽ bị
   báo không nhận diện được.
3. **Auth key Tailscale** của bạn:
   - Tạo tại Tailscale Admin Console → Settings → Keys → *Generate
     auth key*.
   - **Bật tuỳ chọn Reusable** — một key dùng cho nhiều máy (đã kiểm
     chứng thực địa: cùng key join thành công 2 máy liên tiếp).
   - Key chỉ dán vào wizard lúc cài; công cụ **không lưu key** trong
     cấu hình của nó.
4. **Thông báo qua QR** (tuỳ chọn). [Cấu hình máy chủ](../relay/README.md) một lần. Trong tab Thông báo, nhập Relay URL rồi bấm **Tạo QR liên kết**. Quét bằng Zalo hoặc camera, kiểm tra tên miền, mã và máy. Chọn Telegram, Zalo hoặc cả hai rồi nhập mã xác nhận trên điện thoại. Chờ wizard báo đã liên kết và bấm **Gửi thử qua QR**. Vé có hạn 12 giờ, dùng QR mới cho mỗi ca. Không nhập Bot Token trên máy khách khi dùng QR.

## 2. Các bước cài (trên máy đích, qua UltraViewer hoặc tại chỗ)

1. Chạy `UtilityRebuild.exe` → mở module **Cài Đặt Win Tự Động**.
2. **Chọn ISO** và **phiên bản Windows** (edition) cần cài. Đặt **tên
   máy** và **tài khoản admin + mật khẩu** (mật khẩu để trống được,
   nhưng khi đó Remote Desktop sẽ không đăng nhập qua mạng được —
   wizard có cảnh báo ngay trên giao diện).
3. **Hồ sơ triển khai** (tab Tuỳ chọn cài đặt):
   - Ảnh Windows gốc / đầy đủ → để **STANDARD** (mặc định).
   - Ảnh rút gọn kiểu Tiny11 → bật **CORE**. Cả hai hồ sơ đều tự cài
     ứng dụng cơ bản và đều có đường vào sau cài.
4. **Chế độ phân vùng** — chọn đúng một:
   - *Giữ phân vùng*: chỉ format phân vùng Windows cũ, dữ liệu ở các
     phân vùng khác giữ nguyên.
   - *Xoá toàn bộ ổ đĩa*: chia lại từ đầu theo chuẩn GPT.
   - *Cài lại phân vùng hệ thống*: dựng lại EFI/MSR/Windows, khoá cứng
     phân vùng DATA.
   Thao tác phá huỷ bắt buộc **gõ đúng serial đĩa đích** để xác nhận.
5. **Mục 5 — Đường vào sau cài** (chỉ hiện khi *Cài mới*; chế độ *Cài
   đè* không có mục này vì máy đã có sẵn đường remote):
   - Để ô tick **BẬT** (trạng thái này được ghi nhớ cho các lần sau).
   - Dán **auth key Tailscale** vào ô key.
   - Kết quả mong đợi: cuối quá trình cài, máy tự bật Remote Desktop
     và tự join tailnet với **đúng tên máy** đã đặt ở bước 2.
6. Bấm bắt đầu và **đọc kỹ hộp xác nhận cuối** (đĩa đích, chế độ phân
   vùng, hồ sơ, trạng thái đường vào sau cài) trước khi đồng ý.
7. Từ đây **không cần ai trông máy**: công cụ chép bộ cài vào phân
   vùng dữ liệu, khởi động lại vào WinPE, tự chia đĩa → bung ảnh →
   gắn boot → khởi động vào Windows mới → tự chạy qua OOBE vào
   desktop bằng tài khoản đã đặt.

## 3. Sau khi cài xong — kiểm tra kết quả

1. **Máy đã vào mạng của bạn chưa:** mở Tailscale Admin Console →
   Machines: thấy tên máy vừa đặt ở trạng thái *Connected*, ghi lại
   địa chỉ `100.x.x.x` của nó.
2. **Remote vào máy:** dùng Remote Desktop (mstsc) tới địa chỉ
   `100.x.x.x`, đăng nhập bằng tài khoản admin + mật khẩu đã đặt ở
   bước 2.
3. **Ứng dụng cơ bản:** ở lần đăng nhập đầu, máy tự cài lặng
   UltraViewer, Chrome, 7-Zip, Notepad++, VLC, SumatraPDF (mọi bản
   tải đều được đối chiếu SHA256 trước khi cài). Riêng **UniKey**
   không có bản cài lặng: công cụ tải + giải nén sẵn vào
   `C:\ProgramData\QSU\Manual\UniKey` kèm file `CAN-CAI-TAY.txt` —
   mở `UniKeyNT.exe` trong đó là gõ được tiếng Việt.
4. **Báo cáo đường vào:** file `C:\ProgramData\QSU\ReentryReport.txt`
   trên máy mới ghi 2 dòng trạng thái RDP / Tailscale của ca cài (một
   bản nữa nằm trong thư mục log trên ổ Data).
5. **Log toàn ca cài:** thư mục `QSU-Logs` trên ổ Data
   (`install-*.log` của wizard và `winpe-*.log` của engine) — khi báo
   lỗi, gửi cả hai file này.

## 4. Lính canh Tailscale (tự hồi phục — v0.7.33)

Thực tế đã gặp: một máy join tailnet xong, vài phút sau Tailscale tự
văng về trạng thái "Please log in" và nằm offline — nếu phải nhờ
người tại chỗ xử lý thì coi như mất máy. Từ v0.7.33, mỗi máy cài mới
có một **lính canh**:

- Hai scheduled task chạy quyền SYSTEM: `QSU-TailscaleGuard` (kiểm
  tra mỗi 5 phút) và `QSU-TailscaleGuard-Boot` (mỗi lần khởi động).
- Mỗi lượt kiểm tra: dịch vụ Tailscale dừng thì bật lên; máy chưa có
  IP tailnet thì tự `tailscale up` lại bằng auth key đã lưu. Máy đang
  khoẻ thì lính canh thoát im lặng, không làm phiền.
- Auth key được giữ lại trên máy trong
  `C:\ProgramData\QSU\tskey.dat`, khoá ACL chỉ SYSTEM + Administrators
  đọc được. Đây là đánh đổi có chủ đích: giữ key để máy tự hồi phục
  mà không cần người tại chỗ.
- Mọi lần lính canh phải xử lý đều ghi vào
  `C:\ProgramData\QSU\TailscaleGuard.log` (giờ + kết quả tự join).
  Muốn biết máy có từng rớt mạng không, mở file này là rõ.

**Tắt lính canh trên một máy** (khi không cần nữa), chạy CMD quyền
Administrator trên máy đó:

```
schtasks /Delete /TN "QSU-TailscaleGuard" /F
schtasks /Delete /TN "QSU-TailscaleGuard-Boot" /F
del "C:\ProgramData\QSU\tskey.dat"
```

## 5. Xử lý sự cố thường gặp

| Triệu chứng | Nguyên nhân đã biết | Cách xử lý |
|---|---|---|
| Cài xong, máy không xuất hiện trong Tailscale console | Key sai/hết hạn, hoặc máy chưa có mạng lúc setup | Xem dòng Tailscale trong `ReentryReport.txt`. Từ v0.7.33 lính canh tự thử lại mỗi 5 phút — chờ 5–10 phút rồi kiểm tra lại console |
| Máy từng online rồi biến mất khỏi tailnet | Backend Tailscale tự văng đăng nhập (đã gặp thực địa 02/12/2026) | Bản ≥ v0.7.33: máy tự hồi trong ~5 phút, xem `TailscaleGuard.log`. Bản cũ hơn: phải chạy lại `C:\ProgramData\QSU\Reentry.cmd` tại máy |
| Remote Desktop không vào được | Máy chưa online trong tailnet, hoặc ca cài đặt mật khẩu admin trống, hoặc edition Home (không làm RDP host) | Kiểm tra console trước: máy offline thì xử lý Tailscale trước; máy online mà RDP từ chối thì đối chiếu mật khẩu/edition |
| Thiếu Chrome / 7-Zip / UltraViewer sau cài | Máy cài bằng bản ≤ v0.7.31 với hồ sơ CORE (bản cũ bỏ qua bước tự cài cho CORE) | Cài bổ sung bằng tay, hoặc cài lại bằng bản ≥ v0.7.32 (cả hai hồ sơ đều tự cài) |
| Wizard báo không nhận diện được ISO | ISO không có `sources\install.wim` / `.esd` / `.swm` | Dùng ISO khác có cấu trúc chuẩn |
| Máy dừng ở màn hình "phải đổi mật khẩu" lần đăng nhập đầu | Ca cài bằng bản cũ | Để trống cả ba ô mật khẩu rồi Enter để vào desktop; các bản hiện tại đã tự xử lý bước này |
| Muốn xem ca cài đã chạy hồ sơ nào | — | Mở log trong `QSU-Logs` trên ổ Data, tìm dòng `HỒ SƠ TRIỂN KHAI` — log ghi rõ CORE hay STANDARD |

## 6. Lưu ý bảo mật

- Auth key Tailscale là bí mật: chỉ dán vào wizard lúc cài, **không
  gửi qua chat/email**. Key dạng reusable — lộ key là người khác có
  thể đưa máy lạ vào tailnet của bạn; nghi ngờ lộ thì thu hồi
  (revoke) key trong Admin Console và tạo key mới.
- Trên máy khách, key còn nằm trong `tskey.dat` (đã khoá ACL) để
  lính canh hoạt động — xem mục 4 nếu muốn gỡ.
- Các máy từng cài bằng bản ≤ v0.7.31: file
  `C:\ProgramData\QSU\Reentry.cmd` có thể còn sót lại (bên trong có
  chứa auth key, file đã khoá ACL chỉ SYSTEM + Administrators) — xoá
  tay file này khi vào được máy.
- Link tải gói công cụ có thời hạn và ai có link cũng tải được —
  không chuyển tiếp ra ngoài nhóm kỹ thuật.
