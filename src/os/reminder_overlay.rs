use crate::config::{APP_DISPLAY_NAME, AppConfig};
use crate::i18n::{Lang, funny_reminders};
use crate::logger;
use crate::os::guards;
use std::path::PathBuf;

/// Category of anti-Back-Pain reminder, mapped to an animated GIF/PNG sticker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReminderKind {
    Posture,
    Stretch,
    Water,
    Bathroom,
    Eyes,
}

impl ReminderKind {
    pub fn key(self) -> &'static str {
        match self {
            Self::Posture => "posture",
            Self::Stretch => "stretch",
            Self::Water => "water",
            Self::Bathroom => "bathroom",
            Self::Eyes => "eyes",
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

    pub fn gif_bytes(self) -> &'static [u8] {
        match self {
            Self::Posture => include_bytes!("../../assets/stickers/posture.gif"),
            Self::Stretch => include_bytes!("../../assets/stickers/stretch.gif"),
            Self::Water => include_bytes!("../../assets/stickers/water.gif"),
            Self::Bathroom => include_bytes!("../../assets/stickers/bathroom.gif"),
            Self::Eyes => include_bytes!("../../assets/stickers/eyes.gif"),
        }
    }

    pub fn png_bytes(self) -> &'static [u8] {
        match self {
            Self::Posture => include_bytes!("../../assets/stickers/posture.png"),
            Self::Stretch => include_bytes!("../../assets/stickers/stretch.png"),
            Self::Water => include_bytes!("../../assets/stickers/water.png"),
            Self::Bathroom => include_bytes!("../../assets/stickers/bathroom.png"),
            Self::Eyes => include_bytes!("../../assets/stickers/eyes.png"),
        }
    }
}

/// A scheduled non-intrusive corner reminder payload.
#[derive(Debug, Clone)]
pub struct ReminderPopup {
    pub message: &'static str,
    pub gif_path: PathBuf,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub png_path: PathBuf,
    pub duration_secs: u64,
}

impl ReminderPopup {
    pub fn new(kind: ReminderKind, lang: Lang) -> Self {
        let (gif_path, png_path) = ensure_sticker_files(kind);
        Self {
            message: kind.message(lang),
            gif_path,
            png_path,
            duration_secs: 8,
        }
    }
}

fn write_if_changed(path: &PathBuf, bytes: &[u8]) {
    let needs_write = match std::fs::read(path) {
        Ok(existing) => existing != bytes,
        Err(_) => true,
    };
    if needs_write {
        let _ = std::fs::write(path, bytes);
    }
}

