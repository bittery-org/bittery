//! One way out for Core's requests, Sync streams, files and the public questions before sign-in.
//! Desktop can also have the Server in this process. Its address stays the same across restarts
//! and never goes to the network, even while the database is unavailable.

use crate::http::invocation_error;
use bittery_client_core::{RuntimeError, RuntimeErrorCode, TlsPin};
use reqwest::{Request, RequestBuilder, Response};
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub struct NativeHttpClient {
    network: Arc<HttpClients>,
    #[cfg(feature = "desktop")]
    local: tokio::sync::watch::Sender<Option<axum::Router>>,
}

impl NativeHttpClient {
    pub fn new() -> Result<Self, RuntimeError> {
        Ok(Self {
            network: Arc::new(HttpClients::new()?),
            #[cfg(feature = "desktop")]
            local: Default::default(),
        })
    }

    #[cfg(test)]
    pub(crate) fn trusting(root: reqwest::Certificate) -> Self {
        Self {
            network: Arc::new(HttpClients {
                system: exact_builder().tls_certs_only([root]).build().unwrap(),
                pinned: Mutex::new(None),
            }),
            #[cfg(feature = "desktop")]
            local: Default::default(),
        }
    }

    #[cfg(feature = "desktop")]
    pub fn set_local_server(&self, router: Option<axum::Router>) {
        self.local.send_replace(router);
    }

    pub fn request(&self, method: reqwest::Method, url: reqwest::Url) -> RequestBuilder {
        self.network.system.request(method, url)
    }

    pub async fn send(
        &self,
        request: RequestBuilder,
        pin: Option<TlsPin>,
    ) -> Result<Option<Response>, RuntimeError> {
        self.execute(request.build().map_err(|_| invocation_error())?, pin)
            .await
    }

    pub(crate) async fn execute(
        &self,
        request: Request,
        pin: Option<TlsPin>,
    ) -> Result<Option<Response>, RuntimeError> {
        #[cfg(feature = "desktop")]
        if request.url().origin().ascii_serialization() == bittery_client_core::LOCAL_ORIGIN {
            if pin.is_some() {
                return Err(invocation_error());
            }
            return Ok(self.local_response(request).await);
        }
        let client = self.network.for_request(pin)?;
        match client.execute(request).await {
            Ok(response) => Ok(Some(response)),
            Err(error) if crate::tls::is_key_mismatch(&error) => Err(key_mismatch()),
            Err(_) => Ok(None),
        }
    }

    #[cfg(feature = "desktop")]
    async fn local_response(&self, request: Request) -> Option<Response> {
        use axum::{extract::ConnectInfo, http};
        use std::net::{Ipv4Addr, SocketAddr};
        use tower::ServiceExt;

        let router = self.local.borrow().clone()?;
        let mut request = http::Request::try_from(request).ok()?;
        let peer = SocketAddr::from((Ipv4Addr::LOCALHOST, 0));
        request.extensions_mut().insert(ConnectInfo(peer));
        let response = router.oneshot(request).await.ok()?;
        // In particular, never buffer the stream of Sync events or an Attachment.
        let response = response.map(|body| reqwest::Body::wrap_stream(body.into_data_stream()));
        Some(response.into())
    }
}

/// Never reuse a system-trusted connection for a pinned request or across a key change.
/// Keep only the most recent pinned pool. A succession of scans cannot grow the cache.
pub(crate) struct HttpClients {
    system: reqwest::Client,
    pinned: Mutex<Option<(TlsPin, reqwest::Client)>>,
}

impl HttpClients {
    pub(crate) fn new() -> Result<Self, RuntimeError> {
        let system = exact_builder().build().map_err(|_| invocation_error())?;
        Ok(Self {
            system,
            pinned: Mutex::new(None),
        })
    }

    pub(crate) fn for_request(&self, pin: Option<TlsPin>) -> Result<reqwest::Client, RuntimeError> {
        let Some(pin) = pin else {
            return Ok(self.system.clone());
        };
        let mut cached = self
            .pinned
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if let Some((_, client)) = cached.as_ref().filter(|(key, _)| key == &pin) {
            return Ok(client.clone());
        }
        let tls = crate::tls::config(pin).map_err(|_| invocation_error())?;
        let client = exact_builder()
            .https_only(true)
            .tls_backend_preconfigured(tls)
            .build()
            .map_err(|_| invocation_error())?;
        *cached = Some((pin, client.clone()));
        Ok(client)
    }
}

fn key_mismatch() -> RuntimeError {
    RuntimeError {
        code: RuntimeErrorCode::ServerKeyMismatch,
        message: "the Server key does not match".into(),
        team_page_problem: None,
    }
}

fn exact_builder() -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .referer(false)
        .no_gzip()
        .no_brotli()
        .no_deflate()
        .no_zstd()
}

// Used by scripts/self-hosting/protected-backups.py. The test Server issues a certificate
// for home.test. Route only that name to the ephemeral loopback listener without DNS or a proxy.
#[cfg(test)]
#[tokio::test]
#[ignore = "the protected backup flow supplies the synthetic address on stdin"]
async fn restored_server_with_native_pinning() {
    use bittery_client_core::ServerAddress;
    let (address, expected): (String, bool) = serde_json::from_reader(std::io::stdin()).unwrap();
    let server = ServerAddress::parse(&address, false).unwrap();
    assert_eq!(server.url.host_str(), Some("home.test"));
    let pin = server.tls_pin().unwrap();
    let client = NativeHttpClient::new().unwrap();
    let resolved = exact_builder()
        .no_proxy()
        .resolve("home.test", "127.0.0.1:0".parse().unwrap())
        .https_only(true)
        .tls_backend_preconfigured(crate::tls::config(pin).unwrap())
        .build()
        .unwrap();
    *client.network.pinned.lock().unwrap() = Some((pin, resolved));
    let (name, door) = server.header().unwrap();
    let url = server.url.join("/api/v1/auth/registration-status").unwrap();
    let request = client
        .request(reqwest::Method::GET, url)
        .header(name, &*door);
    let response = client.send(request, Some(pin)).await;
    if expected {
        assert_eq!(response.unwrap().unwrap().status(), 200);
    } else {
        assert_eq!(
            response.unwrap_err().code,
            RuntimeErrorCode::ServerKeyMismatch
        );
    }
}
