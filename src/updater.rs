use crate::config::{APP_VERSION, GITHUB_REPO};
use crate::logger;
use crate::sources;
use anyhow::{Context, Result, anyhow};
use minisign_verify::{PublicKey, Signature};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
#[cfg(target_os = "windows")]
use std::process::Command;

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub const PREFERRED_ZIP_ASSET: &str = "BackPaint-win64.zip";
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub const FALLBACK_EXE_ASSET: &str = "BackPaint.exe";
pub const CHECKSUMS_ASSET: &str = "SHA256SUMS.txt";
const MAX_UPDATE_BINARY_BYTES: u64 = 150 * 1024 * 1024; // 150 MiB safety cap
const MAX_SIGNATURE_BYTES: usize = 64 * 1024; // 64 KiB cap (covers Ed25519 and SLH-DSA minisig)

/// Minisign public key used to verify detached release signatures (`<asset>.minisig` or `<asset>.sig`).
///
/// Provision by generating a keypair with `minisign -G`, storing the secret key in the
/// `MINISIGN_SECRET_KEY` GitHub Actions secret, and pasting the public key base64 line
/// (starting with `RW...` for Ed25519 or `U0...` for SLH-DSA) here.
///
/// Can also be supplied at runtime via `BACKPAINT_UPDATE_PUBKEY`.
/// While empty, updates still enforce fail-closed SHA-256 verification and log a warning.
pub const RELEASE_SIGNING_PUBKEY: &str = "";

/// Returns the active release signing public key from `BACKPAINT_UPDATE_PUBKEY` or
/// [`RELEASE_SIGNING_PUBKEY`], if configured.
pub fn active_signing_pubkey() -> Option<String> {
    if let Ok(env_key) = std::env::var("BACKPAINT_UPDATE_PUBKEY") {
        let trimmed = env_key.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    let compiled = RELEASE_SIGNING_PUBKEY.trim();
    if !compiled.is_empty() {
        Some(compiled.to_string())
    } else {
        None
    }
}

const ALLOWED_UPDATE_HOSTS: &[&str] = &[
    "github.com",
    "api.github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
    "github-releases.githubusercontent.com",
];

/// Verifies that a URL uses HTTPS and targets an allowlisted GitHub release host.
pub fn is_allowed_update_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    // Reject userinfo (`user:pass@host`) tricks.
    if authority.contains('@') || authority.is_empty() {
        return false;
    }
    let host = authority
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    ALLOWED_UPDATE_HOSTS.iter().any(|allowed| host == *allowed)
}

pub fn latest_release_api_url() -> String {
    format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest")
}

pub fn releases_page_url() -> String {
    format!("https://github.com/{GITHUB_REPO}/releases/latest")
}

#[derive(Debug, Clone, Deserialize)]
struct ReleasePayload {
    #[serde(default)]
    tag_name: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<ReleaseAsset>,
}

#[derive(Debug, Clone, Deserialize)]
struct ReleaseAsset {
    #[serde(default)]
    name: String,
    #[serde(default)]
    browser_download_url: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    digest: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub tag_name: String,
    pub title: String,
    pub release_notes: String,
    pub html_url: String,
    pub asset_name: String,
    pub download_url: String,
    pub asset_size: u64,
    pub is_zip: bool,
    pub expected_sha256: Option<String>,
    pub checksums_url: Option<String>,
    pub signature_url: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub update: Option<UpdateInfo>,
}

pub fn parse_semver(raw: &str) -> Option<((u64, u64, u64), bool)> {
    let trimmed = raw.trim();
    let stripped = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    if stripped.is_empty() {
        return None;
    }
    let (core, is_prerelease) = match stripped.split_once('-') {
        Some((c, pre)) => (c, !pre.trim().is_empty()),
        None => (stripped, false),
    };
    let core = core.split_once('+').map(|(c, _)| c).unwrap_or(core);
    let mut parts = core.split('.');
    let major: u64 = parts.next()?.trim().parse().ok()?;
    let minor: u64 = parts.next().unwrap_or("0").trim().parse().ok()?;
    let patch: u64 = parts.next().unwrap_or("0").trim().parse().ok()?;
    Some(((major, minor, patch), is_prerelease))
}

pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    let (Some((cur, cur_pre)), Some((cand, cand_pre))) =
        (parse_semver(current), parse_semver(candidate))
    else {
        return false;
    };
    if cand > cur {
        return !cand_pre || cur_pre;
    }
    if cand == cur {
        return cur_pre && !cand_pre;
    }
    false
}

fn pick_release_asset(assets: &[ReleaseAsset]) -> Option<(&ReleaseAsset, bool)> {
    let preferred = crate::os::platform::platform_zip_asset();
    if let Some(a) = assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(preferred))
    {
        return Some((a, true));
    }
    #[cfg(target_os = "windows")]
    {
        if let Some(a) = assets
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case(PREFERRED_ZIP_ASSET))
        {
            return Some((a, true));
        }
        if let Some(a) = assets
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case(FALLBACK_EXE_ASSET))
        {
            return Some((a, false));
        }
    }
    None
}

pub fn parse_github_digest(digest: &str) -> Option<String> {
    let trimmed = digest.trim();
    let hex = trimmed
        .strip_prefix("sha256:")
        .or_else(|| trimmed.strip_prefix("SHA256:"))?;
    let hex = hex.trim();
    if hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(hex.to_ascii_lowercase())
    } else {
        None
    }
}

pub fn parse_sha256_from_sums(sums_text: &str, asset_name: &str) -> Option<String> {
    let target = asset_name.trim().to_ascii_lowercase();
    for raw_line in sums_text.trim_start_matches('\u{feff}').lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let mut iter = line.split_whitespace();
        let Some(hash) = iter.next() else { continue };
        let Some(name_part) = iter.next() else {
            continue;
        };
        let clean_name = name_part.trim_start_matches('*').to_ascii_lowercase();
        if clean_name == target
            && hash.len() == 64
            && hash.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for b in digest {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

pub fn verify_sha256(bytes: &[u8], expected_hex: &str) -> Result<()> {
    let actual = sha256_hex(bytes);
    if actual.eq_ignore_ascii_case(expected_hex.trim()) {
        Ok(())
    } else {
        Err(anyhow!(
            "Mã kiểm tra SHA-256 không khớp (nhận được {actual}, mong đợi {})",
            expected_hex.trim()
        ))
    }
}

fn find_signature_asset_url(assets: &[ReleaseAsset], asset_name: &str) -> Option<String> {
    let minisig_name = format!("{asset_name}.minisig");
    if let Some(a) = assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(&minisig_name))
    {
        return Some(a.browser_download_url.clone());
    }
    let sig_name = format!("{asset_name}.sig");
    assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(&sig_name))
        .map(|a| a.browser_download_url.clone())
}

fn parse_minisign_pubkey(pubkey_str: &str) -> Result<PublicKey> {
    let trimmed = pubkey_str.trim_start_matches('\u{feff}').trim();
    if trimmed.is_empty() {
        return Err(anyhow!("Signing public key is empty."));
    }
    let result = if trimmed.contains('\n') {
        PublicKey::decode(trimmed)
    } else {
        PublicKey::from_base64(trimmed)
    };
    result.map_err(|e| anyhow!("Invalid minisign public key: {e}"))
}

/// Verifies a detached minisign signature (pre-hashed Ed25519 `ED` or post-quantum SLH-DSA `SL`)
/// over `data` using `pubkey_str` (either a base64 public key line or a full `minisign.pub` string).
/// Legacy unhashed `Ed` signatures are rejected.
pub fn verify_detached_signature(data: &[u8], sig_bytes: &[u8], pubkey_str: &str) -> Result<()> {
    let public_key = parse_minisign_pubkey(pubkey_str)?;
    let sig_text = std::str::from_utf8(sig_bytes)
        .map_err(|_| anyhow!("Invalid signature encoding (expected UTF-8 minisign format)."))?;
    let sig_trimmed = sig_text.trim_start_matches('\u{feff}').trim();
    if sig_trimmed.is_empty() {
        return Err(anyhow!("Signature file is empty."));
    }
    let signature =
        Signature::decode(sig_trimmed).map_err(|e| anyhow!("Malformed minisign signature: {e}"))?;
    public_key
        .verify(data, &signature, false)
        .map_err(|e| anyhow!("Cryptographic signature verification failed: {e}"))
}

