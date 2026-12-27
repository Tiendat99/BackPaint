use crate::config::{AppConfig, WallpaperSource, resolve_resolution};
use crate::history::{self, HistoryEntry};
use crate::image_ops;
use crate::logger;
use crate::os::{desktop, guards, hook, ipc, lockscreen, theme};
use crate::sources::{self, FetchedImage};
use anyhow::{Result, anyhow};
use serde::Serialize;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct ChangeResult {
    pub success: bool,
    pub message: String,
    pub saved_path: String,
    pub source_label: String,
    pub resolution: String,
    pub file_size_bytes: u64,
    pub used_fallback: bool,
    pub skipped: bool,
    pub palette: Vec<String>,
}

impl ChangeResult {
    fn err(msg: impl Into<String>) -> Self {
        Self {
            success: false,
            message: msg.into(),
            saved_path: String::new(),
            source_label: String::new(),
            resolution: String::new(),
            file_size_bytes: 0,
            used_fallback: false,
            skipped: false,
            palette: Vec::new(),
        }
    }

    fn skipped(msg: impl Into<String>) -> Self {
        Self {
            success: true,
            message: msg.into(),
            saved_path: String::new(),
            source_label: String::new(),
            resolution: String::new(),
            file_size_bytes: 0,
            used_fallback: false,
            skipped: true,
            palette: Vec::new(),
        }
    }
}

fn fetch_from_source(
    src: WallpaperSource,
    cfg: &mut AppConfig,
    res: (u32, u32),
    recent_keys: &HashSet<String>,
) -> Result<FetchedImage> {
    match src {
        WallpaperSource::LocalFolder => sources::local::pick_and_read(cfg, recent_keys, false),
        WallpaperSource::Picsum => sources::picsum::fetch_random(res),
        WallpaperSource::WallhavenTopic => sources::wallhaven::fetch_random(cfg, res, recent_keys),
        WallpaperSource::BingDaily => sources::bing::fetch_random(cfg, recent_keys),
        WallpaperSource::NasaApod => sources::nasa::fetch_random(cfg, recent_keys),
        WallpaperSource::Wikimedia => {
            let q = first_topic(&cfg.topics);
            sources::wikimedia::fetch_random(q, recent_keys)
        }
        WallpaperSource::Unsplash => {
            let q = first_topic(&cfg.topics);
            sources::unsplash::fetch_random(cfg, q, recent_keys)
        }
    }
}

fn first_topic(topics: &str) -> &str {
    topics
        .split([',', ';', '\r', '\n'])
        .map(|s| s.trim())
        .find(|s| !s.is_empty())
        .unwrap_or("nature landscape")
}

