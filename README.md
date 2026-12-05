# RustInbox v0.1 — Prototype (phương án C)

Ứng dụng Rust native dành cho nghiên cứu khả năng xây dựng client Business Suite. Không dùng WebView, Graph API chính thức, máy chủ trung gian hay dịch vụ telemetry riêng. **Đây chưa phải ứng dụng nhắn tin thật.**

## Có gì trong bản này?
- Giao diện tiếng Việt, dark mode, egui/eframe.
- Dán JSON cookie trực tiếp trên máy; kiểm tra domain/path/hạn dùng, từ chối ký tự có thể chèn header; hỗ trợ `name` hoặc `key`, mảng trực tiếp hoặc object `cookies`.
- Một lần GET HTTPS đến `https://business.facebook.com/latest/inbox/all` do người dùng chủ động bấm. Không theo redirect, không retry, không ghi cookie ra file, không gửi đến dịch vụ trung gian. Kết quả chỉ hiển thị status và dấu hiệu trong HTML. HTTP 200 không chứng minh đăng nhập thành công. Không cố vượt checkpoint, CAPTCHA hoặc hạn chế truy cập.
- Hộp thư mô phỏng tách riêng, không gửi tin thật.
- Nhận diện offline gói điều khiển MQTT PINGREQ, PINGRESP, PUBACK. Không kết nối MQTT/Gateway thật.
- 8 unit tests với dữ liệu giả; chưa chạy tại môi trường tạo ZIP.

## Build trên Windows
1. Cài Rust stable tại https://rustup.rs/ và Visual Studio Build Tools với workload Desktop development with C++ (MSVC + Windows SDK). Nếu đã cài, bỏ qua bước này.
2. Giải nén ZIP, nhấp đúp `build.bat`. Script chạy unit tests rồi build release. Cần mạng để Cargo tải dependency.
3. Nếu thành công, mở `dist\RustInbox.exe`. Có thể chạy `cargo run` từ thư mục dự án để debug.

GitHub Actions: workflow `.github/workflows/windows.yml` chạy test và build trên Windows, upload EXE dạng artifact nếu thành công. Không cần đưa cookie vào repository hay CI.

**Tình trạng kiểm thử:** môi trường tạo mã nguồn không có rustc/Cargo và không truy cập crates.io, nên chưa biên dịch, chưa chạy unit tests, chưa tạo EXE, chưa benchmark. Các file được kiểm tra cấu trúc và rà soát mã nguồn thủ công. Không có Cargo.lock vì chưa resolve dependency; Cargo sẽ tạo khi build.

## Cách kiểm tra phiên
Dán cookie JSON từ phiên bạn có quyền sử dụng. Chỉ thao tác nếu được phép bởi Meta và chủ tài khoản/trang. Mẫu dưới đây là dữ liệu giả, không dùng đăng nhập:

```json
[{"name":"c_user","value":"fake-user","domain":".facebook.com","path":"/"},{"name":"xs","value":"fake-session","domain":".facebook.com","path":"/"}]
```

Cookie thật là thông tin xác thực. Không gửi cho ChatGPT, không chụp ảnh hiển thị giá trị, không commit vào Git. Chế độ ẩn là mặc định. Việc xóa buffer có giới hạn: hệ điều hành, clipboard, parser và thư viện mạng có thể còn bản sao tạm thời. Không có cam kết xóa sạch RAM. Cookie partitioned bị loại bỏ. Nếu Meta yêu cầu đăng nhập lại, hãy sử dụng quy trình chính thức.

## Nghiên cứu và giới hạn
Quan sát của phiên Business Suite: edge-chat dùng khung giống MQTT; gateway có hai đường dẫn realtime/streamcontroller; một khung có JSON chứa định danh và xác thực. Không đủ để triển khai handshake độc lập. GraphQL `BizKitContextCardAutoCaptureLeadQuery` và `BizInboxSuggestionBarQuery` không chứng minh API chính đọc/gửi tin. Không lưu lại bất kỳ thông tin phiên nào từ ảnh hoặc file người dùng.

Nguồn tham khảo (không nhúng hay sao chép code):
- https://github.com/Beirun/messenger-cli — Rust / LightSpeed, chủ yếu tài khoản cá nhân; AGPL-3.0.
- https://github.com/mautrix/meta — Go bridge Messenger / Instagram, không xác nhận hỗ trợ Business Suite.
- https://github.com/motovax/motofb — Go MQTT client, không xác nhận hỗ trợ inbox Fanpage.
- https://github.com/m008v/fbchat-v2 — Python, không xác nhận hỗ trợ inbox Fanpage.

Bản này không kết nối realtime, không tự chạy nền/system tray, không cache lịch sử, không đọc hoặc gửi tin nhắn thật. Để hoàn thành cần backend được kiểm chứng với quyền Fanpage, cơ chế đồng bộ, xác thực và xử lý reconnect. Không giả định API cá nhân hoạt động với Page. API nội bộ có thể thay đổi; việc tự động truy cập khi không được Meta cho phép có thể vi phạm điều khoản và dẫn đến giới hạn tài khoản. Không có số đo RAM/CPU.
