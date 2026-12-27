use crate::config::{ImageEffects, atomic_write_bytes};
use anyhow::{Result, anyhow};
use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, RgbImage, imageops};
use std::collections::HashMap;
use std::io::Cursor;
use std::path::Path;

pub const MIN_VALID_WIDTH: u32 = 200;
pub const MIN_VALID_HEIGHT: u32 = 150;
pub const MAX_IMAGE_SIDE: u32 = 16_384;
pub const MAX_IMAGE_ALLOC_BYTES: u64 = 256 * 1024 * 1024; // 256 MiB
pub const JPEG_QUALITY: u8 = 95;

pub struct ProcessedImage {
    pub width: u32,
    pub height: u32,
    pub palette: Vec<String>,
    pub luminance: f32,
    pub jpeg_bytes: Vec<u8>,
}

/// Decodes an image with strict dimension and memory allocation limits to guard against
/// decompression bombs. On Windows, falls back to WIC for AVIF/HEIF.
pub fn decode_with_limits(bytes: &[u8], ext_hint: &str) -> Result<DynamicImage> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| anyhow!("Could not detect image format ({ext_hint}): {e}"))?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_SIDE);
    limits.max_image_height = Some(MAX_IMAGE_SIDE);
    limits.max_alloc = Some(MAX_IMAGE_ALLOC_BYTES);
    reader.limits(limits);

    #[cfg(target_os = "windows")]
    let decoded = reader.decode().or_else(|e| {
        crate::os::wic::decode_image_via_wic(bytes)
            .map_err(|wic_err| anyhow!("Could not decode image ({ext_hint}): {e}; WIC: {wic_err}"))
    })?;
    #[cfg(not(target_os = "windows"))]
    let decoded = reader
        .decode()
        .map_err(|e| anyhow!("Could not decode image ({ext_hint}): {e}"))?;

    Ok(apply_exif_orientation(decoded, bytes))
}

/// Parses EXIF Orientation tag (0x0112) from a JPEG APP1 segment and rotates/flips accordingly.
fn parse_jpeg_exif_orientation(bytes: &[u8]) -> Option<u16> {
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return None;
    }
    let mut i = 2usize;
    while i + 4 <= bytes.len() {
        if bytes[i] != 0xFF {
            return None;
        }
        let marker = bytes[i + 1];
        i += 2;
        if marker == 0xDA || marker == 0xD9 {
            return None;
        }
        if marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            continue;
        }
        if i + 2 > bytes.len() {
            return None;
        }
        let seg_len = u16::from_be_bytes([bytes[i], bytes[i + 1]]) as usize;
        if seg_len < 2 || i + seg_len > bytes.len() {
            return None;
        }
        let seg = &bytes[i + 2..i + seg_len];
        i += seg_len;

        if marker == 0xE1 && seg.len() > 14 && &seg[0..6] == b"Exif\0\0" {
            let tiff = &seg[6..];
            let le = match &tiff[0..2] {
                b"II" => true,
                b"MM" => false,
                _ => return None,
            };
            let read_u16 = |off: usize| -> Option<u16> {
                let s = tiff.get(off..off + 2)?;
                Some(if le {
                    u16::from_le_bytes([s[0], s[1]])
                } else {
                    u16::from_be_bytes([s[0], s[1]])
                })
            };
            let read_u32 = |off: usize| -> Option<u32> {
                let s = tiff.get(off..off + 4)?;
                Some(if le {
                    u32::from_le_bytes([s[0], s[1], s[2], s[3]])
                } else {
                    u32::from_be_bytes([s[0], s[1], s[2], s[3]])
                })
            };
            if read_u16(2)? != 42 {
                return None;
            }
            let ifd0 = read_u32(4)? as usize;
            let count = read_u16(ifd0)? as usize;
            for idx in 0..count {
                let entry_off = ifd0.checked_add(2)?.checked_add(idx.checked_mul(12)?)?;
                let tag = read_u16(entry_off)?;
                if tag == 0x0112 {
                    return read_u16(entry_off + 8);
                }
            }
            return None;
        }
    }
    None
}

