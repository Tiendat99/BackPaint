<div align="center">

# Back Pain't

**Lightweight desktop & lock screen wallpaper manager — and spine savior.**  
Built with **Rust + GPUI** · Windows · macOS · Linux · `EN` · `VI` · `ZH` · `JA`

[![Latest Release](https://img.shields.io/github/v/release/Tiendat99/BackPaint?style=flat-square&color=f59e0b)](https://github.com/Tiendat99/BackPaint/releases/latest)
[![Platform](https://img.shields.io/badge/Platforms-Windows%20%7C%20macOS%20%7C%20Linux-1e293b?style=flat-square)](https://github.com/Tiendat99/BackPaint/releases/latest)
[![License](https://img.shields.io/github/license/Tiendat99/BackPaint?style=flat-square)](LICENSE)

<br/>

[![Windows ZIP](https://img.shields.io/badge/Windows%20x64-BackPaint--win64.zip-f59e0b?style=for-the-badge&logo=windows&logoColor=1e293b)](https://github.com/Tiendat99/BackPaint/releases/latest/download/BackPaint-win64.zip)
[![macOS ARM64 ZIP](https://img.shields.io/badge/macOS%20Apple%20Silicon-BackPaint--macos--arm64.zip-1e293b?style=for-the-badge&logo=apple&logoColor=f59e0b)](https://github.com/Tiendat99/BackPaint/releases/latest/download/BackPaint-macos-arm64.zip)
[![macOS Intel ZIP](https://img.shields.io/badge/macOS%20Intel-BackPaint--macos--x64.zip-1e293b?style=for-the-badge&logo=apple&logoColor=white)](https://github.com/Tiendat99/BackPaint/releases/latest/download/BackPaint-macos-x64.zip)
[![Linux x64 ZIP](https://img.shields.io/badge/Linux%20x64-BackPaint--linux--x64.zip-1e293b?style=for-the-badge&logo=linux&logoColor=f59e0b)](https://github.com/Tiendat99/BackPaint/releases/latest/download/BackPaint-linux-x64.zip)

*One portable standalone `.zip` per OS — unzip anywhere and run. No installer, no admin required.*

<br/>

<img src="assets/preview.png" alt="Back Pain't v1.2.0" width="900"/>

</div>

---

## Highlights

- **Cross-platform**: Native wallpaper backends for **Windows 10/11** (`IDesktopWallpaper` / WinRT lock screen), **macOS** (`System Events` / `LaunchAgent`), and **Linux** (GNOME, KDE Plasma, XFCE, `swww`, `feh`, XDG autostart).
- **7 wallpaper sources**: Bing Daily (UHD/4K), Wallhaven, NASA APOD, Wikimedia Commons, Unsplash (API key), Picsum, and local folders.
- **Desktop right-click submenu (Windows)**: `Back Pain't ▸` with **New Wallpaper**, **Previous**, **Next**, **Save to Favorites**, **Toggle Desktop Icons**, and **Open Back Pain't**.
- **Desktop Tweaks (non-Windhawk)**:
  - Instant **Toggle Desktop Icons** on Windows, macOS, and Linux.
  - **Time-of-day dynamic filter** (warmth & brightness by hour).
  - **Baked wallpaper overlay** (clock, date, and *UN-SHRIMP YOUR SPINE!* tip — 0% background CPU).
- **Anti-Back-Pain Reminders**: Cute animated stick-figure reminders (posture, stretch, water, bathroom, 20-20-20 eyes) with **non-intrusive click-through corner popup**. Automatically stays **100% silent during fullscreen games**!
- **Multi-language (i18n)**: Auto-detects OS language and switches instantly between **English**, **Tiếng Việt**, **中文**, and **日本語** without restarting.
- **In-app polish**: Slate-blue (`#1e293b`) & amber (`#f59e0b`) theme matching the icon, bigger hero preview, keyboard shortcuts, live effects sliders, color palette copy, and SHA-256 verified self-updates.

## Keyboard Shortcuts

| Key | Action |
| --- | --- |
| `←` / `→` | Previous / next wallpaper in history |
| `Space` | New wallpaper |
| `F` | Save to Favorites |
| `I` | Toggle Desktop Icons |

## Quick CLI

| Command | Description |
| --- | --- |
| `BackPaint --next` / `--force` | Change wallpaper (`--force` ignores smart pause) |
| `BackPaint --prev` / `--forward` | Navigate history |
| `BackPaint --favorite` | Save current wallpaper to Favorites |
| `BackPaint --toggle-icons` | Toggle desktop icons |
| `BackPaint --remind` | Trigger a non-intrusive reminder |
| `BackPaint --apply <file>` | Apply a local image |
| `BackPaint --install-menu` / `--remove-menu` | Add/remove Desktop right-click submenu (Windows) |
| `BackPaint --status` | Output current state as JSON |
| `BackPaint --check-update` / `--update` | Check or install latest release |

## Data Paths

- Config, history, stickers & logs: `%APPDATA%\BackPaint\` (Windows) · `~/Library/Application Support/BackPaint/` (macOS) · `~/.config/BackPaint/` (Linux)
- Favorites: `Pictures/BackPaint Favorites/`

## License

[MIT](LICENSE)
