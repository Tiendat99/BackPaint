use crate::config::WallpaperSource;
use crate::engine::ChangeResult;
use crate::history::HistoryEntry;
use crate::i18n::{Lang, Strings, source_display_name};
use crate::logger;
use crate::os::reminder_overlay::ReminderPopup;
use crate::os::{desktop, integration};
use crate::sources::BrowseItem;
use crate::updater::UpdateCheckResult;
use std::path::PathBuf;

pub(crate) const MAX_CONCURRENT_THUMBNAILS: usize = 4;

/// Wallpaper sources ordered with zero-key and local sources first and BYOK Unsplash last.
pub fn ordered_wallpaper_sources() -> &'static [WallpaperSource] {
    &[
        WallpaperSource::BingDaily,
        WallpaperSource::WallhavenTopic,
        WallpaperSource::NasaApod,
        WallpaperSource::Wikimedia,
        WallpaperSource::Picsum,
        WallpaperSource::LocalFolder,
        WallpaperSource::Unsplash,
    ]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavPage {
    Home,
    Explore,
    Library,
    Monitors,
    Settings,
    Advanced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExploreSource {
    BingDaily,
    Wallhaven,
    NasaApod,
    Wikimedia,
    Unsplash,
}

impl ExploreSource {
    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::BingDaily => source_display_name(WallpaperSource::BingDaily, lang),
            Self::Wallhaven => "Wallhaven",
            Self::NasaApod => source_display_name(WallpaperSource::NasaApod, lang),
            Self::Wikimedia => "Wikimedia",
            Self::Unsplash => source_display_name(WallpaperSource::Unsplash, lang),
        }
    }

    pub fn all() -> &'static [ExploreSource] {
        &[
            Self::BingDaily,
            Self::Wallhaven,
            Self::NasaApod,
            Self::Wikimedia,
            Self::Unsplash,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryTab {
    History,
    Favorites,
}

pub struct LibrarySnapshot {
    pub history_items: Vec<HistoryEntry>,
    pub history_index: i32,
    pub current_entry: Option<HistoryEntry>,
    pub current_preview_path: Option<PathBuf>,
    pub can_back: bool,
    pub can_forward: bool,
    pub favorite_files: Vec<PathBuf>,
    pub monitors: Vec<desktop::MonitorInfo>,
}

pub enum WorkerEvent {
    WallpaperChanged(ChangeResult),
    ExploreLoaded(u64, ExploreSource, Result<Vec<BrowseItem>, String>),
    ThumbnailReady(u64, String, PathBuf),
    LibraryReloaded(LibrarySnapshot),
    MonitorsRefreshed(Vec<desktop::MonitorInfo>),
    SmartPauseChecked(bool),
    IconsToggled(bool),
    FavoriteSaved(Result<PathBuf, String>),
    ReminderReady(ReminderPopup),
    IntegrationRefreshed(IntegrationSnapshot),
    IntegrationActionDone(Result<String, String>),
    LegacyCleaned(integration::LegacyCleanupReport),
    UpdateChecked(Result<UpdateCheckResult, String>, bool),
    UpdateInstalled(Result<String, String>),
}

#[derive(Debug, Clone, Default)]
pub struct IntegrationSnapshot {
    pub menu_exists: bool,
    pub menu_matches: bool,
    pub legacy_menu_exists: bool,
    pub legacy_items_summary: Vec<String>,
    pub task_exists: bool,
    pub task_matches: bool,
    pub task_periodic: bool,
}

impl IntegrationSnapshot {
    pub fn query() -> Self {
        let task = integration::get_task_info();
        let legacy_hkcu = integration::find_legacy_hkcu_menus();
        let legacy_hklm = integration::find_legacy_hklm_menus();
        let legacy_tasks = integration::find_legacy_tasks();
        let mut legacy_items_summary = Vec::new();
        for k in &legacy_hkcu {
            legacy_items_summary.push(format!("menu: {k}"));
        }
        for k in &legacy_hklm {
            legacy_items_summary.push(format!("menu (admin): {k}"));
        }
        for t in &legacy_tasks {
            legacy_items_summary.push(format!("task: \\{t}"));
        }
        Self {
            menu_exists: !integration::get_menu_command_hkcu().is_empty(),
            menu_matches: integration::is_menu_pointing_to_self(),
            legacy_menu_exists: !legacy_hkcu.is_empty()
                || !legacy_hklm.is_empty()
                || !legacy_tasks.is_empty(),
            legacy_items_summary,
            task_exists: task.exists,
            task_matches: integration::is_task_pointing_to_self(&task),
            task_periodic: task.exists && !task.interval.trim().is_empty(),
        }
    }
}

/// Logs a config save error from background threads where UI state is not directly accessible.
pub fn log_save_err(context: &str, err: &dyn std::fmt::Display) {
    logger::warn(&format!("Failed to save config ({context}): {err}"));
}

/// Returns whether the internal GUI auto-rotate timer should yield to an active OS scheduler.
pub(crate) fn should_yield_to_os_scheduler(snap: &IntegrationSnapshot) -> bool {
    snap.task_matches && snap.task_periodic
}

pub fn friendly_error(raw: &str) -> String {
    let lower = raw.to_ascii_lowercase();
    if lower.contains("dns")
        || lower.contains("timed out")
        || lower.contains("timeout")
        || lower.contains("connect")
        || lower.contains("network")
    {
        return "Network error. Please check your internet connection.".to_string();
    }
    if lower.contains("unsplash") && (lower.contains("key") || lower.contains("khóa")) {
        return "Unsplash requires an API key in Settings -> Advanced.".to_string();
    }
    if lower.contains("local folder does not exist") || lower.contains("thư mục ảnh không tồn tại") {
        return "Selected local folder does not exist. Please pick it again in Settings.".to_string();
    }
    if lower.contains("no supported images found") || lower.contains("không tìm thấy ảnh hợp lệ") {
        return "No supported images found in the selected folder.".to_string();
    }
    if lower.contains("too small") || lower.contains("quá nhỏ") {
        return "Image resolution is too small for wallpaper use.".to_string();
    }
    if lower.contains("status 429") || lower.contains("429 too many") || lower.contains("rate limit") {
        return "Source is rate-limited. Please wait a moment and try again.".to_string();
    }
    if lower.contains("status 401")
        || lower.contains("401 unauthorized")
        || lower.contains("status 403")
        || lower.contains("403 forbidden")
    {
        return "Invalid API key or insufficient permissions.".to_string();
    }
    raw.to_string()
}

pub fn friendly_source_label(raw: &str, lang: Lang) -> String {
    if raw.trim().is_empty() {
        return Strings::get(lang).home_empty_title.to_string();
    }
    let s_local = source_display_name(WallpaperSource::LocalFolder, lang);
    let s_picsum = source_display_name(WallpaperSource::Picsum, lang);
    let s_bing = source_display_name(WallpaperSource::BingDaily, lang);
    let s_nasa = source_display_name(WallpaperSource::NasaApod, lang);

    if let Some(rest) = raw.strip_prefix("Local fallback:") {
        return format!("{s_local} (fallback): {}", rest.trim());
    }
    if let Some(rest) = raw.strip_prefix("Local:") {
        return format!("{s_local}: {}", rest.trim());
    }
    if let Some(rest) = raw.strip_prefix("Bing Daily 4K") {
        return format!("{s_bing}{rest}");
    }
    if let Some(rest) = raw.strip_prefix("Bing:") {
        return format!("{s_bing}: {}", rest.trim());
    }
    if let Some(rest) = raw.strip_prefix("NASA APOD") {
        return format!("{s_nasa}{rest}");
    }
    if let Some(rest) = raw.strip_prefix("NASA:") {
        return format!("{s_nasa}: {}", rest.trim());
    }
    if let Some(rest) = raw.strip_prefix("Wikimedia Commons") {
        return format!("Wikimedia{rest}");
    }
    if raw == "Picsum" || raw == "Picsum Photos" {
        return s_picsum.to_string();
    }
    raw.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordered_sources_put_unsplash_last() {
        let sources = ordered_wallpaper_sources();
        assert_eq!(sources.len(), WallpaperSource::all().len());
        assert_eq!(sources.last(), Some(&WallpaperSource::Unsplash));
        assert_eq!(sources.first(), Some(&WallpaperSource::BingDaily));
    }

    #[test]
    fn explore_source_tags_unsplash_key_and_keeps_it_last() {
        let all = ExploreSource::all();
        assert_eq!(all.last(), Some(&ExploreSource::Unsplash));
        assert!(ExploreSource::Unsplash.label(Lang::En).contains("Key"));
    }

    #[test]
    fn scheduler_yield_only_when_matching_and_periodic() {
        let mut snap = IntegrationSnapshot::default();
        assert!(!should_yield_to_os_scheduler(&snap));
        snap.task_matches = true;
        assert!(!should_yield_to_os_scheduler(&snap));
        snap.task_periodic = true;
        assert!(should_yield_to_os_scheduler(&snap));
        snap.task_matches = false;
        assert!(!should_yield_to_os_scheduler(&snap));
    }
}
