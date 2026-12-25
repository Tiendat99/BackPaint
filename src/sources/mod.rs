pub mod bing;
pub mod local;
pub mod nasa;
pub mod picsum;
pub mod unsplash;
pub mod wallhaven;
pub mod wikimedia;

use crate::config::APP_VERSION;
use crate::logger;
use anyhow::{Context, Result, anyhow};
use reqwest::blocking::Client;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct FetchedImage {
    pub bytes: Vec<u8>,
    pub source_label: String,
    pub source_key: String,
    pub source_url: String,
    pub copyright: String,
    pub ext_hint: String,
}

#[derive(Debug, Clone)]
pub struct BrowseItem {
    pub id: String,
    pub title: String,
    #[allow(dead_code)]
    pub subtitle: String,
    pub thumb_url: String,
    pub full_url: String,
    #[allow(dead_code)]
    pub source_label: String,
    #[allow(dead_code)]
    pub resolution: String,
    pub copyright: String,
}

pub fn build_http_client(timeout_secs: u64) -> Result<Client> {
    Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .user_agent(format!(
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Wallcraft/{APP_VERSION}"
        ))
        .redirect(reqwest::redirect::Policy::limited(10))
        .build()
        .context("Không thể khởi tạo HTTP client")
}

pub fn download_bytes_with_retry(url: &str, timeout_secs: u64, max_retries: usize) -> Result<Vec<u8>> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err(anyhow!("URL không hợp lệ: {url}"));
    }

    let client = build_http_client(timeout_secs)?;
    let backoffs = [800u64, 2000, 4000];
    let mut last_err = None;

    for attempt in 0..=max_retries {
        match client.get(url).send().and_then(|r| r.error_for_status()) {
            Ok(resp) => match resp.bytes() {
                Ok(bytes) => {
                    if bytes.is_empty() {
                        last_err = Some(anyhow!("Phản hồi ảnh rỗng từ {url}"));
                    } else {
                        return Ok(bytes.to_vec());
                    }
                }
                Err(e) => last_err = Some(e.into()),
            },
            Err(e) => last_err = Some(e.into()),
        }

        if attempt < max_retries {
            let wait = backoffs[attempt.min(backoffs.len() - 1)];
            logger::warn(&format!(
                "Download lỗi (lần {}/{}), thử lại sau {wait}ms: {}",
                attempt + 1,
                max_retries + 1,
                last_err.as_ref().map(|e| e.to_string()).unwrap_or_default()
            ));
            std::thread::sleep(Duration::from_millis(wait));
        }
    }

    Err(last_err.unwrap_or_else(|| anyhow!("Download thất bại: {url}")))
}

pub fn download_json_with_retry<T: serde::de::DeserializeOwned>(
    url: &str,
    timeout_secs: u64,
    max_retries: usize,
) -> Result<T> {
    let bytes = download_bytes_with_retry(url, timeout_secs, max_retries)?;
    serde_json::from_slice(&bytes).context("Không parse được JSON phản hồi từ API")
}

pub fn url_ext_hint(url: &str) -> String {
    let clean = url.split('?').next().unwrap_or(url);
    clean
        .rsplit('.')
        .next()
        .map(|s| s.to_ascii_lowercase())
        .filter(|s| s.len() <= 5)
        .unwrap_or_else(|| "jpg".to_string())
}