pub fn apply_next(cfg: &mut AppConfig, force: bool) -> ChangeResult {
    let Some(_mutex) = ipc::ApplyMutex::try_acquire() else {
        return ChangeResult::err("Đang có một tiến trình đổi hình nền khác chạy.");
    };

    if !force {
        let pause = guards::check_smart_pause(cfg);
        if pause.paused {
            let msg = pause.reason.unwrap_or_else(|| "Đang tạm dừng.".to_string());
            logger::info(&msg);
            return ChangeResult::skipped(msg);
        }
    }

    let req_res = resolve_resolution(&cfg.resolution);
    let recent_keys = history::recent_keys(cfg.max_history.clamp(1, 15) as usize);
    let src_mode = cfg.source_enum();
    let mut used_fallback = false;

    let fetched = match fetch_from_source(src_mode, cfg, req_res, &recent_keys) {
        Ok(img) => img,
        Err(online_err) => {
            if src_mode != WallpaperSource::LocalFolder
                && cfg.fallback_to_local
                && sources::local::has_valid_local_folder(cfg)
            {
                logger::warn(&format!(
                    "Nguồn {} lỗi, fallback sang LocalFolder: {online_err}",
                    src_mode.name()
                ));
                used_fallback = true;
                match sources::local::pick_and_read(cfg, &recent_keys, true) {
                    Ok(img) => img,
                    Err(e) => {
                        let msg = format!("Lỗi fallback Local: {e}");
                        logger::error(&msg);
                        return ChangeResult::err(msg);
                    }
                }
            } else {
                let msg = format!("Lỗi: {online_err}");
                logger::error(&msg);
                return ChangeResult::err(msg);
            }
        }
    };

    let mut res = apply_fetched_bytes(cfg, &fetched, used_fallback);

    // Optional Per-Monitor distinct wallpapers for secondary screens
    if res.success
        && cfg.monitor_mode.eq_ignore_ascii_case("PerMonitor")
        && !logger::should_skip_os()
    {
        let monitors = desktop::list_monitors();
        if monitors.len() > 1 {
            for mon in monitors.iter().skip(1) {
                let mon_src = cfg
                    .per_monitor_sources
                    .get(&mon.id)
                    .copied()
                    .map(WallpaperSource::from_i32)
                    .unwrap_or(src_mode);
                let mon_res = (mon.width.max(320) as u32, mon.height.max(240) as u32);
                if let Ok(extra) = fetch_from_source(mon_src, cfg, mon_res, &recent_keys) {
                    let out_path = logger::monitor_output_dir()
                        .join(format!("mon_{}.jpg", mon.index));
                    if image_ops::process_and_save_atomic_with_tweaks(
                        &extra.bytes,
                        &extra.ext_hint,
                        &out_path,
                        cfg,
                    )
                    .is_ok()
                    {
                        let fit = cfg
                            .per_monitor_fit
                            .get(&mon.id)
                            .map(|s| s.as_str())
                            .unwrap_or(&cfg.fit_style);
                        let _ = desktop::set_wallpaper_monitor(&mon.id, &out_path, fit);
                    }
                }
            }
            res.message.push_str(" (Per-Monitor)");
        }
    }

    res
}

pub fn apply_url(
    cfg: &AppConfig,
    url: &str,
    label: &str,
    copyright: &str,
) -> ChangeResult {
    let Some(_mutex) = ipc::ApplyMutex::try_acquire() else {
        return ChangeResult::err("Đang có một tiến trình đổi hình nền khác chạy.");
    };

    let bytes = match sources::download_bytes_with_retry(url, 30, 1) {
        Ok(b) => b,
        Err(e) => {
            let msg = format!("Lỗi tải ảnh: {e}");
            logger::error(&msg);
            return ChangeResult::err(msg);
        }
    };

    let fetched = FetchedImage {
        bytes,
        source_label: label.to_string(),
        source_key: url.to_string(),
        source_url: url.to_string(),
        copyright: copyright.to_string(),
        ext_hint: sources::url_ext_hint(url),
    };
    apply_fetched_bytes(cfg, &fetched, false)
}

pub fn apply_local_file(cfg: &AppConfig, path: &Path, label_override: Option<&str>) -> ChangeResult {
    let Some(_mutex) = ipc::ApplyMutex::try_acquire() else {
        return ChangeResult::err("Đang có một tiến trình đổi hình nền khác chạy.");
    };
    let bytes = match fs::read(path) {
        Ok(b) => b,
        Err(e) => return ChangeResult::err(format!("Không đọc được file {}: {e}", path.display())),
    };
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("image");
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("jpg")
        .to_ascii_lowercase();
    let fetched = FetchedImage {
        bytes,
        source_label: label_override
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("Local: {file_name}")),
        source_key: path.to_string_lossy().to_string(),
        source_url: String::new(),
        copyright: String::new(),
        ext_hint: ext,
    };
    apply_fetched_bytes(cfg, &fetched, false)
}

pub fn apply_previous(cfg: &AppConfig) -> ChangeResult {
    let Some(_mutex) = ipc::ApplyMutex::try_acquire() else {
        return ChangeResult::err("Đang có một tiến trình đổi hình nền khác chạy.");
    };
    let Some((entry, hist_path)) = history::step_back() else {
        return ChangeResult::err("Không còn ảnh trước đó trong lịch sử.");
    };
    apply_existing_history_entry(cfg, &entry, &hist_path, "Đã quay lại")
}