fn apply_exif_orientation(img: DynamicImage, bytes: &[u8]) -> DynamicImage {
    match parse_jpeg_exif_orientation(bytes) {
        Some(2) => img.fliph(),
        Some(3) => img.rotate180(),
        Some(4) => img.flipv(),
        Some(5) => img.rotate90().fliph(),
        Some(6) => img.rotate90(),
        Some(7) => img.rotate270().fliph(),
        Some(8) => img.rotate270(),
        _ => img,
    }
}

pub fn decode_and_validate(bytes: &[u8], ext_hint: &str) -> Result<DynamicImage> {
    if bytes.is_empty() {
        return Err(anyhow!("Image data is empty."));
    }

    let decoded = decode_with_limits(bytes, ext_hint)?;

    if decoded.width() < MIN_VALID_WIDTH || decoded.height() < MIN_VALID_HEIGHT {
        return Err(anyhow!(
            "Image resolution is too small ({}x{}). Minimum is {}x{}.",
            decoded.width(),
            decoded.height(),
            MIN_VALID_WIDTH,
            MIN_VALID_HEIGHT
        ));
    }

    Ok(decoded)
}

pub fn apply_effects(img: &DynamicImage, effects: &ImageEffects) -> RgbImage {
    let mut rgb = img.to_rgb8();
    apply_effects_rgb(&mut rgb, effects);
    rgb
}

pub fn apply_effects_rgb(rgb: &mut RgbImage, effects: &ImageEffects) {
    if !effects.is_active() {
        return;
    }

    // Fast blur via downscale + blur + upscale when radius > 0.1
    if effects.blur_radius > 0.1 {
        let (w, h) = rgb.dimensions();
        let scale = (effects.blur_radius / 3.0).clamp(1.0, 6.0);
        let sw = ((w as f32) / scale).max(32.0) as u32;
        let sh = ((h as f32) / scale).max(32.0) as u32;
        let small = imageops::resize(rgb, sw, sh, imageops::FilterType::Triangle);
        let sigma = (effects.blur_radius / scale).max(0.5);
        let blurred = imageops::blur(&small, sigma);
        *rgb = imageops::resize(&blurred, w, h, imageops::FilterType::Triangle);
    }

    // Dim / brightness darkening
    let dim_factor = (1.0 - effects.dim_amount).clamp(0.15, 1.0);
    let vignette = effects.vignette_strength.clamp(0.0, 1.0);
    if dim_factor < 0.999 || vignette > 0.01 {
        let (w, h) = rgb.dimensions();
        let cx = (w as f32) * 0.5;
        let cy = (h as f32) * 0.5;
        let inv_max_r2 = 1.0 / (cx * cx + cy * cy).max(1.0);

        for (x, y, px) in rgb.enumerate_pixels_mut() {
            let mut f = dim_factor;
            if vignette > 0.01 {
                let dx = x as f32 - cx;
                let dy = y as f32 - cy;
                let norm_r2 = ((dx * dx + dy * dy) * inv_max_r2).clamp(0.0, 1.0);
                let v = 1.0 - vignette * norm_r2 * 0.78;
                f *= v.max(0.15);
            }
            px.0[0] = (px.0[0] as f32 * f).clamp(0.0, 255.0) as u8;
            px.0[1] = (px.0[1] as f32 * f).clamp(0.0, 255.0) as u8;
            px.0[2] = (px.0[2] as f32 * f).clamp(0.0, 255.0) as u8;
        }
    }
}

