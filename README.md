<div align="center">

# Back Pain't

**Desktop wallpaper manager with gentle, game-safe posture breaks — zero bloat, zero account required.**  
Built with **Rust + GPUI** · Windows · macOS · Linux · `EN` · `VI` · `ZH` · `JA` · `KO` · `FR` · `ES` · `DE`

[![Latest Release](https://img.shields.io/github/v/release/Tiendat99/BackPaint?style=flat-square&color=f59e0b)](https://github.com/Tiendat99/BackPaint/releases/latest)
[![Platform](https://img.shields.io/badge/Platforms-Windows%20%7C%20macOS%20%7C%20Linux-1e293b?style=flat-square)](https://github.com/Tiendat99/BackPaint/releases/latest)
[![License](https://img.shields.io/github/license/Tiendat99/BackPaint?style=flat-square)](LICENSE)

<br/>

[![Windows ZIP](https://img.shields.io/badge/Windows%20x64-BackPaint--win64.zip-f59e0b?style=for-the-badge&logo=windows&logoColor=1e293b)](https://github.com/Tiendat99/BackPaint/releases/latest/download/BackPaint-win64.zip)
[![macOS ARM64 ZIP](https://img.shields.io/badge/macOS%20Apple%20Silicon-BackPaint--macos--arm64.zip-1e293b?style=for-the-badge&logo=apple&logoColor=f59e0b)](https://github.com/Tiendat99/BackPaint/releases/latest/download/BackPaint-macos-arm64.zip)
[![macOS Intel ZIP](https://img.shields.io/badge/macOS%20Intel-BackPaint--macos--x64.zip-1e293b?style=for-the-badge&logo=apple&logoColor=white)](https://github.com/Tiendat99/BackPaint/releases/latest/download/BackPaint-macos-x64.zip)
[![Linux x64 ZIP](https://img.shields.io/badge/Linux%20x64-BackPaint--linux--x64.zip-1e293b?style=for-the-badge&logo=linux&logoColor=f59e0b)](https://github.com/Tiendat99/BackPaint/releases/latest/download/BackPaint-linux-x64.zip)

*Lightweight standalone downloads — zero installer bloat, zero account, zero telemetry.*

<br/>

<img src="assets/preview.png" alt="Back Pain't v1.2.1" width="900"/>

</div>

---

## Naming

**Back Pain't** is the display brand; **`BackPaint`** (binary, CLI, repository, and config directory) is the clean technical name used for hassle-free scripting, shell commands, and searchability.

## Wallpaper Sources

### 5 Zero-Key Sources + Local Folders (ready out of the box)

| Source | Key required? | Notes |
| --- | --- | --- |
| **Bing Daily 4K** | No | Curated UHD daily photography |
| **Wallhaven** | No *(optional)* | SFW topic search; optional key adds higher limits/extras |
| **NASA Image Library** | No *(optional)* | Keyless `images-api.nasa.gov` search; optional key tries APOD first |
| **Wikimedia Commons** | No | Public-domain & Creative Commons imagery |
| **Picsum** | No | Fast random high-resolution photos |
| **Local Folders** | No | Works fully offline (sequential or randomized) |

### Optional: Unsplash (Bring Your Own Key)

- **Unsplash** is optional and requires your own Unsplash API key (*Settings → Advanced*) because of Unsplash's developer API and download-tracking requirements.
- On the roadmap (only if user demand justifies it): an optional stateless, rate-limited Cloudflare Worker proxy so users don't need to register a key. See [`docs/BUSINESS.md`](docs/BUSINESS.md).

## Distribution & Packaging

Direct archives are available from [GitHub Releases](https://github.com/Tiendat99/BackPaint/releases/latest). Ready-to-submit package manifests live under [`packaging/`](packaging/) targeting our primary distribution wedge:

- **Windows — WinGet:** [`packaging/winget/Tiendat99.BackPaint.yaml`](packaging/winget/Tiendat99.BackPaint.yaml) *(manifest template ready for submission)*
- **macOS — Homebrew Cask:** [`packaging/homebrew/back-paint.rb`](packaging/homebrew/back-paint.rb) *(cask template for `Back Pain't.app` arm64/x64)*
- **Linux — AppImage & Flatpak:** AppImage build configured in release CI + [`packaging/flatpak/io.github.tiendat99.BackPaint.yml`](packaging/flatpak/io.github.tiendat99.BackPaint.yml) *(Flatpak manifest template)*

See [`docs/DISTRIBUTION.md`](docs/DISTRIBUTION.md) for signing, notarization, and package-repository submission steps.

## Highlights

- **Cross-platform**: Wallpaper backends for **Windows 10/11** (`IDesktopWallpaper` / WinRT lock screen), **macOS** (`System Events` / `LaunchAgent` — displays via `system_profiler`), and **Linux** (GNOME light/dark, Cinnamon, KDE Plasma, XFCE, `swww`, `hyprpaper`, `feh`, XDG autostart + `systemd --user` timer).
- **Gentle, game-safe posture breaks**: 5 animated mascot GIF stickers (posture, stretch, water, bathroom, 20-20-20 eyes) in a **standalone frameless bottom-right corner overlay** (zero focus stealing, click to dismiss, auto-dismiss; Win32 CLI fallback is DPI-scaled and click-through). Automatically stays silent during fullscreen apps and games on Windows, macOS, X11, Hyprland, and Sway.
- **Desktop right-click submenu (Windows)**: `Back Pain't ▸` with **New Wallpaper**, **Previous**, **Next** *(auto-loads a new image at the end of history)*, **Save to Favorites**, **Toggle Desktop Icons**, and **Open Back Pain't** — using a cache-busted transparent `.ico`.
- **Desktop Tweaks (non-Windhawk)**:
  - Instant **Toggle Desktop Icons** on Windows, macOS *(restarts Finder)*, and Linux (Cinnamon, GNOME DING, XFCE).
  - **Time-of-day dynamic filter** (warmth & brightness applied when a wallpaper changes).
  - **Baked wallpaper overlay** (static snapshot timestamp, date, and localized ASCII reminder tagline — 0% background CPU; updates on wallpaper change).
- **Multi-language (i18n)**: Auto-detects OS language and switches live between **English**, **Tiếng Việt**, **中文**, **日本語**, **한국어**, **Français**, **Español**, and **Deutsch** without restarting (updates tray menu labels in-place).
- **Security & privacy**: Zero telemetry, HTTPS-only image downloads with size and decompression-bomb caps, EXIF orientation handling, OS keyring storage for optional API keys (with `0600` Unix fallback when no keyring is available), anti-double-rotate guards, fail-closed SHA-256 verified GitHub Releases self-updater (with optional Ed25519/minisign signature verification once a maintainer key is configured), path-traversal guards across history operations, and shared pooled HTTP client.

## Known Limitations

- **Code signing & notarization**: Maintainer signing secrets (Windows Authenticode, macOS Developer ID / notarization, and minisign release key) are wired into release CI as opt-in secrets and are not yet provisioned on published binaries. First launch may trigger Windows SmartScreen or macOS Gatekeeper prompts until signed. See [`docs/DISTRIBUTION.md`](docs/DISTRIBUTION.md).
- **Background timers**: Posture reminders run while the app window is open or minimized to the system tray (enable *Minimize to tray on close* in Advanced). Periodic wallpaper rotation uses Task Scheduler (Windows), `LaunchAgent` (macOS), or `systemd --user` timer (Linux) when configured via Advanced → Autostart.
- **macOS Lock Screen**: Cannot be changed programmatically without privileged system overrides; the app reports this explicitly instead of failing silently.
- **Linux Per-Monitor**: Supported natively on `swww` / `hyprpaper`; GNOME/KDE/XFCE CLI backends fall back to setting all displays with a warning in logs.
- **Preview image**: `assets/preview.png` is currently a stylized UI mockup, not a live screenshot. Replacement commands are in [`docs/DISTRIBUTION.md`](docs/DISTRIBUTION.md).

## Keyboard Shortcuts

| Key | Action |
| --- | --- |
| `←` / `→` | Previous / next wallpaper *(auto-loads a new wallpaper at the end of history)* |
| `Space` | New wallpaper |
| `F` | Save to Favorites |
| `I` | Toggle Desktop Icons |

## Quick CLI

| Command | Description |
| --- | --- |
| `BackPaint --next` / `--silent` / `--force` | Change wallpaper (`--force` ignores smart pause) |
| `BackPaint --prev` | Previous wallpaper in history |
| `BackPaint --forward` | Next wallpaper in history *(loads a new one if none exists; respects smart pause unless `--force`)* |
| `BackPaint --favorite` | Save current wallpaper to Favorites |
| `BackPaint --toggle-icons` | Toggle desktop icons |
| `BackPaint --remind` | Trigger a non-intrusive reminder |
| `BackPaint --apply <file>` | Apply a local image |
| `BackPaint --install-menu` / `--remove-menu` | Add/remove Desktop right-click submenu (Windows) / `.desktop` entry (Linux) |
| `BackPaint --cleanup-legacy` | Remove legacy menus & scheduled tasks (JSON) |
| `BackPaint --status` | Output current state as JSON |
| `BackPaint --check-update` / `--update` | Check or install latest release |

## Data Paths & Docs

- Config, history, cache & logs: `%APPDATA%\BackPaint\` (Windows) · `~/Library/Application Support/BackPaint/` (macOS) · `~/.config/BackPaint/` (Linux)
- Favorites: `Pictures/BackPaint Favorites/`
- Docs: [Product & Sustainability](docs/BUSINESS.md) · [Distribution & Signing Checklist](docs/DISTRIBUTION.md) · [Privacy Policy](docs/PRIVACY.md) · [Changelog](CHANGELOG.md)

## License

[MIT](LICENSE) — the core desktop app stays free forever.
