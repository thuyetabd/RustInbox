# RustInbox v0.2.1

Ứng dụng desktop Windows viết bằng Rust và egui. Màn hình chính dùng cookie JSON để chẩn đoán phiên Business Suite. Cookie được xử lý trên máy chạy ứng dụng và chỉ gửi trực tiếp đến Meta khi người dùng yêu cầu kiểm tra.

## Nhập cookie JSON

1. Xuất JSON từ tiện ích quản lý cookie của phiên Facebook bạn được phép sử dụng. Dán JSON gốc vào **Chẩn đoán cookie**. Ô nhập hỗ trợ nhiều dòng và mặc định ẩn nội dung.
2. Chọn ô xác nhận quyền truy cập rồi bấm **Kiểm tra phiên**.
3. Ứng dụng bỏ qua cookie phụ có giá trị không hợp lệ cho header HTTP, chẳng hạn cookie phụ chứa JSON, và vẫn kiểm tra nghiêm ngặt hai cookie phiên bắt buộc là `c_user` và `xs`. Nếu báo lỗi cú pháp JSON, hãy sao chép trực tiếp từ tiện ích xuất cookie thay vì sao chép qua đoạn Markdown hoặc HTML.

Trên Windows, đóng cửa sổ để ẩn xuống khay nếu biểu tượng đã khởi tạo. Bấm biểu tượng để mở lại hoặc chọn **Thoát** từ menu khay để dừng ứng dụng.

## Chẩn đoán Business Suite và nghiên cứu giao thức

- **Chẩn đoán cookie** nhận mảng cookie JSON hoặc object có mảng `cookies`. Ứng dụng kiểm tra phạm vi domain/path và hạn dùng, rồi gửi đúng một yêu cầu đọc tới `business.facebook.com` khi người dùng đồng ý. Chuyển hướng được trả về như kết quả chẩn đoán. HTTP 200 chỉ xác nhận phản hồi HTTP.
- **MQTT** là giao thức vận chuyển publish/subscribe. Tab MQTT offline nhận diện một số khung điều khiển theo MQTT 3.1.1. PUBACK xác nhận gói ở tầng vận chuyển. [Đặc tả OASIS MQTT 3.1.1](https://www.oasis-open.org/standard/mqttv3-1-1/)
- **LightSpeed** là lớp đồng bộ riêng. Mã nguồn `mautrix/meta` minh họa sự tách biệt giữa xử lý socket và diễn giải dữ liệu LightSpeed. `messenger-cli` mô tả phạm vi Messenger tài khoản cá nhân. Cả hai được tham khảo theo giấy phép AGPL-3.0. RustInbox không nhúng, dịch hay liên kết mã nguồn từ các dự án này. [mautrix/meta](https://github.com/mautrix/meta) · [messenger-cli](https://github.com/Beirun/messenger-cli)
- **Gateway** có phần triển khai stream trong `mautrix/meta`. Chưa có bằng chứng từ nguồn đã rà soát rằng luồng đó cấp đúng quyền Messenger Fanpage của Business Suite Inbox. Kênh sự kiện công khai của Messenger Platform là Page Webhooks, cần ứng dụng đăng ký sự kiện của Page và callback HTTPS để Meta gọi. Luồng cookie hiện hỗ trợ chẩn đoán một lần theo yêu cầu. [Mã nguồn Gateway tham khảo](https://github.com/mautrix/meta/tree/main/pkg/messagix/dgw) · [Meta Page Webhooks](https://developers.facebook.com/docs/graph-api/webhooks/getting-started/webhooks-for-pages/)

Dữ liệu nhạy cảm có thể còn bản sao trong clipboard, bộ nhớ ứng dụng hoặc thư viện hệ thống. Khi thử tại máy cá nhân, nhập thông tin xác thực trực tiếp vào ứng dụng.

## Build và kiểm thử

Cài Rust stable và Visual Studio Build Tools với workload **Desktop development with C++** (MSVC và Windows SDK). Chạy `build.bat` để kiểm tra, chạy unit test và tạo `dist\RustInbox.exe`. Workflow [Windows build](https://github.com/thuyetabd/RustInbox/actions) chạy các lệnh dưới đây và tải `RustInbox.exe` dưới dạng artifact `RustInbox-Windows` khi thành công.

```sh
cargo check --locked --all-targets
cargo test --locked
cargo build --locked --release
```

Unit test kiểm tra parser cookie và khung điều khiển MQTT. Kết quả build của từng commit có trong GitHub Actions. Kiểm tra phiên thật và thao tác khay cần xác minh tại máy Windows được phép. Đọc hội thoại, gửi tin và nhận realtime bằng cookie chưa được triển khai.
