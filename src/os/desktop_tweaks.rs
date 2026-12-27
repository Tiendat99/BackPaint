use crate::config::AppConfig;
use crate::i18n::Lang;
use chrono::Timelike;
#[cfg(test)]
use image::{DynamicImage, RgbaImage};
use image::Rgba;

/// Toggle desktop icons visibility without restarting Explorer / losing wallpaper.
/// - Windows: sends WM_COMMAND (0x7402) to SHELLDLL_DefView inside Progman / WorkerW.
/// - macOS: toggles Finder `CreateDesktop` default.
/// - Linux: toggles GNOME/XFCE desktop icons setting via gsettings / xfconf-query.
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
            SendMessageW(
                defview,
                WM_COMMAND,
                Some(WPARAM(TOGGLE_ICONS_CMD)),
                Some(LPARAM(0)),
            );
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
                SendMessageW(
                    defview,
                    WM_COMMAND,
                    Some(WPARAM(TOGGLE_ICONS_CMD)),
                    Some(LPARAM(0)),
                );
                return true;
            }
            worker = FindWindowExW(None, Some(w_hwnd), w!("WorkerW"), None).ok();
        }
    }
    false
}

#[cfg(target_os = "macos")]
pub fn toggle_desktop_icons() -> bool {
    let cur = std::process::Command::new("defaults")
        .args(["read", "com.apple.finder", "CreateDesktop"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| {
            let s = String::from_utf8_lossy(&o.stdout).trim().to_ascii_lowercase();
            !(s == "0" || s == "false")
        })
        .unwrap_or(true);

    let next = if cur { "false" } else { "true" };
    let ok = std::process::Command::new("defaults")
        .args(["write", "com.apple.finder", "CreateDesktop", "-bool", next])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if ok {
        crate::logger::warn("Restarting Finder to apply desktop icon visibility change.");
        let _ = std::process::Command::new("killall").arg("Finder").spawn();
    }
    ok
}

#[cfg(target_os = "linux")]
pub fn toggle_desktop_icons() -> bool {
    // Cinnamon (Nemo)
    if let Ok(out) = std::process::Command::new("gsettings")
        .args(["get", "org.nemo.desktop", "show-desktop-icons"])
        .output()
        && out.status.success()
    {
        let cur = String::from_utf8_lossy(&out.stdout).trim() == "true";
        let next = if cur { "false" } else { "true" };
        return std::process::Command::new("gsettings")
            .args(["set", "org.nemo.desktop", "show-desktop-icons", next])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
    }

    // Modern Ubuntu / GNOME Shell DING extension
    if let Ok(out) = std::process::Command::new("gsettings")
        .args(["get", "org.gnome.shell.extensions.ding", "show-home"])
        .output()
        && out.status.success()
    {
        let cur = String::from_utf8_lossy(&out.stdout).trim() == "true";
        let next = if cur { "false" } else { "true" };
        let ok1 = std::process::Command::new("gsettings")
            .args(["set", "org.gnome.shell.extensions.ding", "show-home", next])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        let _ = std::process::Command::new("gsettings")
            .args(["set", "org.gnome.shell.extensions.ding", "show-trash", next])
            .output();
        if ok1 {
            return true;
        }
    }

    // Older GNOME / Ubuntu fallback
    if let Ok(out) = std::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.background", "show-desktop-icons"])
        .output()
        && out.status.success()
    {
        let cur = String::from_utf8_lossy(&out.stdout).trim() == "true";
        let next = if cur { "false" } else { "true" };
        return std::process::Command::new("gsettings")
            .args([
                "set",
                "org.gnome.desktop.background",
                "show-desktop-icons",
                next,
            ])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
    }

    // XFCE fallback
    if let Ok(out) = std::process::Command::new("xfconf-query")
        .args(["-c", "xfce4-desktop", "-p", "/desktop-icons/style"])
        .output()
        && out.status.success()
    {
        let cur = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let next = if cur == "0" { "2" } else { "0" };
        return std::process::Command::new("xfconf-query")
            .args(["-c", "xfce4-desktop", "-p", "/desktop-icons/style", "-s", next])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
    }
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

/// Apply subtle time-of-day warmth and brightness adjustment directly in-place on an RGB buffer.
pub fn apply_time_of_day_rgb(rgb: &mut image::RgbImage, hour: u32) {
    let (rg, gg, bg, br) = time_of_day_gains(hour);
    if (rg - 1.0).abs() < 0.001
        && (gg - 1.0).abs() < 0.001
        && (bg - 1.0).abs() < 0.001
        && (br - 1.0).abs() < 0.001
    {
        return;
    }

    for px in rgb.pixels_mut() {
        px[0] = ((px[0] as f32) * rg * br).clamp(0.0, 255.0) as u8;
        px[1] = ((px[1] as f32) * gg * br).clamp(0.0, 255.0) as u8;
        px[2] = ((px[2] as f32) * bg * br).clamp(0.0, 255.0) as u8;
    }
}

/// Apply configured time-of-day filter using the local system hour.
pub fn apply_time_of_day_now_rgb(rgb: &mut image::RgbImage, cfg: &AppConfig) {
    if !cfg.time_of_day_filter {
        return;
    }
    apply_time_of_day_rgb(rgb, chrono::Local::now().hour());
}

/// Returns a concise ASCII-safe tagline compatible with the built-in 5x7 bitmap font.
fn overlay_tagline(lang: Lang) -> &'static str {
    match lang {
        Lang::Vi => "THANG LUNG LEN NAO!",
        Lang::Fr => "TIENS-TOI DROIT!",
        Lang::Es => "ENDEREZA LA ESPALDA!",
        Lang::De => "SITZ GERADE!",
        _ => "UN-SHRIMP YOUR SPINE!",
    }
}

/// Bake a minimal translucent corner card (0% background CPU) onto an RGB image.
/// Note: baked clock reflects the snapshot time when the wallpaper was last applied.
pub fn bake_overlay_rgb(out: &mut image::RgbImage, cfg: &AppConfig, lang: Lang) {
    if !cfg.overlay_enabled
        || (!cfg.overlay_show_clock && !cfg.overlay_show_date && !cfg.overlay_show_reminder)
    {
        return;
    }

    let (w, h) = out.dimensions();
    if w < 480 || h < 240 {
        return;
    }

    let now = chrono::Local::now();
    let scale = (w / 480).clamp(2, 5);
    let pad = 16u32 + scale * 2;
    let margin = (w / 40).clamp(20, 56);

    let mut lines: Vec<(String, u32, Rgba<u8>)> = Vec::new();
    if cfg.overlay_show_clock {
        lines.push((
            format!("{} SNAP", now.format("%H:%M")),
            scale + 1,
            Rgba([255, 255, 255, 245]),
        ));
    }
    if cfg.overlay_show_date {
        lines.push((
            now.format("%a %Y-%m-%d").to_string().to_ascii_uppercase(),
            scale.saturating_sub(1).max(1),
            Rgba([203, 213, 225, 230]),
        ));
    }
    if cfg.overlay_show_reminder {
        lines.push((
            overlay_tagline(lang).to_string(),
            scale.saturating_sub(1).max(1),
            Rgba([245, 158, 11, 250]),
        ));
    }

    let max_text_w = lines
        .iter()
        .map(|(txt, sc, _)| txt.chars().count() as u32 * 6 * sc)
        .max()
        .unwrap_or(120);
    let total_text_h: u32 = lines
        .iter()
        .map(|(_, sc, _)| 7 * sc + 6)
        .sum::<u32>()
        .saturating_sub(6);

    let card_w = (max_text_w + pad * 2 + 12).min(w.saturating_sub(margin * 2));
    let card_h = (total_text_h + pad * 2).min(h.saturating_sub(margin * 2));
    let x0 = w.saturating_sub(card_w + margin);
    let y0 = margin;

    // Translucent dark slate card (#0f172a) + amber accent stripe (#f59e0b)
    blend_rounded_rect_rgb(out, x0, y0, card_w, card_h, 14, Rgba([15, 23, 42, 178]));
    blend_rect_rgb(
        out,
        x0 + 10,
        y0 + 14,
        4,
        card_h.saturating_sub(28),
        Rgba([245, 158, 11, 240]),
    );

    let mut ty = y0 + pad;
    let tx = x0 + pad + 10;
    for (txt, sc, color) in lines {
        draw_text_5x7_rgb(out, tx, ty, &txt, sc, color);
        ty += 7 * sc + 6;
    }
}

#[cfg(test)]
pub fn bake_overlay(img: &DynamicImage, cfg: &AppConfig, lang: Lang) -> DynamicImage {
    let mut rgb = img.to_rgb8();
    bake_overlay_rgb(&mut rgb, cfg, lang);
    DynamicImage::ImageRgb8(rgb)
}

fn draw_text_5x7_rgb(
    img: &mut image::RgbImage,
    x0: u32,
    y0: u32,
    text: &str,
    scale: u32,
    color: Rgba<u8>,
) {
    let mut cx = x0;
    for ch in text.chars() {
        let rows = glyph_5x7(ch.to_ascii_uppercase());
        for (ry, row) in rows.iter().enumerate() {
            for rx in 0..5u32 {
                if (row >> (4 - rx)) & 1 == 1 {
                    blend_rect_rgb(
                        img,
                        cx + rx * scale,
                        y0 + (ry as u32) * scale,
                        scale,
                        scale,
                        color,
                    );
                }
            }
        }
        cx += 6 * scale;
    }
}

/// Complete uppercase A-Z, 0-9, and common punctuation 5x7 bitmap glyphs.
fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch {
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x06, 0x08, 0x10, 0x1F],
        '3' => [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'D' => [0x1C, 0x12, 0x11, 0x11, 0x11, 0x12, 0x1C],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x12, 0x12, 0x0C],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        ':' => [0x00, 0x04, 0x04, 0x00, 0x04, 0x04, 0x00],
        '-' => [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00],
        '!' => [0x04, 0x04, 0x04, 0x04, 0x04, 0x00, 0x04],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x0C],
        ',' => [0x00, 0x00, 0x00, 0x00, 0x04, 0x04, 0x08],
        '/' => [0x01, 0x02, 0x02, 0x04, 0x08, 0x08, 0x10],
        '\'' => [0x04, 0x04, 0x08, 0x00, 0x00, 0x00, 0x00],
        _ => [0x00; 7],
    }
}

fn blend_rect_rgb(img: &mut image::RgbImage, x0: u32, y0: u32, rw: u32, rh: u32, color: Rgba<u8>) {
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

fn blend_rounded_rect_rgb(
    img: &mut image::RgbImage,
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
                dx.saturating_sub(rw.saturating_sub(r).saturating_sub(1))
            } else {
                0
            };
            let cy = if dy < r {
                r - dy
            } else if dy >= rh.saturating_sub(r) {
                dy.saturating_sub(rh.saturating_sub(r).saturating_sub(1))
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
    fn overlay_preserves_dimensions_and_draws_card() {
        let img = DynamicImage::ImageRgba8(RgbaImage::from_pixel(1280, 720, Rgba([20, 40, 60, 255])));
        let cfg = AppConfig {
            overlay_enabled: true,
            ..Default::default()
        };
        let out = bake_overlay(&img, &cfg, Lang::En);
        assert_eq!(out.width(), 1280);
        assert_eq!(out.height(), 720);
        assert_ne!(out.to_rgba8().get_pixel(1220, 50), &Rgba([20, 40, 60, 255]));
    }
}
