//! Pictures that anybody may see, such as the sign of a website. No Account is part of it: nothing is sent
//! but the address.
use crate::client::HttpClients;
use bittery_client_core::RuntimeError;
use std::time::Duration;

/// Far more than such a picture needs.
const MOST_BYTES: usize = 512 * 1024;
const TAKES: Duration = Duration::from_secs(10);

pub(super) struct Pictures(HttpClients);

impl Pictures {
    pub(super) fn new() -> Result<Self, RuntimeError> {
        HttpClients::new().map(Self)
    }

    pub(super) async fn load(
        &self,
        url: reqwest::Url,
        pin: Option<bittery_client_core::TlsPin>,
    ) -> Option<Vec<u8>> {
        let client = self.0.for_request(pin).ok()?;
        tokio::time::timeout(TAKES, Self::read(client.get(url)))
            .await
            .ok()?
    }

    async fn read(request: reqwest::RequestBuilder) -> Option<Vec<u8>> {
        let mut answer = request.send().await.ok()?;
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
