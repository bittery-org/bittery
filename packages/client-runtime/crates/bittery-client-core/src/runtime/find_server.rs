//! What somebody may ask a Server before they have signed in to it.
use super::*;
use crate::{protocol::ServerSearch, server_address::ServerAddress};
use bittery_crypto_core::normalize_email;

impl Runtime {
    fn replaces_server_key(access: &session::Access, address: &ServerAddress) -> bool {
        address
            .tls_pin()
            .is_some_and(|new| match Self::server_pin(access, &address.url) {
                Ok(Some(known)) => new != known,
                Ok(None) => false,
                Err(_) => true,
            })
    }

    /// The same gate protects discovery, sign-in and Desktop's public questions.
    pub fn setup_address(&self, address: &str) -> Result<String, RuntimeError> {
        let typed = ServerAddress::parse(address, true)?;
        let access = self.access();
        let known = self.known_address_in(&access, address);
        if typed.tls_pin().is_none() {
            // A different base path on this TLS origin must neither get the remembered door
            // nor let the caller drop the pin.
            if let Some(pin) = Self::server_pin(&access, &typed.url)? {
                if ServerAddress::parse(&known, true)?.tls_pin() != Some(pin) {
                    return Err(RuntimeError::new(
                        RuntimeErrorCode::ServerKeyMismatch,
                        "use the paired Server address",
                    ));
                }
            }
        } else if Self::replaces_server_key(&access, &typed)
            && !access
                .approved_address
                .as_ref()
                .is_some_and(|allowed| **allowed == typed.whole())
        {
            return Err(RuntimeError::new(
                RuntimeErrorCode::ServerKeyMismatch,
                "confirm the new Server key first",
            ));
        }
        Ok(known)
    }

    pub(super) async fn find_server(
        &self,
        address: &str,
        insecure_transport_confirmed: bool,
        confirm_key: bool,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.ensure_open()?;
        let answer = |answer| Ok(RuntimeResponse::ServerSearched { answer });
        let Ok(parsed) = ServerAddress::parse(address, insecure_transport_confirmed) else {
            let is_address = ServerAddress::parse(address, true).is_ok();
            return answer(if is_address {
                ServerSearch::NotEncrypted
            } else {
                ServerSearch::NoBittery
            });
        };
        {
            let mut access = self.access();
            // The same confirmation can be retried after a failed connection. Any other
            // search or a Lock discards the question and its answer.
            let previous = access
                .pending_address
                .take()
                .or(access.approved_address.take());
            let changed = Self::replaces_server_key(&access, &parsed);
            if confirm_key {
                if !changed
                    || !previous
                        .as_ref()
                        .is_some_and(|asked| **asked == parsed.whole())
                {
                    return answer(ServerSearch::NoBittery);
                }
                access.approved_address = previous;
            } else if changed {
                access.pending_address = Some(parsed.whole().into());
                return answer(ServerSearch::KeyChanged);
            }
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
                RuntimeErrorCode::Cancelled
                | RuntimeErrorCode::RateLimited
                | RuntimeErrorCode::ServerKeyMismatch => Err(error),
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
