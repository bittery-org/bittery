//! One way out for Core's requests, Sync streams, files and the public questions before sign-in.
//! Desktop can also have the Server in this process. Its address stays the same across restarts
//! and never goes to the network, even while the database is unavailable.

use crate::http::invocation_error;
use bittery_client_core::{RuntimeError, RuntimeErrorCode, TlsPin};
use reqwest::{Request, RequestBuilder, Response};
use std::{
    sync::{Arc, Mutex, Weak},
    time::Duration,
};

#[derive(Clone)]
pub struct NativeHttpClient {
    network: Arc<HttpClients>,
    routes: Arc<Mutex<Weak<bittery_client_core::Runtime>>>,
    #[cfg(feature = "desktop")]
    local: tokio::sync::watch::Sender<Option<axum::Router>>,
}

impl NativeHttpClient {
    pub fn new() -> Result<Self, RuntimeError> {
        Ok(Self {
            routes: Default::default(),
            network: Arc::new(HttpClients::new()?),
            #[cfg(feature = "desktop")]
            local: Default::default(),
        })
    }

    #[cfg(test)]
    pub(crate) fn trusting(root: reqwest::Certificate) -> Self {
        Self {
            routes: Default::default(),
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

    pub(crate) fn use_routes(&self, core: &Arc<bittery_client_core::Runtime>) {
        *self.routes.lock().expect("route lock poisoned") = Arc::downgrade(core);
    }

    pub(crate) async fn verify_route(
        &self,
        origin: &str,
        pin: TlsPin,
    ) -> Result<Vec<u8>, RuntimeError> {
        let unavailable = || RuntimeError {
            code: RuntimeErrorCode::ConnectionRequired,
            message: "cannot verify this Server address".into(),
            team_page_problem: None,
        };
        let client = self.network.client(Some(pin), true)?;
        match client
            .get(format!("{origin}/api/meta"))
            .timeout(Duration::from_secs(6))
            .send()
            .await
        {
            Ok(reply) if reply.status() == 200 => crate::http::read_body(reply, 64 * 1024, None)
                .await
                .map_err(|_| unavailable()),
            Err(error) if crate::tls::is_key_mismatch(&error) => Err(key_mismatch()),
            _ => Err(unavailable()),
        }
    }

    pub fn request(&self, method: reqwest::Method, url: reqwest::Url) -> RequestBuilder {
        self.network.system.request(method, url)
    }

    pub async fn send(
        &self,
        request: RequestBuilder,
        pin: Option<TlsPin>,
    ) -> Result<Option<Response>, RuntimeError> {
        self.execute(request.build().map_err(|_| invocation_error())?, pin, None)
            .await
    }

    pub async fn send_picture(
        &self,
        request: RequestBuilder,
        pin: Option<TlsPin>,
    ) -> Option<(reqwest::header::HeaderValue, Vec<u8>)> {
        let request = request.build().ok()?;
        let runtime = self.routes.lock().expect("route lock poisoned").upgrade();
        let routes = pin.and_then(|key| runtime?.picture_routes(request.url(), key));
        let answer = self.execute(request, pin, routes.as_ref()).await.ok()??;
        let kind = answer.headers().get(reqwest::header::CONTENT_TYPE)?.clone();
        if answer.status() != 200 || !kind.to_str().ok()?.starts_with("image/") {
            return None;
        }
        let bytes = crate::http::read_body(answer, 512 * 1024, routes.as_ref())
            .await
            .ok()?;
        Some((kind, bytes))
    }

    pub(crate) async fn execute(
        &self,
        request: Request,
        pin: Option<TlsPin>,
        routes: Option<&bittery_client_core::DirectRoutes>,
    ) -> Result<Option<Response>, RuntimeError> {
        #[cfg(feature = "desktop")]
        if request.url().origin().ascii_serialization() == bittery_client_core::LOCAL_ORIGIN {
            if pin.is_some() {
                return Err(invocation_error());
            }
            return Ok(self.local_response(request).await);
        }
        let local = bittery_client_core::DirectRoutes::private_address(request.url());
        let client = self
            .network
            .client(pin, local || routes.is_some_and(|it| it.private()))?;
        // Object storage uses the exact signed address from its grant. Only a
        // reusable Account request or a picture may try another connection.
        if let (Some(key), Some(routes)) = (pin, routes) {
            let response = tokio::select! {
                biased;
                ()=routes.ended()=>return Ok(None),
                result=try_routes(&client,&request,routes.candidates(request.url()), rediscover(routes,request.url(),key))=>result?,
            };
            if let Some(answer) = &response {
                routes.answered(request.url(), answer.url());
            }
            return Ok(response);
        }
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

/// A silent route cannot clear a warning from another address. Stop at
/// the first verified answer or any failure that could follow a send.
async fn try_routes(
    client: &reqwest::Client,
    request: &Request,
    routes: Vec<reqwest::Url>,
    discovery: impl std::future::Future<Output = Vec<reqwest::Url>>,
) -> Result<Option<Response>, RuntimeError> {
    let mut mismatch = false;
    let mut attempts = routes.clone().into_iter();
    let mut discovery = Some(discovery);
    loop {
        let Some(route) = attempts.next() else {
            let Some(find) = discovery.take() else { break };
            let mut found = find.await;
            found.retain(|route| !routes.contains(route));
            attempts = found.into_iter();
            continue;
        };
        let mut attempt = request.try_clone().ok_or_else(invocation_error)?;
        *attempt.url_mut() = route;
        match client.execute(attempt).await {
            Ok(response) => return Ok(Some(response)),
            Err(error) if crate::tls::is_key_mismatch(&error) => mismatch = true,
            Err(error) if error.is_connect() => {}
            // Even a lost reply may have committed. Core owns the next attempt.
            Err(_) => return Ok(None),
        }
    }
    if mismatch {
        Err(key_mismatch())
    } else {
        Ok(None)
    }
}

/// The OS resolver on Android recognizes the literal suffix ".local".
async fn rediscover(
    routes: &bittery_client_core::DirectRoutes,
    url: &reqwest::Url,
    key: TlsPin,
) -> Vec<reqwest::Url> {
    if !routes.discover(url) {
        return Vec::new();
    }
    let host = bittery_client_core::DirectRoutes::local_name(key);
    let resolve = tokio::net::lookup_host((host, 48220));
    match tokio::time::timeout(Duration::from_secs(3), resolve).await {
        Ok(Ok(found)) => discovery_answers(url, found),
        _ => Vec::new(),
    }
}

/// Preserve the original port and path. Each answer still has to pass
/// the normal IP SAN and key checks before any HTTP can be sent.
fn discovery_answers(
    url: &reqwest::Url,
    found: impl Iterator<Item = std::net::SocketAddr>,
) -> Vec<reqwest::Url> {
    let mut answers = Vec::new();
    for peer in found {
        if matches!(peer.ip(), std::net::IpAddr::V4(addr) if addr.is_private()) {
            let mut answer = url.clone();
            if answer.set_ip_host(peer.ip()).is_ok() && !answers.contains(&answer) {
                answers.push(answer);
                if answers.len() == 8 {
                    break;
                }
            }
        }
    }
    answers
}

/// Never reuse a system-trusted connection for a pinned request or across a key change.
/// Keep only the most recent pinned pool. A succession of scans cannot grow the cache.
pub(crate) struct HttpClients {
    system: reqwest::Client,
    pinned: Mutex<Option<(TlsPin, bool, reqwest::Client)>>,
}

impl HttpClients {
    pub(crate) fn new() -> Result<Self, RuntimeError> {
        let system = exact_builder().build().map_err(|_| invocation_error())?;
        Ok(Self {
            system,
            pinned: Mutex::new(None),
        })
    }

    #[cfg(test)]
    pub(crate) fn for_request(&self, pin: Option<TlsPin>) -> Result<reqwest::Client, RuntimeError> {
        self.client(pin, false)
    }

    fn client(&self, pin: Option<TlsPin>, direct: bool) -> Result<reqwest::Client, RuntimeError> {
        let Some(pin) = pin else {
            return Ok(self.system.clone());
        };
        let mut cached = self
            .pinned
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if let Some((_, _, client)) = cached
            .as_ref()
            .filter(|(key, scope, _)| key == &pin && *scope == direct)
        {
            return Ok(client.clone());
        }
        let tls = crate::tls::config(pin).map_err(|_| invocation_error())?;
        let builder = exact_builder().https_only(true);
        let builder = if direct {
            builder.no_proxy().connect_timeout(Duration::from_secs(3))
        } else {
            builder
        };
        let client = builder
            .tls_backend_preconfigured(tls)
            .build()
            .map_err(|_| invocation_error())?;
        *cached = Some((pin, direct, client.clone()));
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
    *client.network.pinned.lock().unwrap() = Some((pin, false, resolved));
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

#[cfg(test)]
mod tests {
    use super::*;
    use rcgen::{CertificateParams, KeyPair, PublicKeyData};
    use rustls::{pki_types::PrivatePkcs8KeyDer, ServerConfig};
    use sha2::{Digest, Sha256};
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };
    use tokio_rustls::TlsAcceptor;

    struct Peer {
        listener: TcpListener,
        acceptor: TlsAcceptor,
    }

    impl Peer {
        async fn new(key: &KeyPair, host: &str) -> Self {
            let certificate = CertificateParams::new(vec![host.to_owned()])
                .unwrap()
                .self_signed(key)
                .unwrap();
            let config = ServerConfig::builder_with_provider(Arc::new(
                rustls::crypto::aws_lc_rs::default_provider(),
            ))
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(
                vec![certificate.der().clone()],
                PrivatePkcs8KeyDer::from(key.serialize_der()).into(),
            )
            .unwrap();
            Self {
                listener: TcpListener::bind("127.0.0.1:0").await.unwrap(),
                acceptor: TlsAcceptor::from(Arc::new(config)),
            }
        }

        fn url(&self) -> reqwest::Url {
            format!("https://{}/api/meta", self.listener.local_addr().unwrap())
                .parse()
                .unwrap()
        }

        async fn received(&self, reply: bool) -> Vec<u8> {
            let (socket, _) = self.listener.accept().await.unwrap();
            let Ok(mut tls) = self.acceptor.accept(socket).await else {
                return Vec::new();
            };
            let mut read = Vec::new();
            while !read.ends_with(b"\r\n\r\n") {
                let Ok(byte) = tls.read_u8().await else { break };
                read.push(byte);
                assert!(read.len() < 4096);
            }
            if reply {
                tls.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                    .await
                    .unwrap();
            }
            read
        }
    }

    #[test]
    fn shared_address_space_uses_direct_https_without_multicast_discovery() {
        for (ip, local) in [
            ("100.63.255.255", false),
            ("100.64.0.1", true),
            ("100.127.255.254", true),
            ("100.128.0.1", false),
        ] {
            let url = reqwest::Url::parse(&format!("https://{ip}:48220/api/meta")).unwrap();
            assert_eq!(
                bittery_client_core::DirectRoutes::private_address(&url),
                local
            );
            assert!(
                discovery_answers(&url, [format!("{ip}:48220").parse().unwrap()].into_iter())
                    .is_empty()
            );
        }
    }

    #[test]
    fn discovery_keeps_distinct_private_answers_and_the_requested_path() {
        assert!(bittery_client_core::DirectRoutes::local_name([1; 32]).ends_with(".local"));
        let url = reqwest::Url::parse("https://192.168.1.1:48220/api/meta").unwrap();
        let answers = discovery_answers(
            &url,
            [
                "192.168.1.1:80",
                "127.0.0.1:123",
                "192.168.1.1:124",
                "203.0.113.1:80",
                "10.0.1.2:111",
            ]
            .into_iter()
            .map(|s| s.parse().unwrap()),
        );
        assert_eq!(
            answers.iter().map(|u| u.as_str()).collect::<Vec<_>>(),
            [url.as_str(), "https://10.0.1.2:48220/api/meta"]
        );
    }

    #[tokio::test]
    async fn routes_never_send_http_to_a_different_host_or_key_or_replay_a_lost_reply() {
        let key = KeyPair::generate().unwrap();
        let other = KeyPair::generate().unwrap();
        let pin: TlsPin = Sha256::digest(key.subject_public_key_info()).into();
        let home = Peer::new(&key, "127.0.0.1").await;
        let wrong_key = Peer::new(&other, "127.0.0.1").await;
        let wrong_name = Peer::new(&key, "not-this-host.test").await;
        let native = NativeHttpClient::new().unwrap();
        let client = native.network.for_request(Some(pin)).unwrap();
        let request = client
            .post(home.url())
            .header("bittery-door", "fixture")
            .header("authorization", "Bearer fixture")
            .build()
            .unwrap();
        let exercise = async {
            let home_origin = home.url().origin().ascii_serialization();
            let alternate = wrong_key.url().origin().ascii_serialization();
            let (verified, bytes) =
                tokio::join!(native.verify_route(&home_origin, pin), home.received(true));
            verified.unwrap();
            let headers = String::from_utf8(bytes).unwrap().to_lowercase();
            assert!(!headers.contains("authorization") && !headers.contains("bittery-door"));
            let (refused, bytes) = tokio::join!(
                native.verify_route(&alternate, pin),
                wrong_key.received(false)
            );
            assert_eq!(
                refused.unwrap_err().code,
                RuntimeErrorCode::ServerKeyMismatch
            );
            assert!(bytes.is_empty());
            // The old IP has been reassigned. A discovery answer has no more
            // authority than an explicit candidate. Neither wrong peer sees HTTP.
            let (response, old, found) = tokio::join!(
                try_routes(&client, &request, vec![wrong_key.url()], async {
                    vec![wrong_name.url()]
                }),
                wrong_key.received(false),
                wrong_name.received(false)
            );
            assert_eq!(
                response.unwrap_err().code,
                RuntimeErrorCode::ServerKeyMismatch
            );
            assert!(old.is_empty() && found.is_empty());
            let (response, old, found) = tokio::join!(
                try_routes(&client, &request, vec![wrong_key.url()], async {
                    vec![wrong_key.url(), home.url()]
                }),
                wrong_key.received(false),
                home.received(true)
            );
            assert!(response.unwrap().is_some() && old.is_empty() && !found.is_empty());
            let attempts = vec![wrong_key.url(), wrong_name.url(), home.url()];
            let (result, key_bytes, name_bytes, home_bytes) = tokio::join!(
                try_routes(&client, &request, attempts, async { Vec::new() }),
                wrong_key.received(false),
                wrong_name.received(false),
                home.received(true)
            );
            assert!(result.unwrap().is_some());
            assert!(key_bytes.is_empty() && name_bytes.is_empty());
            let sent = String::from_utf8(home_bytes).unwrap().to_lowercase();
            assert!(
                sent.contains("bittery-door: fixture")
                    && sent.contains("authorization: bearer fixture")
            );
            // The first host had a different key. The next one got the POST
            // but closed before replying. Its effect is uncertain.
            let (result, bad, sent) = tokio::join!(
                try_routes(
                    &client,
                    &request,
                    vec![wrong_key.url(), home.url(), wrong_name.url()],
                    async { panic!("a lost reply must not cause discovery") }
                ),
                wrong_key.received(false),
                home.received(false)
            );
            assert!(bad.is_empty() && !sent.is_empty());
            assert!(result.unwrap().is_none());
            assert!(
                tokio::time::timeout(Duration::from_millis(100), wrong_name.listener.accept())
                    .await
                    .is_err()
            );
        };
        tokio::time::timeout(Duration::from_secs(20), exercise)
            .await
            .unwrap();
    }
}
