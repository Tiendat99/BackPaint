use crate::config::atomic_write_bytes;
use crate::logger;
use chrono::{Local, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

static HISTORY_LOCK: LazyLock<Mutex<()>> = LazyLock::new(|| Mutex::new(()));

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "PascalCase")]
pub struct HistoryEntry {
    pub timestamp_utc: String,
    pub source_label: String,
    pub source_key: String,
    pub resolution: String,
    pub file_size_bytes: u64,
    pub file_name: String,

    // v3 optional metadata
    pub dominant_colors: Vec<String>,
    pub luminance: f32,
    pub source_url: String,
    pub monitor_id: String,
    pub copyright: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct HistoryData {
    pub items: Vec<HistoryEntry>,
    pub current_index: i32,
}

impl Default for HistoryData {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            current_index: -1,
        }
    }
}

pub fn load() -> HistoryData {
    let path = logger::history_path();
    if path.exists() {
        match fs::read_to_string(&path) {
            Ok(raw) => {
                let trimmed = raw.trim_start_matches('\u{feff}');
                match serde_json::from_str::<HistoryData>(trimmed) {
                    Ok(mut data) => {
                        if data.items.is_empty() {
                            data.current_index = -1;
                        } else if data.current_index >= data.items.len() as i32 {
                            data.current_index = data.items.len() as i32 - 1;
                        }
                        return data;
                    }
                    Err(e) => logger::warn(&format!("Load history parse failed: {e}")),
                }
            }
            Err(e) => logger::warn(&format!("Load history read failed: {e}")),
        }
    }
    HistoryData::default()
}

pub fn save(data: &HistoryData) {
    if let Ok(json) = serde_json::to_string_pretty(data) {
        let _ = atomic_write_bytes(&logger::history_path(), json.as_bytes());
    }
}

pub fn get_current() -> Option<HistoryEntry> {
    let data = load();
    let idx = usize::try_from(data.current_index).ok()?;
    data.items.get(idx).cloned()
}

pub fn can_step_back() -> bool {
    let data = load();
    data.current_index > 0 && !data.items.is_empty()
}

pub fn can_step_forward() -> bool {
    let data = load();
    data.current_index >= 0 && (data.current_index as usize + 1) < data.items.len()
}

pub fn recent_keys(limit: usize) -> HashSet<String> {
    let data = load();
    let start = data.items.len().saturating_sub(limit);
    data.items[start..]
        .iter()
        .filter(|e| !e.source_key.is_empty())
        .map(|e| e.source_key.to_ascii_lowercase())
        .collect()
}

/// Returns a safe single-component filename inside `history/`, rejecting traversal attempts.
pub fn sanitize_file_name(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        return None;
    }
    if trimmed.contains('/') || trimmed.contains('\\') || trimmed.contains('\0') {
        return None;
    }
    let path = Path::new(trimmed);
    let mut comps = path.components();
    match (comps.next(), comps.next()) {
        (Some(std::path::Component::Normal(name)), None) => name.to_str().map(|s| s.to_string()),
        _ => None,
    }
}

pub fn entry_image_path(entry: &HistoryEntry) -> PathBuf {
    match sanitize_file_name(&entry.file_name) {
        Some(safe_name) => logger::history_dir().join(safe_name),
        None => logger::history_dir().join("__invalid__"),
    }
}

fn resolve_existing_hist_file(hist_dir: &Path, raw_name: &str) -> Option<PathBuf> {
    let safe_name = sanitize_file_name(raw_name)?;
    let p = hist_dir.join(safe_name);
    p.is_file().then_some(p)
}

pub fn record(
    source_jpeg_path: &Path,
    mut entry: HistoryEntry,
    max_history: i32,
) -> Option<HistoryEntry> {
    let _guard = HISTORY_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut data = load();
    let hist_dir = logger::history_dir();

    let suffix = &uuid::Uuid::new_v4().simple().to_string()[..8];
    let file_name = format!(
        "wp_{}_{}.jpg",
        Utc::now().format("%Y%m%d_%H%M%S_%3f"),
        suffix
    );
    let dst = hist_dir.join(&file_name);
    if fs::copy(source_jpeg_path, &dst).is_err() {
        return None;
    }

    let size = fs::metadata(&dst).map(|m| m.len()).unwrap_or(0);
    entry.timestamp_utc = Utc::now().to_rfc3339();
    entry.file_name = file_name;
    entry.file_size_bytes = size;

    // If user stepped back and fetched a new image, discard forward tail.
    if data.current_index >= 0 && (data.current_index as usize) + 1 < data.items.len() {
        let keep = data.current_index as usize + 1;
        for removed in data.items.drain(keep..) {
            delete_hist_file(&hist_dir, &removed.file_name);
        }
    }

    data.items.push(entry.clone());

    let cap = max_history.clamp(1, 50) as usize;
    while data.items.len() > cap {
        let old = data.items.remove(0);
        delete_hist_file(&hist_dir, &old.file_name);
    }

    data.current_index = data.items.len() as i32 - 1;
    save(&data);
    Some(entry)
}

pub fn step_back() -> Option<(HistoryEntry, PathBuf)> {
    let _guard = HISTORY_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut data = load();
    if data.items.len() < 2 || data.current_index <= 0 {
        return None;
    }
    let hist_dir = logger::history_dir();
    let mut idx = data.current_index - 1;
    while idx >= 0 {
        if let Some(candidate) = data.items.get(idx as usize).cloned()
            && let Some(p) = resolve_existing_hist_file(&hist_dir, &candidate.file_name)
        {
            data.current_index = idx;
            save(&data);
            return Some((candidate, p));
        }
        idx -= 1;
    }
    None
}

