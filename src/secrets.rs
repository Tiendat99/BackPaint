//! Cross-platform OS secret store adapter for API keys.
//!
//! Uses native OS tools with zero extra native C dependencies:
//! - Linux: `secret-tool` (libsecret / Freedesktop Secret Service) when a D-Bus session bus is active
//! - macOS: `security` (Keychain Services) via stdin interactive mode for writes
//! - Windows: DPAPI CurrentUser-encrypted JSON file (`%APPDATA%\BackPaint\secrets.dpapi`) via PowerShell
//!
//! Gracefully falls back when no keyring daemon is available (e.g., headless CI or minimal Linux).
//! Set `BACKPAINT_DISABLE_KEYRING=1` (or `BACKPAINT_SKIP_OS=1`) to bypass OS keyring access.

use crate::logger;
use std::io;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub const SERVICE_NAME: &str = "BackPaint";
pub const KEY_WALLHAVEN: &str = "wallhaven_api_key";
pub const KEY_NASA: &str = "nasa_api_key";
pub const KEY_UNSPLASH: &str = "unsplash_api_key";

pub const MANAGED_KEYS: &[&str] = &[KEY_WALLHAVEN, KEY_NASA, KEY_UNSPLASH];

static FALLBACK_WARNED: OnceLock<()> = OnceLock::new();
static KNOWN_STORED: [AtomicBool; 3] = [
    AtomicBool::new(false),
    AtomicBool::new(false),
    AtomicBool::new(false),
];

fn key_index(key: &str) -> Option<usize> {
    MANAGED_KEYS.iter().position(|k| *k == key)
}

pub fn mark_known_stored(key: &str, stored: bool) {
    if let Some(idx) = key_index(key) {
        KNOWN_STORED[idx].store(stored, Ordering::Relaxed);
    }
}

pub fn is_known_stored(key: &str) -> bool {
    key_index(key)
        .map(|idx| KNOWN_STORED[idx].load(Ordering::Relaxed))
        .unwrap_or(false)
}

/// Logs a single warning per process run when falling back to `config.json` storage.
pub fn warn_fallback_once(reason: &str) {
    FALLBACK_WARNED.get_or_init(|| {
        logger::warn(&format!(
            "OS keyring unavailable ({reason}); keeping API keys in config.json (0600 on Unix)."
        ));
    });
}

/// Returns `true` when OS keyring access should be skipped (explicit env override or smoke-test mode).
pub fn is_disabled() -> bool {
    if logger::should_skip_os() {
        return true;
    }
    match std::env::var("BACKPAINT_DISABLE_KEYRING") {
        Ok(v) => {
            let t = v.trim();
            t == "1" || t.eq_ignore_ascii_case("true")
        }
        Err(_) => false,
    }
}

/// Trait abstracting secret storage so hydration/redaction logic is unit-testable without a daemon.
pub trait SecretStore {
    fn get(&self, key: &str) -> io::Result<Option<String>>;
    fn set(&self, key: &str, value: &str) -> io::Result<()>;
    fn delete(&self, key: &str) -> io::Result<()>;
}

/// Production secret store backed by native OS facilities.
pub struct OsSecretStore;

impl SecretStore for OsSecretStore {
    fn get(&self, key: &str) -> io::Result<Option<String>> {
        if is_disabled() {
            return Ok(None);
        }
        validate_key(key)?;
        platform::get(key)
    }

    fn set(&self, key: &str, value: &str) -> io::Result<()> {
        if is_disabled() {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "OS keyring disabled",
            ));
        }
        validate_key(key)?;
        if value.contains('\0') {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Secret contains NUL byte",
            ));
        }
        platform::set(key, value)
    }

    fn delete(&self, key: &str) -> io::Result<()> {
        if is_disabled() {
            return Ok(());
        }
        validate_key(key)?;
        platform::delete(key)
    }
}

