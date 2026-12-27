pub mod bing;
pub mod local;
pub mod nasa;
pub mod picsum;
pub mod unsplash;
pub mod wallhaven;
pub mod wikimedia;

use crate::config::{APP_VERSION, GITHUB_REPO};
use crate::logger;
use anyhow::{Context, Result, anyhow};
use reqwest::blocking::Client;
use std::io::Read;
use std::sync::LazyLock;
use std::time::Duration;

pub const MAX_IMAGE_BYTES: usize = 50 * 1024 * 1024; // 50 MiB
pub const MAX_JSON_BYTES: usize = 5 * 1024 * 1024; // 5 MiB
pub const MAX_UPDATE_ARCHIVE_BYTES: usize = 150 * 1024 * 1024; // 150 MiB

static SHARED_CLIENT: LazyLock<Result<Client, String>> = LazyLock::new(|| {
    Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .user_agent(format!(
            "BackPaint/{APP_VERSION} (+https://github.com/{GITHUB_REPO})"
        ))
        .redirect(reqwest::redirect::Policy::limited(10))
        .build()
        .map_err(|e| format!("Failed to initialize HTTP client: {e}"))
});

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
    #[allow(dead_code)]
    pub download_location: String,
}

pub fn shared_http_client() -> Result<&'static Client> {
    SHARED_CLIENT
        .as_ref()
        .map_err(|e| anyhow!("{e}"))
}

#[allow(dead_code)]
pub fn build_http_client(timeout_secs: u64) -> Result<Client> {
    Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .user_agent(format!(
            "BackPaint/{APP_VERSION} (+https://github.com/{GITHUB_REPO})"
        ))
        .redirect(reqwest::redirect::Policy::limited(10))
        .build()
        .context("Failed to initialize HTTP client")
}

pub fn download_bytes_with_limit(
    url: &str,
    timeout_secs: u64,
    max_retries: usize,
    max_bytes: usize,
) -> Result<Vec<u8>> {
    if !url.starts_with("https://") {
        return Err(anyhow!("Invalid URL (HTTPS required): {url}"));
    }

    let client = shared_http_client()?;
    let backoffs = [800u64, 2000, 4000];
    let mut last_err = None;

    for attempt in 0..=max_retries {
        match client
            .get(url)
            .timeout(Duration::from_secs(timeout_secs))
            .send()
            .and_then(|r| r.error_for_status())
        {
            Ok(resp) => {
                if let Some(len) = resp.content_length()
                    && len > max_bytes as u64
                {
                    return Err(anyhow!(
                        "Response too large ({len} bytes, limit {max_bytes} bytes): {url}"
                    ));
                }
                let mut buf = Vec::new();
                match resp.take((max_bytes as u64).saturating_add(1)).read_to_end(&mut buf) {
                    Ok(_) => {
                        if buf.len() > max_bytes {
                            return Err(anyhow!(
                                "Response exceeded limit ({max_bytes} bytes): {url}"
                            ));
                        }
                        if buf.is_empty() {
                            last_err = Some(anyhow!("Empty response from {url}"));
                        } else {
                            return Ok(buf);
                        }
                    }
                    Err(e) => last_err = Some(e.into()),
                }
            }
            Err(e) => last_err = Some(e.into()),
        }

        if attempt < max_retries {
            let wait = backoffs[attempt.min(backoffs.len() - 1)];
            logger::warn(&format!(
                "Download failed (attempt {}/{}), retrying in {wait}ms: {}",
                attempt + 1,
                max_retries + 1,
                last_err.as_ref().map(|e| e.to_string()).unwrap_or_default()
            ));
            std::thread::sleep(Duration::from_millis(wait));
        }
    }

    Err(last_err.unwrap_or_else(|| anyhow!("Download failed: {url}")))
}

pub fn download_bytes_with_retry(url: &str, timeout_secs: u64, max_retries: usize) -> Result<Vec<u8>> {
    download_bytes_with_limit(url, timeout_secs, max_retries, MAX_IMAGE_BYTES)
}

pub fn download_json_with_retry<T: serde::de::DeserializeOwned>(
    url: &str,
    timeout_secs: u64,
    max_retries: usize,
) -> Result<T> {
    let bytes = download_bytes_with_limit(url, timeout_secs, max_retries, MAX_JSON_BYTES)?;
    serde_json::from_slice(&bytes).context("Failed to parse JSON response from API")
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_https_download_urls() {
        assert!(download_bytes_with_retry("http://example.com/a.jpg", 5, 0).is_err());
        assert!(download_bytes_with_retry("file:///etc/passwd", 5, 0).is_err());
    }
}
