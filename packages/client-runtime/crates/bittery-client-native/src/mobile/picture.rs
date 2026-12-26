//! Pictures that anybody may see, such as the sign of a website. No Account is part of it: nothing is sent
//! but the address.
use crate::{exact_http_client, exact_http_url};
use bittery_client_core::RuntimeError;
use std::time::Duration;

/// Far more than such a picture needs.
const MOST_BYTES: usize = 512 * 1024;
const TAKES: Duration = Duration::from_secs(10);

pub(super) struct Pictures(reqwest::Client);

impl Pictures {
    pub(super) fn new() -> Result<Self, RuntimeError> {
        exact_http_client().map(Self)
    }

    pub(super) async fn load(&self, url: &str) -> Option<Vec<u8>> {
        let url = exact_http_url(url).ok()?;
        tokio::time::timeout(TAKES, self.read(url)).await.ok()?
    }

    async fn read(&self, url: reqwest::Url) -> Option<Vec<u8>> {
        let mut answer = self.0.get(url).send().await.ok()?;
        let kind = answer.headers().get(reqwest::header::CONTENT_TYPE)?;
        if answer.status() != 200 || !kind.to_str().ok()?.starts_with("image/") {
            return None;
        }
        let mut picture = Vec::new();
        while let Some(part) = answer.chunk().await.ok()? {
            picture.extend_from_slice(&part);
            if picture.len() > MOST_BYTES {
                return None;
            }
        }
        Some(picture)
    }
}
