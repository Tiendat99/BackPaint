use super::common::{LegacyCleanupReport, TaskInfo, exe_path_str, parse_run_command};
use anyhow::{Result, anyhow};
use std::path::PathBuf;
use std::process::Command;

pub fn get_menu_command_hkcu() -> String {
    String::new()
}

#[allow(dead_code)]
pub fn get_menu_command_hklm() -> String {
    String::new()
}

pub fn find_legacy_hkcu_menus() -> Vec<String> {
    Vec::new()
}

pub fn find_legacy_hklm_menus() -> Vec<String> {
    Vec::new()
}

pub fn find_legacy_tasks() -> Vec<String> {
    Vec::new()
}

pub fn cleanup_legacy_non_elevated() -> LegacyCleanupReport {
    LegacyCleanupReport::default()
}

pub fn refresh_menu_icon_if_registered() {}

pub fn install_menu_hkcu(_label: &str) -> Result<()> {
    install_linux_desktop_entry();
    Ok(())
}

pub fn remove_menu_hkcu() -> Result<()> {
    if let Some(data_dir) = dirs::data_dir() {
        let _ = std::fs::remove_file(data_dir.join("applications/backpaint.desktop"));
    }
    Ok(())
}

pub fn cleanup_legacy_elevated() -> Result<String> {
    Err(anyhow!("Chỉ hỗ trợ trên Windows"))
}

fn linux_autostart_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("autostart/backpaint.desktop"))
}

fn linux_systemd_user_dir() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("systemd/user"))
}

fn escape_desktop_exec(exe: &str) -> String {
    let clean = exe.replace(['\r', '\n'], "");
    clean
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('$', "\\$")
        .replace('`', "\\`")
        .replace('%', "%%")
}

fn install_linux_desktop_entry() {
    if let Some(data_dir) = dirs::data_dir() {
        let apps = data_dir.join("applications");
        let _ = std::fs::create_dir_all(&apps);
        let exe = escape_desktop_exec(&exe_path_str());
        let entry = format!(
            "[Desktop Entry]\nType=Application\nName=Back Pain't\nComment=Lightweight wallpaper manager & spine savior\nExec=\"{exe}\"\nIcon=backpaint\nCategories=Utility;Graphics;\nTerminal=false\n"
        );
        let _ = std::fs::write(apps.join("backpaint.desktop"), entry);
    }
}

/// Parses systemd user unit files (`backpaint.timer` and `backpaint.service`) into a `TaskInfo`.
pub fn parse_systemd_timer_and_service(timer_content: &str, service_content: &str) -> TaskInfo {
    let mut info = TaskInfo::default();

    let mut section = "";
    for line in timer_content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        if let Some(sec) = trimmed.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            section = sec.trim();
            continue;
        }
        if !section.is_empty() && !section.eq_ignore_ascii_case("Timer") {
            continue;
        }
        if let Some(val) = trimmed.strip_prefix("OnUnitActiveSec=") {
            let v = val.trim();
            if !v.is_empty() {
                info.interval = v.to_string();
            }
        } else if let Some(val) = trimmed.strip_prefix("OnStartupSec=") {
            let v = val.trim();
            if !v.is_empty() {
                info.delay = v.to_string();
            }
        }
    }

    section = "";
    for line in service_content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        if let Some(sec) = trimmed.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            section = sec.trim();
            continue;
        }
        if !section.is_empty() && !section.eq_ignore_ascii_case("Service") {
            continue;
        }
        if let Some(val) = trimmed.strip_prefix("ExecStart=") {
            let (cmd, args) = parse_run_command(val);
            info.command = cmd;
            info.arguments = args;
        }
    }

    info.exists = !info.command.is_empty() || !info.interval.is_empty() || !info.delay.is_empty();
    info
}

fn is_systemd_timer_enabled() -> Option<bool> {
    let out = Command::new("systemctl")
        .args(["--user", "is-enabled", "backpaint.timer"])
        .output()
        .ok()?;
    let stdout = String::from_utf8_lossy(&out.stdout)
        .trim()
        .to_ascii_lowercase();
    if out.status.success()
        && matches!(
            stdout.as_str(),
            "enabled" | "enabled-runtime" | "static" | "linked"
        )
    {
        Some(true)
    } else if matches!(
        stdout.as_str(),
        "disabled" | "masked" | "masked-runtime" | "not-found" | "indirect"
    ) {
        Some(false)
    } else {
        None
    }
}

