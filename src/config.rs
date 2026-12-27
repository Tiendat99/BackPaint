use crate::logger;
use crate::secrets;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::Path;
use uuid::Uuid;

pub const APP_NAME: &str = "BackPaint";
pub const APP_DISPLAY_NAME: &str = "Back Pain't";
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

    #[cfg(test)]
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
    pub dark_mode: Option<bool>,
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
            menu_label: APP_DISPLAY_NAME.to_string(),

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
            close_to_tray: false,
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
            dark_mode: None,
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
            self.max_history = 20;
        } else if self.max_history > 50 {
            self.max_history = 50;
        }
        if self.interval_minutes < 0 {
            self.interval_minutes = 0;
        }
        // Keep legacy `internal_interval_minutes` synchronized with single source of truth `interval_minutes`.
        if self.interval_minutes == 0 && self.internal_interval_minutes > 0 {
            self.interval_minutes = self.internal_interval_minutes.min(10_080) as i32;
        } else {
            self.internal_interval_minutes = self.interval_minutes.max(0) as u32;
        }
        self.logon_delay_seconds = self.logon_delay_seconds.clamp(0, 600);
        if self.menu_label.trim().is_empty() {
            self.menu_label = APP_DISPLAY_NAME.to_string();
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
        self.reminder_interval_minutes = self.reminder_interval_minutes.clamp(0, 240);
        self.effects.normalize();
    }

    fn load_from_disk() -> Self {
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
        Self::default()
    }

    /// Populates empty API key fields from the provided secret store.
    /// Returns a flag array aligned with `secrets::MANAGED_KEYS` marking keys found in the store.
    pub fn hydrate_secrets_with(&mut self, store: &dyn secrets::SecretStore) -> [bool; 3] {
        let mut found = [false; 3];
        let slots = [
            (secrets::KEY_WALLHAVEN, &mut self.wallhaven_api_key),
            (secrets::KEY_NASA, &mut self.nasa_api_key),
            (secrets::KEY_UNSPLASH, &mut self.unsplash_api_key),
        ];
        for (idx, (key, field)) in slots.into_iter().enumerate() {
            if field.trim().is_empty() {
                match store.get(key) {
                    Ok(Some(val)) if !val.trim().is_empty() => {
                        *field = val;
                        found[idx] = true;
                    }
                    Ok(_) => {}
                    Err(e) => {
                        logger::warn(&format!("Failed to read {key} from OS keyring: {e}"));
                    }
                }
            }
        }
        found
    }

    /// Writes non-empty API keys to the provided secret store and clears them from the returned
    /// disk copy so plaintext secrets are not persisted in `config.json`.
    /// Empty keys whose corresponding `delete_if_empty` entry is `true` are deleted from the store.
    /// Returns `(disk_copy, stored_after_op, all_keyring_writes_succeeded)`.
    pub fn persist_secrets_and_redact_with(
        &self,
        store: &dyn secrets::SecretStore,
        delete_if_empty: &[bool; 3],
    ) -> (AppConfig, [bool; 3], bool) {
        let mut disk_copy = self.clone();
        disk_copy.normalize();
        let mut all_ok = true;
        let mut stored_state = *delete_if_empty;
        let mut first_err: Option<String> = None;

        let slots = [
            (secrets::KEY_WALLHAVEN, &mut disk_copy.wallhaven_api_key),
            (secrets::KEY_NASA, &mut disk_copy.nasa_api_key),
            (secrets::KEY_UNSPLASH, &mut disk_copy.unsplash_api_key),
        ];
        for (idx, (key, field)) in slots.into_iter().enumerate() {
            let trimmed = field.trim();
            if trimmed.is_empty() {
                if delete_if_empty[idx] {
                    match store.delete(key) {
                        Ok(()) => stored_state[idx] = false,
                        Err(e) => {
                            logger::warn(&format!("Failed to delete {key} from OS keyring: {e}"));
                        }
                    }
                }
                continue;
            }
            match store.set(key, trimmed) {
                Ok(()) => {
                    // Redact plaintext key from config.json now that OS keyring holds it.
                    field.clear();
                    stored_state[idx] = true;
                }
                Err(e) => {
                    all_ok = false;
                    if first_err.is_none() {
                        first_err = Some(e.to_string());
                    }
                }
            }
        }

        if let Some(reason) = first_err {
            secrets::warn_fallback_once(&reason);
        }
        (disk_copy, stored_state, all_ok)
    }

    pub fn load() -> Self {
        let mut cfg = Self::load_from_disk();
        if !secrets::is_disabled() {
            let found = cfg.hydrate_secrets_with(&secrets::OsSecretStore);
            for (idx, key) in secrets::MANAGED_KEYS.iter().enumerate() {
                if found[idx] {
                    secrets::mark_known_stored(key, true);
                }
            }
        }
        cfg
    }

    pub fn save(&self) -> io::Result<()> {
        let copy = if secrets::is_disabled() {
            let mut c = self.clone();
            c.normalize();
            c
        } else {
            let known = [
                secrets::is_known_stored(secrets::KEY_WALLHAVEN),
                secrets::is_known_stored(secrets::KEY_NASA),
                secrets::is_known_stored(secrets::KEY_UNSPLASH),
            ];
            let (disk_copy, updated_known, _all_ok) =
                self.persist_secrets_and_redact_with(&secrets::OsSecretStore, &known);
            for (idx, key) in secrets::MANAGED_KEYS.iter().enumerate() {
                secrets::mark_known_stored(key, updated_known[idx]);
            }
            disk_copy
        };
        let json = serde_json::to_string_pretty(&copy)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let path = logger::config_path();
        atomic_write_bytes(&path, json.as_bytes())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
        }
        Ok(())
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

    if let Err(e) = fs::write(&tmp_path, data) {
        let _ = fs::remove_file(&tmp_path);
        return Err(e);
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
        assert!(!cfg.close_to_tray);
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

    #[test]
    fn syncs_legacy_and_primary_interval_fields() {
        let mut cfg = AppConfig {
            interval_minutes: 0,
            internal_interval_minutes: 60,
            dark_mode: Some(false),
            ..Default::default()
        };
        cfg.normalize();
        assert_eq!(cfg.interval_minutes, 60);
        assert_eq!(cfg.internal_interval_minutes, 60);
        assert_eq!(cfg.dark_mode, Some(false));

        cfg.interval_minutes = 120;
        cfg.normalize();
        assert_eq!(cfg.internal_interval_minutes, 120);
    }

    struct MockSecretStore {
        entries: std::cell::RefCell<HashMap<String, String>>,
        fail_writes: bool,
    }

    impl MockSecretStore {
        fn new() -> Self {
            Self {
                entries: std::cell::RefCell::new(HashMap::new()),
                fail_writes: false,
            }
        }

        fn failing() -> Self {
            Self {
                entries: std::cell::RefCell::new(HashMap::new()),
                fail_writes: true,
            }
        }
    }

    impl secrets::SecretStore for MockSecretStore {
        fn get(&self, key: &str) -> io::Result<Option<String>> {
            Ok(self.entries.borrow().get(key).cloned())
        }

        fn set(&self, key: &str, value: &str) -> io::Result<()> {
            if self.fail_writes {
                return Err(io::Error::new(
                    io::ErrorKind::NotConnected,
                    "mock keyring unavailable",
                ));
            }
            self.entries
                .borrow_mut()
                .insert(key.to_string(), value.to_string());
            Ok(())
        }

        fn delete(&self, key: &str) -> io::Result<()> {
            self.entries.borrow_mut().remove(key);
            Ok(())
        }
    }

    #[test]
    fn redacts_api_keys_to_keyring_and_hydrates_on_load() {
        let store = MockSecretStore::new();
        let cfg = AppConfig {
            wallhaven_api_key: "wh_secret_123".into(),
            nasa_api_key: "nasa_secret_456".into(),
            unsplash_api_key: "un_secret_789".into(),
            ..Default::default()
        };

        let (disk_copy, stored, all_ok) =
            cfg.persist_secrets_and_redact_with(&store, &[false; 3]);
        assert!(all_ok);
        assert_eq!(stored, [true, true, true]);
        assert!(disk_copy.wallhaven_api_key.is_empty());
        assert!(disk_copy.nasa_api_key.is_empty());
        assert!(disk_copy.unsplash_api_key.is_empty());

        let json = serde_json::to_string(&disk_copy).unwrap();
        assert!(!json.contains("wh_secret_123"));
        assert!(!json.contains("nasa_secret_456"));
        assert!(!json.contains("un_secret_789"));

        let mut reloaded: AppConfig = serde_json::from_str(&json).unwrap();
        let found = reloaded.hydrate_secrets_with(&store);
        assert_eq!(found, [true, true, true]);
        assert_eq!(reloaded.wallhaven_api_key, "wh_secret_123");
        assert_eq!(reloaded.nasa_api_key, "nasa_secret_456");
        assert_eq!(reloaded.unsplash_api_key, "un_secret_789");
    }

    #[test]
    fn keeps_existing_plaintext_key_if_keyring_unavailable_and_does_not_overwrite_non_empty() {
        let failing = MockSecretStore::failing();
        let cfg = AppConfig {
            wallhaven_api_key: "wh_fallback".into(),
            ..Default::default()
        };
        let (disk_copy, stored, all_ok) =
            cfg.persist_secrets_and_redact_with(&failing, &[false; 3]);
        assert!(!all_ok);
        assert_eq!(stored, [false, false, false]);
        assert_eq!(disk_copy.wallhaven_api_key, "wh_fallback");

        let store = MockSecretStore::new();
        store
            .entries
            .borrow_mut()
            .insert(secrets::KEY_WALLHAVEN.into(), "from_keyring".into());
        let mut with_existing = AppConfig {
            wallhaven_api_key: "from_disk".into(),
            ..Default::default()
        };
        let found = with_existing.hydrate_secrets_with(&store);
        assert_eq!(found, [false, false, false]);
        assert_eq!(with_existing.wallhaven_api_key, "from_disk");
    }

    #[test]
    fn deletes_cleared_key_from_keyring_when_previously_stored() {
        let store = MockSecretStore::new();
        store
            .entries
            .borrow_mut()
            .insert(secrets::KEY_NASA.into(), "old_nasa".into());

        let cleared = AppConfig {
            nasa_api_key: String::new(),
            ..Default::default()
        };
        let (_disk, stored, all_ok) =
            cleared.persist_secrets_and_redact_with(&store, &[false, true, false]);
        assert!(all_ok);
        assert_eq!(stored, [false, false, false]);
        assert!(store.entries.borrow().get(secrets::KEY_NASA).is_none());
    }
}