fn validate_signature_url_if_required<'a>(
    info: &'a UpdateInfo,
    active_pubkey: Option<&str>,
) -> Result<Option<&'a str>> {
    if active_pubkey.is_none() {
        return Ok(None);
    }
    let sig_url = info.signature_url.as_deref().ok_or_else(|| {
        anyhow!(
            "Missing detached signature asset for {} — aborting update for safety.",
            info.asset_name
        )
    })?;
    if !is_allowed_update_url(sig_url) {
        return Err(anyhow!(
            "Invalid update signature URL (must be HTTPS on GitHub Releases)."
        ));
    }
    Ok(Some(sig_url))
}

pub fn check_for_update() -> Result<UpdateCheckResult> {
    let api_url = latest_release_api_url();
    let client = sources::build_http_client(15)?;
    let resp = client
        .get(&api_url)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .send()
        .context("Không thể kết nối GitHub để kiểm tra cập nhật")?;

    if resp.status() == reqwest::StatusCode::FORBIDDEN
        || resp.status() == reqwest::StatusCode::TOO_MANY_REQUESTS
    {
        return Err(anyhow!(
            "GitHub đang giới hạn số lượt kiểm tra. Vui lòng thử lại sau ít phút."
        ));
    }
    let resp = resp
        .error_for_status()
        .context("GitHub trả về lỗi khi kiểm tra bản mới")?;
    let payload: ReleasePayload = resp
        .json()
        .context("Không đọc được thông tin phiên bản từ GitHub")?;

    if payload.draft || payload.prerelease {
        return Ok(UpdateCheckResult {
            current_version: APP_VERSION.to_string(),
            latest_version: APP_VERSION.to_string(),
            has_update: false,
            update: None,
        });
    }

    let latest_version = payload
        .tag_name
        .trim()
        .strip_prefix('v')
        .or_else(|| payload.tag_name.trim().strip_prefix('V'))
        .unwrap_or(payload.tag_name.trim())
        .to_string();

    let has_update = is_newer_version(APP_VERSION, &payload.tag_name);
    if !has_update {
        return Ok(UpdateCheckResult {
            current_version: APP_VERSION.to_string(),
            latest_version,
            has_update: false,
            update: None,
        });
    }

    let Some((asset, is_zip)) = pick_release_asset(&payload.assets) else {
        return Err(anyhow!(
            "Bản phát hành v{latest_version} chưa có gói tải về phù hợp (BackPaint-win64.zip / BackPaint.exe)."
        ));
    };

    let checksums_url = payload
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(CHECKSUMS_ASSET))
        .map(|a| a.browser_download_url.clone());

    let signature_url = find_signature_asset_url(&payload.assets, &asset.name);

    let expected_sha256 = asset
        .digest
        .as_deref()
        .and_then(parse_github_digest);

    let html_url = if payload.html_url.is_empty() {
        releases_page_url()
    } else {
        payload.html_url
    };

    Ok(UpdateCheckResult {
        current_version: APP_VERSION.to_string(),
        latest_version: latest_version.clone(),
        has_update: true,
        update: Some(UpdateInfo {
            version: latest_version,
            tag_name: payload.tag_name,
            title: if payload.name.is_empty() {
                "Bản cập nhật mới".to_string()
            } else {
                payload.name
            },
            release_notes: payload.body,
            html_url,
            asset_name: asset.name.clone(),
            download_url: asset.browser_download_url.clone(),
            asset_size: asset.size,
            is_zip,
            expected_sha256,
            checksums_url,
            signature_url,
        }),
    })
}

