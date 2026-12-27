use super::FetchedImage;
use crate::config::AppConfig;
use anyhow::{Context, Result, anyhow};
use rand::seq::IndexedRandom;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

const SUPPORTED_EXTS: &[&str] = &["jpg", "jpeg", "png", "bmp", "webp", "gif", "tiff", "tif", "avif"];

pub fn is_supported_image(path: &Path) -> bool {
    path.is_file()
        && path
            .extension()
            .and_then(|e| e.to_str())
            .map(|ext| SUPPORTED_EXTS.contains(&ext.to_ascii_lowercase().as_str()))
            .unwrap_or(false)
}

pub fn scan_folder(folder: &Path, recursive: bool) -> Vec<PathBuf> {
    let mut out = Vec::new();
    collect(folder, recursive, &mut out);
    out.sort_by(|a, b| {
        a.to_string_lossy()
            .to_ascii_lowercase()
            .cmp(&b.to_string_lossy().to_ascii_lowercase())
    });
    out
}

fn collect(dir: &Path, recursive: bool, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_symlink() {
            continue;
        }
        let path = entry.path();
        if ft.is_dir() && recursive {
            collect(&path, true, out);
        } else if ft.is_file() && is_supported_image(&path) {
            out.push(path);
        }
    }
}

pub fn has_valid_local_folder(cfg: &AppConfig) -> bool {
    let folder = cfg.local_folder.trim();
    if folder.is_empty() {
        return false;
    }
    let p = Path::new(folder);
    p.exists() && p.is_dir() && !scan_folder(p, cfg.local_recursive).is_empty()
}

pub fn pick_and_read(
    cfg: &mut AppConfig,
    recent_keys: &HashSet<String>,
    is_fallback: bool,
) -> Result<FetchedImage> {
    let folder = cfg.local_folder.trim();
    if folder.is_empty() || !Path::new(folder).is_dir() {
        return Err(anyhow!("Local folder does not exist: {folder}"));
    }

    let files = scan_folder(Path::new(folder), cfg.local_recursive);
    if files.is_empty() {
        return Err(anyhow!(
            "No supported images found (.jpg/.png/.bmp/.webp/.gif/.tiff/.avif) in: {folder}"
        ));
    }

    let idx = if cfg.local_random {
        let fresh: Vec<usize> = files
            .iter()
            .enumerate()
            .filter(|(_, p)| !recent_keys.contains(&p.to_string_lossy().to_ascii_lowercase()))
            .map(|(i, _)| i)
            .collect();
        let mut rng = rand::rng();
        if !fresh.is_empty() {
            *fresh.choose(&mut rng).unwrap_or(&0)
        } else {
            (0..files.len()).collect::<Vec<_>>().choose(&mut rng).copied().unwrap_or(0)
        }
    } else {
        let next = cfg.last_local_index.saturating_add(1);
        if next < 0 {
            0
        } else {
            (next as usize) % files.len()
        }
    };

    if !is_fallback {
        cfg.last_local_index = idx as i32;
        if let Err(e) = cfg.save() {
            crate::logger::warn(&format!("Failed to save config after local pick: {e}"));
        }
    }

    let path = &files[idx];
    let bytes = fs::read(path).with_context(|| format!("Failed to read file: {}", path.display()))?;
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("image");
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("jpg")
        .to_ascii_lowercase();

    Ok(FetchedImage {
        bytes,
        source_label: if is_fallback {
            format!("Local fallback: {file_name}")
        } else {
            format!("Local: {file_name}")
        },
        source_key: path.to_string_lossy().to_string(),
        source_url: String::new(),
        copyright: String::new(),
        ext_hint: ext,
    })
}
