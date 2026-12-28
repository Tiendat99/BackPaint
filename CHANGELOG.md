# Changelog

All notable changes to **Back Pain't** (`BackPaint`) are documented here.

## [Unreleased]

## [1.3.0-beta.1] - 2026-12-28

> **Beta pre-release:** Binaries are currently unsigned on Windows/Linux and ad-hoc signed on macOS; `minisign` detached signatures (`.minisig`) are emitted only once `MINISIGN_SECRET_KEY` and `RELEASE_SIGNING_PUBKEY` are configured. See [docs/DISTRIBUTION.md](docs/DISTRIBUTION.md) for current distribution status.

### Added
- **4 new languages (8 total)**: Added **한국어** (`ko`), **Français** (`fr`), **Español** (`es`), and **Deutsch** (`de`) with full UI, tray menu, context menu, and all 6 anti-back-pain reminder messages.
- **Auto-fetch on Next**: Stepping forward (`→`, **Next**, `--forward`, or context menu) now automatically fetches and applies a fresh wallpaper when already at the end of history.
- **Detached minisign release signature verification** (`src/updater.rs`): Added `minisign-verify = "0.3.2"` (pure Rust, zero transitive dependencies), `RELEASE_SIGNING_PUBKEY` / `BACKPAINT_UPDATE_PUBKEY` configuration, `UpdateInfo.signature_url` matching `<asset>.minisig` (or `<asset>.sig`), and fail-closed verification of pre-hashed Ed25519 (`ED`) / SLH-DSA (`SL`) signatures whenever a public key is configured (rejects legacy unhashed `Ed`). SHA-256 verification remains mandatory and fail-closed.
- **OS keyring storage for API keys** (`src/secrets.rs`, `src/config.rs`): Stores `wallhaven_api_key`, `nasa_api_key`, and `unsplash_api_key` in the OS secret store — `secret-tool` (Linux libsecret when `DBUS_SESSION_BUS_ADDRESS` is set), `security -i` Keychain (macOS), and CurrentUser DPAPI-encrypted `%APPDATA%\BackPaint\secrets.dpapi` (Windows) — redacting plaintext keys from `config.json` when keyring storage succeeds and falling back to `0o600` Unix permissions with a one-time warning when unavailable. Supports `BACKPAINT_DISABLE_KEYRING=1`.
- **Cross-platform packaging templates & CI validation** (`packaging/`, `.github/workflows/{release,ci}.yml`, `scripts/capture-preview.sh`):
  - macOS `Back Pain't.app` bundle assembly (`packaging/macos/Info.plist`, `sips`/`iconutil` icon conversion), ad-hoc signing by default, and opt-in Developer ID signing + `xcrun notarytool` notarization/stapling via GitHub Actions secrets.
  - Windows opt-in Authenticode signing (`WINDOWS_CERT_PFX_BASE64` / `WINDOWS_CERT_PASSWORD`).
  - Linux `BackPaint-linux-x64.zip` (now bundling `backpaint.desktop` + `logo.png`), best-effort `BackPaint-x86_64.AppImage` build in release CI, and Flatpak manifest template (`packaging/flatpak/io.github.tiendat99.BackPaint.yml`).
  - WinGet (`packaging/winget/Tiendat99.BackPaint.yaml`) and Homebrew Cask (`packaging/homebrew/back-paint.rb`) manifest templates.
  - Conditional `*.minisig` release signing in the `publish` job when `MINISIGN_SECRET_KEY` is configured, plus a `validate-manifests` CI job validating workflow/packaging YAML, `Info.plist`, Homebrew cask syntax, and `.desktop` entries.
  - Helper script `scripts/capture-preview.sh` for capturing a live Linux screenshot without overwriting `assets/preview.png`.
- **Product, distribution & privacy docs**: Added `docs/BUSINESS.md`, `docs/DISTRIBUTION.md`, and `docs/PRIVACY.md`, and updated `README.md` with unified positioning, naming explanation, 5 zero-key sources + optional BYOK Unsplash, and packaging links.

