//! An additional way to reach an already paired Server. The first address remains the
//! identity for the Account, its KDF profile, known keys, Session and Replica.
use super::*;
use crate::{auth_http::ClientPlatform, platform_storage::AccountMetadataDocument};
use url::Url;

const MOST_ROUTES: usize = 4;

fn invalid() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthenticationUnavailable,
        "use a direct HTTPS origin",
    )
}

fn origin(text: &str) -> Option<String> {
    let authority = text.strip_prefix("https://")?;
    let authority = authority.strip_suffix('/').unwrap_or(authority);
    if authority.contains(['/', '\\', '?', '#', '@']) || authority.chars().any(char::is_whitespace)
    {
        return None;
    }
    let url = Url::parse(text).ok()?;
    (url.port() != Some(0)).then(|| url.origin().ascii_serialization())
}

fn hint(text: &str, metadata: &AccountMetadataDocument) -> Result<String, RuntimeError> {
    let text = text.trim();
    if text.len() > 2048 {
        return Err(invalid());
    }
    if let Some((base, _)) = text.split_once("/open#") {
        let address = ServerAddress::parse(text, false)?;
        if address.tls_pin().is_none() || address.door != metadata.door {
            return Err(RuntimeError::new(
                RuntimeErrorCode::ServerKeyMismatch,
                "use the code for this Server",
            ));
        }
        return origin(base).ok_or_else(invalid);
    }
    origin(text).ok_or_else(invalid)
}

impl Runtime {
    pub(super) async fn server_routes(
        &self,
        id: AccountId,
        change: Option<(crate::SecretString, bool)>,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let state = self.require_snapshot(&id)?;
        let storage = &self.platform_storage;
        let load = || storage.load_account_metadata(&id, &state.incarnation);
        let metadata = load().await?.ok_or_else(worker::session_required)?;
        let native = self.auth_client_config.as_ref().is_some_and(|config| {
            matches!(
                config.platform,
                ClientPlatform::Desktop | ClientPlatform::Mobile
            )
        });
        let pin = metadata.door.as_ref().and_then(|door| door.pin);
        let Some(pin) = pin.filter(|_| native && origin(&metadata.normalized_server_url).is_some())
        else {
            return if change.is_none() {
                Ok(RuntimeResponse::ServerRoutes { origins: None })
            } else {
                Err(invalid())
            };
        };
        let Some((text, remove)) = change else {
            return Ok(RuntimeResponse::ServerRoutes {
                origins: Some(metadata.routes),
            });
        };
        let route = hint(&text, &metadata)?;
        if route == metadata.normalized_server_url {
            return Err(invalid());
        }
        if !remove {
            // This probe has no door or Account headers, follows no redirects and cannot
            // fall back to another address. Never accept a key from the candidate itself.
            self.http_transport.verify_route(&route, pin).await?;
        }
        let _turn = self.sign_in_of(&id).await?;
        let mut current = load().await?.ok_or_else(worker::session_required)?;
        if metadata.door != current.door
            || metadata.normalized_server_url != current.normalized_server_url
        {
            return Err(invalid());
        }
        current.routes.retain(|known| known != &route);
        if !remove {
            if current.routes.len() >= MOST_ROUTES {
                return Err(invalid());
            }
            current.routes.insert(0, route);
        }
        storage.store_account_metadata(&current).await?;
        {
            let mut access = self.access();
            let account = access.account(&id);
            account.describe(&current);
            if !remove && account.waiting_reason == Some(AccountWaitingReason::ServerKeyMismatch) {
                account.waiting_reason = None;
            }
        }
        self.publish_change();
        self.note_network_returned();
        Ok(RuntimeResponse::ServerRoutes {
            origins: Some(current.routes),
        })
    }

    /// The native transport asks again on every request, even on a long-lived Sync worker.
    /// No origin inherits another's secrets from a pasted address or a shared DNS name.
    pub fn direct_routes(&self, url: &Url, pin: TlsPin) -> Vec<Url> {
        let source = url.origin().ascii_serialization();
        let access = self.access();
        let Some(account) = access.accounts.values().find(|account| {
            account.door.as_ref().and_then(|door| door.pin) == Some(pin)
                && account
                    .identity
                    .as_ref()
                    .is_some_and(|identity| identity.server_url == source)
                && !account.routes.is_empty()
        }) else {
            return Vec::new();
        };
        let mut routes = vec![url.clone()];
        routes.extend(
            account
                .routes
                .iter()
                .take(MOST_ROUTES)
                .filter_map(|route| origin(route))
                .filter_map(|route| {
                    Url::parse(&format!("{}{}", route, &url[url::Position::BeforePath..])).ok()
                }),
        );
        if let Some(last) = &account.responding {
            routes.sort_by_key(|route| route.origin().ascii_serialization() != *last);
        }
        routes
    }

    pub fn route_answered(&self, source: &Url, pin: TlsPin, answered: &Url) {
        let source = source.origin().ascii_serialization();
        let destination = answered.origin().ascii_serialization();
        for account in self.access().accounts.values_mut() {
            if account.door.as_ref().and_then(|door| door.pin) == Some(pin)
                && account
                    .identity
                    .as_ref()
                    .is_some_and(|identity| identity.server_url == source)
                && (destination == source || account.routes.contains(&destination))
            {
                account.responding = Some(destination.clone());
            }
        }
    }
}
