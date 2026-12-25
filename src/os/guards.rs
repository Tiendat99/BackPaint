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
            reason: Some(format!("Tạm dừng vì pin yếu ({pct}% ≤ {}%).", cfg.low_battery_percent)),
        };
    }

    if cfg.pause_on_fullscreen && is_fullscreen_active() {
        return PauseStatus {
            paused: true,
            reason: Some("Tạm dừng vì đang chạy ứng dụng/game toàn màn hình.".to_string()),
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
        if GetSystemPowerStatus(&mut status).is_ok() {
            // ACLineStatus == 0 means offline (on battery); 255 means no battery/unknown.
            if status.ACLineStatus == 0
                && status.BatteryLifePercent <= 100
                && status.BatteryLifePercent <= threshold
            {
                return Some(status.BatteryLifePercent);
            }
        }
    }
    None
}

#[cfg(not(target_os = "windows"))]
pub fn low_battery_percent_if_discharging(_threshold: u8) -> Option<u8> {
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

#[cfg(not(target_os = "windows"))]
pub fn is_fullscreen_active() -> bool {
    false
}
