use super::{BrowseItem, FetchedImage, download_bytes_with_retry, download_json_with_retry};
use crate::config::AppConfig;
use anyhow::{Result, anyhow};
use rand::seq::IndexedRandom;
use serde::Deserialize;
use std::collections::HashSet;

#[derive(Debug, Deserialize)]
struct UnsplashSearchResp {
    #[serde(default)]
    results: Vec<UnsplashPhoto>,
}

#[derive(Debug, Deserialize)]
struct UnsplashPhoto {
    #[serde(default)]
    id: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    alt_description: Option<String>,
    #[serde(default)]
    width: u32,
    #[serde(default)]
    height: u32,
    urls: UnsplashUrls,
    #[serde(default)]
    links: Option<UnsplashLinks>,
    user: Option<UnsplashUser>,
}

#[derive(Debug, Deserialize)]
struct UnsplashLinks {
    #[serde(default)]
    download_location: String,
}

#[derive(Debug, Deserialize)]
struct UnsplashUrls {
    #[serde(default)]
    raw: String,
    #[serde(default)]
    full: String,
    #[serde(default)]
    small: String,
}

#[derive(Debug, Deserialize)]
struct UnsplashUser {
    #[serde(default)]
    name: String,
}

fn require_key(cfg: &AppConfig) -> Result<&str> {
    let key = cfg.unsplash_api_key.trim();
    if key.is_empty() {
        return Err(anyhow!(
            "Unsplash requires an API key in Settings -> Advanced."
        ));
    }
    Ok(key)
}

/// Best-effort Unsplash download tracking ping per Unsplash API guidelines.
pub fn notify_download(cfg: &AppConfig, download_location: &str) {
    let key = cfg.unsplash_api_key.trim();
    if key.is_empty() || !download_location.starts_with("https://api.unsplash.com/") {
        return;
    }
    let sep = if download_location.contains('?') { '&' } else { '?' };
    let url = format!("{download_location}{sep}client_id={}", urlencoding::encode(key));
    let _ = super::download_bytes_with_limit(&url, 10, 0, super::MAX_JSON_BYTES);
}

pub fn fetch_random(
    cfg: &AppConfig,
    query: &str,
    recent_keys: &HashSet<String>,
) -> Result<FetchedImage> {
    let items = browse(cfg, query)?;
    if items.is_empty() {
        return Err(anyhow!("No matching Unsplash photos found."));
    }
    let fresh: Vec<&BrowseItem> = items
        .iter()
        .filter(|i| !recent_keys.contains(&i.full_url.to_ascii_lowercase()))
        .collect();
    let mut rng = rand::rng();
    let picked = if !fresh.is_empty() {
        fresh.choose(&mut rng).copied()
    } else {
        items.choose(&mut rng)
    }
    .ok_or_else(|| anyhow!("Could not select an Unsplash photo."))?;

    notify_download(cfg, &picked.download_location);
    let bytes = download_bytes_with_retry(&picked.full_url, 25, 1)?;
    Ok(FetchedImage {
        bytes,
        source_label: format!("Unsplash: {}", picked.title),
        source_key: picked.full_url.clone(),
        source_url: picked.full_url.clone(),
        copyright: picked.copyright.clone(),
        ext_hint: "jpg".to_string(),
    })
}

pub fn browse(cfg: &AppConfig, query: &str) -> Result<Vec<BrowseItem>> {
    let key = require_key(cfg)?;
    let q = if query.trim().is_empty() {
        "nature landscape"
    } else {
        query.trim()
    };
    let url = format!(
        "https://api.unsplash.com/search/photos?query={}&orientation=landscape&per_page=18&client_id={}",
        urlencoding::encode(q),
        urlencoding::encode(key)
    );
    let resp: UnsplashSearchResp = download_json_with_retry(&url, 15, 1)?;
    Ok(resp
        .results
        .into_iter()
        .map(|p| {
            let title = p
                .description
                .or(p.alt_description)
                .unwrap_or_else(|| p.id.clone());
            let author = p.user.map(|u| u.name).unwrap_or_default();
            let full = if !p.urls.full.is_empty() {
                p.urls.full
            } else {
                p.urls.raw
            };
            let download_location = p
                .links
                .map(|l| l.download_location)
                .unwrap_or_default();
            let res = format!("{}x{}", p.width, p.height);
            BrowseItem {
                id: format!("uns_{}", p.id),
                title,
                subtitle: format!("{res} · {author}"),
                thumb_url: p.urls.small,
                full_url: full,
                source_label: format!("Unsplash ({q})"),
                resolution: res,
                copyright: format!("Photo by {author} on Unsplash"),
                download_location,
            }
        })
        .collect())
}
