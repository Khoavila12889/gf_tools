# Golden Farm QR Relay · v0.7.53

Máy chủ chuyển trạng thái cài Windows đến một chat Telegram và một chat Zalo do quản trị viên đặt sẵn. Điện thoại chọn kênh nhận cho từng ca. Quét QR bằng Zalo chỉ mở trang xác nhận, không tự lấy tài khoản Zalo của người quét.

## Cài một lần trên máy chủ

1. Trỏ một tên miền riêng về máy chủ có Docker Compose, mở cổng 80 và 443 cho Caddy. Nếu đã có reverse proxy, chỉ chạy dịch vụ relay trên mạng nội bộ và chuyển tiếp HTTPS tới cổng 8080. Giới hạn tần suất tại proxy cho /pair-create và /pair/*, không ghi nội dung yêu cầu, ticket hoặc đường dẫn QR vào log.
2. Tại thư mục relay, sao chép .env.example thành .env và giới hạn quyền đọc. Đặt GF_DOMAIN là tên miền, không có https://. Tạo GF_APPROVAL_KEY bằng `python -c "import secrets; print(secrets.token_urlsafe(24))"`. Lưu mã trong trình quản lý mật khẩu trên điện thoại. Dùng mã khác với bot token.
3. Đặt TELEGRAM_BOT_TOKEN và TELEGRAM_CHAT_ID của bot và chat đã bắt đầu trò chuyện. Tạo Zalo Bot qua Zalo Bot Manager, nhắn cho bot, lấy chat.id từ bản cập nhật của chính bot. Đặt ZALO_BOT_TOKEN và ZALO_CHAT_ID. Mỗi kênh chỉ hiện khi đủ hai biến. Để trống cặp biến nếu chưa dùng. Không đưa .env vào Git hoặc bộ cài.
4. Chạy `docker compose up -d --build`. Kiểm tra `docker compose ps`. Chỉ nhập mã kỹ thuật viên trên tên miền đã cấu hình với HTTPS hợp lệ. Không dùng mã này trên máy khách.
5. Điền https://tên-miền vào Relay URL của wizard hoặc đặt trường zaloRelayUrl trong modules/settings.json trước khi phân phối. Có thể sao chép modules/settings.example.json khi chưa có cấu hình. Giữ các trường bí mật trống.

## Sử dụng

Trong Cài Đặt Win Tự Động → Thông báo, bấm **Tạo QR liên kết**. Quét qua Zalo hoặc camera, kiểm tra tên miền, tên máy và sáu ký tự đối chiếu. Chọn kênh, nhập mã kỹ thuật viên và xác nhận. Wizard tự kiểm tra sau mỗi 2 giây và đóng QR khi đã nhận. Bấm **Gửi thử qua QR** một lần, kiểm tra cả hai chat trước khi cài. Nút Hủy liên kết ngắt liên kết cục bộ, không thu hồi ca đang chạy.

QR dùng một lần trong 5 phút. Sau 5 lần nhập sai, tạo QR khác. Máy chủ lưu mã băm của vé, không lưu nội dung thông báo. Khi cài mới, máy khách lưu vé giới hạn trong stage.json và RelayNotify.json để dùng qua khởi động lại. Vé có hạn 12 giờ kể từ lúc duyệt. Mỗi kênh nhận tối đa một tin thử, một tin bắt đầu, một kết quả và một tin Desktop. Gửi lặp trạng thái đã thành công được bỏ qua. Cần tạo QR mới cho ca khác. Khi một kênh lỗi, gửi lại cùng giai đoạn chỉ thử lại kênh lỗi.

Thông báo cần mạng và TLS tin cậy ở từng giai đoạn. WinPE mất mạng có thể bỏ lỡ tin. Tin Desktop phụ thuộc bước hậu cài. Cài đè bằng setup.exe chỉ báo khởi chạy và lỗi chuẩn bị, không theo dõi Windows Setup sau khi bàn giao. Relay này dành cho QR chung, không thay thế API nhập Relay Secret thủ công của các phiên bản cũ.

## Kiểm thử

Cài `python -m pip install -r requirements.txt`, chạy `python -B test_relay.py -v`. Kiểm thử dùng bot giả lập. Có thể chạy riêng sau proxy bằng `waitress-serve --listen=127.0.0.1:8080 --call app:create_app` khi đã đặt các biến môi trường. File .env do Docker Compose nạp.

[Telegram Bot API](https://core.telegram.org/bots/api#sendmessage) · [Tạo Zalo Bot](https://bot.zaloplatforms.com/docs/create-bot/) · [Zalo sendMessage](https://bot.zaloplatforms.com/docs/apis/sendMessage/)
