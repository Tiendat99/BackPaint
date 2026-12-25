use crate::logger;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::Path;
use uuid::Uuid;

pub const APP_NAME: &str = "BackPaint";
pub const APP_DISPLAY_NAME: &str = "Back Pain't";
pub const ACCENT_HEX: &str = "#f59e0b";
pub const ICON_BG_HEX: &str = "#1e293b";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const GITHUB_REPO: &str = "Tiendat99/BackPaint";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum WallpaperSource {
    Picsum = 0,
    WallhavenTopic = 1,
    LocalFolder = 2,
    BingDaily = 3,
    NasaApod = 4,
    Wikimedia = 5,
    Unsplash = 6,
}

impl WallpaperSource {
    pub fn from_i32(v: i32) -> Self {
        match v {
            0 => Self::Picsum,
            1 => Self::WallhavenTopic,
            2 => Self::LocalFolder,
            3 => Self::BingDaily,
            4 => Self::NasaApod,
            5 => Self::Wikimedia,
            6 => Self::Unsplash,
            _ => Self::Picsum,
        }
    }

    pub fn as_i32(self) -> i32 {
        self as i32
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Picsum => "Picsum",
            Self::WallhavenTopic => "WallhavenTopic",
            Self::LocalFolder => "LocalFolder",
            Self::BingDaily => "BingDaily",
            Self::NasaApod => "NasaApod",
            Self::Wikimedia => "Wikimedia",
            Self::Unsplash => "Unsplash",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Picsum => "Ngẫu nhiên",
            Self::WallhavenTopic => "Wallhaven",
            Self::LocalFolder => "Ảnh của tôi",
            Self::BingDaily => "Bing hôm nay",
            Self::NasaApod => "Vũ trụ (NASA)",
            Self::Wikimedia => "Wikimedia",
            Self::Unsplash => "Unsplash",
        }
    }

    pub fn fit_style_label(fit: &str) -> &'static str {
        match fit.trim().to_ascii_lowercase().as_str() {
            "fit" => "Vừa khung",
            "stretch" => "Kéo giãn",
            "center" => "Căn giữa",
            "tile" => "Lặp ô",
            "span" => "Trải dài",
            _ => "Lấp đầy",
        }
    }

    pub fn all() -> &'static [WallpaperSource] {
        &[
            Self::Picsum,
            Self::WallhavenTopic,
            Self::BingDaily,
            Self::NasaApod,
            Self::Wikimedia,
            Self::Unsplash,
            Self::LocalFolder,
        ]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "PascalCase")]
pub struct ImageEffects {
    pub enabled: bool,
    pub blur_radius: f32,
    pub dim_amount: f32,
    pub vignette_strength: f32,
}

impl Default for ImageEffects {
    fn default() -> Self {
        Self {
            enabled: false,
            blur_radius: 0.0,
            dim_amount: 0.0,
            vignette_strength: 0.0,
        }
    }
}

impl ImageEffects {
    pub fn normalize(&mut self) {
        self.blur_radius = self.blur_radius.clamp(0.0, 24.0);
        self.dim_amount = self.dim_amount.clamp(0.0, 0.8);
        self.vignette_strength = self.vignette_strength.clamp(0.0, 1.0);
    }

