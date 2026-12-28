//! Pictures that anybody may see, such as the sign of a website. No Account is part of it: nothing is sent
//! but the address.
use crate::NativeHttpClient;
use bittery_client_core::RuntimeError;
use std::time::Duration;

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
        let (_, bytes) = tokio::time::timeout(TAKES, self.0.send_picture(request, pin))
            .await
            .ok()??;
        Some(bytes)
    }
}
