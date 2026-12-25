use super::{BrowseItem, FetchedImage, download_bytes_with_retry, download_json_with_retry, url_ext_hint};
use crate::config::AppConfig;
use anyhow::{Result, anyhow};
use rand::seq::IndexedRandom;
use serde::Deserialize;
use std::collections::HashSet;

#[derive(Debug, Deserialize)]
struct ApodItem {
    #[serde(default)]
    date: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    copyright: String,
    #[serde(default)]
    media_type: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    hdurl: String,
}

fn api_url(api_key: &str, count: u32) -> String {
    let key = if api_key.trim().is_empty() {
        "DEMO_KEY"
    } else {
        api_key.trim()
    };
    format!(
        "https://api.nasa.gov/planetary/apod?api_key={}&count={count}",
        urlencoding::encode(key)
    )
}

pub fn fetch_random(cfg: &AppConfig, recent_keys: &HashSet<String>) -> Result<FetchedImage> {
    let items: Vec<ApodItem> = download_json_with_retry(&api_url(&cfg.nasa_api_key, 10), 20, 1)?;
    let images: Vec<ApodItem> = items
        .into_iter()
        .filter(|i| i.media_type.eq_ignore_ascii_case("image") && (!i.hdurl.is_empty() || !i.url.is_empty()))
        .collect();
    if images.is_empty() {
        return Err(anyhow!("Hiện chưa lấy được ảnh từ NASA. Vui lòng thử lại sau ít phút."));
    }

    let fresh: Vec<&ApodItem> = images
        .iter()
        .filter(|i| {
            let u = if !i.hdurl.is_empty() { &i.hdurl } else { &i.url };
            !recent_keys.contains(&u.to_ascii_lowercase())
        })
        .collect();
    let mut rng = rand::rng();
    let picked = if !fresh.is_empty() {
        fresh.choose(&mut rng).copied()
    } else {
        images.choose(&mut rng)
    }
    .ok_or_else(|| anyhow!("Không chọn được ảnh NASA APOD."))?;

    let target_url = if !picked.hdurl.is_empty() {
        &picked.hdurl
    } else {
        &picked.url
    };
    let bytes = download_bytes_with_retry(target_url, 30, 1)?;
    Ok(FetchedImage {
        bytes,
        source_label: format!("NASA APOD: {}", picked.title),
        source_key: target_url.clone(),
        source_url: target_url.clone(),
        copyright: picked.copyright.trim().to_string(),
        ext_hint: url_ext_hint(target_url),
    })
}

pub fn browse(cfg: &AppConfig) -> Result<Vec<BrowseItem>> {
    let items: Vec<ApodItem> = download_json_with_retry(&api_url(&cfg.nasa_api_key, 12), 20, 1)?;
    Ok(items
        .into_iter()
        .filter(|i| i.media_type.eq_ignore_ascii_case("image") && (!i.hdurl.is_empty() || !i.url.is_empty()))
        .map(|i| {
            let full = if !i.hdurl.is_empty() { i.hdurl } else { i.url.clone() };
            BrowseItem {
                id: format!("nasa_{}", i.date),
                title: i.title,
                subtitle: i.date,
                thumb_url: i.url,
                full_url: full,
                source_label: "NASA APOD".to_string(),
                resolution: "HD".to_string(),
                copyright: i.copyright.trim().to_string(),
            }
        })
        .collect())
}