    pub fn is_active(&self) -> bool {
        self.enabled
            && (self.blur_radius > 0.1 || self.dim_amount > 0.01 || self.vignette_strength > 0.01)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct AppConfig {
    // v1/v2 fields (100% PascalCase compatible)
    pub source: i32,
    pub topics: String,
    pub local_folder: String,
    pub local_random: bool,
    pub last_local_index: i32,
    pub resolution: String,
    pub fit_style: String,
    pub set_lock_screen: bool,

    pub wallhaven_ratio: String,
    pub wallhaven_api_key: String,
    pub fallback_to_local: bool,
    pub max_history: i32,
    pub interval_minutes: i32,
    pub logon_delay_seconds: i32,
    pub menu_label: String,

    // v3 fields
    pub local_recursive: bool,
    pub bing_market: String,
    pub nasa_api_key: String,
    pub unsplash_api_key: String,
    pub monitor_mode: String,
    pub per_monitor_fit: HashMap<String, String>,
    pub per_monitor_sources: HashMap<String, i32>,
    pub effects: ImageEffects,
    pub sync_accent_color: bool,
    pub auto_theme_from_image: bool,
    pub pause_on_battery_low: bool,
    pub low_battery_percent: u8,
    pub pause_on_fullscreen: bool,
    pub post_change_script: String,
    pub hotkey_next: String,
    pub hotkey_prev: String,
    pub close_to_tray: bool,
    pub start_minimized: bool,
    pub internal_interval_minutes: u32,

    // v4 fields (i18n + non-Windhawk desktop tweaks)
    pub language: String,
    pub time_of_day_filter: bool,
    pub overlay_enabled: bool,
    pub overlay_show_clock: bool,
    pub overlay_show_date: bool,
    pub overlay_show_reminder: bool,
    pub reminder_enabled: bool,
    pub reminder_interval_minutes: u32,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            source: WallpaperSource::Picsum.as_i32(),
            topics: "nature, minimal, space, mountains, architecture".to_string(),
            local_folder: String::new(),
            local_random: true,
            last_local_index: -1,
            resolution: "Auto".to_string(),
            fit_style: "Fill".to_string(),
            set_lock_screen: true,

            wallhaven_ratio: "landscape".to_string(),
            wallhaven_api_key: String::new(),
            fallback_to_local: true,
            max_history: 20,
            interval_minutes: 0,
            logon_delay_seconds: 30,
            menu_label: "Đổi hình nền tiếp theo".to_string(),

            local_recursive: false,
            bing_market: "en-US".to_string(),
            nasa_api_key: String::new(),
            unsplash_api_key: String::new(),
            monitor_mode: "Same".to_string(),
            per_monitor_fit: HashMap::new(),
            per_monitor_sources: HashMap::new(),
            effects: ImageEffects::default(),
            sync_accent_color: false,
            auto_theme_from_image: false,
            pause_on_battery_low: true,
            low_battery_percent: 20,
            pause_on_fullscreen: true,
            post_change_script: String::new(),
            hotkey_next: "Ctrl+Alt+W".to_string(),
            hotkey_prev: "Ctrl+Alt+Shift+W".to_string(),
            close_to_tray: true,
            start_minimized: false,
            internal_interval_minutes: 0,
            language: "auto".to_string(),
            time_of_day_filter: false,
            overlay_enabled: false,
            overlay_show_clock: true,
            overlay_show_date: true,
            overlay_show_reminder: true,
            reminder_enabled: true,
            reminder_interval_minutes: 45,
        }
    }
}

impl AppConfig {
    pub fn lang(&self) -> crate::i18n::Lang {
        crate::i18n::Lang::from_config(&self.language)
    }

    pub fn source_enum(&self) -> WallpaperSource {
        WallpaperSource::from_i32(self.source)
    }

    pub fn normalize(&mut self) {
        if !(0..=6).contains(&self.source) {
            self.source = WallpaperSource::Picsum.as_i32();
        }
        if self.resolution.trim().is_empty() {
            self.resolution = "Auto".to_string();
        }
        if self.fit_style.trim().is_empty() {
            self.fit_style = "Fill".to_string();
        }
        if self.wallhaven_ratio.trim().is_empty() {
            self.wallhaven_ratio = "landscape".to_string();
        }
        if self.max_history < 1 {
            self.max_history = 10;
        } else if self.max_history > 50 {
            self.max_history = 50;
        }
        if self.interval_minutes < 0 {
            self.interval_minutes = 0;
        }
        self.logon_delay_seconds = self.logon_delay_seconds.clamp(0, 600);
        if self.menu_label.trim().is_empty() {
            self.menu_label = "Đổi hình nền tiếp theo".to_string();
        }
        if self.bing_market.trim().is_empty() {
            self.bing_market = "en-US".to_string();
        }
        match self.monitor_mode.trim().to_ascii_lowercase().as_str() {
            "permonitor" | "per_monitor" | "per-monitor" => {
                self.monitor_mode = "PerMonitor".to_string();
            }
            "span" => self.monitor_mode = "Span".to_string(),
            _ => self.monitor_mode = "Same".to_string(),
        }
        self.low_battery_percent = self.low_battery_percent.clamp(5, 80);
        self.effects.normalize();
    }

    pub fn load() -> Self {
        let path = logger::config_path();
        if path.exists() {
            match fs::read_to_string(&path) {
                Ok(raw) => {
                    let trimmed = raw.trim_start_matches('\u{feff}');
                    match serde_json::from_str::<AppConfig>(trimmed) {
                        Ok(mut cfg) => {
                            cfg.normalize();
                            return cfg;
                        }
                        Err(e) => {
                            logger::warn(&format!("Load config parse failed: {e}"));
                        }
                    }
                }
                Err(e) => {
                    logger::warn(&format!("Load config read failed: {e}"));
                }
            }
        }
        Self {
            max_history: 10,
            ..Default::default()
        }
    }