pub fn apply_forward(cfg: &mut AppConfig) -> ChangeResult {
    let stepped = {
        let Some(_mutex) = ipc::ApplyMutex::try_acquire() else {
            return ChangeResult::err("Đang có một tiến trình đổi hình nền khác chạy.");
        };
        history::step_forward()
    };
    if let Some((entry, hist_path)) = stepped {
        let Some(_mutex) = ipc::ApplyMutex::try_acquire() else {
            return ChangeResult::err("Đang có một tiến trình đổi hình nền khác chạy.");
        };
        apply_existing_history_entry(cfg, &entry, &hist_path, "Đã tiến tới")
    } else {
        // No next image in history yet — automatically fetch a fresh wallpaper.
        apply_next(cfg, true)
    }
}

pub fn apply_history_index(cfg: &AppConfig, index: usize) -> ChangeResult {
    let Some(_mutex) = ipc::ApplyMutex::try_acquire() else {
        return ChangeResult::err("Đang có một tiến trình đổi hình nền khác chạy.");
    };
    let Some((entry, hist_path)) = history::select_index(index) else {
        return ChangeResult::err("Không tìm thấy file ảnh trong lịch sử.");
    };
    apply_existing_history_entry(cfg, &entry, &hist_path, "Đã áp dụng lịch sử")
}

fn apply_fetched_bytes(cfg: &AppConfig, fetched: &FetchedImage, used_fallback: bool) -> ChangeResult {
    let target_path = logger::wallpaper_path();
    let processed = match image_ops::process_and_save_atomic_with_tweaks(
        &fetched.bytes,
        &fetched.ext_hint,
        &target_path,
        cfg,
    ) {
        Ok(p) => p,
        Err(e) => {
            let msg = format!("Lỗi xử lý ảnh: {e}");
            logger::error(&msg);
            return ChangeResult::err(msg);
        }
    };

    let res_text = format!("{}x{}", processed.width, processed.height);
    let file_size = processed.jpeg_bytes.len() as u64;

    if let Err(e) = apply_desktop_according_to_mode(cfg, &target_path, &processed.jpeg_bytes) {
        let msg = format!("Lỗi đặt hình nền Desktop: {e}");
        logger::error(&msg);
        return ChangeResult::err(msg);
    }

    let mut notes = String::new();
    if cfg.set_lock_screen {
        match lockscreen::try_set_lock_screen(&target_path) {
            None => notes.push_str(" + Lock Screen"),
            Some(err) => {
                logger::warn(&err);
                notes.push_str(&format!(" (Desktop OK; {err})"));
            }
        }
    }

    let primary_accent = processed
        .palette
        .first()
        .map(|s| s.as_str())
        .unwrap_or("#0067C0");
    if cfg.sync_accent_color {
        theme::sync_accent_color(primary_accent);
    }
    if cfg.auto_theme_from_image {
        theme::sync_app_theme_from_luminance(processed.luminance);
    }
    if let Some(hook_warn) = hook::run_post_change_hook(
        &cfg.post_change_script,
        &target_path,
        &fetched.source_label,
        &res_text,
        primary_accent,
    ) {
        notes.push_str(&format!(" ({hook_warn})"));
    }

    let entry = HistoryEntry {
        source_label: fetched.source_label.clone(),
        source_key: fetched.source_key.clone(),
        resolution: res_text.clone(),
        dominant_colors: processed.palette.clone(),
        luminance: processed.luminance,
        source_url: fetched.source_url.clone(),
        copyright: fetched.copyright.clone(),
        ..Default::default()
    };
    history::record(&target_path, entry, cfg.max_history);

    let msg = format!("Đã đổi hình nền: {} {res_text}{notes}", fetched.source_label);
    logger::info(&msg);

    ChangeResult {
        success: true,
        message: msg,
        saved_path: target_path.to_string_lossy().to_string(),
        source_label: fetched.source_label.clone(),
        resolution: res_text,
        file_size_bytes: file_size,
        used_fallback,
        skipped: false,
        palette: processed.palette,
    }
}