fn validate_key(key: &str) -> io::Result<()> {
    if MANAGED_KEYS.contains(&key) {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("Unsupported secret key: {key}"),
        ))
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::SERVICE_NAME;
    use std::io::{self, Write};
    use std::process::{Command, Stdio};

    fn has_session_bus() -> bool {
        std::env::var_os("DBUS_SESSION_BUS_ADDRESS")
            .map(|v| !v.is_empty())
            .unwrap_or(false)
    }

    pub fn get(key: &str) -> io::Result<Option<String>> {
        if !has_session_bus() {
            return Ok(None);
        }
        let output = match Command::new("secret-tool")
            .args(["lookup", "service", SERVICE_NAME, "key", key])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
        {
            Ok(out) => out,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
        };
        if !output.status.success() {
            // `secret-tool lookup` exits 1 when no item matches or daemon is unavailable.
            return Ok(None);
        }
        let value = String::from_utf8(output.stdout)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let trimmed = value.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            Ok(None)
        } else {
            Ok(Some(trimmed.to_string()))
        }
    }

    pub fn set(key: &str, value: &str) -> io::Result<()> {
        if !has_session_bus() {
            return Err(io::Error::new(
                io::ErrorKind::NotConnected,
                "DBUS_SESSION_BUS_ADDRESS is unset",
            ));
        }
        let label = format!("BackPaint {key}");
        let mut child = Command::new("secret-tool")
            .args([
                "store",
                "--label",
                &label,
                "service",
                SERVICE_NAME,
                "key",
                key,
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(value.as_bytes())?;
        }
        let status = child.wait()?;
        if status.success() {
            Ok(())
        } else {
            Err(io::Error::other(format!(
                "secret-tool store exited with {status}"
            )))
        }
    }

    pub fn delete(key: &str) -> io::Result<()> {
        if !has_session_bus() {
            return Ok(());
        }
        match Command::new("secret-tool")
            .args(["clear", "service", SERVICE_NAME, "key", key])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
        {
            Ok(_) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        }
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::SERVICE_NAME;
    use std::io::{self, Write};
    use std::process::{Command, Stdio};

    fn escape_security_arg(value: &str) -> io::Result<String> {
        if value.contains(['\0', '\r', '\n']) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Secret contains control characters unsupported by Keychain CLI",
            ));
        }
        let mut escaped = String::with_capacity(value.len());
        for ch in value.chars() {
            if ch == '\\' || ch == '"' {
                escaped.push('\\');
            }
            escaped.push(ch);
        }
        Ok(escaped)
    }

    pub fn get(key: &str) -> io::Result<Option<String>> {
        let output = Command::new("security")
            .args(["find-generic-password", "-s", SERVICE_NAME, "-a", key, "-w"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()?;
        if !output.status.success() {
            return Ok(None);
        }
        let value = String::from_utf8(output.stdout)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let trimmed = value.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            Ok(None)
        } else {
            Ok(Some(trimmed.to_string()))
        }
    }

    pub fn set(key: &str, value: &str) -> io::Result<()> {
        // Feed the command through `security -i` stdin so the secret is not exposed in argv.
        let escaped = escape_security_arg(value)?;
        let line = format!(
            "add-generic-password -U -s \"{SERVICE_NAME}\" -a \"{key}\" -w \"{escaped}\"\n"
        );
        let mut child = Command::new("security")
            .arg("-i")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(line.as_bytes())?;
        }
        let output = child.wait_with_output()?;
        if output.status.success() && output.stderr.is_empty() {
            Ok(())
        } else {
            let err = String::from_utf8_lossy(&output.stderr);
            Err(io::Error::other(format!(
                "security add-generic-password failed: {}",
                err.trim()
            )))
        }
    }

    pub fn delete(key: &str) -> io::Result<()> {
        let _ = Command::new("security")
            .args(["delete-generic-password", "-s", SERVICE_NAME, "-a", key])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()?;
        Ok(())
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use crate::logger;
    use std::io;
    use std::os::windows::process::CommandExt;
    use std::path::PathBuf;
    use std::process::{Command, Stdio};

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    fn dpapi_file() -> PathBuf {
        logger::app_data_dir().join("secrets.dpapi")
    }

    const READ_SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
$file = $env:BP_SECRET_FILE
if (-not (Test-Path -LiteralPath $file)) { exit 0 }
$cipher = (Get-Content -LiteralPath $file -Raw).Trim()
if ([string]::IsNullOrEmpty($cipher)) { exit 0 }
$ss = ConvertTo-SecureString -String $cipher
$bstr = [System.Runtime.InteropServices.Marshal]::SecureStringToBSTR($ss)
try {
    $json = [System.Runtime.InteropServices.Marshal]::PtrToStringBSTR($bstr)
} finally {
    [System.Runtime.InteropServices.Marshal]::ZeroFreeBSTR($bstr)
}
if ([string]::IsNullOrEmpty($json)) { exit 0 }
$map = $json | ConvertFrom-Json
$prop = $map.PSObject.Properties[$env:BP_SECRET_KEY]
if ($null -ne $prop -and -not [string]::IsNullOrEmpty([string]$prop.Value)) {
    [Console]::Out.Write([string]$prop.Value)
}
"#;

    const WRITE_SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
$file = $env:BP_SECRET_FILE
$map = @{}
if (Test-Path -LiteralPath $file) {
    $cipher = (Get-Content -LiteralPath $file -Raw).Trim()
    if (-not [string]::IsNullOrEmpty($cipher)) {
        $ss = ConvertTo-SecureString -String $cipher
        $bstr = [System.Runtime.InteropServices.Marshal]::SecureStringToBSTR($ss)
        try {
            $json = [System.Runtime.InteropServices.Marshal]::PtrToStringBSTR($bstr)
        } finally {
            [System.Runtime.InteropServices.Marshal]::ZeroFreeBSTR($bstr)
        }
        if (-not [string]::IsNullOrEmpty($json)) {
            $parsed = $json | ConvertFrom-Json
            foreach ($p in $parsed.PSObject.Properties) {
                $map[$p.Name] = [string]$p.Value
            }
        }
    }
}
if ($env:BP_SECRET_DELETE -eq '1') {
    $null = $map.Remove($env:BP_SECRET_KEY)
} else {
    $map[$env:BP_SECRET_KEY] = $env:BP_SECRET_VALUE
}
$outJson = $map | ConvertTo-Json -Compress
$outSs = ConvertTo-SecureString -String $outJson -AsPlainText -Force
$outCipher = ConvertFrom-SecureString -SecureString $outSs
$tmp = "$file.tmp"
Set-Content -LiteralPath $tmp -Value $outCipher -NoNewline -Encoding Ascii
Move-Item -LiteralPath $tmp -Destination $file -Force
"#;

    pub fn get(key: &str) -> io::Result<Option<String>> {
        let file = dpapi_file();
        if !file.is_file() {
            return Ok(None);
        }
        let output = Command::new("powershell.exe")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", READ_SCRIPT])
            .env("BP_SECRET_FILE", file.as_os_str())
            .env("BP_SECRET_KEY", key)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .output()?;
        if !output.status.success() {
            return Err(io::Error::other(format!(
                "DPAPI secret read exited with {}",
                output.status
            )));
        }
        let value = String::from_utf8(output.stdout)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        if value.is_empty() {
            Ok(None)
        } else {
            Ok(Some(value))
        }
    }

    pub fn set(key: &str, value: &str) -> io::Result<()> {
        let file = dpapi_file();
        let status = Command::new("powershell.exe")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", WRITE_SCRIPT])
            .env("BP_SECRET_FILE", file.as_os_str())
            .env("BP_SECRET_KEY", key)
            .env("BP_SECRET_VALUE", value)
            .env("BP_SECRET_DELETE", "0")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .status()?;
        if status.success() {
            Ok(())
        } else {
            Err(io::Error::other(format!(
                "DPAPI secret write exited with {status}"
            )))
        }
    }

    pub fn delete(key: &str) -> io::Result<()> {
        let file = dpapi_file();
        if !file.is_file() {
            return Ok(());
        }
        let _ = Command::new("powershell.exe")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", WRITE_SCRIPT])
            .env("BP_SECRET_FILE", file.as_os_str())
            .env("BP_SECRET_KEY", key)
            .env("BP_SECRET_DELETE", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .status()?;
        Ok(())
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
mod platform {
    use std::io;

    pub fn get(_key: &str) -> io::Result<Option<String>> {
        Ok(None)
    }

    pub fn set(_key: &str, _value: &str) -> io::Result<()> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "No OS keyring backend for this platform",
        ))
    }

    pub fn delete(_key: &str) -> io::Result<()> {
        Ok(())
    }
}
