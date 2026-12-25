# Changelog

Mọi thay đổi đáng chú ý của **BackPaint** đều được ghi nhận tại đây theo định dạng [Keep a Changelog](https://keepachangelog.com/vi/1.1.0/) và [Semantic Versioning](https://semver.org/).

## [1.1.0] - 2026-12-25

### Thêm mới
- **Tự động cập nhật từ GitHub Releases** (`src/updater.rs`):
  - Tự động kiểm tra bản phát hành mới ngầm khi khởi động (không chặn giao diện).
  - Hiển thị thông báo **Bản mới vX.Y.Z** ở thanh bên trái và thẻ **Cập nhật ứng dụng** trong **Cài đặt** (nút kiểm tra, xem ghi chú, cập nhật ngay kèm dung lượng).
  - Hỗ trợ tải `BackPaint-win64.zip`, giải nén an toàn chống zip-slip, đối chiếu mã **SHA-256** (từ GitHub asset digest hoặc `SHA256SUMS.txt`), kiểm tra chữ ký PE (`MZ`), thay thế tệp thực thi an toàn trên Windows và tự khởi động lại.
  - Tự động dọn tệp `BackPaint.exe.old` / `BackPaint.exe.new` còn sót ở lần khởi động tiếp theo.
- **Tự động dọn dẹp menu chuột phải và tác vụ lịch của các phiên bản cũ**:
  - Nhận diện an toàn (đối chiếu cả tên khóa/tác vụ và nội dung lệnh/mô tả) đối với các tên cũ: `Wallcraft`, `WallpaperChanger`, `ChangeWallpaper`, `AutoWallpaper`.
  - Tự động dọn không cần UAC khi khởi động, khi cài/cập nhật menu chuột phải hoặc khi tạo/cập nhật tác vụ lịch.
  - Hiển thị danh sách các mục cũ còn cần quyền quản trị (`HKLM` / tác vụ bị từ chối quyền) trong **Cài đặt → Tùy chọn nâng cao** với một nút **Dọn dẹp**.
- **Tham số CLI mới**: `--check-update`, `--update`, `--cleanup-legacy`.
- **Phát hành gói `.zip` chính thức**: Đính kèm `BackPaint-win64.zip` với đường dẫn tải trực tiếp ổn định qua `releases/latest/download/BackPaint-win64.zip`, kèm `BackPaint.exe` và `SHA256SUMS.txt`.
- **Chuẩn hóa kho mã nguồn**: Bổ sung nút tải ZIP nổi bật trên README, `CHANGELOG.md`, GitHub Actions CI/Release và Issue Templates.

### Sửa lỗi & Cải tiến
- Đồng bộ nguồn phiên bản duy nhất từ `Cargo.toml` cho `APP_VERSION`, `build.rs` (FileVersion/ProductVersion) và `tests/smoke-test.ps1`.
- Sửa `open_current_in_explorer()` dùng `raw_arg` trên Windows để luôn chọn đúng tệp kể cả khi đường dẫn có khoảng trắng.
- Cải thiện `open_log_file()` báo trạng thái thân thiện khi chưa có nhật ký.
- Tinh chỉnh `friendly_error()` ưu tiên thông báo lỗi mạng thay vì nhầm sang thông báo khóa Unsplash.
- Hiển thị phiên bản ứng dụng gọn gàng dưới tên `BackPaint` ở thanh bên trái.

## [1.0.0] - 2026-12-25

### Thêm mới
- Phát hành đầu tiên của **BackPaint** (đổi tên từ `Wallcraft`), xây dựng bằng **Rust + GPUI**.
- Giao diện tối giản tự động Sáng / Tối theo Windows với các mục: Trang chủ, Khám phá, Bộ sưu tập, Màn hình (khi có nhiều màn hình), Cài đặt và Tùy chọn nâng cao.
- Hỗ trợ 7 nguồn ảnh: Bing hôm nay, Wallhaven, Vũ trụ (NASA), Wikimedia, Unsplash, Ngẫu nhiên (Picsum) và Ảnh của tôi (kèm WIC decode cho AVIF/HEIF).
- Trích xuất 5 màu chủ đạo, đồng bộ màu nhấn và giao diện Sáng / Tối Windows, hiệu ứng ảnh nhẹ (làm mờ, làm tối, tối viền góc).
- Tạm dừng thông minh khi pin yếu hoặc toàn màn hình, khay hệ thống, phím tắt toàn cục, menu chuột phải và Task Scheduler.
- Di trú dữ liệu một lần không phá hủy từ `%APPDATA%\Wallcraft` và `%APPDATA%\WallpaperChanger`.
