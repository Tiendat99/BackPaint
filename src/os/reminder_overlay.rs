use crate::config::AppConfig;
#[cfg(not(target_os = "windows"))]
use crate::config::APP_DISPLAY_NAME;
use crate::i18n::{Lang, funny_reminders};
use crate::logger;
use crate::os::guards;
use std::path::{Path, PathBuf};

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
            // Mix both posture reminders (0 and 4) so all 6 messages are reachable.
            Self::Posture => {
                if rand::random::<bool>() {
                    0
                } else {
                    4
                }
            }
            Self::Stretch => 1,
            Self::Water => 2,
            Self::Bathroom => 3,
            Self::Eyes => 5,
        };
        list.get(idx)
            .or_else(|| list.first())
            .copied()
            .unwrap_or("Time for a quick stretch!")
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

fn write_if_changed(path: &Path, bytes: &[u8]) {
    let needs_write = match std::fs::read(path) {
        Ok(existing) => existing != bytes,
        Err(_) => true,
    };
    if needs_write {
        let _ = crate::config::atomic_write_bytes(path, bytes);
    }
}

fn sticker_cache_slot(kind: ReminderKind) -> &'static std::sync::OnceLock<(PathBuf, PathBuf)> {
    use std::sync::OnceLock;
    static POSTURE: OnceLock<(PathBuf, PathBuf)> = OnceLock::new();
    static STRETCH: OnceLock<(PathBuf, PathBuf)> = OnceLock::new();
    static WATER: OnceLock<(PathBuf, PathBuf)> = OnceLock::new();
    static BATHROOM: OnceLock<(PathBuf, PathBuf)> = OnceLock::new();
    static EYES: OnceLock<(PathBuf, PathBuf)> = OnceLock::new();
    match kind {
        ReminderKind::Posture => &POSTURE,
        ReminderKind::Stretch => &STRETCH,
        ReminderKind::Water => &WATER,
        ReminderKind::Bathroom => &BATHROOM,
        ReminderKind::Eyes => &EYES,
    }
}

/// Extract embedded sticker GIF/PNG into app data dir once per process (updating stale copies).
pub fn ensure_sticker_files(kind: ReminderKind) -> (PathBuf, PathBuf) {
    sticker_cache_slot(kind)
        .get_or_init(|| {
            let dir = logger::ensure_dir(&logger::app_data_dir().join("stickers"));
            let gif_path = dir.join(format!("{}.gif", kind.key()));
            let png_path = dir.join(format!("{}.png", kind.key()));
            write_if_changed(&gif_path, kind.gif_bytes());
            write_if_changed(&png_path, kind.png_bytes());
            (gif_path, png_path)
        })
        .clone()
}

/// Returns `true` only when reminders are enabled and the user is NOT in a
/// fullscreen/D3D game or presentation (so hardcore gaming is never impacted).
#[allow(dead_code)]
pub fn can_show_reminder(cfg: &AppConfig) -> bool {
    if !cfg.reminder_enabled || cfg.reminder_interval_minutes == 0 {
        return false;
    }
    !guards::is_fullscreen_active()
}

/// Returns `true` when enough time has elapsed to show a reminder.
#[cfg_attr(not(test), allow(dead_code))]
pub fn should_fire_reminder(elapsed_minutes: u32, cfg: &AppConfig) -> bool {
    if !cfg.reminder_enabled || cfg.reminder_interval_minutes == 0 {
        return false;
    }
    elapsed_minutes >= cfg.reminder_interval_minutes && !guards::is_fullscreen_active()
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
        let mut cmd = std::process::Command::new("osascript");
        cmd.args([
            "-e",
            "on run argv",
            "-e",
            "display notification (item 1 of argv) with title (item 2 of argv)",
            "-e",
            "end run",
            popup.message,
            APP_DISPLAY_NAME,
        ]);
        crate::os::platform::spawn_detached(&mut cmd);
    }

    #[cfg(target_os = "linux")]
    {
        let icon = popup.png_path.to_string_lossy().to_string();
        let ms = (popup.duration_secs * 1000).to_string();
        let mut cmd = std::process::Command::new("notify-send");
        cmd.args([
            "-a",
            APP_DISPLAY_NAME,
            "-t",
            &ms,
            "-i",
            &icon,
            "--",
            APP_DISPLAY_NAME,
            popup.message,
        ]);
        crate::os::platform::spawn_detached(&mut cmd);
    }
}

