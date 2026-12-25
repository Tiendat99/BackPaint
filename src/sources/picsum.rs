use super::{FetchedImage, download_bytes_with_retry};
use anyhow::Result;
use chrono::Utc;

pub fn fetch_random(res: (u32, u32)) -> Result<FetchedImage> {
    let ts = Utc::now().timestamp_nanos_opt().unwrap_or(0);
    let url = format!("https://picsum.photos/{}/{}?random={ts}", res.0, res.1);
    let bytes = download_bytes_with_retry(&url, 25, 2)?;
    Ok(FetchedImage {
        bytes,
        source_label: "Picsum".to_string(),
        source_key: url.clone(),
        source_url: url,
        copyright: String::new(),
        ext_hint: "jpg".to_string(),
    })
}
