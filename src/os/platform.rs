use std::path::Path;
use std::process::Command;

/// Name of the single portable standalone release archive for the current platform.
pub fn platform_zip_asset() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "BackPaint-win64.zip"
    }
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        "BackPaint-macos-arm64.zip"
    }
    #[cfg(all(target_os = "macos", not(target_arch = "aarch64")))]
    {
        "BackPaint-macos-x64.zip"
    }
    #[cfg(target_os = "linux")]
    {
        "BackPaint-linux-x64.zip"
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        "BackPaint-win64.zip"
    }
}

/// Returns true if the current desktop session is Wayland (Linux).
#[cfg(target_os = "linux")]
#[allow(dead_code)]
pub fn is_wayland() -> bool {
    std::env::var("XDG_SESSION_TYPE")
        .map(|s| s.eq_ignore_ascii_case("wayland"))
        .unwrap_or(false)
        || std::env::var("WAYLAND_DISPLAY").is_ok()
}

/// Open an external HTTPS/HTTP URL in the user's default browser.
pub fn open_url(url: &str) {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return;
    }
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        use windows::core::{HSTRING, w};

        let h_url = HSTRING::from(url);
        unsafe {
            let _ = ShellExecuteW(None, w!("open"), &h_url, None, None, SW_SHOWNORMAL);
        }
    }
    #[cfg(target_os = "macos")]
    {
        spawn_detached(Command::new("open").arg(url));
    }
    #[cfg(target_os = "linux")]
    {
        spawn_detached(Command::new("xdg-open").arg(url));
    }
}

/// Reveal a file inside the OS file manager (Explorer / Finder / xdg-open parent).
pub fn reveal_file(path: &Path) {
    if !path.exists() {
        return;
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let _ = Command::new("explorer.exe")
            .raw_arg(format!("/select,\"{}\"", path.display()))
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        spawn_detached(Command::new("open").args(["-R"]).arg(path));
    }
    #[cfg(target_os = "linux")]
    {
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        spawn_detached(Command::new("xdg-open").arg(parent));
    }
}

/// Open a directory in the OS file manager.
pub fn open_directory(dir: &Path) {
    #[cfg(target_os = "windows")]
    {
        let _ = Command::new("explorer.exe").arg(dir).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        spawn_detached(Command::new("open").arg(dir));
    }
    #[cfg(target_os = "linux")]
    {
        spawn_detached(Command::new("xdg-open").arg(dir));
    }
}

/// Open a text/log file with the default OS viewer.
pub fn open_file(path: &Path) {
    if !path.exists() {
        return;
    }
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        use windows::core::{HSTRING, w};

        let h_path = HSTRING::from(path.as_os_str());
        unsafe {
            let _ = ShellExecuteW(None, w!("open"), &h_path, None, None, SW_SHOWNORMAL);
        }
    }
    #[cfg(target_os = "macos")]
    {
        spawn_detached(Command::new("open").arg(path));
    }
    #[cfg(target_os = "linux")]
    {
        spawn_detached(Command::new("xdg-open").arg(path));
    }
}

/// Encode a filesystem path as a proper RFC 8089 `file://` URI, percent-encoding
/// spaces, `#`, `?`, `%`, and non-ASCII characters while preserving `/` separators.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn path_to_file_uri(path: &Path) -> String {
    let raw = path.to_string_lossy();
    let encoded: String = raw
        .split('/')
        .map(|seg| urlencoding::encode(seg).into_owned())
        .collect::<Vec<_>>()
        .join("/");
    if encoded.starts_with('/') {
        format!("file://{encoded}")
    } else {
        format!("file:///{encoded}")
    }
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn spawn_detached(cmd: &mut Command) {
    if let Ok(mut child) = cmd.spawn() {
        std::thread::spawn(move || {
            let _ = child.wait();
        });
    }
}