pub fn extract_exe_from_zip(zip_path: &Path, dest_exe: &Path) -> Result<()> {
    let file = File::open(zip_path).context("Không mở được tệp zip cập nhật")?;
    let mut archive = zip::ZipArchive::new(file).context("Tệp zip cập nhật không hợp lệ")?;

    let mut matched_idx = None;
    for i in 0..archive.len() {
        let entry = archive.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        // Reject zip-slip paths.
        let Some(safe_path) = entry.enclosed_name() else {
            continue;
        };
        let is_exe = safe_path
            .file_name()
            .and_then(|n| n.to_str())
            .map(|n| {
                #[cfg(target_os = "windows")]
                {
                    n.eq_ignore_ascii_case(FALLBACK_EXE_ASSET)
                }
                #[cfg(not(target_os = "windows"))]
                {
                    n.eq_ignore_ascii_case("BackPaint")
                }
            })
            .unwrap_or(false);
        if is_exe {
            matched_idx = Some(i);
            break;
        }
    }

    let idx = matched_idx
        .ok_or_else(|| anyhow!("Could not find BackPaint binary inside update archive"))?;
    let entry = archive.by_index(idx)?;
    if entry.size() > MAX_UPDATE_BINARY_BYTES {
        return Err(anyhow!(
            "Update binary exceeds maximum allowed size ({} bytes).",
            MAX_UPDATE_BINARY_BYTES
        ));
    }
    if let Some(parent) = dest_exe.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut out = File::create(dest_exe).context("Failed to create staged update binary")?;
    let copied = io::copy(
        &mut entry.take(MAX_UPDATE_BINARY_BYTES.saturating_add(1)),
        &mut out,
    )
    .context("Failed to extract update binary")?;
    if copied > MAX_UPDATE_BINARY_BYTES {
        let _ = fs::remove_file(dest_exe);
        return Err(anyhow!("Extracted update binary exceeded safe size limit."));
    }
    out.sync_all().ok();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(dest_exe, fs::Permissions::from_mode(0o755));
    }
    Ok(())
}

fn validate_binary_header(path: &Path) -> Result<()> {
    let mut head = [0u8; 8];
    let mut f = File::open(path)?;
    let n = f.read(&mut head)?;
    if n < 4 {
        return Err(anyhow!("Update binary too small or corrupted"));
    }
    #[cfg(target_os = "windows")]
    {
        if &head[..2] != b"MZ" {
            return Err(anyhow!("Downloaded file is not a valid Windows executable."));
        }
    }
    #[cfg(target_os = "linux")]
    {
        if &head[..4] != b"\x7fELF" {
            return Err(anyhow!("Downloaded file is not a valid Linux ELF executable."));
        }
    }
    #[cfg(target_os = "macos")]
    {
        let magic4 = [head[0], head[1], head[2], head[3]];
        let is_thin_macho = matches!(
            magic4,
            [0xFE, 0xED, 0xFA, 0xCE]
                | [0xCE, 0xFA, 0xED, 0xFE]
                | [0xFE, 0xED, 0xFA, 0xCF]
                | [0xCF, 0xFA, 0xED, 0xFE]
        );
        // Distinguish Mach-O universal fat binaries (nfat_arch typically 1..=16) from Java .class files (major version >= 45).
        let is_fat_macho = if magic4 == [0xCA, 0xFE, 0xBA, 0xBE] && n >= 8 {
            let nfat_arch = u32::from_be_bytes([head[4], head[5], head[6], head[7]]);
            (1..=16).contains(&nfat_arch)
        } else {
            false
        };
        if !is_thin_macho && !is_fat_macho {
            return Err(anyhow!("Downloaded file is not a valid macOS Mach-O executable."));
        }
    }
    Ok(())
}