/// Spawns a click-through, non-activating, topmost Win32 corner popup that never
/// steals focus, never appears in Alt-Tab, and auto-dismisses cleanly.
#[cfg(target_os = "windows")]
fn spawn_windows_corner_toast(message: String, duration_secs: u64) {
    std::thread::spawn(move || {
        use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
        use windows::Win32::Graphics::Gdi::{
            BeginPaint, CLIP_DEFAULT_PRECIS, CreateFontW, CreateSolidBrush, DEFAULT_CHARSET,
            DEFAULT_PITCH, DEFAULT_QUALITY, DT_LEFT, DT_WORDBREAK, DeleteObject, DrawTextW,
            EndPaint, FW_MEDIUM, FillRect, OUT_DEFAULT_PRECIS, PAINTSTRUCT, SelectObject,
            SetBkMode, SetTextColor, TRANSPARENT,
        };
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect,
            GetMessageW, GetSystemMetrics, GetWindowTextLengthW, GetWindowTextW, LWA_ALPHA, MSG,
            PostQuitMessage, RegisterClassW, SM_CXSCREEN, SM_CYSCREEN, SW_SHOWNOACTIVATE,
            SetLayeredWindowAttributes, SetTimer, ShowWindow, TranslateMessage, WM_DESTROY,
            WM_ERASEBKGND, WM_PAINT, WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
            WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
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
                WM_PAINT => {
                    unsafe {
                        let mut ps = PAINTSTRUCT::default();
                        let hdc = BeginPaint(hwnd, &mut ps);
                        if !hdc.0.is_null() {
                            let mut rc = RECT::default();
                            let _ = GetClientRect(hwnd, &mut rc);
                            let bg = CreateSolidBrush(COLORREF(0x003B_291E)); // BGR for #1e293b
                            FillRect(hdc, &rc, bg);
                            let _ = DeleteObject(bg.into());

                            let bar = CreateSolidBrush(COLORREF(0x000B_9EF5)); // BGR for #f59e0b
                            let bar_rect = RECT {
                                left: 0,
                                top: 0,
                                right: (rc.bottom / 14).clamp(4, 10),
                                bottom: rc.bottom,
                            };
                            FillRect(hdc, &bar_rect, bar);
                            let _ = DeleteObject(bar.into());

                            let font_px = -((rc.bottom / 6).clamp(13, 28));
                            let font = CreateFontW(
                                font_px,
                                0,
                                0,
                                0,
                                FW_MEDIUM.0 as i32,
                                0,
                                0,
                                0,
                                DEFAULT_CHARSET,
                                OUT_DEFAULT_PRECIS,
                                CLIP_DEFAULT_PRECIS,
                                DEFAULT_QUALITY,
                                DEFAULT_PITCH.0 as u32,
                                w!("Segoe UI"),
                            );
                            let old_font = if !font.0.is_null() {
                                Some(SelectObject(hdc, font.into()))
                            } else {
                                None
                            };

                            SetBkMode(hdc, TRANSPARENT);
                            SetTextColor(hdc, COLORREF(0x00FF_FFFF));
                            let pad_x = (rc.right / 22).clamp(14, 32);
                            let pad_y = (rc.bottom / 8).clamp(8, 22);
                            let mut text_rect = RECT {
                                left: pad_x,
                                top: pad_y,
                                right: rc.right - pad_x,
                                bottom: rc.bottom - pad_y,
                            };
                            let text_len = GetWindowTextLengthW(hwnd).max(0) as usize;
                            if text_len > 0 {
                                let mut title_buf = vec![0u16; text_len + 1];
                                let n = GetWindowTextW(hwnd, &mut title_buf) as usize;
                                let mut buf = title_buf[..n.min(title_buf.len())].to_vec();
                                if !buf.is_empty() {
                                    DrawTextW(hdc, &mut buf, &mut text_rect, DT_LEFT | DT_WORDBREAK);
                                }
                            }

                            if let Some(prev) = old_font {
                                SelectObject(hdc, prev);
                                let _ = DeleteObject(font.into());
                            }
                        }
                        let _ = EndPaint(hwnd, &ps);
                    }
                    LRESULT(0)
                }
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
            // Scale toast roughly to screen height so 4K/HiDPI monitors remain legible.
            let scale = (sh as f32 / 1080.0).clamp(1.0, 2.0);
            let w_px = (380.0 * scale).round() as i32;
            let h_px = (100.0 * scale).round() as i32;
            let x = sw - w_px - (20.0 * scale).round() as i32;
            let y = sh - h_px - (64.0 * scale).round() as i32;

            let title_w: Vec<u16> = format!("BACK PAIN'T CHECK\n{message}")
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
            if SetTimer(Some(hwnd), 1, (duration_secs as u32).saturating_mul(1000), None) == 0 {
                let _ = DestroyWindow(hwnd);
                return;
            }
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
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
