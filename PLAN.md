# Back Pain't — Improvement Plan (`PLAN.md`)

> **Baseline:** commit `4262d52` · release `v1.3.0-beta.1` (`Latest` on GitHub) · CI Run [`52202828081`](https://github.com/Tiendat99/BackPaint/actions/runs/52202828081) (5/5 jobs green)
> **Harsh Audit Date:** 2026-12-28

## Scorecard Snapshot

| Dimension | Score | Verdict |
| --- | :---: | --- |
| **Technical** | **7.4 / 10** | Solid Rust + GPUI architecture, clean Clippy (`-D warnings`), 58 unit tests, working 3-OS release pipeline (incl. macOS `.app` & Linux AppImage). Dragged down by missing code signing, updater bugs on `.app`/AppImage/prerelease, zero integration/GUI smoke tests on macOS/Linux, remaining large files, and unverified real-hardware behavior. |
| **Business** | **5.0 / 10** | Clear positioning on paper (`docs/BUSINESS.md`), 5 zero-key sources, strong privacy story. Dragged down by SmartScreen/Gatekeeper conversion wall (unsigned builds), zero live package-manager listings, mockup `preview.png`, no demo GIF of the posture sticker differentiator, `close_to_tray: false` undermining break-reminder retention, and zero traction/launch loop. |
| **Overall** | **6.2 / 10** | Strong indie open-source beta, **not yet production-grade `v1.3.0`**. |

### Verified Codebase Metrics (`4262d52`)

| Metric | Value | Notes |
| --- | ---: | --- |
| Rust LOC (`src/`) | `15,637` | Largest: `i18n.rs` (1,687), `updater.rs` (998), `os/desktop.rs` (684), `config.rs` (668), `ui/views/settings.rs` (647), `os/integration/windows.rs` (634) |
| Unit tests (`#[test]`) | `58` | All passing; 0 HTTP mock integration tests, 0 macOS/Linux smoke tests |
| Swallowed `let _ = *.save()` | `0` | Fully eliminated |
| Total `let _ =` in `src/` | `145` | Top: `windows.rs` (23), `workers.rs` (15), `actions.rs` (15), `reminder_overlay.rs` (12), `updater.rs` (11), `logger.rs` (11) |
| `#[allow(dead_code\|unused_imports)]` | `35` | Top: `os/integration/common.rs` (13), `sources/mod.rs` (5), `os/integration/mod.rs` (4) |
| `unsafe` tokens | `44` | Top: `windows.rs` (14), `reminder_overlay.rs` (6), `desktop.rs` (6), `theme.rs` (4) |
| `spawn(` calls in `src/ui/` | `25` | `actions.rs` (12), `workers.rs` (11), `reminder_window.rs` (2) |
| `.unwrap()` / `.expect()` | `25` / `1` | All 25 `.unwrap()` are inside tests; 1 `.expect()` in `src/os/tray.rs:143` |
| `TODO`/`FIXME`/`HACK`/`XXX` | `0` | Clean |

---

## P0 — Blockers Before Stable `v1.3.0` (Security, Updater & Release Trust)

- [ ] **P0.1 — Fix self-updater for macOS `.app`, Linux AppImage, and cross-filesystem moves (`src/updater.rs:704-717`)**
  - **Problem:** `apply_staged_update()` calls `fs::rename(staged_exe, target_exe)` directly:
    - On **macOS**, replacing only `Contents/MacOS/BackPaint` breaks the `.app` bundle code-signature seal and relaunches the bare Mach-O via `sh -c 'exec "$1"'` instead of `open -a "Back Pain't.app"`.
    - On **Linux AppImage**, `current_exe()` resolves inside the read-only FUSE mount (`/tmp/.mount_...`); updating must target `$APPIMAGE` (if set and writable) and atomically replace the `.AppImage` file.
    - Across filesystems (temp dir vs `/Applications` or `/usr/local/bin`), `fs::rename` fails with `EXDEV`.
  - **Done when:** macOS extracts & swaps the whole `Back Pain't.app` bundle (verifying `codesign --verify` when signed) and relaunches with `open -a`; Linux detects `std::env::var("APPIMAGE")` and either updates the AppImage directly or guides users cleanly when non-writable; cross-device fallback copies to a sibling temp file before atomic rename.

- [ ] **P0.2 — Fix semver prerelease ordering & `Latest` channel alignment (`src/updater.rs:148-173`, `.github/workflows/release.yml`)**
  - **Problem:**
    - `is_newer_version()` only tracks `is_prerelease: bool`, so `1.3.0-beta.1` → `1.3.0-beta.2` returns `false`.
    - Having `v1.3.0-beta.1` marked `Latest` on GitHub while `v1.2.1` clients ignore `-beta` tags creates a UX mismatch (GitHub shows `v1.3.0-beta.1`, app says "Up to date").
  - **Done when:** Parse numeric prerelease identifiers (or add `semver` crate / clean unit-tested comparator) so `1.3.0-beta.1 < 1.3.0-beta.2 < 1.3.0`, and restore the release rule that only stable `vX.Y.Z` tags become GitHub `Latest` (optional "Check beta updates" toggle in Advanced settings).

- [ ] **P0.3 — Provision real cryptographic signing (`RELEASE_SIGNING_PUBKEY`, Authenticode, Apple Developer ID)**
  - **Problem:** `RELEASE_SIGNING_PUBKEY` is still `""` in `src/updater.rs:30`. `v1.3.0-beta.1` shipped with **no `.minisig` files**, **unsigned Windows/Linux binaries**, and **ad-hoc macOS signing**. SmartScreen/Gatekeeper warnings kill conversion.
  - **Done when:**
    1. Generate offline minisign keypair, set `MINISIGN_SECRET_KEY` (+ optional `MINISIGN_PASSWORD`) in GitHub Actions secrets, cut a signed release, and embed `RELEASE_SIGNING_PUBKEY` in `src/updater.rs`.
    2. Provision Windows Authenticode (`WINDOWS_CERT_PFX_BASE64`, `WINDOWS_CERT_PASSWORD` or Azure Trusted Signing) and verify `signtool verify /pa`.
    3. Provision Apple Developer ID + App Store Connect API key secrets (`APPLE_DEVELOPER_ID`, `APPLE_CERTIFICATE_P12_BASE64`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_API_KEY_*`) and verify notarization + `spctl --assess`.

- [ ] **P0.4 — Add startup rollback guard after self-update (`src/updater.rs`)**
  - **Problem:** If a freshly replaced binary crashes on launch, the user is left with a broken install.
  - **Done when:** Keep `<binary>.old` until the new version writes a healthy startup marker (or completes first init), with documented/CLI rollback (`--rollback`) or automatic restore from the Windows helper script if the relaunched process exits immediately with non-zero status.

- [ ] **P0.5 — Real-hardware QA pass on `v1.3.0-beta.1` before cutting `v1.3.0`**
  - **Windows 10/11:** Clean install of `BackPaint-win64.zip`, DPAPI keyring write/read/delete, `X` close vs `close_to_tray`, right-click desktop submenu icon, fullscreen game suppression, DPI-scaled corner reminder overlay, `v1.2.1` → `v1.3.0` upgrade path.
  - **macOS (arm64 + Intel):** Open `Back Pain't.app`, verify icon & Gatekeeper behavior, `system_profiler` multi-monitor detection, Keychain (`security -i`) storage, `LaunchAgent` autostart, Finder icon toggle, fullscreen video/game guard.
  - **Linux (X11 + Wayland):** Run `BackPaint-x86_64.AppImage` and ZIP build across GNOME/KDE/Hyprland/Sway, `secret-tool` keyring roundtrip, `systemd --user` timer creation & `get_task_info()`, tray icon via GTK/AppIndicator, `notify-send` reminder.

---

## P1 — Distribution, Packaging & Product Presentation (Conversion & Trust)

- [ ] **P1.1 — Replace `assets/preview.png` mockup with live screenshots + add posture-sticker demo GIF**
  - **Problem:** `README.md:23` still shows `alt="Back Pain't v1.2.1"` and a stylized mockup (`assets/preview.png`, 142 KB). The strongest differentiator (animated kawaii posture sticker popping up game-safely) isn't visually demonstrated anywhere.
  - **Done when:** Real high-DPI screenshot replaces `assets/preview.png` (update alt text to current version), plus add a short looping `assets/demo-reminder.gif` (or MP4) showing wallpaper switch + corner posture overlay in `README.md`.

- [ ] **P1.2 — Sync & publish real package manager manifests (`packaging/`)**
  - `packaging/winget/Tiendat99.BackPaint.yaml`: Update from `1.2.1` to `v1.3.0` + new `InstallerSha256`, run `winget validate`, submit PR to `microsoft/winget-pkgs`.
  - `packaging/homebrew/back-paint.rb`: **Critical** — currently points to `v1.2.1` portable ZIP SHA-256 while declaring `app "Back Pain't.app"` (broken if installed). Update to `v1.3.0` `.app` ZIP SHA-256s, test `brew audit --cask --new`, publish via `tiendat99/homebrew-tap` (and submit to `Homebrew/homebrew-cask` after notarization).
  - `packaging/flatpak/io.github.tiendat99.BackPaint.yml`: Update tag from `v1.2.1` to `v1.3.0`, generate & commit `cargo-sources.json` for offline build, add `io.github.tiendat99.BackPaint.metainfo.xml`, verify Flatpak sandbox permissions (`dconf`, `flatpak-spawn --host` if needed for wallpaper/systemd), submit to Flathub.
  - **AppImage metadata:** Add `usr/share/metainfo/backpaint.appdata.xml` into `build-linux` of `.github/workflows/release.yml` to clear the `appimagetool` warning, and add an **AppImage download badge** to `README.md`.

- [ ] **P1.3 — Fix the "reminders silently stop on close" product gap (`src/config.rs:194`)**
  - **Problem:** Headline promise is *"gentle, game-safe posture breaks"*, yet `close_to_tray` defaults to `false` — clicking `X` terminates the reminder timer without warning.
  - **Done when:** Either prompt once on first close ("Keep running in tray for posture reminders? [Minimize to tray] [Quit]"), OR show a clear subtle note in the reminder card / status bar explaining when reminders are paused while the app is closed, AND offer an OS scheduler (`--remind`) toggle for users who prefer closed-app reminders.

- [ ] **P1.4 — Automated manifest version bumping on release**
  - Add a release script (`scripts/bump-version.sh`) or CI check in `validate-manifests` ensuring `Cargo.toml`, `packaging/macos/Info.plist`, `packaging/winget/`, `packaging/homebrew/`, and `packaging/flatpak/` versions stay synchronized on stable tags (and flagging drift on PRs).

- [ ] **P1.5 — Add repository trust & community hygiene files**
  - `SECURITY.md` (vulnerability reporting + verification steps for `SHA256SUMS.txt` / `.minisig`).
  - `CONTRIBUTING.md` (local build setup for Windows/macOS/Linux + `clippy`/`test` checklist).
  - `CODE_OF_CONDUCT.md`.
  - `.github/FUNDING.yml` (GitHub Sponsors button to fund signing certs per `docs/BUSINESS.md`).
  - `.github/dependabot.yml` (Cargo + GitHub Actions updates).
  - Upgrade GitHub Actions off deprecated Node.js 20 targets (`actions/checkout`, `upload-artifact`, `download-artifact`, `softprops/action-gh-release`) to clear CI deprecation annotations.

- [ ] **P1.6 — Fill GitHub repository metadata & discoverability**
  - Add concise description, homepage URL, and topics (`rust`, `gpui`, `wallpaper`, `desktop`, `cross-platform`, `ergonomics`, `posture-reminder`, `windows`, `macos`, `linux`) — `gh repo view` currently returned empty metadata fields.
  - Enable GitHub Discussions for feature voting / wallpaper pack feedback.

---

## P2 — Engineering Quality, Modularity & Test Coverage

- [ ] **P2.1 — Break up remaining large files (>500 LOC)**
  - `src/i18n.rs` (1,687 LOC) → split per language module (`src/i18n/{mod,en,vi,zh,ja,ko,fr,es,de}.rs`) or compile-time JSON/TOML locale tables so adding a language is trivial and diffs stay readable.
  - `src/updater.rs` (998 LOC) → split into `src/updater/{mod,version,manifest,verify,download,apply}.rs`.
  - `src/os/desktop.rs` (684 LOC) → split into `src/os/desktop/{mod,windows,macos,linux}.rs` (matching `os/integration/`).
  - `src/config.rs` (668 LOC) → separate schema defaults/migration from keyring persistence/IO.
  - `src/ui/views/settings.rs` (647 LOC) → split into focused section components.

- [ ] **P2.2 — Replace 25 ad-hoc `spawn(` calls in `src/ui/` with a bounded task runner**
  - Files: `src/ui/app/actions.rs` (12), `src/ui/app/workers.rs` (11), `src/ui/reminder_window.rs` (2).
  - Goal: Prevent rapid-click thread storms and add explicit cancellation/generation tokens + consistent error-reporting channel back to UI status bar.

- [ ] **P2.3 — Audit `145` `let _ =` occurrences and `35` `#[allow(dead_code|unused_imports)]` attributes**
  - Especially in `src/os/integration/windows.rs` (23 `let _ =`), `src/ui/app/workers.rs` (15), `src/ui/app/actions.rs` (15), `src/updater.rs` (11), `src/logger.rs` (11).
  - Log unexpected I/O / OS failures at `debug`/`warn` instead of discarding them silently (leave deliberate channel-send ignores documented).
  - Remove dead/unused code in `src/sources/mod.rs` (5 allows) or move test-only helpers behind `#[cfg(test)]`. Replace platform-wide `allow(dead_code)` in `src/os/integration/common.rs` (13 allows) with precise `#[cfg(...)]` gating.

- [ ] **P2.4 — Audit `44` `unsafe` tokens and document `// SAFETY:` invariants**
  - Top files: `src/os/integration/windows.rs` (14), `src/os/reminder_overlay.rs` (6), `src/os/desktop.rs` (6), `src/os/theme.rs` (4).
  - Add brief `// SAFETY:` comments on every `unsafe` block and replace raw Win32 patterns where safe wrappers exist.
  - Replace the sole non-test `.expect()` in `src/os/tray.rs:143` with graceful `Option` fallback logging.

- [ ] **P2.5 — Expand test coverage beyond unit helpers**
  - Add **local mock HTTP server tests** (`tiny_http` / `std::net::TcpListener` in dev-deps) covering `sources/` timeouts, 429 rate-limits, malformed JSON, non-HTTPS redirects, and `updater.rs` download size limits + SHA-256 mismatch + minisign fail-closed flow.
  - Add **headless CLI smoke tests** in CI for **macOS** and **Linux** (matching Windows `tests/smoke-test.ps1`): verify `--help`, `--status`, unknown flag exit code `2`, `BACKPAINT_SKIP_OS=1` `--next` dry run, and version string match.
  - Add **test coverage reporting** (`cargo-llvm-cov`) in CI as an informational metric first, then enforce a floor on pure core modules (`config`, `history`, `engine`, `updater`, `i18n`).
  - Add `os/reminder_overlay.rs` visual layout / multi-DPI tests and `i18n.rs` placeholder/format parity checks across all 8 languages.
  - Add `cargo-audit` / `cargo-deny` check in CI for dependency CVEs and license compliance.

- [ ] **P2.6 — Reduce `Cargo.toml` bloat & speed up CI builds**
  - `build-macos (x64)` took **18m41s** and `build-windows` took **11m35s** in release CI.
  - Review feature flags on heavy crates, cache `flatpak`/`appimagetool` downloads or pin verified `appimagetool` checksum, and consider running release matrix only on tags while keeping fast PR checks.

---

## P3 — Business, Growth & Monetization Execution

- [ ] **P3.1 — Launch assets & first 100 real users**
  - Prepare a tight launch post (problem: ugly/bloated wallpaper apps + break reminders that ruin fullscreen games; demo GIF; direct WinGet/Homebrew/AppImage links; MIT open-source; zero telemetry) for:
    - Reddit (`r/rust`, `r/windows`, `r/macapps`, `r/linux`, `r/ergonomics`)
    - Hacker News (*Show HN*)
    - Product Hunt / Awesome Rust lists
  - Track installs via **privacy-respecting public GitHub Releases download counts** (zero app telemetry).

- [ ] **P3.2 — Validate demand for optional Unsplash proxy**
  - Only build the stateless, rate-limited Cloudflare Worker proxy (described in `docs/BUSINESS.md`) if ≥10 real users ask for keyless Unsplash; keep direct BYOK permanently supported.

- [ ] **P3.3 — First sustainability milestone (fund signing certificates)**
  - Activate GitHub Sponsors once `.github/FUNDING.yml` is live.
  - Evaluate **Microsoft Store ($4–$9 one-time convenience build)** first (lowest friction, removes SmartScreen immediately without buying a separate EV cert!), then **Mac App Store** ($99/yr Apple Developer membership).
  - Pilot 1 small **curated creator wallpaper pack** (royalty-shared, DRM-free ZIP loadable via Local Folders) to test willingness to pay.

- [ ] **P3.4 — Feature upgrades worth building *only after* traction**
  - Multi-monitor independent source/playlist per display.
  - Richer native corner overlay parity on macOS/Linux (animated mascot GIF window matching Windows instead of plain OS notification toast).
  - Wayland-native lock-screen support (`hyprlock` / `swaylock` config snippet export).
  - Optional import/export config backup JSON (excluding OS keyring secrets, with explicit notice).
  - Localization polish by native speakers across `ko`, `fr`, `es`, `de`, `ja`, `zh`, `vi` (plus missing app-name/accessibility labels).

---

## Suggested Execution Order (Next 3 Sprints)

1. **Sprint 1 — Make `v1.3.0` genuinely shippable:** `P0.1` (updater `.app`/AppImage/`EXDEV`) → `P0.2` (semver prerelease + `Latest` rule) → `P0.4` (rollback guard) → `P0.5` (real-hardware QA) → `P1.1` (real screenshot + demo GIF) → `P1.3` (close-to-tray reminder prompt).
2. **Sprint 2 — Trust & Distribution:** `P0.3` (minisign + Authenticode + Apple Developer ID) → `P1.2` (submit WinGet, Homebrew Tap/Cask, AppImage AppStream, Flatpak) → `P1.4` & `P1.5` (version bump check, `SECURITY.md`, `CONTRIBUTING.md`, `FUNDING.yml`, Node 24 actions) → `P1.6` (GitHub metadata).
3. **Sprint 3 — Harden & Grow:** `P2.1`–`P2.5` (split `i18n.rs`/`updater.rs`/`desktop.rs`, bounded UI task runner, HTTP mock tests, macOS/Linux smoke tests, `cargo-audit`, `// SAFETY:` comments) → `P3.1`–`P3.3` (launch posts, Sponsors, Microsoft Store pilot).