pub fn download_and_stage(info: &UpdateInfo, target_exe: &Path) -> Result<PathBuf> {
    if !is_allowed_update_url(&info.download_url) {
        return Err(anyhow!(
            "Invalid update URL (must be HTTPS on GitHub Releases)."
        ));
    }

    let signing_pubkey = active_signing_pubkey();
    let required_sig_url = validate_signature_url_if_required(info, signing_pubkey.as_deref())?
        .map(str::to_string);

    let target_dir = target_exe
        .parent()
        .ok_or_else(|| anyhow!("Could not determine application directory."))?;
    let probe_path = target_dir.join(format!(
        ".backpaint_write_test_{}",
        uuid::Uuid::new_v4().simple()
    ));
    match File::create(&probe_path) {
        Ok(_) => {
            let _ = fs::remove_file(&probe_path);
        }
        Err(e) => {
            return Err(anyhow!(
                "No write permission in {}: {e}",
                target_dir.display()
            ));
        }
    }

    logger::info(&format!(
        "Downloading update v{} ({})...",
        info.version, info.asset_name
    ));

    let bytes = sources::download_bytes_with_limit(
        &info.download_url,
        120,
        1,
        sources::MAX_UPDATE_ARCHIVE_BYTES,
    )
    .context("Failed to download update archive from GitHub")?;

    let expected = info.expected_sha256.clone().or_else(|| {
        let sums_url = info.checksums_url.as_deref()?;
        if !is_allowed_update_url(sums_url) {
            return None;
        }
        let sums_bytes = sources::download_bytes_with_limit(
            sums_url,
            20,
            0,
            sources::MAX_JSON_BYTES,
        )
        .ok()?;
        let sums_text = String::from_utf8_lossy(&sums_bytes);
        parse_sha256_from_sums(&sums_text, &info.asset_name)
    });

    // Fail-closed: refuse to install unverified binaries.
    let Some(hash) = expected.as_deref() else {
        return Err(anyhow!(
            "No SHA-256 checksum found for {} — aborting update for safety.",
            info.asset_name
        ));
    };
    verify_sha256(&bytes, hash)?;
    logger::info(&format!("Verified SHA-256 for {}", info.asset_name));

    if let (Some(pubkey), Some(sig_url)) = (signing_pubkey.as_deref(), required_sig_url.as_deref())
    {
        let sig_bytes = sources::download_bytes_with_limit(sig_url, 20, 0, MAX_SIGNATURE_BYTES)
            .context("Failed to download detached update signature from GitHub")?;
        verify_detached_signature(&bytes, &sig_bytes, pubkey)?;
        logger::info(&format!(
            "Verified detached signature for {}",
            info.asset_name
        ));
    } else {
        logger::warn(
            "No release signing public key configured (RELEASE_SIGNING_PUBKEY / BACKPAINT_UPDATE_PUBKEY); proceeding with SHA-256 verification only.",
        );
    }

    let tmp_dir =
        std::env::temp_dir().join(format!("backpaint_upd_{}", uuid::Uuid::new_v4().simple()));
    fs::create_dir_all(&tmp_dir)?;
    let staged_name = if cfg!(target_os = "windows") {
        "BackPaint.exe.new"
    } else {
        "BackPaint.new"
    };
    let staged_exe = target_dir.join(staged_name);

    let stage_res = (|| -> Result<()> {
        if info.is_zip {
            let zip_path = tmp_dir.join(&info.asset_name);
            fs::write(&zip_path, &bytes)?;
            extract_exe_from_zip(&zip_path, &staged_exe)?;
        } else {
            fs::write(&staged_exe, &bytes)?;
        }
        validate_binary_header(&staged_exe)?;
        Ok(())
    })();

    let _ = fs::remove_dir_all(&tmp_dir);
    if let Err(e) = stage_res {
        let _ = fs::remove_file(&staged_exe);
        return Err(e);
    }

    Ok(staged_exe)
}

#[cfg(target_os = "windows")]
pub fn apply_staged_update(staged_exe: &Path, target_exe: &Path, relaunch: bool) -> Result<()> {
    use std::os::windows::process::CommandExt;

    let backup_exe = target_exe.with_file_name("BackPaint.exe.old");
    let _ = fs::remove_file(&backup_exe);

    // Windows allows renaming a currently running executable.
    if fs::rename(target_exe, &backup_exe).is_ok() {
        if let Err(e) = fs::rename(staged_exe, target_exe) {
            // Roll back immediately if replacing fails.
            let _ = fs::rename(&backup_exe, target_exe);
            return Err(anyhow!("Failed to replace executable: {e}"));
        }
        logger::info(&format!(
            "Updated {} successfully (backup at {}).",
            target_exe.display(),
            backup_exe.display()
        ));
        if relaunch {
            // Pass path via environment variable to avoid shell metacharacter injection.
            let _ = Command::new("powershell.exe")
                .args([
                    "-NoProfile",
                    "-WindowStyle",
                    "Hidden",
                    "-Command",
                    "Start-Sleep -Seconds 1; Start-Process -FilePath $env:BP_TARGET",
                ])
                .env("BP_TARGET", target_exe.as_os_str())
                .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
                .spawn();
        }
        return Ok(());
    }

    // Fallback: spawn a hidden PowerShell helper passing paths exclusively via env vars.
    let script = if relaunch {
        "Start-Sleep -Seconds 2; Move-Item -LiteralPath $env:BP_STAGED -Destination $env:BP_TARGET -Force; Start-Process -FilePath $env:BP_TARGET"
    } else {
        "Start-Sleep -Seconds 2; Move-Item -LiteralPath $env:BP_STAGED -Destination $env:BP_TARGET -Force"
    };
    Command::new("powershell.exe")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", script])
        .env("BP_STAGED", staged_exe.as_os_str())
        .env("BP_TARGET", target_exe.as_os_str())
        .creation_flags(0x0800_0000)
        .spawn()
        .context("Failed to launch update completion helper")?;
    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn apply_staged_update(staged_exe: &Path, target_exe: &Path, relaunch: bool) -> Result<()> {
    fs::rename(staged_exe, target_exe)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(target_exe, fs::Permissions::from_mode(0o755));
    }
    if relaunch {
        let mut cmd = std::process::Command::new("sh");
        cmd.args(["-c", "sleep 1; exec \"$1\"", "_", &target_exe.to_string_lossy()]);
        crate::os::platform::spawn_detached(&mut cmd);
    }
    Ok(())
}

