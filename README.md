# BackPaint

Ứng dụng quản lý hình nền nhẹ, tối giản và thân thiện cho Windows 10/11 — đổi hình nền desktop và màn hình khóa chỉ với một lần bấm.

![BackPaint](assets/preview.png)

## Tải về

Tải bản `BackPaint.exe` mới nhất (Windows 10/11 64-bit, không cần cài đặt) tại mục [Releases](https://github.com/Tiendat99/BackPaint/releases/latest).

## Tính năng nổi bật

- **Giao diện tối giản, dễ dùng**: Sáng / Tối tự động theo Windows, không gây rối bởi thông số kỹ thuật; mọi tùy chọn chuyên sâu được gom gọn trong **Cài đặt → Tùy chọn nâng cao**.
- **Đa nguồn ảnh phong phú**: Bing hôm nay, Wallhaven, Vũ trụ (NASA), Wikimedia, Unsplash, Ngẫu nhiên (Picsum), và **Ảnh của tôi** (hỗ trợ JPG, PNG, BMP, WebP, GIF, TIFF, AVIF cùng thư mục con).
- **Khám phá & Bộ sưu tập**: Duyệt ảnh trực tiếp ngay trong ứng dụng, tìm nhanh bằng phím Enter, xem lại ảnh **Đã dùng** và lưu **Yêu thích**.
- **Bảng màu & đồng bộ Windows**: Tự trích xuất 5 màu chủ đạo (bấm để sao chép), tùy chọn đồng bộ màu nhấn và giao diện Sáng / Tối Windows theo ảnh.
- **Đa màn hình**: Một ảnh chung, mỗi màn hình một ảnh riêng, hoặc trải dài liền mạch (hiển thị tự động khi kết nối nhiều màn hình).
- **Hiệu ứng ảnh nhẹ**: Làm mờ, làm tối, và tối viền góc với thanh trượt phản hồi trực tiếp.
- **Tự động & tiết kiệm năng lượng**: Đặt lịch đổi tự động, tạm dừng khi pin yếu hoặc đang chơi game / xem toàn màn hình, thu gọn xuống khay hệ thống.
- **Tùy chọn nâng cao (ẩn gọn)**: Phím tắt toàn cục, menu chuột phải màn hình nền, tự chạy khi mở máy, khóa truy cập riêng, tệp lệnh chạy kèm và nhật ký hoạt động.

## Dòng lệnh (CLI)

```powershell
BackPaint.exe                 # Mở ứng dụng
BackPaint.exe --next          # Đổi hình nền ngầm
BackPaint.exe --next --force  # Đổi ngay, bỏ qua tạm dừng
BackPaint.exe --prev          # Quay lại ảnh trước
BackPaint.exe --forward       # Tiến tới ảnh tiếp theo
BackPaint.exe --apply <file>  # Đặt một ảnh bất kỳ làm hình nền
BackPaint.exe --status        # Xuất trạng thái hiện tại (JSON)
BackPaint.exe --install-menu  # Thêm vào menu chuột phải màn hình nền
BackPaint.exe --remove-menu   # Gỡ khỏi menu chuột phải màn hình nền
```

## Build & Kiểm thử

Yêu cầu: Windows 10/11 và Rust toolchain (MSVC).

```powershell
# Chạy kiểm tra & unit tests
cargo clippy --all-targets -- -D warnings
cargo test

# Build release -> dist\BackPaint.exe
.\build.ps1

# Build & deploy -> E:\App\BackPaint.exe
.\build.ps1 -Deploy

# Smoke test CLI (cách ly hoàn toàn, không chạm màn hình thật)
powershell -NoProfile -ExecutionPolicy Bypass -File .\tests\smoke-test.ps1
```

## Giấy phép

Phát hành theo giấy phép [MIT](LICENSE).