pub fn step_forward() -> Option<(HistoryEntry, PathBuf)> {
    let _guard = HISTORY_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut data = load();
    if data.items.is_empty() || data.current_index < 0 {
        return None;
    }
    let hist_dir = logger::history_dir();
    let mut idx = (data.current_index as usize) + 1;
    while idx < data.items.len() {
        let candidate = data.items[idx].clone();
        if let Some(p) = resolve_existing_hist_file(&hist_dir, &candidate.file_name) {
            data.current_index = idx as i32;
            save(&data);
            return Some((candidate, p));
        }
        idx += 1;
    }
    None
}

pub fn select_index(target_idx: usize) -> Option<(HistoryEntry, PathBuf)> {
    let _guard = HISTORY_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut data = load();
    let candidate = data.items.get(target_idx)?.clone();
    let p = resolve_existing_hist_file(&logger::history_dir(), &candidate.file_name)?;
    data.current_index = target_idx as i32;
    save(&data);
    Some((candidate, p))
}

pub fn delete_index(target_idx: usize) -> bool {
    let _guard = HISTORY_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut data = load();
    if target_idx >= data.items.len() {
        return false;
    }
    let removed = data.items.remove(target_idx);
    delete_hist_file(&logger::history_dir(), &removed.file_name);
    if data.items.is_empty() {
        data.current_index = -1;
    } else if data.current_index >= target_idx as i32 {
        data.current_index = (data.current_index - 1).max(0);
    }
    save(&data);
    true
}

pub fn save_favorite(current_image_path: &Path, current_entry: Option<&HistoryEntry>) -> Result<PathBuf, String> {
    if !current_image_path.exists() {
        return Err("No current wallpaper available to save.".to_string());
    }
    let raw_label = current_entry
        .map(|e| e.source_label.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("wallpaper");

    let clean_slug = slugify_label(raw_label);
    let file_name = format!("{}_{}.jpg", Local::now().format("%Y%m%d_%H%M%S"), clean_slug);
    let dst = logger::favorites_dir().join(file_name);
    fs::copy(current_image_path, &dst).map_err(|e| format!("Failed to save favorite: {e}"))?;
    logger::info(&format!("Saved favorite: {}", dst.display()));
    Ok(dst)
}

pub fn list_favorites() -> Vec<PathBuf> {
    let dir = logger::favorites_dir();
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .and_then(|s| s.to_str())
                    .map(|ext| {
                        matches!(
                            ext.to_ascii_lowercase().as_str(),
                            "jpg" | "jpeg" | "png" | "bmp" | "webp" | "gif" | "tiff" | "avif"
                        )
                    })
                    .unwrap_or(false)
        })
        .collect();
    files.sort_by(|a, b| {
        let ma = fs::metadata(a).and_then(|m| m.modified()).ok();
        let mb = fs::metadata(b).and_then(|m| m.modified()).ok();
        mb.cmp(&ma)
    });
    files
}

fn delete_hist_file(hist_dir: &Path, file_name: &str) {
    if let Some(safe_name) = sanitize_file_name(file_name) {
        let _ = fs::remove_file(hist_dir.join(safe_name));
    }
}

fn slugify_label(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.chars() {
        if ch.is_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch);
        } else if (ch.is_whitespace() || ch == '(' || ch == ')' || ch == ':')
            && !out.is_empty()
            && !out.ends_with('_')
        {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches('_');
    let capped: String = trimmed.chars().take(40).collect();
    let capped = capped.trim_matches('_');
    if capped.is_empty() {
        "wallpaper".to_string()
    } else {
        capped.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugifies_labels_cleanly() {
        assert_eq!(slugify_label("Wallhaven (minimal)"), "Wallhaven_minimal");
        assert_eq!(slugify_label("Local: 01_red.png"), "Local_01_redpng");
        assert_eq!(slugify_label("!!!"), "wallpaper");
    }

    #[test]
    fn rejects_path_traversal_history_filenames() {
        assert_eq!(sanitize_file_name("wp_123.jpg"), Some("wp_123.jpg".to_string()));
        assert_eq!(sanitize_file_name("../secret.txt"), None);
        assert_eq!(sanitize_file_name("..\\secret.txt"), None);
        assert_eq!(sanitize_file_name("sub/wp.jpg"), None);
        assert_eq!(sanitize_file_name("/etc/passwd"), None);
        assert_eq!(sanitize_file_name(".."), None);
        assert_eq!(sanitize_file_name("."), None);
        assert_eq!(sanitize_file_name(""), None);
    }

    #[test]
    fn preserves_unicode_in_slug_without_panicking() {
        assert_eq!(slugify_label("Hình nền Đà Lạt"), "Hình_nền_Đà_Lạt");
        let long_vi = "Hình nền thiên nhiên buổi sáng rất đẹp tại Đà Lạt Việt Nam";
        assert!(slugify_label(long_vi).chars().count() <= 40);
    }

    #[test]
    fn deserializes_v2_history_json() {
        let raw = r#"{
            "Items": [{
                "TimestampUtc": "2026-01-01T00:00:00Z",
                "SourceLabel": "Local: test.png",
                "SourceKey": "C:\\test.png",
                "Resolution": "1920x1080",
                "FileSizeBytes": 12345,
                "FileName": "wp_1.jpg"
            }],
            "CurrentIndex": 0
        }"#;
        let data: HistoryData = serde_json::from_str(raw).unwrap();
        assert_eq!(data.items.len(), 1);
        assert_eq!(data.current_index, 0);
        assert!(data.items[0].dominant_colors.is_empty());
    }
}
