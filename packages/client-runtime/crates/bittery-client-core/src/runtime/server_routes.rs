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
        change: Option<(crate::SecretString, Option<bool>)>,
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
        let Some(remove) = remove else {
            let url = Url::parse(&route).map_err(|_| invalid())?;
            return Ok(RuntimeResponse::ServerRouteHost {
                host: url.host().ok_or_else(invalid)?.to_string(),
            });
        };
        let verified = if remove {
            None
        } else {
            // This probe has no door or Account headers, follows no redirects and cannot
            // fall back to another address. Never accept a key from the candidate itself.
            Some(self.http_transport.verify_route(&route, pin).await?)
        };
        // An installation cannot carry an old copy of the routes past removal.
        let _catalog = self.catalog().await;
        let _turn = self.sign_in_of(&id).await?;
        let mut current = load().await?.ok_or_else(worker::session_required)?;
        if metadata.door != current.door
            || metadata.normalized_server_url != current.normalized_server_url
        {
            return Err(invalid());
        }
        current.routes.retain(|known| known != &route);
        if let Some(server) = verified {
            if current.routes.len() >= MOST_ROUTES {
                return Err(invalid());
            }
            // The Account's own key survives a password reset, including one
            // whose reply never arrived. Remember it before trusting this route.
            let session = self.session(&id)?;
            let keys = &session.keys;
            let private = crate::account_keys::open_private_key(
                &keys.encrypted_private_key,
                &keys.master_unlock_key,
            )?;
            let public = bittery_crypto_core::public_key_from_private(&private)
                .map_err(|_| credentials_rejected())?;
            let mut known = storage.load_known_keys(&current).await?;
            known.accept(&current.user_id, &public)?;
            storage.store_known_keys(&known).await?;
            // A planned move keeps the key but can change the kind of Server.
            current.uses_desktop_server = server.is_desktop_server().then_some(true);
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

    /// A picture carries no Account identity. Refuse to guess between different route sets.
    pub fn picture_routes(&self, url: &Url, pin: TlsPin) -> Option<DirectRoutes> {
        let access = self.access();
        let mut sources = access.accounts.values().filter(|account| {
            account.door.as_ref().and_then(|door| door.pin) == Some(pin)
                && account.identity.as_ref().is_some_and(|identity| {
                    crate::server_address::is_picture(url, &identity.server_url)
                })
        });
        let first = sources.next()?;
        sources.next().is_none().then(|| first.routes.clone())
    }
}

/// One snapshot shared by the issuing Account's HTTP requests, files and event stream.
/// Never serialized or passed to the Web executor. Withdrawal ends this snapshot for good.
#[derive(Clone, Default)]
pub struct DirectRoutes {
    pub(crate) saved: Vec<String>,
    pub(crate) withdrawn: RequestCancellation,
    desktop: bool,
    known: Arc<std::sync::Mutex<Reachable>>,
}

#[derive(Default)]
struct Reachable {
    last: Option<String>,
    discovered: Vec<String>,
}

impl DirectRoutes {
    #[doc(hidden)]
    #[cfg(feature = "binding-test-harness")]
    pub fn withdraw_after_headers_for_test(&self) -> bool {
        if self
            .known
            .lock()
            .expect("route lock poisoned")
            .last
            .is_none()
        {
            return false;
        }
        self.withdrawn.cancel();
        true
    }

    pub(crate) fn replace(&mut self, saved: &[String], desktop: bool) {
        self.withdrawn.cancel();
        *self = Self {
            saved: saved.to_owned(),
            desktop,
            ..Self::default()
        };
    }

    pub(crate) fn contains(&self, origin: &String) -> bool {
        self.saved.contains(origin)
            || self
                .known
                .lock()
                .expect("route lock poisoned")
                .discovered
                .contains(origin)
    }

    pub(crate) fn origins(&self) -> Vec<String> {
        let mut origins = self.saved.clone();
        origins.extend_from_slice(&self.known.lock().expect("route lock poisoned").discovered);
        origins
    }

    pub fn private(&self) -> bool {
        self.desktop || !self.saved.is_empty()
    }

    /// The public name is only for local discovery. It never authenticates a Server.
    pub fn local_name(pin: TlsPin) -> String {
        format!("bittery-{}.local", hex::encode(&pin[..12]))
    }

    /// Match the addresses Desktop can offer for direct HTTPS, including
    /// shared address space on private tunnels.
    pub fn private_address(url: &Url) -> bool {
        url.port() == Some(48220)
            && matches!(url.host(), Some(url::Host::Ipv4(ip))
            if ip.is_private() || matches!(ip.octets(), [100, 64..=127, _, _]))
    }

    /// Multicast lookup stays on private LAN addresses.
    pub fn discover(&self, url: &Url) -> bool {
        self.desktop
            && url.port() == Some(48220)
            && matches!(url.host(),Some(url::Host::Ipv4(ip)) if ip.is_private())
    }

    // A grant and all its bytes belong to the issuing Account, including
    // when an Item is moved between two Accounts on different Servers.
    pub(super) async fn during_transfer<T>(
        &self,
        work: impl std::future::Future<Output = Result<T, RuntimeError>>,
    ) -> Result<T, RuntimeError> {
        tokio::select! {
            biased;
            () = self.ended() => Err(RuntimeError::new(RuntimeErrorCode::Cancelled,"route withdrawn")),
            result = work => result,
        }
    }

    pub async fn ended(&self) {
        self.withdrawn.cancelled().await
    }

    pub fn candidates(&self, url: &Url) -> Vec<Url> {
        if self.withdrawn.is_cancelled() {
            return vec![];
        }
        let mut routes = vec![url.clone()];
        routes.extend(
            self.origins()
                .iter()
                .take(MOST_ROUTES + 1)
                .filter_map(|route| origin(route))
                .filter_map(|route| {
                    Url::parse(&format!("{}{}", route, &url[url::Position::BeforePath..])).ok()
                }),
        );
        if let Some(last) = &self.known.lock().expect("route lock poisoned").last {
            routes.sort_by_key(|route| route.origin().ascii_serialization() != *last);
        }
        routes
    }

    pub fn answered(&self, source: &Url, answered: &Url) {
        let origin = answered.origin().ascii_serialization();
        let mut known = self.known.lock().expect("route lock poisoned");
        if self.discover(source)
            && source.origin() != answered.origin()
            && !self.saved.contains(&origin)
        {
            known.discovered.retain(|route| *route != origin);
            known.discovered.insert(0, origin.clone());
        }
        known.last = Some(origin);
    }
}
