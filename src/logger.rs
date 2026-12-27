use chrono::Local;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, OnceLock};

const MAX_LOG_BYTES: u64 = 512 * 1024;
static LOG_LOCK: LazyLock<Mutex<()>> = LazyLock::new(|| Mutex::new(()));
static MIGRATION_DONE: OnceLock<()> = OnceLock::new();

pub fn ensure_dir(path: &Path) -> PathBuf {
    let _ = fs::create_dir_all(path);
    path.to_path_buf()
}

pub fn app_data_dir() -> PathBuf {
    if let Ok(override_dir) = std::env::var("BACKPAINT_DATA_DIR") {
        let trimmed = override_dir.trim();
        if !trimmed.is_empty() {
            return ensure_dir(Path::new(trimmed));
        }
    }
    let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    let backpaint_dir = base.join("BackPaint");
    MIGRATION_DONE.get_or_init(|| {
        let prev_wallcraft_dir = base.join("Wallcraft");
        let legacy_dir = base.join("WallpaperChanger");
        if prev_wallcraft_dir.exists() {
            migrate_legacy_data_once(&prev_wallcraft_dir, &backpaint_dir);
        } else {
            migrate_legacy_data_once(&legacy_dir, &backpaint_dir);
        }
    });
    ensure_dir(&backpaint_dir)
}

/// One-time non-destructive copy of legacy data (`config.json`, `history.json`, `history/`)
/// into `%APPDATA%\BackPaint` when the new folder does not exist yet.
pub fn migrate_legacy_data_once(legacy_dir: &Path, new_dir: &Path) {
    if new_dir.exists() || !legacy_dir.exists() {
        return;
    }
    let _ = fs::create_dir_all(new_dir);
    for file in ["config.json", "history.json"] {
        let src = legacy_dir.join(file);
        if src.is_file() {
            let _ = fs::copy(&src, new_dir.join(file));
        }
    }
    let src_hist = legacy_dir.join("history");
    if src_hist.is_dir() {
        let dst_hist = new_dir.join("history");
        let _ = fs::create_dir_all(&dst_hist);
        if let Ok(entries) = fs::read_dir(&src_hist) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file()
                    && let Some(name) = p.file_name()
                {
                    let _ = fs::copy(&p, dst_hist.join(name));
                }
            }
        }
    }
}

pub fn config_path() -> PathBuf {
    app_data_dir().join("config.json")
}

pub fn history_path() -> PathBuf {
    app_data_dir().join("history.json")
}

pub fn history_dir() -> PathBuf {
    ensure_dir(&app_data_dir().join("history"))
}

pub fn thumbnails_dir() -> PathBuf {
    ensure_dir(&app_data_dir().join("cache").join("thumbnails"))
}

pub fn monitor_output_dir() -> PathBuf {
    ensure_dir(&app_data_dir().join("monitors"))
}

pub fn log_path() -> PathBuf {
    app_data_dir().join("backpaint.log")
}

pub fn log_old_path() -> PathBuf {
    app_data_dir().join("backpaint.log.old")
}

pub fn wallpaper_path() -> PathBuf {
    if let Ok(override_path) = std::env::var("BACKPAINT_OUTPUT_PATH") {
        let trimmed = override_path.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            if let Some(parent) = p.parent() {
                let _ = fs::create_dir_all(parent);
            }
            return p;
        }
    }
    let pic_dir = dirs::picture_dir().unwrap_or_else(app_data_dir);
    let _ = fs::create_dir_all(&pic_dir);
    pic_dir.join("backpaint_current.jpg")
}

pub fn favorites_dir() -> PathBuf {
    if let Ok(override_dir) = std::env::var("BACKPAINT_DATA_DIR") {
        let trimmed = override_dir.trim();
        if !trimmed.is_empty() {
            return ensure_dir(&Path::new(trimmed).join("favorites"));
        }
    }
    let pic_dir = dirs::picture_dir().unwrap_or_else(app_data_dir);
    let backpaint_fav = pic_dir.join("BackPaint Favorites");
    let prev_wallcraft_fav = pic_dir.join("Wallcraft Favorites");
    let legacy_fav = pic_dir.join("WallpaperFavorites");
    if !backpaint_fav.exists() {
        if prev_wallcraft_fav.is_dir() {
            return prev_wallcraft_fav;
        }
        if legacy_fav.is_dir() {
            return legacy_fav;
        }
    }
    ensure_dir(&backpaint_fav)
}

pub fn should_skip_os() -> bool {
    match std::env::var("BACKPAINT_SKIP_OS") {
        Ok(v) => {
            let t = v.trim();
            t == "1" || t.eq_ignore_ascii_case("true")
        }
        Err(_) => false,
    }
}

pub fn log(level: &str, message: &str) {
    let _guard = LOG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let path = log_path();
    if let Ok(meta) = fs::metadata(&path)
        && meta.len() >= MAX_LOG_BYTES
    {
        let old = log_old_path();
        let _ = fs::remove_file(&old);
        let _ = fs::rename(&path, &old);
    }

    let now = Local::now().format("%Y-%m-%d %H:%M:%S");
    let eol = if cfg!(target_os = "windows") { "\r\n" } else { "\n" };
    let line = format!("[{now}] [{level}] {message}{eol}");
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = file.write_all(line.as_bytes());
    }
}

pub fn info(message: &str) {
    log("INFO", message);
}

pub fn warn(message: &str) {
    log("WARN", message);
}

pub fn error(message: &str) {
    log("ERROR", message);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_legacy_data_once_without_overwriting() {
        let base = std::env::temp_dir().join(format!("backpaint_mig_{}", uuid::Uuid::new_v4().simple()));
        let old = base.join("old");
        let new = base.join("new");
        fs::create_dir_all(old.join("history")).unwrap();
        fs::write(old.join("config.json"), r#"{"Source":2}"#).unwrap();
        fs::write(old.join("history").join("a.jpg"), b"abc").unwrap();

        migrate_legacy_data_once(&old, &new);
        assert_eq!(fs::read_to_string(new.join("config.json")).unwrap(), r#"{"Source":2}"#);
        assert_eq!(fs::read(new.join("history").join("a.jpg")).unwrap(), b"abc");

        // Second call must not overwrite existing new data
        fs::write(new.join("config.json"), r#"{"Source":3}"#).unwrap();
        migrate_legacy_data_once(&old, &new);
        assert_eq!(fs::read_to_string(new.join("config.json")).unwrap(), r#"{"Source":3}"#);

        let _ = fs::remove_dir_all(&base);
    }
}
