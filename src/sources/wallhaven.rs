use super::{BrowseItem, FetchedImage, download_bytes_with_retry, download_json_with_retry, url_ext_hint};
use crate::config::AppConfig;
use anyhow::{Result, anyhow};
use rand::seq::IndexedRandom;
use serde::Deserialize;
use std::collections::HashSet;

#[derive(Debug, Deserialize)]
struct WallhavenResponse {
    #[serde(default)]
    data: Vec<WallhavenItem>,
}

#[derive(Debug, Deserialize)]
struct WallhavenThumbs {
    #[serde(default)]
    large: String,
    #[serde(default)]
    small: String,
}

#[derive(Debug, Deserialize)]
struct WallhavenItem {
    #[serde(default)]
    id: String,
    #[serde(default)]
    path: String,
    #[serde(default)]
    resolution: String,
    #[serde(default)]
    category: String,
    #[serde(default)]
    thumbs: Option<WallhavenThumbs>,
}

pub fn build_query_url(
    topic: &str,
    res: (u32, u32),
    ratio_mode: &str,
    api_key: &str,
    include_atleast: bool,
    sorting: &str,
) -> String {
    let mut url = format!(
        "https://wallhaven.cc/api/v1/search?q={}&categories=111&purity=100&sorting={}",
        urlencoding::encode(topic.trim()),
        sorting
    );
    if include_atleast {
        url.push_str(&format!("&atleast={}x{}", res.0, res.1));
    }
    match ratio_mode.trim().to_ascii_lowercase().as_str() {
        "landscape" => url.push_str("&ratios=landscape"),
        "match" if res.1 > 0 => url.push_str(&format!("&ratios={}x{}", res.0, res.1)),
        _ => {}
    }
    let key = api_key.trim();
    if !key.is_empty() {
        url.push_str(&format!("&apikey={}", urlencoding::encode(key)));
    }
    url
}

pub fn fetch_random(
    cfg: &AppConfig,
    res: (u32, u32),
    recent_keys: &HashSet<String>,
) -> Result<FetchedImage> {
    let raw_topics = if cfg.topics.trim().is_empty() {
        "nature"
    } else {
        cfg.topics.as_str()
    };
    let topics: Vec<&str> = raw_topics
        .split([',', ';', '\r', '\n'])
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    let mut rng = rand::rng();
    let chosen = topics.choose(&mut rng).copied().unwrap_or("nature");

    let candidates = [
        build_query_url(chosen, res, &cfg.wallhaven_ratio, &cfg.wallhaven_api_key, true, "random"),
        build_query_url(chosen, res, &cfg.wallhaven_ratio, &cfg.wallhaven_api_key, false, "random"),
        build_query_url(chosen, res, "any", &cfg.wallhaven_api_key, false, "random"),
    ];

    let mut seen = HashSet::new();
    for url in candidates {
        if !seen.insert(url.clone()) {
            continue;
        }
        let resp: WallhavenResponse = download_json_with_retry(&url, 15, 1)?;
        let all: Vec<&WallhavenItem> = resp.data.iter().filter(|i| !i.path.is_empty()).collect();
        if all.is_empty() {
            continue;
        }
        let fresh: Vec<&WallhavenItem> = all
            .iter()
            .copied()
            .filter(|i| !recent_keys.contains(&i.path.to_ascii_lowercase()))
            .collect();
        let picked = if !fresh.is_empty() {
            fresh.choose(&mut rng).copied()
        } else {
            all.choose(&mut rng).copied()
        };
        if let Some(item) = picked {
            let bytes = download_bytes_with_retry(&item.path, 25, 2)?;
            return Ok(FetchedImage {
                bytes,
                source_label: format!("Wallhaven ({chosen})"),
                source_key: item.path.clone(),
                source_url: item.path.clone(),
                copyright: String::new(),
                ext_hint: url_ext_hint(&item.path),
            });
        }
    }

    Err(anyhow!("No Wallhaven images found for topic: {chosen}"))
}

pub fn browse(cfg: &AppConfig, query: &str, res: (u32, u32)) -> Result<Vec<BrowseItem>> {
    let q = if query.trim().is_empty() {
        "landscape"
    } else {
        query.trim()
    };
    let url = build_query_url(q, res, &cfg.wallhaven_ratio, &cfg.wallhaven_api_key, false, "toplist");
    let resp: WallhavenResponse = download_json_with_retry(&url, 15, 1)?;
    Ok(resp
        .data
        .into_iter()
        .filter(|i| !i.path.is_empty())
        .take(18)
        .map(|i| {
            let thumb = i
                .thumbs
                .as_ref()
                .map(|t| if !t.large.is_empty() { &t.large } else { &t.small })
                .cloned()
                .unwrap_or_else(|| i.path.clone());
            BrowseItem {
                id: format!("wh_{}", i.id),
                title: format!("Wallhaven {}", i.id),
                subtitle: format!("{} · {}", i.resolution, i.category),
                thumb_url: thumb,
                full_url: i.path,
                source_label: format!("Wallhaven ({q})"),
                resolution: i.resolution,
                copyright: String::new(),
                download_location: String::new(),
            }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_wallhaven_url_with_ratio_and_key() {
        let u = build_query_url("dark forest", (2560, 1440), "match", "abc123", true, "random");
        assert!(u.contains("q=dark%20forest"));
        assert!(u.contains("atleast=2560x1440"));
        assert!(u.contains("ratios=2560x1440"));
        assert!(u.contains("apikey=abc123"));
    }
}
