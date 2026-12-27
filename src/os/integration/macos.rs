use super::common::{LegacyCleanupReport, TaskInfo, exe_path_str, xml_escape};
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
    Ok(())
}

pub fn remove_menu_hkcu() -> Result<()> {
    Ok(())
}

pub fn cleanup_legacy_elevated() -> Result<String> {
    Err(anyhow!("Chỉ hỗ trợ trên Windows"))
}

fn macos_plist_path() -> Option<PathBuf> {
    dirs::home_dir().map(|h| h.join("Library/LaunchAgents/com.backpaint.app.plist"))
}

pub fn get_task_info() -> TaskInfo {
    let mut info = TaskInfo::default();
    if let Some(p) = macos_plist_path()
        && p.exists()
    {
        let xml = std::fs::read_to_string(&p).unwrap_or_default();
        info.exists = true;
        // Parse first <string> inside ProgramArguments array.
        if let Some(pa_idx) = xml.find("<key>ProgramArguments</key>") {
            let rest = &xml[pa_idx..];
            if let Some(arr_start) = rest.find("<array>") {
                let arr = &rest[arr_start + 7..];
                let arr_end = arr.find("</array>").unwrap_or(arr.len());
                let slice = &arr[..arr_end];
                let mut strings = Vec::new();
                let mut cur = slice;
                while let Some(s) = cur.find("<string>") {
                    let after = &cur[s + 8..];
                    if let Some(e) = after.find("</string>") {
                        strings.push(after[..e].trim().to_string());
                        cur = &after[e + 9..];
                    } else {
                        break;
                    }
                }
                if let Some(first) = strings.first() {
                    info.command = first
                        .replace("&amp;", "&")
                        .replace("&lt;", "<")
                        .replace("&gt;", ">")
                        .replace("&quot;", "\"")
                        .replace("&apos;", "'");
                }
                if strings.len() > 1 {
                    info.arguments = strings[1..].join(" ");
                }
            }
        }
    }
    info
}

pub fn install_or_update_task(interval_minutes: i32, _logon_delay_seconds: i32) -> Result<String> {
    let path = macos_plist_path().ok_or_else(|| anyhow!("No home directory"))?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let exe = xml_escape(&exe_path_str());
    let interval_xml = if interval_minutes > 0 {
        let secs = (interval_minutes as i64).saturating_mul(60);
        format!("  <key>StartInterval</key>\n  <integer>{secs}</integer>\n")
    } else {
        String::new()
    };
    let plist = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n<dict>\n\
  <key>Label</key><string>com.backpaint.app</string>\n\
  <key>ProgramArguments</key>\n  <array>\n    <string>{exe}</string>\n    <string>--next</string>\n  </array>\n  <key>RunAtLoad</key><true/>\n\
{interval_xml}</dict>\n</plist>\n"
    );
    let path_str = path.to_string_lossy().to_string();
    let uid = Command::new("id")
        .arg("-u")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    let domain = format!("gui/{uid}");

    // Prefer modern launchctl bootout/bootstrap; fall back to unload/load if unavailable.
    if !uid.is_empty() {
        let _ = Command::new("launchctl")
            .args(["bootout", &domain, &path_str])
            .output();
    } else {
        let _ = Command::new("launchctl")
            .args(["unload", "-w", &path_str])
            .output();
    }
    std::fs::write(&path, plist)?;
    let load_out = if !uid.is_empty() {
        Command::new("launchctl")
            .args(["bootstrap", &domain, &path_str])
            .output()
    } else {
        Command::new("launchctl")
            .args(["load", "-w", &path_str])
            .output()
    };
    if let Ok(o) = load_out
        && !o.status.success()
    {
        crate::logger::warn(&format!(
            "launchctl load failed: {}",
            String::from_utf8_lossy(&o.stderr).trim()
        ));
    }
    Ok("LaunchAgent installed".to_string())
}

pub fn delete_task() -> Result<String> {
    if let Some(path) = macos_plist_path() {
        let path_str = path.to_string_lossy().to_string();
        let uid = Command::new("id")
            .arg("-u")
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_default();
        if !uid.is_empty() {
            let _ = Command::new("launchctl")
                .args(["bootout", &format!("gui/{uid}"), &path_str])
                .output();
        } else {
            let _ = Command::new("launchctl")
                .args(["unload", "-w", &path_str])
                .output();
        }
        let _ = std::fs::remove_file(path);
    }
    Ok("LaunchAgent removed".to_string())
}
