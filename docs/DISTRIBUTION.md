# Back Pain't — Distribution, Signing & Release Checklist

This guide is the maintainer checklist for turning the release pipeline and manifest templates in `.github/workflows/release.yml` and `packaging/` into cryptographically signed, notarized, package-manager-distributed releases.

> **Current status:** All signing, notarization, AppImage, and minisign steps in `.github/workflows/release.yml` are already wired as opt-in GitHub Actions secrets, and package manifests live under `packaging/`. Until you provision those secrets and submit PRs to the upstream package repositories, releases ship with SHA-256 checksums (`SHA256SUMS.txt`) and ad-hoc macOS signing.

---

## 1. Self-Updater Signing (`MINISIGN_SECRET_KEY`)

Back Pain't uses [`minisign-verify`](https://github.com/jedisct1/rust-minisign-verify) (pure Rust, zero transitive dependencies) in [`src/updater.rs`](../src/updater.rs) to verify detached `.minisig` signatures on release archives.

### Step 1 — Generate a maintainer key pair (offline, securely)

```bash
# Install minisign (choose one)
brew install minisign          # macOS
sudo apt-get install minisign  # Debian / Ubuntu
scoop install minisign         # Windows

# Generate key pair (choose a strong password and back up the secret key safely)
minisign -G -p backpaint-release.pub -s backpaint-release.key
```

### Step 2 — Embed the public key in `src/updater.rs`

Open `backpaint-release.pub` and copy either the full 2-line file contents or the base64 key line into `RELEASE_SIGNING_PUBKEY` in [`src/updater.rs`](../src/updater.rs):

```rust
pub const RELEASE_SIGNING_PUBKEY: &str = "RW...";
```

*(You can also test verification at runtime without rebuilding by setting `BACKPAINT_UPDATE_PUBKEY`.)*

Once `RELEASE_SIGNING_PUBKEY` is non-empty, `download_and_stage()` **fails closed** if the matching `<asset>.minisig` (or `<asset>.sig`) asset is missing, comes from a non-allowlisted host, or fails verification. Legacy unhashed `Ed` signatures are rejected; only pre-hashed Ed25519 (`ED`) and SLH-DSA (`SL`) signatures are accepted.

### Step 3 — Add GitHub Actions secrets

In **GitHub Repository → Settings → Secrets and variables → Actions**, add:

| Secret | Value |
| --- | --- |
| `MINISIGN_SECRET_KEY` | Full contents of `backpaint-release.key` |
| `MINISIGN_PASSWORD` | Password protecting the key *(omit only if unencrypted)* |

When `MINISIGN_SECRET_KEY` is present, the `publish` job in [`.github/workflows/release.yml`](../.github/workflows/release.yml) automatically signs all `*.zip`, `*.AppImage`, and `SHA256SUMS.txt` assets and uploads `*.minisig` alongside them.

> **Important:** Cut the signed release workflow *before* shipping binaries with `RELEASE_SIGNING_PUBKEY` set, or ship the first signed release while existing clients are still on the previous version so every future upgrade passes signature checks seamlessly.

---

## 2. Windows Authenticode Signing

To remove Windows SmartScreen unknown-publisher warnings, configure an Authenticode code-signing certificate (OV/EV or Azure Trusted Signing alternative).

In **Settings → Secrets and variables → Actions**, add:

| Secret | Value |
| --- | --- |
| `WINDOWS_CERT_PFX_BASE64` | Base64-encoded `.pfx` code-signing certificate |
| `WINDOWS_CERT_PASSWORD` | Password for the `.pfx` file |

Generate the base64 string locally:

```powershell
# PowerShell
[Convert]::ToBase64String([IO.File]::ReadAllBytes("codesign.pfx")) | Set-Clipboard
```

When both secrets are set, `build-windows` in `.github/workflows/release.yml` automatically signs `dist\BackPaint.exe` with `signtool.exe` before zipping `BackPaint-win64.zip` and running `tests\smoke-test.ps1`.

---

## 3. macOS Developer ID Signing & Notarization

By default, `build-macos` assembles `Back Pain't.app` using [`packaging/macos/Info.plist`](../packaging/macos/Info.plist) and applies an ad-hoc signature (`codesign --force --deep --sign -`). To eliminate Gatekeeper warnings, configure Apple Developer ID signing and notarization.

In **Settings → Secrets and variables → Actions**, add:

| Secret | Value |
| --- | --- |
| `APPLE_DEVELOPER_ID` | Signing identity string, e.g. `Developer ID Application: Your Name (TEAMID)` |
| `APPLE_CERTIFICATE_P12_BASE64` | Base64-encoded `.p12` Developer ID certificate *(creates an ephemeral keychain on the runner)* |
| `APPLE_CERTIFICATE_PASSWORD` | Password for the `.p12` file |

And configure **one** of the following notarization authentication methods for `xcrun notarytool`:

- **App Store Connect API Key (recommended for CI):**
  - `APPLE_API_KEY_BASE64` — Base64-encoded `AuthKey_<ID>.p8`
  - `APPLE_API_KEY_ID` — Key ID
  - `APPLE_API_ISSUER` — Issuer UUID
- **Or preconfigured keychain profile:**
  - `APPLE_NOTARY_PROFILE` — Keychain profile name

Encode secrets locally on macOS:

```bash
base64 -i DeveloperID.p12 | pbcopy
base64 -i AuthKey_XXXXXXXXXX.p8 | pbcopy
```