### Changed
- **Modular architecture splits**:
  - Split `src/os/integration.rs` into `src/os/integration/{mod,common,windows,macos,linux}.rs` preserving the full public API.
  - Split `src/ui/app.rs` into `src/ui/app/{mod,state,workers,actions,view}.rs` preserving the full public API.
- **Zero-key-first UX & masked API key inputs**: Ordered wallpaper sources with the 5 zero-key sources + Local Folders first and Unsplash clearly tagged as `"Unsplash (Key)"` with a BYOK hint card in Explore when no key is configured. Masked API key inputs via `InputState::masked(true)` and added `Input::mask_toggle()` in Advanced settings.
- **Internationalization cleanup**: Moved remaining hardcoded English strings in `src/ui/views/settings.rs` (`overlay_clock_snapshot` and `reminder_tray_note`) into `src/i18n.rs` across all 8 languages, with unit tests covering all 8 translations.

### Fixed
- **Anti-double-rotate guards** (`src/engine.rs`, `src/ui/app/workers.rs`): Persists `last_rotate_ts` (Unix seconds) in the app data directory on wallpaper apply, skips non-forced rotations within `(interval_minutes * 60 / 2).max(60)` seconds (skipped when `BACKPAINT_SKIP_OS` is set), and makes the GUI internal auto-rotate timer yield when a periodic OS scheduler (`task_periodic`) is active.
- **Linux systemd timer inspection** (`src/os/integration/linux.rs`): `get_task_info()` now inspects `~/.config/systemd/user/backpaint.timer` and `backpaint.service` (parsing `OnUnitActiveSec=`, `OnStartupSec=`, `ExecStart=`, and checking `systemctl --user is-enabled backpaint.timer` when available) before falling back to `autostart/backpaint.desktop`, and adds `has_active_periodic_scheduler()`.
- **Surfaced config save failures**: Eliminated all swallowed `let _ = ...save()` calls in `src/ui/` (unified via `BackPaintApp::persist_cfg` setting error status + logging, and `log_save_err` on background threads) and in `src/sources/local.rs`.
- **Windows close button, taskbar title & right-click menu icon**:
  - Set explicit `titlebar.title` / `window.set_window_title("Back Pain't")` and `app_id` so the taskbar displays the app name properly.
  - Changed `close_to_tray` default to `false` (and guard close interception on tray availability + `cx.quit()`) so clicking **X** actually closes Back Pain't cleanly instead of getting stuck minimized.
  - Extracted `assets/app.ico` to a content-hashed path (`icons/backpaint_<hash8>.ico`), fired `SHChangeNotify(SHCNE_ASSOCCHANGED)`, and auto-refreshed stale menu icons on startup so Windows Explorer immediately shows the new transparent icon.
