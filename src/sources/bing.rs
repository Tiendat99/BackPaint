use super::{BrowseItem, FetchedImage, download_bytes_with_retry, download_json_with_retry};
use crate::config::AppConfig;
use anyhow::{Result, anyhow};
use rand::seq::IndexedRandom;
use serde::Deserialize;
use std::collections::HashSet;

#[derive(Debug, Deserialize)]
struct BingArchive {
    #[serde(default)]
    images: Vec<BingImage>,
}

#[derive(Debug, Deserialize)]
struct BingImage {
    #[serde(default)]
    urlbase: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    copyright: String,
    #[serde(default)]
    startdate: String,
}

fn archive_url(market: &str) -> String {
    let mkt = if market.trim().is_empty() {
        "en-US"
    } else {
        market.trim()
    };
    format!(
        "https://www.bing.com/HPImageArchive.aspx?format=js&idx=0&n=8&mkt={}",
        urlencoding::encode(mkt)
    )
}

fn uhd_url(img: &BingImage) -> String {
    if !img.urlbase.is_empty() {
        format!("https://www.bing.com{}_UHD.jpg", img.urlbase)
    } else if img.url.starts_with("http") {
        img.url.clone()
    } else {
        format!("https://www.bing.com{}", img.url)
    }
}

fn fhd_url(img: &BingImage) -> String {
    if img.url.starts_with("http") {
        img.url.clone()
    } else {
        format!("https://www.bing.com{}", img.url)
    }
}

pub fn fetch_random(cfg: &AppConfig, recent_keys: &HashSet<String>) -> Result<FetchedImage> {
    let resp: BingArchive = download_json_with_retry(&archive_url(&cfg.bing_market), 15, 2)?;
    if resp.images.is_empty() {
        return Err(anyhow!("Bing Daily returned no images."));
    }
    let fresh: Vec<&BingImage> = resp
        .images
        .iter()
        .filter(|i| !recent_keys.contains(&uhd_url(i).to_ascii_lowercase()))
        .collect();
    let mut rng = rand::rng();
    let picked = if !fresh.is_empty() {
        fresh.choose(&mut rng).copied()
    } else {
        Some(&resp.images[0])
    }
    .ok_or_else(|| anyhow!("Could not select a Bing Daily image."))?;

    let primary = uhd_url(picked);
    let bytes = download_bytes_with_retry(&primary, 25, 1)
        .or_else(|_| download_bytes_with_retry(&fhd_url(picked), 25, 1))?;

    let label = if picked.title.is_empty() {
        "Bing Daily 4K".to_string()
    } else {
        format!("Bing: {}", picked.title)
    };
    Ok(FetchedImage {
        bytes,
        source_label: label,
        source_key: primary.clone(),
        source_url: primary,
        copyright: picked.copyright.clone(),
        ext_hint: "jpg".to_string(),
    })
}

pub fn browse(cfg: &AppConfig) -> Result<Vec<BrowseItem>> {
    let resp: BingArchive = download_json_with_retry(&archive_url(&cfg.bing_market), 15, 1)?;
    Ok(resp
        .images
        .into_iter()
        .map(|i| {
            let full = uhd_url(&i);
            let thumb = if !i.urlbase.is_empty() {
                format!("https://www.bing.com{}_400x240.jpg", i.urlbase)
            } else {
                fhd_url(&i)
            };
            BrowseItem {
                id: format!("bing_{}", i.startdate),
                title: if i.title.is_empty() {
                    i.startdate.clone()
                } else {
                    i.title
                },
                subtitle: i.startdate,
                thumb_url: thumb,
                full_url: full,
                source_label: "Bing Daily 4K".to_string(),
                resolution: "UHD / 4K".to_string(),
                copyright: i.copyright,
                download_location: String::new(),
            }
        })
        .collect())
}