pub fn extract_palette(img: &DynamicImage, count: usize) -> (Vec<String>, f32) {
    let small = img.thumbnail(48, 48).to_rgb8();
    type ColorBucket = (u32, u64, u64, u64);
    let mut buckets: HashMap<(u8, u8, u8), ColorBucket> = HashMap::new();
    let mut lum_sum = 0.0f64;
    let mut total = 0u64;

    for px in small.pixels() {
        let (r, g, b) = (px.0[0], px.0[1], px.0[2]);
        lum_sum += 0.2126 * (r as f64) + 0.7152 * (g as f64) + 0.0722 * (b as f64);
        total += 1;
        // Quantize to 32-step buckets (8 levels per channel)
        let key = (r / 32, g / 32, b / 32);
        let entry = buckets.entry(key).or_insert((0, 0, 0, 0));
        entry.0 += 1;
        entry.1 += r as u64;
        entry.2 += g as u64;
        entry.3 += b as u64;
    }

    let mut ranked: Vec<_> = buckets.into_values().collect();
    ranked.sort_by_key(|a| std::cmp::Reverse(a.0));

    let mut palette: Vec<String> = Vec::new();
    let mut chosen_rgb: Vec<(i32, i32, i32)> = Vec::new();

    for (cnt, sr, sg, sb) in ranked {
        let r = (sr / cnt as u64) as i32;
        let g = (sg / cnt as u64) as i32;
        let b = (sb / cnt as u64) as i32;

        // Avoid nearly identical swatches
        let too_close = chosen_rgb.iter().any(|&(cr, cg, cb)| {
            let dr = r - cr;
            let dg = g - cg;
            let db = b - cb;
            (dr * dr + dg * dg + db * db) < 42 * 42
        });
        if too_close {
            continue;
        }
        chosen_rgb.push((r, g, b));
        palette.push(format!("#{r:02X}{g:02X}{b:02X}"));
        if palette.len() >= count {
            break;
        }
    }

    let avg_lum = if total > 0 {
        (lum_sum / (total as f64 * 255.0)) as f32
    } else {
        0.5
    };
    (palette, avg_lum)
}

pub fn encode_jpeg(rgb: &RgbImage, quality: u8) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(Cursor::new(&mut out), quality);
    encoder.encode_image(rgb)?;
    Ok(out)
}

#[allow(dead_code)]
pub fn process_and_save_atomic(
    bytes: &[u8],
    ext_hint: &str,
    target_path: &Path,
    effects: &ImageEffects,
) -> Result<ProcessedImage> {
    let img = decode_and_validate(bytes, ext_hint)?;
    let (palette, luminance) = extract_palette(&img, 5);
    let processed = apply_effects(&img, effects);
    let (width, height) = processed.dimensions();
    let jpeg_bytes = encode_jpeg(&processed, JPEG_QUALITY)?;
    atomic_write_bytes(target_path, &jpeg_bytes)?;
    Ok(ProcessedImage {
        width,
        height,
        palette,
        luminance,
        jpeg_bytes,
    })
}

pub fn process_and_save_atomic_with_tweaks(
    bytes: &[u8],
    ext_hint: &str,
    target_path: &Path,
    cfg: &crate::config::AppConfig,
) -> Result<ProcessedImage> {
    let img = decode_and_validate(bytes, ext_hint)?;
    let (palette, luminance) = extract_palette(&img, 5);
    // Operate directly in RGB8 to avoid multiple full-frame RGBA copies on 4K images.
    let mut rgb = img.into_rgb8();
    crate::os::desktop_tweaks::apply_time_of_day_now_rgb(&mut rgb, cfg);
    apply_effects_rgb(&mut rgb, &cfg.effects);
    crate::os::desktop_tweaks::bake_overlay_rgb(&mut rgb, cfg, cfg.lang());
    let (width, height) = rgb.dimensions();
    let jpeg_bytes = encode_jpeg(&rgb, JPEG_QUALITY)?;
    atomic_write_bytes(target_path, &jpeg_bytes)?;
    Ok(ProcessedImage {
        width,
        height,
        palette,
        luminance,
        jpeg_bytes,
    })
}

