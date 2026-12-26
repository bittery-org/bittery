//! What somebody may ask a Server before they have signed in to it.
use super::*;
use crate::{protocol::ServerSearch, server_address::ServerAddress};
use bittery_crypto_core::normalize_email;

impl Runtime {
    pub(super) async fn find_server(
        &self,
        address: &str,
        insecure_transport_confirmed: bool,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.ensure_open()?;
        let answer = |answer| Ok(RuntimeResponse::ServerSearched { answer });
        if ServerAddress::parse(address, insecure_transport_confirmed).is_err() {
            let is_address = ServerAddress::parse(address, true).is_ok();
            return answer(if is_address {
                ServerSearch::NotEncrypted
            } else {
                ServerSearch::NoBittery
            });
        }
        let http = self.sessionless_http(address, insecure_transport_confirmed)?;
        let has_secret = http.door().is_some();
        let found = async {
            // Everybody may ask this one, so it says whether a Bittery is there.
            let metadata = http.server_metadata(cancellation.clone()).await?;
            http.registration_status(cancellation).await?;
            Ok::<_, RuntimeError>(metadata)
        };
        match found.await {
            Ok(metadata) => answer(ServerSearch::Found {
                server_url: http.whole_address(),
                sends_mail: metadata.capabilities.iter().any(|it| it == "mail"),
            }),
            Err(error) => match error.code {
                RuntimeErrorCode::Cancelled | RuntimeErrorCode::RateLimited => Err(error),
                RuntimeErrorCode::ServerClosed => answer(ServerSearch::Closed { has_secret }),
                RuntimeErrorCode::ConnectionRequired => answer(ServerSearch::Silent),
                _ => answer(ServerSearch::NoBittery),
            },
        }
    }

    pub(super) async fn read_secret_key_hint(
        &self,
        server_url: &str,
        email: &str,
        insecure_transport_confirmed: bool,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.ensure_open()?;
        let http = self.sessionless_http(server_url, insecure_transport_confirmed)?;
        let email = normalize_email(email);
        let hint = http.secret_key_hint(&email, cancellation).await?;
        let hint = Some(hint).filter(|hint| !hint.is_empty());
        Ok(RuntimeResponse::SecretKeyHintRead { hint })
    }
}
