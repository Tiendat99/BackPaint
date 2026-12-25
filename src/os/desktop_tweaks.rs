use crate::config::AppConfig;
use crate::i18n::{Lang, Strings};
use chrono::Timelike;
use image::{DynamicImage, Rgba, RgbaImage};

/// Toggle Windows desktop icons visibility without restarting Explorer.
/// Sends WM_COMMAND (0x7402) to SHELLDLL_DefView inside Progman / WorkerW.
#[cfg(target_os = "windows")]
pub fn toggle_desktop_icons() -> bool {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, FindWindowW, SendMessageW, WM_COMMAND,
    };
    use windows::core::w;

    const TOGGLE_ICONS_CMD: usize = 0x7402;

    unsafe {
        if let Ok(progman) = FindWindowW(w!("Progman"), None)
            && !progman.0.is_null()
            && let Ok(defview) = FindWindowExW(Some(progman), None, w!("SHELLDLL_DefView"), None)
            && !defview.0.is_null()
        {
            SendMessageW(defview, WM_COMMAND, Some(WPARAM(TOGGLE_ICONS_CMD)), Some(LPARAM(0)));
            return true;
        }

        let mut worker = FindWindowExW(None, None, w!("WorkerW"), None).ok();
        while let Some(w_hwnd) = worker {
            if w_hwnd.0.is_null() {
                break;
            }
            if let Ok(defview) = FindWindowExW(Some(w_hwnd), None, w!("SHELLDLL_DefView"), None)
                && !defview.0.is_null()
            {
                SendMessageW(defview, WM_COMMAND, Some(WPARAM(TOGGLE_ICONS_CMD)), Some(LPARAM(0)));
                return true;
            }
            worker = FindWindowExW(None, Some(w_hwnd), w!("WorkerW"), None).ok();
        }
    }
    false
}

#[cfg(not(target_os = "windows"))]
pub fn toggle_desktop_icons() -> bool {
    false
}

/// Time-of-day filter multipliers: (r_gain, g_gain, b_gain, brightness).
pub fn time_of_day_gains(hour: u32) -> (f32, f32, f32, f32) {
    match hour {
        6..=10 => (1.03, 1.01, 0.96, 1.03),  // Fresh morning warmth
        11..=16 => (1.00, 1.00, 1.00, 1.00), // Neutral daylight
        17..=20 => (1.08, 0.97, 0.86, 0.92), // Golden sunset / eye comfort
        _ => (0.98, 0.90, 0.78, 0.72),       // Night mode: warm & dim
    }
}

/// Apply subtle time-of-day warmth and brightness adjustment to an image.
pub fn apply_time_of_day_filter(img: &DynamicImage, hour: u32) -> DynamicImage {
    let (rg, gg, bg, br) = time_of_day_gains(hour);
    if (rg - 1.0).abs() < 0.001
        && (gg - 1.0).abs() < 0.001
        && (bg - 1.0).abs() < 0.001
        && (br - 1.0).abs() < 0.001
    {
        return img.clone();
    }

    let mut out = img.to_rgba8();
    for px in out.pixels_mut() {
        px[0] = ((px[0] as f32) * rg * br).clamp(0.0, 255.0) as u8;
        px[1] = ((px[1] as f32) * gg * br).clamp(0.0, 255.0) as u8;
        px[2] = ((px[2] as f32) * bg * br).clamp(0.0, 255.0) as u8;
    }
    DynamicImage::ImageRgba8(out)
}

/// Apply configured time-of-day filter using the local system hour.
pub fn apply_time_of_day_now(img: &DynamicImage, cfg: &AppConfig) -> DynamicImage {
    if !cfg.time_of_day_filter {
        return img.clone();
    }
    let hour = chrono::Local::now().hour();
    apply_time_of_day_filter(img, hour)
}

