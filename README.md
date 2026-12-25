<div align="center">

# BackPaint

**Ứng dụng quản lý hình nền nhẹ, tối giản và thân thiện cho Windows 10/11**  
Đổi hình nền desktop và màn hình khóa chỉ với một lần bấm — viết bằng **Rust + GPUI**.

[![Latest Release](https://img.shields.io/github/v/release/Tiendat99/BackPaint?style=flat-square&color=2563eb&label=Phiên%20bản)](https://github.com/Tiendat99/BackPaint/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/Tiendat99/BackPaint/total?style=flat-square&color=16a34a&label=Lượt%20tải)](https://github.com/Tiendat99/BackPaint/releases)
[![Platform](https://img.shields.io/badge/Nền%20tảng-Windows%2010%2F11%20x64-0078D6?style=flat-square&logo=windows&logoColor=white)](https://github.com/Tiendat99/BackPaint/releases/latest)
[![Built with Rust](https://img.shields.io/badge/Rust-2024%20Edition-DEA584?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![License](https://img.shields.io/github/license/Tiendat99/BackPaint?style=flat-square&label=Giấy%20phép)](LICENSE)

<br/>

[![Tải trực tiếp ZIP](https://img.shields.io/badge/Tải%20về%20ZIP%20(Windows%2064--bit)-BackPaint--win64.zip-2563eb?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/Tiendat99/BackPaint/releases/latest/download/BackPaint-win64.zip)
[![Tải trực tiếp EXE](https://img.shields.io/badge/Tải%20trực%20tiếp-BackPaint.exe-334155?style=for-the-badge&logo=github&logoColor=white)](https://github.com/Tiendat99/BackPaint/releases/latest/download/BackPaint.exe)

[Tất cả phiên bản](https://github.com/Tiendat99/BackPaint/releases) · [Nhật ký thay đổi](CHANGELOG.md) · [Báo lỗi](https://github.com/Tiendat99/BackPaint/issues/new?template=bug_report.md) · [Đề xuất tính năng](https://github.com/Tiendat99/BackPaint/issues/new?template=feature_request.md)

<br/>

<img src="assets/preview.png" alt="Giao diện BackPaint" width="900"/>

</div>

---

## Cài đặt nhanh

1. Bấm nút **[Tải về ZIP (`BackPaint-win64.zip`)](https://github.com/Tiendat99/BackPaint/releases/latest/download/BackPaint-win64.zip)** ở trên (hoặc tải lẻ [`BackPaint.exe`](https://github.com/Tiendat99/BackPaint/releases/latest/download/BackPaint.exe)).
2. Giải nén vào thư mục cố định (ví dụ `E:\App\` hoặc `C:\Tools\BackPaint\`).
3. Mở **`BackPaint.exe`** — không cần cài đặt, không cần quyền quản trị.

> **Xác thực toàn vẹn tệp**: Mỗi bản phát hành đều đính kèm [`SHA256SUMS.txt`](https://github.com/Tiendat99/BackPaint/releases/latest/download/SHA256SUMS.txt). Bạn có thể kiểm tra bằng PowerShell:
> ```powershell
> Get-FileHash .\BackPaint-win64.zip -Algorithm SHA256
> ```

## Tự động cập nhật & dọn dẹp bản cũ

- **Tự cập nhật từ GitHub**: BackPaint tự động kiểm tra bản mới ngầm khi mở ứng dụng. Khi có phiên bản mới, nút **Bản mới vX.Y.Z** sẽ xuất hiện ở thanh bên trái — bấm vào **Cài đặt → Cập nhật ngay** để tải gói `.zip`, đối chiếu mã **SHA-256**, thay thế tệp thực thi an toàn và khởi động lại.
- **Tự dọn dẹp di sản bản cũ**: Khi khởi động (hoặc khi bật/cập nhật tích hợp Windows), BackPaint tự động phát hiện và dọn sạch các mục **menu chuột phải** và **tác vụ lịch (Task Scheduler)** còn sót lại từ các tên cũ (`Wallcraft`, `WallpaperChanger`, `ChangeWallpaper`, `AutoWallpaper`) mà không đụng tới ứng dụng khác. Nếu có mục cũ nằm ở `HKLM` cần quyền Admin, ứng dụng sẽ hiển thị nút **Dọn dẹp** trong **Cài đặt → Tùy chọn nâng cao**.
- **Di trú dữ liệu an toàn**: Tự động sao chép một lần cấu hình và lịch sử từ `%APPDATA%\Wallcraft` hoặc `%APPDATA%\WallpaperChanger` sang `%APPDATA%\BackPaint` mà không ghi đè dữ liệu hiện có.

## Tính năng nổi bật

| Nhóm | Chi tiết |
| --- | --- |
| **Giao diện tối giản** | Tự động đổi Sáng / Tối theo Windows, ít chữ, dễ dùng; mọi tùy chọn chuyên sâu được gom gọn trong **Cài đặt → Tùy chọn nâng cao**. |
| **Đa nguồn ảnh** | Bing hôm nay (UHD/4K), Wallhaven, Vũ trụ (NASA APOD), Wikimedia Commons, Unsplash (cần key riêng), Ngẫu nhiên (Picsum) và **Ảnh của tôi** (JPG, PNG, BMP, WebP, GIF, TIFF, AVIF cùng thư mục con). |
| **Khám phá & Bộ sưu tập** | Duyệt và tìm ảnh ngay trong ứng dụng (phím Enter), xem lại lịch sử **Đã dùng** và lưu ảnh **Yêu thích**. |
| **Bảng màu & đồng bộ** | Tự trích xuất 5 màu chủ đạo (bấm để sao chép), tùy chọn đồng bộ màu nhấn và giao diện Sáng / Tối Windows theo ảnh. |
| **Đa màn hình** | Một ảnh chung, mỗi màn hình một ảnh riêng, hoặc trải dài liền mạch (tự hiển thị khi kết nối ≥ 2 màn hình). |
| **Hiệu ứng ảnh nhẹ** | Làm mờ, làm tối và tối viền góc với thanh trượt phản hồi trực tiếp. |
| **Tự động & tiết kiệm pin** | Đặt lịch đổi tự động, tạm dừng khi pin yếu hoặc đang chơi game / xem toàn màn hình, thu gọn xuống khay hệ thống. |
| **Tích hợp Windows** | Phím tắt toàn cục, menu chuột phải màn hình nền, tự chạy khi mở máy, tệp lệnh chạy kèm và nhật ký hoạt động. |
| **Tự cập nhật & bảo trì** | Kiểm tra / cài đặt bản mới từ GitHub có xác thực SHA-256 và tự dọn menu/tác vụ lịch của phiên bản cũ. |

## Dòng lệnh (CLI)

| Lệnh | Chức năng |
| --- | --- |
| `BackPaint.exe` | Mở giao diện ứng dụng |
| `BackPaint.exe --next` / `--silent` | Đổi hình nền ngầm (tuân theo quy tắc tạm dừng thông minh) |
| `BackPaint.exe --next --force` | Đổi hình nền ngay, bỏ qua tạm dừng |
| `BackPaint.exe --prev` | Quay lại ảnh trước đó trong lịch sử |
| `BackPaint.exe --forward` | Tiến tới ảnh tiếp theo trong lịch sử |
| `BackPaint.exe --apply <file>` | Đặt một tệp ảnh bất kỳ làm hình nền |
| `BackPaint.exe --status` | Xuất trạng thái hiện tại dạng JSON |
| `BackPaint.exe --check-update` | Kiểm tra phiên bản mới từ GitHub (JSON) |
| `BackPaint.exe --update` | Tự động tải, xác thực SHA-256 và cập nhật lên bản mới nhất |
| `BackPaint.exe --cleanup-legacy` | Dọn dẹp menu chuột phải và tác vụ lịch cũ (JSON) |
| `BackPaint.exe --install-menu` | Thêm vào menu chuột phải màn hình nền (tự dọn mục cũ) |
| `BackPaint.exe --remove-menu` | Gỡ khỏi menu chuột phải màn hình nền |

## Đường dẫn dữ liệu

| Dữ liệu | Đường dẫn mặc định |
| --- | --- |
| Cấu hình, lịch sử & nhật ký | `%APPDATA%\BackPaint\` (`config.json`, `history.json`, `backpaint.log`) |
| Ảnh hình nền hiện tại | `%USERPROFILE%\Pictures\backpaint_current.jpg` |
| Bộ sưu tập Yêu thích | `%USERPROFILE%\Pictures\BackPaint Favorites\` |

## Build & Kiểm thử

Yêu cầu: Windows 10/11 (64-bit) và Rust toolchain (MSVC).

```powershell
# Kiểm tra mã nguồn & chạy unit tests
cargo clippy --all-targets -- -D warnings
cargo test

# Build release -> dist\BackPaint.exe
.\build.ps1

# Build & đóng gói release (exe + zip + SHA256SUMS.txt)
.\build.ps1 -Package

# Build & triển khai -> E:\App\BackPaint.exe
.\build.ps1 -Deploy

# Smoke test CLI (cách ly hoàn toàn, không chạm màn hình hay registry thật)
powershell -NoProfile -ExecutionPolicy Bypass -File .\tests\smoke-test.ps1
```

## Cấu trúc dự án

```text
BackPaint/
├── assets/          # Biểu tượng ứng dụng & ảnh xem trước
├── src/
│   ├── cli.rs       # Xử lý tham số dòng lệnh (--next, --update, --cleanup-legacy, ...)
│   ├── config.rs    # Cấu hình tương thích ngược (PascalCase) & ghi tệp nguyên tử
│   ├── engine.rs    # Điều phối tải, xử lý ảnh, áp dụng desktop/lock screen & lịch sử
│   ├── updater.rs   # Tự cập nhật từ GitHub Releases (ZIP + kiểm tra SHA-256)
│   ├── os/          # Tích hợp Windows (COM, WinRT, WIC, registry, Task Scheduler, tray, hotkey)
│   ├── sources/     # Các nguồn ảnh (Bing, Wallhaven, NASA, Wikimedia, Unsplash, Picsum, Local)
│   └── ui/          # Giao diện GPUI (sidebar, trang chủ, khám phá, bộ sưu tập, màn hình, cài đặt)
├── tests/           # Smoke test CLI cách ly hoàn toàn
└── .github/         # CI, release workflow và biểu mẫu issue
```

## Giấy phép

Phát hành theo giấy phép [MIT](LICENSE).
