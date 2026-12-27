use super::{
    BrowseItem, FetchedImage, download_bytes_with_retry, download_json_with_retry, url_ext_hint,
};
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

#[derive(Debug, Deserialize)]
struct NasaSearchResp {
    #[serde(default)]
    collection: NasaCollection,
}

#[derive(Debug, Default, Deserialize)]
struct NasaCollection {
    #[serde(default)]
    items: Vec<NasaSearchItem>,
}

#[derive(Debug, Deserialize)]
struct NasaSearchItem {
    #[serde(default)]
    data: Vec<NasaItemMeta>,
    #[serde(default)]
    links: Vec<NasaLink>,
}

#[derive(Debug, Deserialize)]
struct NasaItemMeta {
    #[serde(default)]
    nasa_id: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    secondary_creator: String,
    #[serde(default)]
    center: String,
    #[serde(default)]
    date_created: String,
}

#[derive(Debug, Deserialize)]
struct NasaLink {
    #[serde(default)]
    href: String,
    #[serde(default)]
    rel: String,
    #[serde(default)]
    render: String,
    #[serde(default)]
    width: u32,
    #[serde(default)]
    height: u32,
}

const SPACE_QUERIES: &[&str] = &[
    "nebula",
    "james webb",
    "galaxy",
    "aurora earth",
    "saturn",
    "milky way",
    "mars landscape",
    "earth from space",
];

fn apod_url(api_key: &str, count: u32) -> String {
    format!(
        "https://api.nasa.gov/planetary/apod?api_key={}&count={count}",
        urlencoding::encode(api_key.trim())
    )
}

fn library_search_url(query: &str, page_size: u32) -> String {
    format!(
        "https://images-api.nasa.gov/search?q={}&media_type=image&page_size={page_size}",
        urlencoding::encode(query.trim())
    )
}

fn ensure_https(url: &str) -> String {
    if let Some(rest) = url.strip_prefix("http://") {
        format!("https://{rest}")
    } else {
        url.to_string()
    }
}

fn is_supported_image_url(url: &str) -> bool {
    let lower = url.split('?').next().unwrap_or(url).to_ascii_lowercase();
    lower.ends_with(".jpg") || lower.ends_with(".jpeg") || lower.ends_with(".png")
}

fn pick_library_urls(links: &[NasaLink]) -> Option<(String, String, u32, u32)> {
    let image_links: Vec<&NasaLink> = links
        .iter()
        .filter(|l| {
            !l.href.is_empty()
                && (l.render.is_empty() || l.render.eq_ignore_ascii_case("image"))
                && is_supported_image_url(&l.href)
        })
        .collect();
    if image_links.is_empty() {
        return None;
    }

    // Prefer high-res landscape ~orig/~large/~medium JPGs over tiny thumbs.
    let full = image_links
        .iter()
        .find(|l| l.rel.eq_ignore_ascii_case("canonical") && l.width >= 1000 && l.width >= l.height)
        .or_else(|| {
            image_links
                .iter()
                .find(|l| l.href.contains("~large.") || l.href.contains("~orig."))
        })
        .or_else(|| image_links.iter().find(|l| l.href.contains("~medium.")))
        .or_else(|| image_links.first())?;

    // Skip strongly portrait images when dimensions are known.
    if full.width > 0 && full.height > 0 && full.height > full.width {
        return None;
    }

    let thumb = image_links
        .iter()
        .find(|l| l.href.contains("~medium."))
        .or_else(|| image_links.iter().find(|l| l.rel.eq_ignore_ascii_case("preview")))
        .or_else(|| image_links.first())?;

    Some((
        ensure_https(&thumb.href),
        ensure_https(&full.href),
        full.width,
        full.height,
    ))
}

fn browse_library_with_query(query: &str, page_size: u32) -> Result<Vec<BrowseItem>> {
    let resp: NasaSearchResp =
        download_json_with_retry(&library_search_url(query, page_size), 15, 1)?;
    let mut out = Vec::new();
    for item in resp.collection.items {
        let Some(meta) = item.data.into_iter().next() else {
            continue;
        };
        let Some((thumb_url, full_url, w, h)) = pick_library_urls(&item.links) else {
            continue;
        };
        let title = if meta.title.trim().is_empty() {
            meta.nasa_id.clone()
        } else {
            meta.title
        };
        let credit = if !meta.secondary_creator.trim().is_empty() {
            meta.secondary_creator
        } else if !meta.center.trim().is_empty() {
            format!("NASA/{}", meta.center)
        } else {
            "NASA Image Library".to_string()
        };
        let date = meta.date_created.chars().take(10).collect::<String>();
        let resolution = if w > 0 && h > 0 {
            format!("{w}x{h}")
        } else {
            "HD".to_string()
        };
        out.push(BrowseItem {
            id: format!("nasa_{}", meta.nasa_id),
            title,
            subtitle: date,
            thumb_url,
            full_url,
            source_label: "NASA".to_string(),
            resolution,
            copyright: credit,
            download_location: String::new(),
        });
    }
    Ok(out)
}

