//! Pictures that anybody may see, such as the sign of a website. No Account is part of it: nothing is sent
//! but the address.
use crate::NativeHttpClient;
use bittery_client_core::RuntimeError;
use std::time::Duration;

/// Far more than such a picture needs.
const MOST_BYTES: usize = 512 * 1024;
const TAKES: Duration = Duration::from_secs(10);

pub(super) struct Pictures(pub(super) NativeHttpClient);

impl Pictures {
    pub(super) fn new() -> Result<Self, RuntimeError> {
        NativeHttpClient::new().map(Self)
    }

    pub(super) async fn load(
        &self,
        url: reqwest::Url,
        pin: Option<bittery_client_core::TlsPin>,
    ) -> Option<Vec<u8>> {
        let request = self.0.request(reqwest::Method::GET, url);
        tokio::time::timeout(TAKES, self.read(request, pin))
            .await
            .ok()?
    }

    async fn read(
        &self,
        request: reqwest::RequestBuilder,
        pin: Option<bittery_client_core::TlsPin>,
    ) -> Option<Vec<u8>> {
        let mut answer = self.0.send_picture(request, pin).await.ok()??;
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