pub fn crop_for_span(
    img: &RgbImage,
    mon_rect: (i32, i32, i32, i32),
    virtual_rect: (i32, i32, i32, i32),
) -> RgbImage {
    let (vx, vy, vw, vh) = virtual_rect;
    let (mx, my, mw, mh) = mon_rect;
    let vw = vw.max(1) as f32;
    let vh = vh.max(1) as f32;
    let (iw, ih) = (img.width() as f32, img.height() as f32);

    // Cover-fit image onto virtual desktop bounds
    let scale = (iw / vw).min(ih / vh);
    let used_w = vw * scale;
    let used_h = vh * scale;
    let offset_x = (iw - used_w) * 0.5;
    let offset_y = (ih - used_h) * 0.5;

    let crop_x = (offset_x + (mx - vx) as f32 * scale).clamp(0.0, iw - 1.0) as u32;
    let crop_y = (offset_y + (my - vy) as f32 * scale).clamp(0.0, ih - 1.0) as u32;
    let crop_w = ((mw.max(1) as f32) * scale)
        .round()
        .clamp(1.0, (img.width() - crop_x) as f32) as u32;
    let crop_h = ((mh.max(1) as f32) * scale)
        .round()
        .clamp(1.0, (img.height() - crop_y) as f32) as u32;

    imageops::crop_imm(img, crop_x, crop_y, crop_w, crop_h).to_image()
}

pub fn parse_hex_color(hex: &str) -> Option<(u8, u8, u8)> {
    let h = hex.trim().trim_start_matches('#');
    if h.len() != 6 || !h.is_ascii() {
        return None;
    }
    let r = u8::from_str_radix(&h[0..2], 16).ok()?;
    let g = u8::from_str_radix(&h[2..4], 16).ok()?;
    let b = u8::from_str_radix(&h[4..6], 16).ok()?;
    Some((r, g, b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgb};

    fn make_solid(w: u32, h: u32, r: u8, g: u8, b: u8) -> DynamicImage {
        let buf: RgbImage = ImageBuffer::from_pixel(w, h, Rgb([r, g, b]));
        DynamicImage::ImageRgb8(buf)
    }

    #[test]
    fn rejects_too_small_image() {
        let small = make_solid(64, 64, 120, 40, 40);
        let mut bytes = Vec::new();
        small
            .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
            .unwrap();
        assert!(decode_and_validate(&bytes, "png").is_err());
    }

    #[test]
    fn extracts_palette_and_luminance() {
        let img = make_solid(320, 200, 255, 255, 255);
        let (pal, lum) = extract_palette(&img, 5);
        assert!(!pal.is_empty());
        assert_eq!(pal[0], "#FFFFFF");
        assert!(lum > 0.99);
    }

    #[test]
    fn applies_dim_and_blur_effects() {
        let img = make_solid(320, 200, 200, 200, 200);
        let fx = ImageEffects {
            enabled: true,
            blur_radius: 4.0,
            dim_amount: 0.5,
            vignette_strength: 0.4,
        };
        let out = apply_effects(&img, &fx);
        let center = out.get_pixel(160, 100);
        let corner = out.get_pixel(0, 0);
        assert!(center.0[0] < 120);
        assert!(corner.0[0] < center.0[0]);
    }

    #[test]
    fn span_crop_splits_dual_monitors() {
        let img = ImageBuffer::from_pixel(3840, 1080, Rgb([10, 20, 30]));
        let left = crop_for_span(&img, (0, 0, 1920, 1080), (0, 0, 3840, 1080));
        let right = crop_for_span(&img, (1920, 0, 1920, 1080), (0, 0, 3840, 1080));
        assert_eq!(left.dimensions(), (1920, 1080));
        assert_eq!(right.dimensions(), (1920, 1080));
    }

    #[test]
    fn rejects_non_ascii_hex_color_without_panic() {
        assert_eq!(parse_hex_color("#FF8800"), Some((255, 136, 0)));
        assert_eq!(parse_hex_color("aéabc"), None);
        assert_eq!(parse_hex_color("ééé"), None);
    }
}