fn browse_apod(api_key: &str) -> Result<Vec<BrowseItem>> {
    let items: Vec<ApodItem> = download_json_with_retry(&apod_url(api_key, 12), 10, 0)?;
    Ok(items
        .into_iter()
        .filter(|i| {
            i.media_type.eq_ignore_ascii_case("image") && (!i.hdurl.is_empty() || !i.url.is_empty())
        })
        .map(|i| {
            let full = ensure_https(if !i.hdurl.is_empty() {
                &i.hdurl
            } else {
                &i.url
            });
            let thumb = ensure_https(&i.url);
            BrowseItem {
                id: format!("nasa_{}", i.date),
                title: i.title,
                subtitle: i.date,
                thumb_url: thumb,
                full_url: full,
                source_label: "NASA APOD".to_string(),
                resolution: "HD".to_string(),
                copyright: i.copyright.trim().to_string(),
                download_location: String::new(),
            }
        })
        .collect())
}

pub fn fetch_random(cfg: &AppConfig, recent_keys: &HashSet<String>) -> Result<FetchedImage> {
    let mut items = Vec::new();
    let user_key = cfg.nasa_api_key.trim();
    if !user_key.is_empty()
        && let Ok(apod_items) = browse_apod(user_key)
    {
        items = apod_items;
    }
    if items.is_empty() {
        let mut rng = rand::rng();
        let q = SPACE_QUERIES.choose(&mut rng).copied().unwrap_or("nebula");
        items = browse_library_with_query(q, 24)?;
    }
    if items.is_empty() {
        return Err(anyhow!(
            "Could not fetch NASA images right now. Please try again shortly."
        ));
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
    .ok_or_else(|| anyhow!("Could not select a NASA image."))?;

    let bytes = download_bytes_with_retry(&picked.full_url, 30, 1)?;
    Ok(FetchedImage {
        bytes,
        source_label: format!("NASA: {}", picked.title),
        source_key: picked.full_url.clone(),
        source_url: picked.full_url.clone(),
        copyright: picked.copyright.clone(),
        ext_hint: url_ext_hint(&picked.full_url),
    })
}

pub fn browse(cfg: &AppConfig) -> Result<Vec<BrowseItem>> {
    let user_key = cfg.nasa_api_key.trim();
    if !user_key.is_empty()
        && let Ok(apod_items) = browse_apod(user_key)
        && !apod_items.is_empty()
    {
        return Ok(apod_items);
    }
    let items = browse_library_with_query("nebula galaxy", 24)?;
    Ok(items.into_iter().take(18).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upgrades_http_to_https() {
        assert_eq!(
            ensure_https("http://images-assets.nasa.gov/image/a/a~orig.jpg"),
            "https://images-assets.nasa.gov/image/a/a~orig.jpg"
        );
    }

    #[test]
    fn picks_landscape_canonical_over_thumb() {
        let links = vec![
            NasaLink {
                href: "http://example.com/a~thumb.jpg".into(),
                rel: "preview".into(),
                render: "image".into(),
                width: 640,
                height: 360,
            },
            NasaLink {
                href: "http://example.com/a~orig.jpg".into(),
                rel: "canonical".into(),
                render: "image".into(),
                width: 2800,
                height: 1400,
            },
        ];
        let (thumb, full, w, h) = pick_library_urls(&links).unwrap();
        assert_eq!(thumb, "https://example.com/a~thumb.jpg");
        assert_eq!(full, "https://example.com/a~orig.jpg");
        assert_eq!((w, h), (2800, 1400));
    }

    #[test]
    fn skips_portrait_images() {
        let links = vec![NasaLink {
            href: "https://example.com/p~orig.jpg".into(),
            rel: "canonical".into(),
            render: "image".into(),
            width: 800,
            height: 1600,
        }];
        assert!(pick_library_urls(&links).is_none());
    }
}