- **Linux startup crash**: Added `gtk = "0.19.0"` (already in `Cargo.lock`) on Linux and initialized `gtk::init()` before creating the `tray-icon` menu, plus pumped pending GTK events in `poll_action()`.
- **Cross-platform self-updater safety**: Prevented macOS/Linux from downloading wrong-OS archives (only accepts the matching platform zip), matched the OS binary name inside archives, and validated ELF/Mach-O magic bytes before replacing the binary.
- **Full codebase security & bug audit fixes**:
  - Replaced `cmd.exe /C start` in Windows `open_url` with native `ShellExecuteW` (eliminates shell metacharacter injection).
  - Fixed macOS AppleScript notification syntax error (`"Back Pain't"` quote escaping) and wallpaper scripts using `on run argv`.
  - Fixed `tray-icon` always falling back to a solid square by loading embedded `logo_128.png` instead of unsupported `.ico`.
  - Fixed Linux `xrandr --listmonitors` primary detection (`*` vs `+`), percent-encoded `file://` URIs for spaces/non-ASCII paths, escaped `.desktop` `Exec=` values, removed `.desktop` on menu uninstall, and checked `xfconf-query` / `gsettings` exit codes.
  - Implemented real cross-process `ApplyMutex` file locking on macOS/Linux, reaped timed-out hook children, fixed Windows `GetMessageW` error loop & added `WM_PAINT` + `SetTimer` checks in the native corner toast, added `COINIT_MULTITHREADED` + RAII `CoUninitialize` in WinRT lock screen, added overflow/OOM guards in WIC decoder, and broadcast `WM_SETTINGCHANGE` for Windows theme/accent sync.
  - Fixed `parse_hex_color` UTF-8 boundary panic, skipped symlink cycles in recursive local folder scans, prevented fallback local picks from overwriting `config.json`, guarded history filenames against path traversal, used SHA-256 IDs for Wikimedia browse items & thumbnail cache filenames, fixed reminder popup clipping and async open race, cached logo path & smart-pause status off the render path, made all 6 funny reminders reachable, fixed `friendly_source_label` / `friendly_error`, reset `status_is_error`, synced hotkeys/tray on `reset_defaults`, and fixed initial shortcut focus + status bar truncation.
  - Fixed Japanese typo (`切り替えました`), missing Japanese favorites hint, improved `Lang::from_config` region matching & Unix `LC_MESSAGES`/`LANGUAGE`/`LANG` detection, and softened Vietnamese bathroom reminder tone.

## [1.2.1] - 2026-12-26

### Added
- **Real illustrated mascot GIF stickers**: Replaced basic stick figures with 5 cohesive kawaii cartoon buddy stickers (`posture`, `stretch`, `water`, `bathroom`, `eyes`), each exported as a smooth 16-frame animated `.gif` (with bounce/stretch/jog/twinkle motion) and transparent `.png`.
- **Standalone bottom-right screen overlay** (`src/ui/reminder_window.rs`): Reminders now open as a real frameless, always-on-top, non-activating `WindowKind::PopUp` overlay positioned at the bottom-right corner of the primary display (above the taskbar), playing the animated GIF stickers with zero focus stealing and auto-dismiss.
- **Panic hook logging**: Records any unexpected crash location and message directly into `backpaint.log`.
- **Implemented missing CLI flags**: `--favorite`, `--toggle-icons`, and `--remind` now work directly in `cli::handle_args()`.

### Changed
- **Unified single `TitleBar`**: Integrated the transparent brand icon, **Back Pain't**, and version pill into one sleek native-styled `gpui-component` `TitleBar` and removed the duplicate brand header from the sidebar.
- **Restrained border-radius & simplified UX/UI**: Reduced rounded corners across the entire app (cards `12px → 6px`, wallpaper previews `10px → 3px` with `ObjectFit::Contain` so corners are never cropped, controls/pills/badges `8px → 4px`/`3px`), unified chip pill heights, added `min_h_0()` scrolling fixes so bottom controls never clip, and removed broken emoji glyphs from preview buttons.
- **Non-blocking OS integration**: Menu, autostart, and legacy cleanup actions now execute on background worker threads with live status feedback and disabled states while running.

### Fixed
- **Transparent icon corners**: Removed all opaque white corner pixels from `assets/logo.png`, `assets/logo_128.png`, and all 7 sizes inside `assets/app.ico` (4× supersampled squircle mask, exact `alpha=0` corners), and ensured cached icons/stickers refresh automatically when embedded bytes change.
- **Autostart crash / freeze on Windows**: Switched Windows "Run at login" to a zero-UAC, non-elevated `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` registry key (`parse_run_command` helper) and eliminated blocking `schtasks.exe` / `ShellExecuteExW` calls from the UI thread.
- **NASA image source**: Switched default keyless NASA fetching to NASA's fast, official Image and Video Library API (`https://images-api.nasa.gov/search`) to bypass `api.nasa.gov` `DEMO_KEY` 503 timeouts and rate limits; when a personal API key is configured, APOD is tried first with automatic fallback.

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
