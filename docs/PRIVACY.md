# Back Pain't — Privacy Policy

**Effective date:** December 27, 2026  
**TL;DR:** Back Pain't has **zero telemetry, zero analytics, zero ads, and zero accounts**. Everything stays on your computer except the HTTPS requests needed to fetch wallpapers you ask for or check GitHub Releases for updates.

---

## 1. What We Do Not Collect

Back Pain't does **not** include or run:
- Telemetry, usage analytics, or crash-reporting servers
- User accounts, logins, or cloud sync
- Advertising SDKs, tracking pixels, or device fingerprinting
- Background uploads of your files, desktop screenshots, or wallpaper history

---

## 2. Local Storage Paths

All configuration, cache, history, and logs are stored locally on your machine:

| OS | App data directory |
| --- | --- |
| **Windows** | `%APPDATA%\BackPaint\` |
| **macOS** | `~/Library/Application Support/BackPaint/` |
| **Linux** | `~/.config/BackPaint/` *(or `$XDG_CONFIG_HOME/BackPaint/`)* |

*(Can be overridden with the `BACKPAINT_DATA_DIR` environment variable.)*

Inside the app data directory:
- `config.json` — preferences, topics, schedule, and reminder settings
- `history.json` and `history/` — local wallpaper history metadata and cached images
- `cache/thumbnails/` — Explore/Library thumbnail cache
- `monitors/` — generated per-monitor output images
- `last_rotate_ts` — Unix timestamp used locally to prevent duplicate auto-rotation
- `backpaint.log` and `backpaint.log.old` — local rotating logs (capped at 512 KiB each; panic messages are logged here locally and never uploaded)

Outside the app data directory:
- **Current wallpaper:** `<Pictures>/backpaint_current.jpg` *(or `BACKPAINT_OUTPUT_PATH`)*
- **Favorites:** `<Pictures>/BackPaint Favorites/`

---

## 3. API Keys & OS Keyring Storage

Back Pain't works with zero API keys on 5 online sources plus Local Folders. If you optionally add a key for **Wallhaven**, **NASA APOD**, or **Unsplash** (`wallhaven_api_key`, `nasa_api_key`, `unsplash_api_key`):

- **Linux:** Stored via `secret-tool` (libsecret / Freedesktop Secret Service) when `DBUS_SESSION_BUS_ADDRESS` is available.
- **macOS:** Stored in the macOS Keychain via `security` (passed over `stdin`, not command-line arguments).
- **Windows:** Encrypted with CurrentUser DPAPI and stored in `%APPDATA%\BackPaint\secrets.dpapi`.

When keyring storage succeeds, Back Pain't **redacts the plaintext key to `""` in `config.json`**. If no OS keyring daemon is available (for example, headless CI or a minimal Linux desktop), it logs a one-time warning and falls back to saving the key in `config.json` with restrictive `0600` file permissions on Unix.

API keys are never sent anywhere except to their matching provider's HTTPS API. *(Set `BACKPAINT_DISABLE_KEYRING=1` to disable OS keyring calls.)*

---

## 4. Third-Party Network Requests

All outbound HTTP requests enforce **HTTPS only**, apply response size limits, and send the standard User-Agent header:

```text
BackPaint/<version> (+https://github.com/Tiendat99/BackPaint)
```

Back Pain't contacts external services **only** when you use the corresponding feature:

| Feature / Source | Domain(s) contacted | Notes |
| --- | --- | --- |
| **Bing Daily 4K** | `www.bing.com` | Fetches daily wallpaper metadata and UHD images. No API key. |
| **Wallhaven** | `wallhaven.cc` | SFW topic search (`purity=100`). Sends `apikey` only if you configured one. |
| **NASA Image Library / APOD** | `images-api.nasa.gov`, `images-assets.nasa.gov`, `api.nasa.gov` | Keyless Image Library search by default; `api.nasa.gov` APOD is used only when you configure a NASA API key. |
| **Wikimedia Commons** | `commons.wikimedia.org` | Searches and downloads public-domain / CC imagery. No API key. |
| **Picsum** | `picsum.photos` | Downloads random images at your selected resolution. No API key. |
| **Unsplash (Optional BYOK)** | `api.unsplash.com` *(+ returned image CDN URL)* | Contacted only if you provide your own Unsplash API key. Sends a best-effort `download_location` ping per Unsplash API guidelines. |
| **Local Folders** | *None* | 100% offline. |
| **Update check / install** | `api.github.com`, `github.com`, `objects.githubusercontent.com` | Checks `Tiendat99/BackPaint` latest release and downloads verified archives (allowlisted GitHub HTTPS hosts only). |

Each third-party image provider operates under its own privacy policy and receives standard HTTP request data (such as your IP address, User-Agent, and search topic). Back Pain't does not control those providers.

---

## 5. Deleting Your Data

To remove all local Back Pain't data, delete the app data directory listed in Section 2, `<Pictures>/BackPaint Favorites/`, `<Pictures>/backpaint_current.jpg`, and any stored `BackPaint` entries in your OS keyring (Windows `secrets.dpapi`, macOS Keychain, or Linux `secret-tool`).

---

## 6. Questions

Back Pain't is open source under the [MIT License](../LICENSE). If you have privacy questions or want to inspect every outbound request, review `src/sources/`, `src/secrets.rs`, and `src/updater.rs`, or open an issue at <https://github.com/Tiendat99/BackPaint/issues>.
