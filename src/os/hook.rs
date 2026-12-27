use crate::logger;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Runs an optional user-configured post-change hook script hidden with a 30s timeout.
pub fn run_post_change_hook(
    script_path: &str,
    wallpaper_path: &Path,
    source_label: &str,
    resolution: &str,
    accent_hex: &str,
) -> Option<String> {
    let trimmed = script_path.trim();
    if trimmed.is_empty() || logger::should_skip_os() {
        return None;
    }
    let path = Path::new(trimmed);
    if !path.is_file() {
        let msg = format!("Hook script không tồn tại: {trimmed}");
        logger::warn(&msg);
        return Some(msg);
    }

    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    #[cfg(target_os = "windows")]
    let mut cmd = if ext == "ps1" {
        let mut c = Command::new("powershell.exe");
        c.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", trimmed]);
        c
    } else if ext == "bat" || ext == "cmd" {
        let mut c = Command::new("cmd.exe");
        c.args(["/S", "/C", trimmed]);
        c
    } else if ext == "sh" {
        let mut c = Command::new("sh");
        c.arg(trimmed);
        c
    } else {
        Command::new(trimmed)
    };

    #[cfg(not(target_os = "windows"))]
    let mut cmd = if ext == "sh" {
        let mut c = Command::new("sh");
        c.arg(trimmed);
        c
    } else {
        Command::new(trimmed)
    };

    cmd.env("WP_PATH", wallpaper_path.to_string_lossy().as_ref())
        .env("WP_SOURCE", source_label)
        .env("WP_RESOLUTION", resolution)
        .env("WP_HEX_ACCENT", accent_hex)
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            let msg = format!("Không chạy được hook script: {e}");
            logger::warn(&msg);
            return Some(msg);
        }
    };

    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if !status.success() {
                    let msg = format!("Hook script thoát với mã {status}");
                    logger::warn(&msg);
                    return Some(msg);
                }
                return None;
            }
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    let msg = "Hook script timeout (30s).".to_string();
                    logger::warn(&msg);
                    return Some(msg);
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(e) => {
                let msg = format!("Hook wait error: {e}");
                logger::warn(&msg);
                return Some(msg);
            }
        }
    }
}