When configured, `build-macos` signs `Back Pain't.app`, submits it to `xcrun notarytool --wait`, staples the ticket, and zips the bundle with `ditto -c -k --keepParent`.

---

## 4. Submitting Package Manager Manifests

### Windows — WinGet (`packaging/winget/Tiendat99.BackPaint.yaml`)

1. Verify `PackageVersion`, `InstallerUrl`, `ReleaseNotesUrl`, and `InstallerSha256` match the latest GitHub Release `BackPaint-win64.zip`.
2. Validate locally on Windows:
   ```powershell
   winget validate --manifest packaging\winget\Tiendat99.BackPaint.yaml
   ```
3. Fork [`microsoft/winget-pkgs`](https://github.com/microsoft/winget-pkgs), copy the manifest to:
   ```text
   manifests/t/Tiendat99/BackPaint/<version>/Tiendat99.BackPaint.yaml
   ```
   *(Or automate updates with `wingetcreate update Tiendat99.BackPaint --urls <zip-url> --version <version> --submit`.)*
4. Open a pull request against `microsoft/winget-pkgs`.

### macOS — Homebrew Cask (`packaging/homebrew/back-paint.rb`)

1. **Important:** The current `sha256` values in `packaging/homebrew/back-paint.rb` match the v1.2.1 portable ZIP release. After cutting the first release that bundles `Back Pain't.app` inside `BackPaint-macos-{arm64,x64}.zip`, update `version` and both `sha256` hashes from `SHA256SUMS.txt`.
2. Audit and test on macOS:
   ```bash
   brew audit --cask --new packaging/homebrew/back-paint.rb
   brew style packaging/homebrew/back-paint.rb
   brew install --cask packaging/homebrew/back-paint.rb
   ```
3. Publish via your own tap (`homebrew-tap`, users run `brew install --cask tiendat99/tap/back-paint`) and/or open a PR to [`Homebrew/homebrew-cask`](https://github.com/Homebrew/homebrew-cask) once the app is Developer ID-signed and notarized.

### Linux — AppImage & Flatpak (`packaging/flatpak/io.github.tiendat99.BackPaint.yml`)

- **AppImage:** Built automatically on a best-effort basis in `build-linux` of `.github/workflows/release.yml` using `appimagetool` (`BackPaint-x86_64.AppImage`). Inspect the job log for any `::warning::` fallback notice after each tag push.
- **Flatpak / Flathub:**
  1. Update `tag:` (or `commit:`) in `packaging/flatpak/io.github.tiendat99.BackPaint.yml` to the target release.
  2. Generate offline Cargo sources (required by Flathub):
     ```bash
     python3 flatpak-cargo-generator.py Cargo.lock -o cargo-sources.json
     ```
     Then uncomment `- cargo-sources.json` in the manifest.
  3. Add an AppStream MetaInfo file (`io.github.tiendat99.BackPaint.metainfo.xml`) with screenshots and release notes.
  4. Test build locally:
     ```bash
     flatpak-builder --force-clean --user --install build-dir packaging/flatpak/io.github.tiendat99.BackPaint.yml
     flatpak run io.github.tiendat99.BackPaint
     ```
  5. Submit a PR to [`flathub/flathub`](https://github.com/flathub/flathub) following their submission guide.

---

## 5. Replacing `assets/preview.png` with a Live Screenshot

`assets/preview.png` is currently a stylized mockup. Replace it with a real live capture before announcing a major release or submitting to app stores.

### Linux

Use the helper script [`scripts/capture-preview.sh`](../scripts/capture-preview.sh) (works with an active `$DISPLAY` or `xvfb-run`; requires one of `import` [ImageMagick], `scrot`, `maim`, or `xwd`):

```bash
sudo apt-get install -y imagemagick  # if no screenshot tool is installed
cargo build --release --bin BackPaint
./scripts/capture-preview.sh ./target/release/BackPaint ./preview-live.png
# Inspect ./preview-live.png, then replace:
mv ./preview-live.png assets/preview.png
```

### macOS

```bash
cargo build --release --bin BackPaint
./target/release/BackPaint &
# Click the Back Pain't window to capture it cleanly with shadow disabled:
screencapture -o -w assets/preview.png
```

### Windows (PowerShell)

```powershell
# Launch the app, arrange a clean wallpaper preview, then press Win+Shift+S
# (Snipping Tool -> Window mode), save as PNG, and replace assets\preview.png.
.\dist\BackPaint.exe
```

Wait for a real wallpaper to load in the preview card before capturing, and verify no personal file paths, folders, or API keys appear in the screenshot.

---

## 6. Release Tag Checklist

1. Bump version in `Cargo.toml`, `packaging/macos/Info.plist`, `packaging/winget/Tiendat99.BackPaint.yaml`, `packaging/homebrew/back-paint.rb`, and `packaging/flatpak/io.github.tiendat99.BackPaint.yml`.
2. Move `[Unreleased]` entries in `CHANGELOG.md` under the new version heading.
3. Run `cargo clippy --all-targets -- -D warnings` and `cargo test`.
4. Tag and push `vX.Y.Z` to trigger `.github/workflows/release.yml`.
5. Verify release assets (`*.zip`, `BackPaint-x86_64.AppImage`, `SHA256SUMS.txt`, and `*.minisig` when `MINISIGN_SECRET_KEY` is set) and update package manager hashes.
