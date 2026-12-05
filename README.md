# RustInbox v0.2

Ứng dụng desktop Rust dành cho Windows, dùng eframe/egui và OpenGL. Ứng dụng kết nối trực tiếp đến Meta qua HTTPS. Cookie và Page Access Token được nhập trên máy chạy ứng dụng, giữ trong RAM và không ghi vào cấu hình hay GitHub.

## Dùng hộp thư Messenger

1. Tạo hoặc dùng ứng dụng Meta đã cấu hình Messenger Platform. Lấy **Page Access Token** cho Fanpage mà bạn có quyền thực hiện tác vụ **MESSAGING**. Cần quyền `pages_manage_metadata`, `pages_read_engagement` và `pages_messaging` để đọc hội thoại theo tài liệu Meta. App Review hoặc Advanced Access có thể cần thiết, tùy tài khoản và cách triển khai.
2. Trong **Hộp thư**, mở **Thêm Fanpage bằng Page Access Token**. Nhập ID Fanpage và token tương ứng. Có thể thêm nhiều Page và chuyển giữa chúng. Thoát ứng dụng hoặc ngắt Page để bỏ token khỏi trạng thái ứng dụng.
3. Chọn hội thoại để xem tin nhắn theo từng lô. Dùng **Tin cũ hơn** để duyệt lịch sử, hoặc **Tải mới tin nhắn** để trở về lô mới nhất. Ứng dụng gửi trả lời văn bản đến PSID của người tham gia duy nhất ngoài Page. Meta quyết định điều kiện gửi, bao gồm giới hạn cửa sổ nhắn tin. Kiểm tra lịch sử nếu yêu cầu gửi bị ngắt trước khi Meta xác nhận.
4. Bật đồng bộ để kiểm tra tối đa 25 hội thoại mới nhất của Page đang chọn mỗi 45 giây. Lượt đầu tạo mốc so sánh. Lượt sau có thể cập nhật tin mới của hội thoại đang mở và hiện thông báo Windows khi phát hiện tin đến. Đồng bộ tạm dừng khi duyệt trang hội thoại cũ. Thông báo chỉ hiển thị số hội thoại có thay đổi.
5. Trên Windows, đóng cửa sổ để ẩn xuống khay nếu biểu tượng đã khởi tạo. Bấm biểu tượng để mở lại, hoặc chọn **Thoát** từ menu khay để dừng ứng dụng.

API đang dùng là Messenger Graph v25.0. Nội dung hiển thị và gửi giới hạn ở văn bản. Đồng bộ định kỳ có thể bỏ lỡ thay đổi giữa hai lần kiểm tra hoặc ngoài phạm vi 25 hội thoại.

- [Page Conversations](https://developers.facebook.com/docs/graph-api/reference/page/conversations/)
- [Conversation Messages](https://developers.facebook.com/docs/graph-api/reference/conversation/)
- [Send API](https://www.postman.com/meta/messenger-platform-api/request/0mu35la/text-message)

## Chẩn đoán Business Suite và nghiên cứu giao thức

- **Chẩn đoán cookie** nhận mảng cookie JSON hoặc object có mảng `cookies`. Ứng dụng kiểm tra phạm vi domain/path và hạn dùng, rồi gửi đúng một yêu cầu đọc tới `business.facebook.com` khi người dùng đồng ý. Chuyển hướng được trả về như kết quả chẩn đoán. HTTP 200 chỉ xác nhận phản hồi HTTP. Cookie phục vụ chẩn đoán, còn luồng hộp thư dùng Page Access Token.
- **MQTT** là giao thức vận chuyển publish/subscribe. Tab MQTT offline nhận diện một số khung điều khiển theo MQTT 3.1.1. PUBACK xác nhận gói ở tầng vận chuyển. [Đặc tả OASIS MQTT 3.1.1](https://www.oasis-open.org/standard/mqttv3-1-1/)
- **LightSpeed** là lớp đồng bộ riêng. Mã nguồn `mautrix/meta` minh họa sự tách biệt giữa xử lý socket và diễn giải dữ liệu LightSpeed. `messenger-cli` mô tả phạm vi Messenger tài khoản cá nhân. Cả hai được tham khảo theo giấy phép AGPL-3.0. RustInbox không nhúng, dịch hay liên kết mã nguồn từ các dự án này. [mautrix/meta](https://github.com/mautrix/meta) · [messenger-cli](https://github.com/Beirun/messenger-cli)
- **Gateway** có phần triển khai stream trong `mautrix/meta`. Chưa có bằng chứng từ nguồn đã rà soát rằng luồng đó cấp đúng quyền Messenger Fanpage của Business Suite Inbox. Kênh sự kiện công khai của Messenger Platform là Page Webhooks, cần ứng dụng đăng ký sự kiện của Page và callback HTTPS để Meta gọi. Phiên bản này dùng polling desktop. [Mã nguồn Gateway tham khảo](https://github.com/mautrix/meta/tree/main/pkg/messagix/dgw) · [Meta Page Webhooks](https://developers.facebook.com/docs/graph-api/webhooks/getting-started/webhooks-for-pages/)

Dữ liệu nhạy cảm có thể còn bản sao trong clipboard, bộ nhớ ứng dụng hoặc thư viện hệ thống. Khi thử tại máy cá nhân, nhập thông tin xác thực trực tiếp vào ứng dụng.

## Build và kiểm thử

Cài Rust stable và Visual Studio Build Tools với workload **Desktop development with C++** (MSVC và Windows SDK). Chạy `build.bat` để kiểm tra, chạy unit test và tạo `dist\RustInbox.exe`. Workflow [Windows build](https://github.com/thuyetabd/RustInbox/actions) chạy các lệnh dưới đây và tải `RustInbox.exe` dưới dạng artifact `RustInbox-Windows` khi thành công.

```sh
cargo check --locked --all-targets
cargo test --locked
cargo build --locked --release
```

Unit test kiểm tra parser cookie, khung điều khiển MQTT, chọn người nhận và cursor phân trang. Kết quả build của từng commit có trong GitHub Actions. Luồng dùng tài khoản Meta, gửi/nhận thật, thông báo và thao tác khay trên desktop Windows cần kiểm thử đầu cuối tại máy được phép. Chưa triển khai nhận sự kiện realtime qua Gateway hoặc webhook.

Ứng dụng tái sử dụng HTTP client, yêu cầu các trường cần thiết, giữ một trang hội thoại và một trang lịch sử ở mỗi thời điểm, giới hạn phản hồi Graph ở 2 MiB, và giãn đồng bộ lên ba phút khi có lỗi. Chưa benchmark RAM, CPU và băng thông.
