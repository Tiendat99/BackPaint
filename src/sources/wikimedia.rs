use super::{BrowseItem, FetchedImage, download_bytes_with_retry, download_json_with_retry, url_ext_hint};
use anyhow::{Result, anyhow};
use rand::seq::IndexedRandom;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Deserialize)]
struct WikiResp {
    #[serde(default)]
    query: Option<WikiQuery>,
}

#[derive(Debug, Deserialize)]
struct WikiQuery {
    #[serde(default)]
    pages: HashMap<String, WikiPage>,
}

#[derive(Debug, Deserialize)]
struct WikiPage {
    #[serde(default)]
    title: String,
    #[serde(default)]
    imageinfo: Vec<WikiImageInfo>,
}

#[derive(Debug, Deserialize)]
struct WikiImageInfo {
    #[serde(default)]
    url: String,
    #[serde(default)]
    thumburl: String,
    #[serde(default)]
    width: u32,
    #[serde(default)]
    height: u32,
    #[serde(default)]
    mime: String,
}

fn search_url(query: &str, limit: u32) -> String {
    let q = if query.trim().is_empty() {
        "landscape mountain sunset featured"
    } else {
        query.trim()
    };
    format!(
        "https://commons.wikimedia.org/w/api.php?action=query&generator=search&gsrnamespace=6&gsrsearch={}&gsrlimit={limit}&prop=imageinfo&iiprop=url|size|mime&iiurlwidth=480&format=json",
        urlencoding::encode(&format!("filetype:bitmap {q}"))
    )
}

fn parse_valid_pages(resp: WikiResp) -> Vec<(String, WikiImageInfo)> {
    resp.query
        .map(|q| {
            q.pages
                .into_values()
                .filter_map(|p| {
                    let info = p.imageinfo.into_iter().next()?;
                    let mime_ok = matches!(info.mime.as_str(), "image/jpeg" | "image/png" | "image/webp");
                    if mime_ok && info.width >= 1280 && info.height >= 720 && info.width >= info.height && !info.url.is_empty() {
                        Some((p.title, info))
                    } else {
                        None
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn fetch_random(query: &str, recent_keys: &HashSet<String>) -> Result<FetchedImage> {
    let resp: WikiResp = download_json_with_retry(&search_url(query, 25), 20, 1)?;
    let pages = parse_valid_pages(resp);
    if pages.is_empty() {
        return Err(anyhow!("No suitable landscape images found on Wikimedia Commons."));
    }
    let fresh: Vec<&(String, WikiImageInfo)> = pages
        .iter()
        .filter(|(_, info)| !recent_keys.contains(&info.url.to_ascii_lowercase()))
        .collect();
    let mut rng = rand::rng();
    let (title, info) = if !fresh.is_empty() {
        fresh.choose(&mut rng).copied()
    } else {
        pages.choose(&mut rng)
    }
    .ok_or_else(|| anyhow!("Could not select a Wikimedia image."))?;

    let bytes = download_bytes_with_retry(&info.url, 30, 1)?;
    let clean_title = title.strip_prefix("File:").unwrap_or(title);
    Ok(FetchedImage {
        bytes,
        source_label: format!("Wikimedia: {clean_title}"),
        source_key: info.url.clone(),
        source_url: info.url.clone(),
        copyright: "Wikimedia Commons".to_string(),
        ext_hint: url_ext_hint(&info.url),
    })
}

pub fn browse(query: &str) -> Result<Vec<BrowseItem>> {
    let resp: WikiResp = download_json_with_retry(&search_url(query, 25), 20, 1)?;
    Ok(parse_valid_pages(resp)
        .into_iter()
        .take(18)
        .map(|(title, info)| {
            let clean = title.strip_prefix("File:").unwrap_or(&title).to_string();
            let res = format!("{}x{}", info.width, info.height);
            let thumb = if !info.thumburl.is_empty() {
                info.thumburl
            } else {
                info.url.clone()
            };
            let hash = crate::updater::sha256_hex(info.url.as_bytes());
            BrowseItem {
                id: format!("wiki_{}", &hash[..12]),
                title: clean,
                subtitle: res.clone(),
                thumb_url: thumb,
                full_url: info.url,
                source_label: "Wikimedia Commons".to_string(),
                resolution: res,
                copyright: "Wikimedia Commons".to_string(),
                download_location: String::new(),
            }
        })
        .collect())
}