fn apply_existing_history_entry(
    cfg: &AppConfig,
    entry: &HistoryEntry,
    hist_path: &PathBuf,
    verb: &str,
) -> ChangeResult {
    let bytes = match fs::read(hist_path) {
        Ok(b) => b,
        Err(e) => return ChangeResult::err(format!("Không đọc được ảnh lịch sử: {e}")),
    };
    let target_path = logger::wallpaper_path();
    let processed = match image_ops::process_and_save_atomic(
        &bytes,
        "jpg",
        &target_path,
        &crate::config::ImageEffects::default(),
    ) {
        Ok(p) => p,
        Err(e) => return ChangeResult::err(format!("Lỗi khôi phục ảnh lịch sử: {e}")),
    };

    if let Err(e) = apply_desktop_according_to_mode(cfg, &target_path, &processed.jpeg_bytes) {
        return ChangeResult::err(format!("Lỗi đặt hình nền Desktop: {e}"));
    }

    let mut note = String::new();
    if cfg.set_lock_screen {
        match lockscreen::try_set_lock_screen(&target_path) {
            None => note.push_str(" + Lock Screen"),
            Some(err) => {
                logger::warn(&err);
                note.push_str(&format!(" (Desktop OK; {err})"));
            }
        }
    }

    let accent = processed
        .palette
        .first()
        .map(|s| s.as_str())
        .unwrap_or("#0067C0");
    if cfg.sync_accent_color {
        theme::sync_accent_color(accent);
    }
    let res_text = if entry.resolution.is_empty() {
        format!("{}x{}", processed.width, processed.height)
    } else {
        entry.resolution.clone()
    };
    let msg = format!("{verb}: {} {res_text}{note}", entry.source_label);
    logger::info(&msg);

    ChangeResult {
        success: true,
        message: msg,
        saved_path: target_path.to_string_lossy().to_string(),
        source_label: entry.source_label.clone(),
        resolution: res_text,
        file_size_bytes: processed.jpeg_bytes.len() as u64,
        used_fallback: false,
        skipped: false,
        palette: if entry.dominant_colors.is_empty() {
            processed.palette
        } else {
            entry.dominant_colors.clone()
        },
    }
}

fn apply_desktop_according_to_mode(
    cfg: &AppConfig,
    target_path: &Path,
    jpeg_bytes: &[u8],
) -> Result<()> {
    if logger::should_skip_os() {
        return Ok(());
    }

    match cfg.monitor_mode.as_str() {
        "Span" => {
            let monitors = desktop::list_monitors();
            if monitors.len() > 1 {
                let decoded = image::load_from_memory(jpeg_bytes)
                    .map_err(|e| anyhow!("Decode span image failed: {e}"))?
                    .to_rgb8();
                let vbounds = desktop::virtual_bounds(&monitors);
                for mon in &monitors {
                    let cropped = image_ops::crop_for_span(&decoded, mon.rect(), vbounds);
                    let enc = image_ops::encode_jpeg(&cropped, image_ops::JPEG_QUALITY)?;
                    let out = logger::monitor_output_dir()
                        .join(format!("span_{}.jpg", mon.index));
                    crate::config::atomic_write_bytes(&out, &enc)?;
                    desktop::set_wallpaper_monitor(&mon.id, &out, "Fill")?;
                }
                return Ok(());
            }
            desktop::set_wallpaper_all(target_path, "Span")
        }
        "PerMonitor" => {
            let monitors = desktop::list_monitors();
            if let Some(primary) = monitors.first() {
                let fit = cfg
                    .per_monitor_fit
                    .get(&primary.id)
                    .map(|s| s.as_str())
                    .unwrap_or(&cfg.fit_style);
                desktop::set_wallpaper_monitor(&primary.id, target_path, fit)
            } else {
                desktop::set_wallpaper_all(target_path, &cfg.fit_style)
            }
        }
        _ => desktop::set_wallpaper_all(target_path, &cfg.fit_style),
    }
}
