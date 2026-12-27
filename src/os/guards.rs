use crate::config::AppConfig;
use crate::logger;

#[derive(Debug, Clone)]
pub struct PauseStatus {
    pub paused: bool,
    pub reason: Option<String>,
}

pub fn check_smart_pause(cfg: &AppConfig) -> PauseStatus {
    if logger::should_skip_os() {
        return PauseStatus {
            paused: false,
            reason: None,
        };
    }

    if cfg.pause_on_battery_low
        && let Some(pct) = low_battery_percent_if_discharging(cfg.low_battery_percent)
    {
        return PauseStatus {
            paused: true,
            reason: Some(format!("Low battery ({pct}% ≤ {}%)", cfg.low_battery_percent)),
        };
    }

    if cfg.pause_on_fullscreen && is_fullscreen_active() {
        return PauseStatus {
            paused: true,
            reason: Some("Paused for fullscreen app / game.".to_string()),
        };
    }

    PauseStatus {
        paused: false,
        reason: None,
    }
}

#[cfg(target_os = "windows")]
pub fn low_battery_percent_if_discharging(threshold: u8) -> Option<u8> {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

    unsafe {
        let mut status = SYSTEM_POWER_STATUS::default();
        if GetSystemPowerStatus(&mut status).is_ok()
            && status.ACLineStatus == 0
            && status.BatteryLifePercent <= 100
            && status.BatteryLifePercent <= threshold
        {
            return Some(status.BatteryLifePercent);
        }
    }
    None
}

#[cfg(target_os = "macos")]
pub fn low_battery_percent_if_discharging(threshold: u8) -> Option<u8> {
    let out = std::process::Command::new("pmset")
        .args(["-g", "batt"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let txt = String::from_utf8_lossy(&out.stdout);
    if !txt.contains("Battery Power") && !txt.contains("discharging") {
        return None;
    }
    for tok in txt.split_whitespace() {
        if let Some(pct_str) = tok.strip_suffix("%;").or_else(|| tok.strip_suffix('%'))
            && let Ok(pct) = pct_str.parse::<u8>()
            && pct <= threshold
        {
            return Some(pct);
        }
    }
    None
}

#[cfg(target_os = "linux")]
pub fn low_battery_percent_if_discharging(threshold: u8) -> Option<u8> {
    let entries = std::fs::read_dir("/sys/class/power_supply").ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if !name.starts_with("BAT") {
            continue;
        }
        let status = std::fs::read_to_string(p.join("status")).unwrap_or_default();
        if !status.trim().eq_ignore_ascii_case("discharging") {
            continue;
        }
        if let Ok(cap) = std::fs::read_to_string(p.join("capacity"))
            && let Ok(pct) = cap.trim().parse::<u8>()
            && pct <= threshold
        {
            return Some(pct);
        }
    }
    None
}

#[cfg(target_os = "windows")]
pub fn is_fullscreen_active() -> bool {
    use windows::Win32::UI::Shell::{
        QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
        SHQueryUserNotificationState,
    };

    unsafe {
        if let Ok(state) = SHQueryUserNotificationState() {
            return state == QUNS_BUSY
                || state == QUNS_RUNNING_D3D_FULL_SCREEN
                || state == QUNS_PRESENTATION_MODE;
        }
    }
    false
}

#[cfg(target_os = "macos")]
pub fn is_fullscreen_active() -> bool {
    // Query macOS frontmost window fullscreen attribute via System Events (safe no-op if denied).
    let out = std::process::Command::new("osascript")
        .args([
            "-e",
            "try\ntell application \"System Events\" to get value of attribute \"AXFullScreen\" of front window of first application process whose frontmost is true\non error\nreturn false\nend try",
        ])
        .output();
    out.ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

#[cfg(target_os = "linux")]
pub fn is_fullscreen_active() -> bool {
    // Hyprland (Wayland)
    if std::env::var("HYPRLAND_INSTANCE_SIGNATURE").is_ok()
        && let Ok(out) = std::process::Command::new("hyprctl")
            .args(["activewindow", "-j"])
            .output()
        && out.status.success()
        && let Ok(val) = serde_json::from_slice::<serde_json::Value>(&out.stdout)
        && val
            .get("fullscreen")
            .and_then(|v| v.as_u64().or_else(|| v.as_bool().map(u64::from)))
            .is_some_and(|fs| fs > 0)
    {
        return true;
    }

    // Sway (Wayland)
    if std::env::var("SWAYSOCK").is_ok()
        && let Ok(out) = std::process::Command::new("swaymsg")
            .args(["-t", "get_tree"])
            .output()
        && out.status.success()
        && let Ok(tree) = serde_json::from_slice::<serde_json::Value>(&out.stdout)
        && sway_tree_has_focused_fullscreen(&tree)
    {
        return true;
    }

    // X11 fallback via _NET_WM_STATE_FULLSCREEN on the active window.
    let Ok(win_out) = std::process::Command::new("xprop")
        .args(["-root", "_NET_ACTIVE_WINDOW"])
        .output()
    else {
        return false;
    };
    if !win_out.status.success() {
        return false;
    }
    let txt = String::from_utf8_lossy(&win_out.stdout);
    let Some(win_id) = txt.split_whitespace().last() else {
        return false;
    };
    if !win_id.starts_with("0x") || win_id == "0x0" {
        return false;
    }
    let Ok(state_out) = std::process::Command::new("xprop")
        .args(["-id", win_id, "_NET_WM_STATE"])
        .output()
    else {
        return false;
    };
    state_out.status.success()
        && String::from_utf8_lossy(&state_out.stdout).contains("_NET_WM_STATE_FULLSCREEN")
}

#[cfg(target_os = "linux")]
fn sway_tree_has_focused_fullscreen(node: &serde_json::Value) -> bool {
    let focused = node.get("focused").and_then(|v| v.as_bool()).unwrap_or(false);
    let fs_mode = node
        .get("fullscreen_mode")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    if focused && fs_mode > 0 {
        return true;
    }
    for key in ["nodes", "floating_nodes"] {
        if let Some(children) = node.get(key).and_then(|v| v.as_array())
            && children.iter().any(sway_tree_has_focused_fullscreen)
        {
            return true;
        }
    }
    false
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn detects_focused_fullscreen_in_sway_tree() {
        let fs_tree = serde_json::json!({
            "nodes": [
                { "focused": false, "fullscreen_mode": 1 },
                { "focused": true, "fullscreen_mode": 1 }
            ]
        });
        assert!(sway_tree_has_focused_fullscreen(&fs_tree));

        let non_fs_tree = serde_json::json!({
            "nodes": [
                { "focused": false, "fullscreen_mode": 1 },
                { "focused": true, "fullscreen_mode": 0 }
            ]
        });
        assert!(!sway_tree_has_focused_fullscreen(&non_fs_tree));
    }
}
