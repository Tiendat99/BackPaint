use crate::config::AppConfig;
use crate::i18n::{Lang, funny_reminders};
use crate::os::guards;

/// Category of anti-Back-Pain reminder, mapped to an animated GIF/sticker
/// in `assets/stickers/<kind>.gif`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReminderKind {
    Posture,
    Stretch,
    Water,
    Bathroom,
    Eyes,
}

impl ReminderKind {
    pub fn sticker_filename(self) -> &'static str {
        match self {
            Self::Posture => "posture.gif",
            Self::Stretch => "stretch.gif",
            Self::Water => "water.gif",
            Self::Bathroom => "bathroom.gif",
            Self::Eyes => "eyes.gif",
        }
    }

    pub fn message(self, lang: Lang) -> &'static str {
        let list = funny_reminders(lang);
        let idx = match self {
            Self::Posture => 0,
            Self::Stretch => 1,
            Self::Water => 2,
            Self::Bathroom => 3,
            Self::Eyes => 5,
        };
        list.get(idx).copied().unwrap_or(list[0])
    }

    pub fn random() -> Self {
        const ALL: [ReminderKind; 5] = [
            ReminderKind::Posture,
            ReminderKind::Stretch,
            ReminderKind::Water,
            ReminderKind::Bathroom,
            ReminderKind::Eyes,
        ];
        let idx = (rand::random::<u64>() as usize) % ALL.len();
        ALL[idx]
    }
}

/// A scheduled non-intrusive corner reminder payload.
#[derive(Debug, Clone)]
pub struct ReminderPopup {
    pub kind: ReminderKind,
    pub message: &'static str,
    pub sticker_file: &'static str,
    pub duration_secs: u64,
}

impl ReminderPopup {
    pub fn new(kind: ReminderKind, lang: Lang) -> Self {
        Self {
            kind,
            message: kind.message(lang),
            sticker_file: kind.sticker_filename(),
            duration_secs: 8,
        }
    }
}

/// Returns `true` only when reminders are enabled and the user is NOT in a
/// fullscreen/D3D game or presentation (so hardcore gaming is never impacted).
pub fn can_show_reminder(cfg: &AppConfig) -> bool {
    if !cfg.reminder_enabled || cfg.reminder_interval_minutes == 0 {
        return false;
    }
    !guards::is_fullscreen_active()
}

/// Returns `true` when enough time has elapsed to show a reminder.
pub fn should_fire_reminder(elapsed_minutes: u32, cfg: &AppConfig) -> bool {
    can_show_reminder(cfg) && elapsed_minutes >= cfg.reminder_interval_minutes
}

/// Extended Win32 styles required so the corner overlay NEVER steals focus,
/// NEVER appears in Alt-Tab, and lets mouse clicks pass straight through.
#[cfg(target_os = "windows")]
pub const OVERLAY_EX_STYLE: u32 = {
    use windows::Win32::UI::WindowsAndMessaging::{
        WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
    };
    WS_EX_LAYERED.0
        | WS_EX_TRANSPARENT.0
        | WS_EX_TOPMOST.0
        | WS_EX_TOOLWINDOW.0
        | WS_EX_NOACTIVATE.0
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_or_zero_interval_never_fires() {
        let mut cfg = AppConfig::default();
        cfg.reminder_enabled = false;
        assert!(!should_fire_reminder(120, &cfg));

        cfg.reminder_enabled = true;
        cfg.reminder_interval_minutes = 0;
        assert!(!should_fire_reminder(120, &cfg));
    }

    #[test]
    fn fires_only_after_interval() {
        let mut cfg = AppConfig::default();
        cfg.reminder_enabled = true;
        cfg.reminder_interval_minutes = 45;
        assert!(!should_fire_reminder(44, &cfg));
        assert!(should_fire_reminder(45, &cfg));
    }

    #[test]
    fn sticker_filenames_are_gifs() {
        for kind in [
            ReminderKind::Posture,
            ReminderKind::Stretch,
            ReminderKind::Water,
            ReminderKind::Bathroom,
            ReminderKind::Eyes,
        ] {
            assert!(kind.sticker_filename().ends_with(".gif"));
            assert!(!kind.message(Lang::Vi).is_empty());
            assert!(!kind.message(Lang::En).is_empty());
        }
    }
}