/// Removes leftover `.old` and `.new` files from previous self-updates.
pub fn cleanup_old_binary() {
    if logger::should_skip_os() {
        return;
    }
    let Ok(cur) = std::env::current_exe() else {
        return;
    };
    for suffix in ["BackPaint.exe.old", "BackPaint.exe.new", "BackPaint.old", "BackPaint.new"] {
        let p = cur.with_file_name(suffix);
        if p.exists() {
            let _ = fs::remove_file(&p);
        }
    }
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn compares_semver_correctly() {
        assert!(is_newer_version("1.0.0", "v1.1.0"));
        assert!(is_newer_version("1.0.0", "1.0.1"));
        assert!(is_newer_version("1.0.0", "2.0.0"));
        assert!(!is_newer_version("1.1.0", "v1.1.0"));
        assert!(!is_newer_version("1.2.0", "v1.1.9"));
        assert!(!is_newer_version("1.0.0", "v1.1.0-beta.1"));
        assert!(is_newer_version("1.1.0-beta.1", "v1.1.0"));
        assert!(!is_newer_version("1.0.0", "invalid"));
    }

    #[test]
    fn picks_zip_asset_over_exe() {
        let preferred = crate::os::platform::platform_zip_asset();
        let assets = vec![
            ReleaseAsset {
                name: "BackPaint.exe".into(),
                browser_download_url: "https://example.com/BackPaint.exe".into(),
                size: 100,
                digest: None,
            },
            ReleaseAsset {
                name: preferred.into(),
                browser_download_url: format!("https://example.com/{preferred}"),
                size: 80,
                digest: None,
            },
        ];
        let (picked, is_zip) = pick_release_asset(&assets).unwrap();
        assert!(is_zip);
        assert_eq!(picked.name, preferred);

        #[cfg(not(target_os = "windows"))]
        {
            let win_only = vec![ReleaseAsset {
                name: "BackPaint-win64.zip".into(),
                browser_download_url: "https://example.com/BackPaint-win64.zip".into(),
                size: 80,
                digest: None,
            }];
            assert!(pick_release_asset(&win_only).is_none());
        }
    }

    #[test]
    fn parses_checksums_and_github_digest() {
        let hash = "87801a6103d9058edf436613c1cdd296a547175d082639a22fe46774722baf8c";
        let sums = format!("\u{feff}{hash}  BackPaint.exe\r\n{hash} *BackPaint-win64.zip\r\n");
        assert_eq!(
            parse_sha256_from_sums(&sums, "BackPaint-win64.zip").as_deref(),
            Some(hash)
        );
        assert_eq!(
            parse_github_digest(&format!("sha256:{hash}")).as_deref(),
            Some(hash)
        );
        assert!(verify_sha256(b"hello", "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824").is_ok());
        assert!(verify_sha256(b"hello", "0000000000000000000000000000000000000000000000000000000000000000").is_err());
    }

    #[test]
    fn extracts_backpaint_exe_from_zip_safely() {
        let base = std::env::temp_dir().join(format!("bp_zip_test_{}", uuid::Uuid::new_v4().simple()));
        fs::create_dir_all(&base).unwrap();
        let zip_path = base.join("test.zip");
        let dst_exe = base.join("BackPaint.new");
        let bin_entry = if cfg!(target_os = "windows") {
            "BackPaint-win64/BackPaint.exe"
        } else {
            "BackPaint"
        };

        {
            let file = File::create(&zip_path).unwrap();
            let mut writer = zip::ZipWriter::new(file);
            let opts = zip::write::SimpleFileOptions::default();
            writer.start_file("README.md", opts).unwrap();
            writer.write_all(b"readme").unwrap();
            writer.start_file(bin_entry, opts).unwrap();
            writer.write_all(b"FAKE_BIN").unwrap();
            writer.finish().unwrap();
        }

        extract_exe_from_zip(&zip_path, &dst_exe).unwrap();
        assert_eq!(fs::read(&dst_exe).unwrap(), b"FAKE_BIN");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn allowlists_only_github_https_update_urls() {
        assert!(is_allowed_update_url(
            "https://github.com/Tiendat99/BackPaint/releases/download/v1.2.1/BackPaint-win64.zip"
        ));
        assert!(is_allowed_update_url(
            "https://objects.githubusercontent.com/some/asset"
        ));
        assert!(!is_allowed_update_url(
            "http://github.com/Tiendat99/BackPaint/releases/download/v1.2.1/BackPaint-win64.zip"
        ));
        assert!(!is_allowed_update_url(
            "https://evil.example/github.com/BackPaint.zip"
        ));
        assert!(!is_allowed_update_url(
            "https://github.com@evil.example/BackPaint.zip"
        ));
        assert!(!is_allowed_update_url(
            "https://github.com.evil.example/BackPaint.zip"
        ));
    }

    const TEST_ED25519_PUBKEY: &str = "RWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3";
    const TEST_ED25519_PUBKEY_FILE: &str = "untrusted comment: minisign public key\nRWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3\n";
    const TEST_ED25519_PREHASHED_SIG: &str = "untrusted comment: signature from minisign secret key\nRUQf6LRCGA9i559r3g7V1qNyJDApGip8MfqcadIgT9CuhV3EMhHoN1mGTkUidF/z7SrlQgXdy8ofjb7bNJJylDOocrCo8KLzZwo=\ntrusted comment: timestamp:1556193335\tfile:test\ny/rUw2y8/hOUYjZU71eHp/Wo1KZ40fGy2VJEDl34XMJM+TX48Ss/17u3IvIfbVR1FkZZSNCisQbuQY+bHwhEBg==";
    const TEST_ED25519_LEGACY_SIG: &str = "untrusted comment: signature from minisign secret key\nRWQf6LRCGA9i59SLOFxz6NxvASXDJeRtuZykwQepbDEGt87ig1BNpWaVWuNrm73YiIiJbq71Wi+dP9eKL8OC351vwIasSSbXxwA=\ntrusted comment: timestamp:1555779966\tfile:test\nQtKMXWyYcwdpZAlPF7tE2ENJkRd1ujvKjlj1m9RtHTBnZPa5WKU5uWRs5GoP5M/VqE81QFuMKI5k/SfNQUaOAA==";
    const TEST_OTHER_PUBKEY: &str = "U0wBI0VniavN7yAhIiMkJSYnKCkqKywtLi+ZDOYph5KxKIRqjko6aJVM";

    #[test]
    fn verifies_valid_minisign_signature_formats() {
        assert!(
            verify_detached_signature(b"test", TEST_ED25519_PREHASHED_SIG.as_bytes(), TEST_ED25519_PUBKEY)
                .is_ok()
        );
        assert!(
            verify_detached_signature(
                b"test",
                TEST_ED25519_PREHASHED_SIG.as_bytes(),
                TEST_ED25519_PUBKEY_FILE
            )
            .is_ok()
        );
        let crlf_sig = format!("\u{feff}{}\r\n", TEST_ED25519_PREHASHED_SIG.replace('\n', "\r\n"));
        assert!(
            verify_detached_signature(b"test", crlf_sig.as_bytes(), TEST_ED25519_PUBKEY).is_ok()
        );
    }

    #[test]
    fn rejects_tampered_payload_wrong_key_and_malformed_signatures() {
        // Tampered payload
        assert!(
            verify_detached_signature(b"Test", TEST_ED25519_PREHASHED_SIG.as_bytes(), TEST_ED25519_PUBKEY)
                .is_err()
        );
        // Tampered trusted comment
        let tampered_comment = TEST_ED25519_PREHASHED_SIG.replace("file:test", "file:evil");
        assert!(
            verify_detached_signature(b"test", tampered_comment.as_bytes(), TEST_ED25519_PUBKEY)
                .is_err()
        );
        // Wrong public key (different algorithm/key id)
        assert!(
            verify_detached_signature(b"test", TEST_ED25519_PREHASHED_SIG.as_bytes(), TEST_OTHER_PUBKEY)
                .is_err()
        );
        // Legacy unhashed Ed25519 signature rejected
        assert!(
            verify_detached_signature(b"test", TEST_ED25519_LEGACY_SIG.as_bytes(), TEST_ED25519_PUBKEY)
                .is_err()
        );
        // Malformed / empty / non-UTF-8 signatures and empty / invalid pubkey
        assert!(verify_detached_signature(b"test", b"", TEST_ED25519_PUBKEY).is_err());
        assert!(verify_detached_signature(b"test", &[0xff, 0xfe], TEST_ED25519_PUBKEY).is_err());
        assert!(verify_detached_signature(b"test", b"not a signature", TEST_ED25519_PUBKEY).is_err());
        assert!(verify_detached_signature(b"test", TEST_ED25519_PREHASHED_SIG.as_bytes(), "").is_err());
        assert!(
            verify_detached_signature(b"test", TEST_ED25519_PREHASHED_SIG.as_bytes(), "invalid!!!")
                .is_err()
        );
    }

    #[test]
    fn finds_signature_asset_preferring_minisig() {
        let with_both = vec![
            ReleaseAsset {
                name: "BackPaint-win64.zip.sig".into(),
                browser_download_url: "https://github.com/a/b/sig".into(),
                size: 100,
                digest: None,
            },
            ReleaseAsset {
                name: "BackPaint-win64.zip.minisig".into(),
                browser_download_url: "https://github.com/a/b/minisig".into(),
                size: 100,
                digest: None,
            },
        ];
        assert_eq!(
            find_signature_asset_url(&with_both, "BackPaint-win64.zip").as_deref(),
            Some("https://github.com/a/b/minisig")
        );

        let sig_only = vec![ReleaseAsset {
            name: "BackPaint-win64.zip.sig".into(),
            browser_download_url: "https://github.com/a/b/sig".into(),
            size: 100,
            digest: None,
        }];
        assert_eq!(
            find_signature_asset_url(&sig_only, "BackPaint-win64.zip").as_deref(),
            Some("https://github.com/a/b/sig")
        );

        assert!(find_signature_asset_url(&[], "BackPaint-win64.zip").is_none());
    }

    #[test]
    fn enforces_allowlisted_signature_url_when_pubkey_configured() {
        let make_info = |sig_url: Option<&str>| UpdateInfo {
            version: "1.2.2".into(),
            tag_name: "v1.2.2".into(),
            title: "t".into(),
            release_notes: String::new(),
            html_url: "https://github.com/Tiendat99/BackPaint/releases/tag/v1.2.2".into(),
            asset_name: "BackPaint-linux-x64.zip".into(),
            download_url: "https://github.com/Tiendat99/BackPaint/releases/download/v1.2.2/BackPaint-linux-x64.zip".into(),
            asset_size: 10,
            is_zip: true,
            expected_sha256: None,
            checksums_url: None,
            signature_url: sig_url.map(str::to_string),
        };

        // No pubkey configured -> signature optional
        assert_eq!(
            validate_signature_url_if_required(&make_info(None), None).unwrap(),
            None
        );
        // Pubkey configured + missing signature -> fail closed
        assert!(
            validate_signature_url_if_required(&make_info(None), Some(TEST_ED25519_PUBKEY)).is_err()
        );
        // Pubkey configured + untrusted host -> fail closed
        assert!(
            validate_signature_url_if_required(
                &make_info(Some("https://evil.example/BackPaint.minisig")),
                Some(TEST_ED25519_PUBKEY)
            )
            .is_err()
        );
        // Pubkey configured + allowlisted GitHub HTTPS URL -> ok
        let valid_url = "https://github.com/Tiendat99/BackPaint/releases/download/v1.2.2/BackPaint-linux-x64.zip.minisig";
        assert_eq!(
            validate_signature_url_if_required(&make_info(Some(valid_url)), Some(TEST_ED25519_PUBKEY))
                .unwrap(),
            Some(valid_url)
        );
    }
}