pub fn get_task_info() -> TaskInfo {
    if let Some(sysd_dir) = linux_systemd_user_dir() {
        let timer_path = sysd_dir.join("backpaint.timer");
        let service_path = sysd_dir.join("backpaint.service");
        if timer_path.exists() {
            let timer_content = std::fs::read_to_string(&timer_path).unwrap_or_default();
            let service_content = std::fs::read_to_string(&service_path).unwrap_or_default();
            let timer_info = parse_systemd_timer_and_service(&timer_content, &service_content);
            if timer_info.exists && is_systemd_timer_enabled() != Some(false) {
                return timer_info;
            }
        }
    }

    let mut info = TaskInfo::default();
    if let Some(p) = linux_autostart_path()
        && p.exists()
    {
        let content = std::fs::read_to_string(&p).unwrap_or_default();
        info.exists = true;
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with('#') {
                continue;
            }
            if let Some(val) = trimmed.strip_prefix("Exec=") {
                let (cmd, args) = parse_run_command(val);
                info.command = cmd;
                info.arguments = args;
                break;
            }
        }
    }
    info
}

fn remove_linux_systemd_timer() {
    if let Some(dir) = linux_systemd_user_dir() {
        let _ = Command::new("systemctl")
            .args(["--user", "disable", "--now", "backpaint.timer"])
            .output();
        let _ = std::fs::remove_file(dir.join("backpaint.timer"));
        let _ = std::fs::remove_file(dir.join("backpaint.service"));
    }
}

pub fn install_or_update_task(interval_minutes: i32, logon_delay_seconds: i32) -> Result<String> {
    let path = linux_autostart_path().ok_or_else(|| anyhow!("No config directory"))?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let exe = escape_desktop_exec(&exe_path_str());
    let desktop = format!(
        "[Desktop Entry]\nType=Application\nName=Back Pain't\nExec=\"{exe}\" --next\nHidden=false\nX-GNOME-Autostart-enabled=true\n"
    );
    std::fs::write(&path, desktop)?;
    install_linux_desktop_entry();

    if interval_minutes > 0
        && let Some(sysd_dir) = linux_systemd_user_dir()
    {
        std::fs::create_dir_all(&sysd_dir)?;
        let raw_exe = exe_path_str().replace(['\r', '\n'], "").replace('"', "\\\"");
        let service = format!(
            "[Unit]\nDescription=Back Pain't Wallpaper Rotation\n\n[Service]\nType=oneshot\nExecStart=\"{raw_exe}\" --next\n"
        );
        let delay = logon_delay_seconds.max(15);
        let timer = format!(
            "[Unit]\nDescription=Back Pain't Periodic Wallpaper Timer\n\n[Timer]\nOnStartupSec={delay}s\nOnUnitActiveSec={interval_minutes}min\nPersistent=true\n\n[Install]\nWantedBy=timers.target\n"
        );
        std::fs::write(sysd_dir.join("backpaint.service"), service)?;
        std::fs::write(sysd_dir.join("backpaint.timer"), timer)?;
        let _ = Command::new("systemctl")
            .args(["--user", "daemon-reload"])
            .output();
        let enable = Command::new("systemctl")
            .args(["--user", "enable", "--now", "backpaint.timer"])
            .output();
        if let Ok(o) = enable
            && o.status.success()
        {
            return Ok("Autostart and systemd user timer enabled".to_string());
        }
        crate::logger::warn("systemd --user timer could not be enabled; login autostart kept.");
    } else {
        remove_linux_systemd_timer();
    }
    Ok("Autostart desktop entry created".to_string())
}

pub fn delete_task() -> Result<String> {
    remove_linux_systemd_timer();
    if let Some(path) = linux_autostart_path() {
        let _ = std::fs::remove_file(path);
    }
    Ok("Autostart removed".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_systemd_timer_and_service_units() {
        let timer = "\
[Unit]
Description=Back Pain't Periodic Wallpaper Timer

[Timer]
# commented out
OnStartupSec=20s
OnUnitActiveSec=45min
Persistent=true

[Install]
WantedBy=timers.target
";
        let service = "\
[Unit]
Description=Back Pain't Wallpaper Rotation

[Service]
Type=oneshot
ExecStart=\"/opt/BackPaint/backpaint\" --next
";
        let info = parse_systemd_timer_and_service(timer, service);
        assert!(info.exists);
        assert_eq!(info.command, "/opt/BackPaint/backpaint");
        assert_eq!(info.arguments, "--next");
        assert_eq!(info.interval, "45min");
        assert_eq!(info.delay, "20s");
    }

    #[test]
    fn parses_empty_or_commented_systemd_units_as_nonexistent() {
        let info = parse_systemd_timer_and_service("# empty\n; comment\n", "");
        assert!(!info.exists);
        assert!(info.command.is_empty());
        assert!(info.interval.is_empty());
    }

    #[test]
    fn ignores_keys_outside_expected_systemd_sections() {
        let timer = "[Unit]\nOnUnitActiveSec=99min\n[Timer]\nOnStartupSec=15s\n";
        let service = "[Unit]\nExecStart=/wrong\n[Service]\nExecStart=/usr/bin/backpaint --next\n";
        let info = parse_systemd_timer_and_service(timer, service);
        assert!(info.exists);
        assert!(info.interval.is_empty());
        assert_eq!(info.delay, "15s");
        assert_eq!(info.command, "/usr/bin/backpaint");
        assert_eq!(info.arguments, "--next");
    }
}