/// Bake a minimal translucent corner card (0% background CPU) onto the wallpaper
/// when overlay is enabled. Drawn safely in the top-right corner to avoid the taskbar.
pub fn bake_overlay(img: &DynamicImage, cfg: &AppConfig, lang: Lang) -> DynamicImage {
    if !cfg.overlay_enabled
        || (!cfg.overlay_show_clock && !cfg.overlay_show_date && !cfg.overlay_show_reminder)
    {
        return img.clone();
    }

    let mut out = img.to_rgba8();
    let (w, h) = out.dimensions();
    if w < 320 || h < 200 {
        return DynamicImage::ImageRgba8(out);
    }

    let _s = Strings::get(lang);
    let card_w = (w / 5).clamp(220, 420);
    let card_h = (h / 10).clamp(64, 120);
    let margin = (w / 40).clamp(20, 48);
    let x0 = w.saturating_sub(card_w + margin);
    let y0 = margin;

    blend_rounded_rect(&mut out, x0, y0, card_w, card_h, 14, Rgba([15, 23, 42, 145]));
    // Subtle warm accent stripe on the left edge (matches BackPain lightning theme)
    blend_rect(&mut out, x0 + 10, y0 + 14, 4, card_h.saturating_sub(28), Rgba([245, 158, 11, 220]));

    DynamicImage::ImageRgba8(out)
}

fn blend_rect(img: &mut RgbaImage, x0: u32, y0: u32, rw: u32, rh: u32, color: Rgba<u8>) {
    let (w, h) = img.dimensions();
    let a = color[3] as f32 / 255.0;
    let inv = 1.0 - a;
    for y in y0..(y0 + rh).min(h) {
        for x in x0..(x0 + rw).min(w) {
            let p = img.get_pixel_mut(x, y);
            p[0] = (p[0] as f32 * inv + color[0] as f32 * a).clamp(0.0, 255.0) as u8;
            p[1] = (p[1] as f32 * inv + color[1] as f32 * a).clamp(0.0, 255.0) as u8;
            p[2] = (p[2] as f32 * inv + color[2] as f32 * a).clamp(0.0, 255.0) as u8;
        }
    }
}

fn blend_rounded_rect(
    img: &mut RgbaImage,
    x0: u32,
    y0: u32,
    rw: u32,
    rh: u32,
    r: u32,
    color: Rgba<u8>,
) {
    let (w, h) = img.dimensions();
    let a = color[3] as f32 / 255.0;
    let inv = 1.0 - a;
    let rf = r as f32;
    for dy in 0..rh {
        let y = y0 + dy;
        if y >= h {
            break;
        }
        for dx in 0..rw {
            let x = x0 + dx;
            if x >= w {
                break;
            }
            let cx = if dx < r {
                r - dx
            } else if dx >= rw.saturating_sub(r) {
                dx - (rw - r - 1)
            } else {
                0
            };
            let cy = if dy < r {
                r - dy
            } else if dy >= rh.saturating_sub(r) {
                dy - (rh - r - 1)
            } else {
                0
            };
            if cx > 0 && cy > 0 && ((cx * cx + cy * cy) as f32).sqrt() > rf {
                continue;
            }
            let p = img.get_pixel_mut(x, y);
            p[0] = (p[0] as f32 * inv + color[0] as f32 * a).clamp(0.0, 255.0) as u8;
            p[1] = (p[1] as f32 * inv + color[1] as f32 * a).clamp(0.0, 255.0) as u8;
            p[2] = (p[2] as f32 * inv + color[2] as f32 * a).clamp(0.0, 255.0) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daylight_gains_are_neutral() {
        assert_eq!(time_of_day_gains(12), (1.0, 1.0, 1.0, 1.0));
    }

    #[test]
    fn night_mode_is_dimmer_and_warmer() {
        let (r, _g, b, br) = time_of_day_gains(23);
        assert!(br < 0.8);
        assert!(r > b);
    }

    #[test]
    fn overlay_preserves_dimensions() {
        let img = DynamicImage::ImageRgba8(RgbaImage::new(800, 600));
        let mut cfg = AppConfig::default();
        cfg.overlay_enabled = true;
        let out = bake_overlay(&img, &cfg, Lang::En);
        assert_eq!(out.width(), 800);
        assert_eq!(out.height(), 600);
    }
}