    pub fn save(&self) -> io::Result<()> {
        let mut copy = self.clone();
        copy.normalize();
        let json = serde_json::to_string_pretty(&copy)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        atomic_write_bytes(&logger::config_path(), json.as_bytes())
    }
}

pub fn atomic_write_bytes(target_path: &Path, data: &[u8]) -> io::Result<()> {
    if let Some(parent) = target_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }

    let tmp_name = format!(
        "{}.tmp.{}",
        target_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("file"),
        Uuid::new_v4().simple()
    );
    let tmp_path = target_path.with_file_name(tmp_name);

    let write_res = fs::write(&tmp_path, data);
    if let Err(e) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(e);
    }

    #[cfg(target_os = "windows")]
    {
        if target_path.exists() {
            let bak_path = target_path.with_file_name(format!(
                "{}.bak",
                target_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("file")
            ));
            let _ = fs::remove_file(&bak_path);
            if fs::rename(target_path, &bak_path).is_ok() {
                match fs::rename(&tmp_path, target_path) {
                    Ok(()) => {
                        let _ = fs::remove_file(&bak_path);
                        return Ok(());
                    }
                    Err(e) => {
                        let _ = fs::rename(&bak_path, target_path);
                        let _ = fs::remove_file(&tmp_path);
                        return Err(e);
                    }
                }
            }
            let _ = fs::remove_file(target_path);
        }
    }

    match fs::rename(&tmp_path, target_path) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = fs::remove_file(&tmp_path);
            Err(e)
        }
    }
}

pub fn parse_resolution(setting: &str) -> Option<(u32, u32)> {
    let trimmed = setting.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("auto") {
        return Some(crate::os::desktop::primary_screen_size());
    }
    let lower = trimmed.to_ascii_lowercase();
    let (w_str, h_str) = lower.split_once('x')?;
    let w: u32 = w_str.trim().parse().ok()?;
    let h: u32 = h_str.trim().parse().ok()?;
    if (320..=15360).contains(&w) && (240..=8640).contains(&h) {
        Some((w, h))
    } else {
        None
    }
}

pub fn resolve_resolution(setting: &str) -> (u32, u32) {
    parse_resolution(setting).unwrap_or_else(crate::os::desktop::primary_screen_size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_v1_v2_config_pascal_case() {
        let raw = r#"{
            "Source": 2,
            "Topics": "space, minimal",
            "LocalFolder": "C:\\Walls",
            "LocalRandom": false,
            "LastLocalIndex": 3,
            "Resolution": "2560x1440",
            "FitStyle": "Fit",
            "SetLockScreen": false,
            "WallhavenRatio": "match",
            "FallbackToLocal": true
        }"#;
        let mut cfg: AppConfig = serde_json::from_str(raw).unwrap();
        cfg.normalize();
        assert_eq!(cfg.source, 2);
        assert_eq!(cfg.source_enum(), WallpaperSource::LocalFolder);
        assert_eq!(cfg.last_local_index, 3);
        assert_eq!(cfg.resolution, "2560x1440");
        assert_eq!(cfg.wallhaven_ratio, "match");
        assert_eq!(cfg.monitor_mode, "Same");
        assert!(cfg.close_to_tray);
        assert!(cfg.pause_on_battery_low);
    }

    #[test]
    fn normalizes_invalid_values() {
        let mut cfg = AppConfig {
            source: 99,
            max_history: 999,
            logon_delay_seconds: 9999,
            monitor_mode: "per_monitor".into(),
            low_battery_percent: 1,
            effects: ImageEffects {
                enabled: true,
                blur_radius: 100.0,
                dim_amount: -1.0,
                vignette_strength: 5.0,
            },
            ..Default::default()
        };
        cfg.normalize();
        assert_eq!(cfg.source, 0);
        assert_eq!(cfg.max_history, 50);
        assert_eq!(cfg.logon_delay_seconds, 600);
        assert_eq!(cfg.monitor_mode, "PerMonitor");
        assert_eq!(cfg.low_battery_percent, 5);
        assert_eq!(cfg.effects.blur_radius, 24.0);
        assert_eq!(cfg.effects.dim_amount, 0.0);
        assert_eq!(cfg.effects.vignette_strength, 1.0);
    }

    #[test]
    fn parses_resolution_bounds() {
        assert_eq!(parse_resolution("1920x1080"), Some((1920, 1080)));
        assert_eq!(parse_resolution("3840 X 2160"), Some((3840, 2160)));
        assert_eq!(parse_resolution("100x100"), None);
        assert_eq!(parse_resolution("abc"), None);
    }
}
