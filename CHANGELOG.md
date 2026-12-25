# Changelog

All notable changes to **Back Pain't** (`BackPaint`) are documented here.

## [1.2.0] - 2026-12-25

### Added
- **Cross-platform support (Windows, macOS, Linux)**:
  - **macOS**: AppleScript desktop wallpaper & monitor support, dark/light theme sync, `pmset` battery & fullscreen guards, Finder `CreateDesktop` icon toggle, `LaunchAgent` autostart, and non-intrusive notifications.
  - **Linux**: GNOME / Cinnamon / KDE Plasma / XFCE / `swww` / `feh` wallpaper backends, GNOME lock screen sync, `color-scheme` theme detection, `/sys/class/power_supply` battery & X11 fullscreen guards, desktop icon toggle, XDG autostart + `.desktop` entry, and `notify-send` reminders.
- **Anti-Back-Pain Reminders**:
  - 5 custom animated stick-figure GIF/PNG stickers (`posture`, `stretch`, `water`, `bathroom`, `eyes`) matching the brand icon.
  - Non-intrusive, click-through, focus-free corner overlay on Windows (`WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE`) + native macOS/Linux notifications + in-app reminder card with **Test reminder 😄** button.
  - Guaranteed silent during fullscreen apps and games.
- **Desktop Tweaks (non-Windhawk)**:
  - Instant **Toggle Desktop Icons** across Windows, macOS, and Linux.
  - **Time-of-day dynamic filter** (subtle morning warmth, neutral daylight, sunset comfort, night dim).
  - **Baked wallpaper overlay** with crisp zero-dependency 5×7 bitmap clock, date, and reminder tagline (0% background CPU).
- **Windows cascading desktop submenu**: `Back Pain't ▸` with **New Wallpaper**, **Previous**, **Next**, **Save to Favorites**, **Toggle Desktop Icons**, and **Open Back Pain't**.
- **Multi-language (i18n)**: Zero-dependency live switching between **English**, **Tiếng Việt**, **中文**, and **日本語** (auto-detects OS language, rebuilds tray menu immediately without restart).
- **New CLI flags**: `--favorite`, `--toggle-icons`, `--remind`.
- **Keyboard shortcuts inside app**: `←/→`, `Space`, `F`, `I`.

### Changed
- Display branding updated to **Back Pain't** while keeping clean `BackPaint` / `BackPaint.exe` binary filenames.
- New minimalist flat-vector paintbrush + big lightning bolts **Back Pain't** app icon (`assets/app.ico`, `assets/logo.png`).
- Applied icon slate-blue (`#1e293b` / `#0f172a`) & amber (`#f59e0b`) theme palette throughout the UI.
- Refreshed `assets/preview.png` screenshot.
- **Single portable standalone `.zip` per OS** on GitHub Releases (`BackPaint-win64.zip`, `BackPaint-macos-arm64.zip`, `BackPaint-macos-x64.zip`, `BackPaint-linux-x64.zip` + `SHA256SUMS.txt`).

### Fixed
- Resolved all Clippy (`-D warnings`) and compilation errors from earlier v1.2 WIP commits.
- Removed duplicate network error branch in `friendly_error()`.
- Replaced hardcoded Windows launchers with cross-platform `os::platform` helpers.

## [1.1.0] - 2026-12-25

- Added SHA-256 verified self-updater from GitHub Releases and automatic legacy menu/task cleanup.

## [1.0.0] - 2026-12-25

- Initial Rust + GPUI release for Windows 10/11.
