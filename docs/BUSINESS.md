# Back Pain't — Product Positioning & Sustainability

> **Desktop wallpaper manager with gentle, game-safe posture breaks — zero bloat, zero account required.**

This document captures the single product positioning, naming convention, distribution strategy, and long-term sustainability thesis for **Back Pain't** (`BackPaint`).

---

## 1. Product Positioning

**Category:** Cross-platform desktop utility (wallpaper manager + posture/wellness micro-breaks).

**Core promise:** *Desktop wallpaper manager with gentle, game-safe posture breaks — zero bloat, zero account required.*

**Who it is for:**
- Developers, designers, gamers, and knowledge workers who spend long hours at a desk and want fresh, sharp wallpapers without heavy Electron daemons, accounts, or noisy break-reminder apps.
- People who get annoyed when break popups interrupt fullscreen games, presentations, or video calls.

**Why it stands apart:**
- **Native Rust + GPUI footprint:** Single lightweight binary, fast startup, no browser runtime, no background web server.
- **Game-safe posture reminders:** Animated mascot GIF stickers in a frameless, non-activating bottom-right corner overlay that automatically stays silent during fullscreen apps and games across Windows, macOS, X11, Hyprland, and Sway.
- **Works immediately with zero accounts and zero API keys:** Ships with **5 zero-key online wallpaper sources** plus **Local Folders** out of the box.
- **Privacy by design:** Zero telemetry, zero analytics, zero ads, HTTPS-only downloads, and OS keyring storage for optional API keys.

---

## 2. Brand & Naming Convention

We intentionally keep a clear split between the human-facing brand and the technical identifier:

| Context | Name | Reason |
| --- | --- | --- |
| Display name, title bar, tray, store listings | **Back Pain't** | Memorable wordplay that immediately communicates the posture-break personality. |
| Repository, binary, CLI, config dir, package IDs | **`BackPaint`** (`backpaint`) | Clean scripting (no apostrophe/space quoting headaches in shells, CI, Task Scheduler, or systemd), predictable paths, and straightforward searchability. |

---

## 3. Wallpaper Source Strategy

### Default: 5 Zero-Key Online Sources + Local Folders

Every new user gets high-resolution wallpapers on first launch with **no sign-up and no API key**:

1. **Bing Daily 4K** — Curated daily UHD photography (`www.bing.com`).
2. **Wallhaven** — High-resolution SFW topic search (`wallhaven.cc`; optional API key raises limits/extra queries).
3. **NASA Image Library** — Keyless search via `images-api.nasa.gov` (optional personal API key enables APOD-first fetching with automatic fallback).
4. **Wikimedia Commons** — Public-domain and Creative Commons photography (`commons.wikimedia.org`).
5. **Picsum** — Fast random high-resolution photos (`picsum.photos`).
6. **Local Folders** — Your own curated directories, sequential or randomized, completely offline.

### Optional: Unsplash (Bring Your Own Key)

**Unsplash** is clearly labeled as an optional *Bring Your Own Key (BYOK)* source because Unsplash's API requires a registered developer key and download-tracking callbacks (`download_location`). It is never required to use Back Pain't.

**Future roadmap option (only if user demand justifies it):** A tiny, **stateless, rate-limited Cloudflare Worker proxy** could hold a single registered Unsplash API key so casual users can browse Unsplash without creating a developer account. Constraints if ever built:
- Zero user accounts, zero cookies, zero IP/query logging, zero database.
- Strict per-IP rate limiting and response caching to stay within free-tier quotas and Unsplash API guidelines.
- Opt-in only (direct BYOK always remains supported and self-hostable).

---

## 4. Distribution Wedge

To make installation effortless on every desktop OS without forcing users to trust raw unsigned zip downloads, the primary distribution wedge is native package managers, backed by manifest templates in [`packaging/`](../packaging/):

- **Windows:** **WinGet** (`packaging/winget/Tiendat99.BackPaint.yaml`) — one-line install and upgrades via `winget`.
- **macOS:** **Homebrew Cask** (`packaging/homebrew/back-paint.rb`) — native `Back Pain't.app` bundle for Apple Silicon and Intel Macs.
- **Linux:** **AppImage** (built in release CI for portable one-file execution) and **Flatpak** (`packaging/flatpak/io.github.tiendat99.BackPaint.yml` for sandboxed desktop store distribution).
- **Direct downloads:** Standalone release archives + `SHA256SUMS.txt` (and optional `.minisig` signatures once maintainer keys are provisioned) on GitHub Releases.

See [`DISTRIBUTION.md`](DISTRIBUTION.md) for the exact maintainer checklist for signing, notarizing, and submitting manifests.

---

## 5. Sustainable Monetization Thesis

**Core rule: The MIT-licensed open-source core stays free forever.** No paywalled posture reminders, no nerfed rotation timers, no ads, and no telemetry.

Optional future revenue streams only fund signing certificates, store fees, maintenance time, and artwork:

1. **Signed App Store Convenience Builds ($4–$9 one-time):**
   - Optional paid listings on the **Microsoft Store** and **Mac App Store** offering automatic OS-managed updates, publisher verification, and zero SmartScreen/Gatekeeper friction.
   - Same MIT core functionality remains freely available on GitHub Releases, WinGet, Homebrew, AppImage, and Flatpak.
2. **GitHub Sponsors:**
   - Voluntary recurring or one-time sponsorship to cover Apple Developer ID membership, Windows Authenticode certificate costs, and ongoing maintenance.
3. **Curated Creator Wallpaper Packs:**
   - Optional paid zip packs commissioned with independent photographers and illustrators (royalty-shared or fairly compensated), loadable directly via Local Folders with zero proprietary DRM or launcher lock-in.

**Hard non-negotiables:**
- Never show ads or affiliate wallpaper injections.
- Never add telemetry, analytics, or user tracking.
- Never require an account or cloud subscription for the core desktop app.
