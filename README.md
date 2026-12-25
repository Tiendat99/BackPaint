<div align="center">

# Back Pain't

**Lightweight desktop & lock screen wallpaper manager for Windows 10/11**  
Built with **Rust + GPUI** · Multi-language (`EN` · `VI` · `ZH` · `JA`) · Anti-Back-Pain reminders 🦐

[![Latest Release](https://img.shields.io/github/v/release/Tiendat99/BackPaint?style=flat-square&color=f59e0b)](https://github.com/Tiendat99/BackPaint/releases/latest)
[![Platform](https://img.shields.io/badge/Windows-10%2F11%20x64-1e293b?style=flat-square&logo=windows&logoColor=white)](https://github.com/Tiendat99/BackPaint/releases/latest)
[![License](https://img.shields.io/github/license/Tiendat99/BackPaint?style=flat-square)](LICENSE)

<br/>

[![Download Portable ZIP](https://img.shields.io/badge/Download%20Portable%20ZIP-BackPaint--win64.zip-f59e0b?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/Tiendat99/BackPaint/releases/latest/download/BackPaint-win64.zip)

*Single portable standalone package — unzip anywhere and run `BackPaint.exe`. No installer, no admin required.*

<br/>

<img src="assets/preview.png" alt="BackPaint preview" width="880"/>

</div>

---

## Features

- **Multi-source wallpapers**: Bing Daily (4K), Wallhaven, NASA APOD, Wikimedia, Unsplash (API key), Picsum, and local folders.
- **Desktop right-click submenu**: `BackPaint ▸` with **New Wallpaper**, **Previous**, **Next**, **Save to Favorites**, **Toggle Desktop Icons**, and **Open BackPaint**.
- **Desktop Tweaks (non-Windhawk)**:
  - Instant **Toggle Desktop Icons** from Tray or right-click menu.
  - **Time-of-day dynamic filter** (subtle warmth & brightness by hour).
  - **Wallpaper overlay** (baked corner card with clock / date / *Back Pain* stretch reminder — 0% background CPU).
- **Multi-monitor & effects**: Same / Per-monitor / Span, plus blur, dim, vignette, and Windows accent sync.
- **Multi-language (i18n)**: Auto-detects Windows language (`English`, `Tiếng Việt`, `中文`, `日本語`).
- **Auto-update**: Verified via `SHA256SUMS.txt` from GitHub Releases.

## Quick CLI

| Command | Description |
| --- | --- |
| `BackPaint.exe --next` / `--force` | Next wallpaper (skip smart pause with `--force`) |
| `BackPaint.exe --prev` / `--forward` | Navigate wallpaper history |
| `BackPaint.exe --apply <file>` | Apply a local image |
| `BackPaint.exe --install-menu` / `--remove-menu` | Add/remove Desktop context menu |
| `BackPaint.exe --update` | Self-update from GitHub Releases |

## Data Paths

- Config, history & logs: `%APPDATA%\BackPaint\` (preserved when updating ZIP)
- Favorites: `%USERPROFILE%\Pictures\BackPaint Favorites\`

## License

[MIT](LICENSE)