/// Extract embedded sticker GIF/PNG into app data dir (updating stale copies automatically).
pub fn ensure_sticker_files(kind: ReminderKind) -> (PathBuf, PathBuf) {
    let dir = logger::ensure_dir(&logger::app_data_dir().join("stickers"));
    let gif_path = dir.join(format!("{}.gif", kind.key()));
    let png_path = dir.join(format!("{}.png", kind.key()));
    write_if_changed(&gif_path, kind.gif_bytes());
    write_if_changed(&png_path, kind.png_bytes());
    (gif_path, png_path)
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

/// Show a non-intrusive native corner notification/toast (CLI fallback when GUI isn't running).
/// Never steals focus, never interrupts fullscreen games.
pub fn show_native_reminder(popup: &ReminderPopup) {
    if logger::should_skip_os() || guards::is_fullscreen_active() {
        return;
    }

    #[cfg(target_os = "windows")]
    {
        spawn_windows_corner_toast(popup.message.to_string(), popup.duration_secs);
    }

    #[cfg(target_os = "macos")]
    {
        let msg = popup.message.replace('"', "\\\"");
        let title = APP_DISPLAY_NAME.replace('\'', "'\\''");
        let script = format!("display notification \"{msg}\" with title \"{title}\"");
        let _ = std::process::Command::new("osascript")
            .args(["-e", &script])
            .spawn();
    }

    #[cfg(target_os = "linux")]
    {
        let icon = popup.png_path.to_string_lossy().to_string();
        let ms = (popup.duration_secs * 1000).to_string();
        let _ = std::process::Command::new("notify-send")
            .args([
                "-a",
                APP_DISPLAY_NAME,
                "-t",
                &ms,
                "-i",
                &icon,
                APP_DISPLAY_NAME,
                popup.message,
            ])
            .spawn();
    }
}

/// Spawns a click-through, non-activating, topmost Win32 corner popup that never
/// steals focus, never appears in Alt-Tab, and auto-dismisses cleanly.
#[cfg(target_os = "windows")]
fn spawn_windows_corner_toast(message: String, duration_secs: u64) {
    std::thread::spawn(move || {
        use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
        use windows::Win32::Graphics::Gdi::{
            CreateSolidBrush, DT_LEFT, DT_WORDBREAK, DeleteObject, DrawTextW, FillRect, ReleaseDC,
            SetBkMode, SetTextColor, TRANSPARENT, GetDC,
        };
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
            GetSystemMetrics, LWA_ALPHA, MSG, PostQuitMessage, RegisterClassW, SM_CXSCREEN,
            SM_CYSCREEN, SW_SHOWNOACTIVATE, SetLayeredWindowAttributes, SetTimer, ShowWindow,
            TranslateMessage, WM_DESTROY, WM_ERASEBKGND, WM_TIMER, WNDCLASSW,
            WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
            WS_POPUP,
        };
        use windows::core::{PCWSTR, w};

        unsafe extern "system" fn wnd_proc(
            hwnd: HWND,
            msg: u32,
            wparam: WPARAM,
            lparam: LPARAM,
        ) -> LRESULT {
            match msg {
                WM_ERASEBKGND => LRESULT(1),
                WM_TIMER => {
                    unsafe {
                        let _ = DestroyWindow(hwnd);
                    }
                    LRESULT(0)
                }
                WM_DESTROY => {
                    unsafe {
                        PostQuitMessage(0);
                    }
                    LRESULT(0)
                }
                _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
            }
        }

        unsafe {
            let class_name = w!("BackPaintReminderToast");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(wnd_proc),
                lpszClassName: class_name,
                ..Default::default()
            };
            let _ = RegisterClassW(&wc);

            let sw = GetSystemMetrics(SM_CXSCREEN).max(800);
            let sh = GetSystemMetrics(SM_CYSCREEN).max(600);
            let w_px = 340i32;
            let h_px = 78i32;
            let x = sw - w_px - 20;
            let y = sh - h_px - 60;

            let title_w: Vec<u16> = format!("{APP_DISPLAY_NAME}: {message}")
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();

            let ex_style = WS_EX_LAYERED
                | WS_EX_TRANSPARENT
                | WS_EX_TOPMOST
                | WS_EX_TOOLWINDOW
                | WS_EX_NOACTIVATE;

            let Ok(hwnd) = CreateWindowExW(
                ex_style,
                class_name,
                PCWSTR(title_w.as_ptr()),
                WS_POPUP,
                x,
                y,
                w_px,
                h_px,
                None,
                None,
                None,
                None,
            ) else {
                return;
            };
            if hwnd.0.is_null() {
                return;
            }
            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 235, LWA_ALPHA);
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);

            let hdc = GetDC(Some(hwnd));
            if !hdc.0.is_null() {
                let bg = CreateSolidBrush(COLORREF(0x003B_291E)); // BGR for #1e293b
                let full = RECT {
                    left: 0,
                    top: 0,
                    right: w_px,
                    bottom: h_px,
                };
                FillRect(hdc, &full, bg);
                let _ = DeleteObject(bg.into());

                let bar = CreateSolidBrush(COLORREF(0x000B_9EF5)); // BGR for #f59e0b
                let bar_rect = RECT {
                    left: 0,
                    top: 0,
                    right: 6,
                    bottom: h_px,
                };
                FillRect(hdc, &bar_rect, bar);
                let _ = DeleteObject(bar.into());

                SetBkMode(hdc, TRANSPARENT);
                SetTextColor(hdc, COLORREF(0x00FF_FFFF));
                let mut text_rect = RECT {
                    left: 16,
                    top: 10,
                    right: w_px - 14,
                    bottom: h_px - 10,
                };
                let mut buf: Vec<u16> = format!("BACK PAIN'T CHECK\n{message}")
                    .encode_utf16()
                    .collect();
                DrawTextW(hdc, &mut buf, &mut text_rect, DT_LEFT | DT_WORDBREAK);
                ReleaseDC(Some(hwnd), hdc);
            }

            SetTimer(Some(hwnd), 1, (duration_secs as u32) * 1000, None);
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_or_zero_interval_never_fires() {
        let cfg_off = AppConfig {
            reminder_enabled: false,
            ..Default::default()
        };
        assert!(!should_fire_reminder(120, &cfg_off));

        let cfg_zero = AppConfig {
            reminder_enabled: true,
            reminder_interval_minutes: 0,
            ..Default::default()
        };
        assert!(!should_fire_reminder(120, &cfg_zero));
    }

    #[test]
    fn fires_only_after_interval() {
        let cfg = AppConfig {
            reminder_enabled: true,
            reminder_interval_minutes: 45,
            ..Default::default()
        };
        assert!(!should_fire_reminder(44, &cfg));
        assert!(should_fire_reminder(45, &cfg));
    }

    #[test]
    fn all_stickers_embedded_and_non_empty() {
        for kind in [
            ReminderKind::Posture,
            ReminderKind::Stretch,
            ReminderKind::Water,
            ReminderKind::Bathroom,
            ReminderKind::Eyes,
        ] {
            assert!(!kind.gif_bytes().is_empty());
            assert!(!kind.png_bytes().is_empty());
            assert!(!kind.message(Lang::Vi).is_empty());
            assert!(!kind.message(Lang::En).is_empty());
        }
    }
}
