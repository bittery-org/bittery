//! An extra entrance to the running Desktop Server. Nothing here outlives run_in_desktop:
//! dropping the futures drops every socket, even a half-open handshake or a Sync stream.
use super::AppState;
use crate::{create_app, data_folder::https::Identity, domains::door, EdgeHttpConfig};
use axum::{extract::ConnectInfo, Router};
use futures_util::{stream::FuturesUnordered, FutureExt, StreamExt};
use hyper::{server::conn::http1, service::service_fn};
use hyper_util::rt::{TokioIo, TokioTimer};
use std::{net::SocketAddr, sync::Arc, time::Duration};
use time::OffsetDateTime;
use tokio::{
    net::TcpListener,
    sync::{mpsc, oneshot},
    time::{interval, timeout},
};
use tower::ServiceExt;

type Failure = Box<dyn std::error::Error + Send + Sync>;
type Allowed = Arc<dyn Fn(SocketAddr) -> bool + Send + Sync>;

enum Change {
    Listen(TcpListener, Allowed),
    Read,
    Off,
}

struct Request {
    change: Change,
    answer: oneshot::Sender<Result<Vec<String>, Failure>>,
}

/// Desktop supplies the bound interface and verifies that the grant is still current.
/// All key access happens in the Server task while it holds the data folder lock.
#[derive(Clone)]
pub struct PrivateAccess(mpsc::Sender<Request>);

impl PrivateAccess {
    /// Queue the socket synchronously, in the same short critical section as
    /// checking the selection. Never wait for the OS or TLS with that lock held.
    pub fn listen(
        &self,
        socket: TcpListener,
        allowed: impl Fn(SocketAddr) -> bool + Send + Sync + 'static,
    ) -> impl std::future::Future<Output = Result<Vec<String>, Failure>> + Send + 'static {
        let (answer, response) = oneshot::channel();
        let _ = self.0.try_send(Request {
            change: Change::Listen(socket, Arc::new(allowed)),
            answer,
        });
        async move { response.await? }
    }

    pub async fn addresses(&self) -> Result<Vec<String>, Failure> {
        self.change(Change::Read).await
    }

    pub async fn disable(&self) -> Result<(), Failure> {
        self.change(Change::Off).await.map(drop)
    }

    async fn change(&self, change: Change) -> Result<Vec<String>, Failure> {
        let (answer, response) = oneshot::channel();
        self.0
            .send(Request { change, answer })
            .await
            .map_err(|_| "Server stopped")?;
        response.await?
    }
}

pub(super) struct PrivateServer {
    state: AppState,
    pub(super) access: PrivateAccess,
    requests: mpsc::Receiver<Request>,
}

impl PrivateServer {
    pub(super) fn new(state: AppState) -> Self {
        let (sender, requests) = mpsc::channel(4);
        Self {
            state,
            access: PrivateAccess(sender),
            requests,
        }
    }

    pub(super) async fn run(mut self) {
        let mut checking = FuturesUnordered::new();
        let mut listeners = FuturesUnordered::new();
        let mut addresses = Vec::new();
        loop {
            tokio::select! {
                biased;
                Some(request) = self.requests.recv() => {
                    let result = match request.change {
                        Change::Read => Ok(addresses.clone()),
                        Change::Off => {
                            checking.clear();
                            listeners.clear();
                            addresses.clear();
                            Ok(Vec::new())
                        }
                        Change::Listen(socket, allowed) => {
                            checking.push(async move {
                                let permit = match socket.local_addr() {
                                    Ok(local) if !local.ip().is_unspecified() => permitted(&allowed, local).await,
                                    _ => false,
                                };
                                (request.answer, socket, allowed, permit)
                            });
                            continue;
                        }
                    };
                    let _ = request.answer.send(result);
                }
                Some((answer, socket, allowed, permit)) = checking.next(), if !checking.is_empty() => {
                    if answer.is_closed() { continue; }
                    if !permit {
                        let _ = answer.send(Err("unavailable interface".into()));
                        continue;
                    }
                    let opened = Entrance::open(self.state.clone(), socket, allowed);
                    let result = opened.map(|(address, listener)| {
                        let ending = address.clone();
                        listeners.push(listener.run().map(move |()| ending));
                        addresses.push(address);
                        addresses.clone()
                    });
                    let _ = answer.send(result);
                }
                Some(ended) = listeners.next(), if !listeners.is_empty() => {
                    // Another selected network can still be available.
                    addresses.retain(|address| *address != ended);
                }
            }
        }
    }
}

// Blocking OS queries own no socket or Server state. Dropping their future
// closes the socket immediately, even when a platform call cannot be cancelled.
async fn permitted(allowed: &Allowed, peer: SocketAddr) -> bool {
    let allowed = allowed.clone();
    matches!(
        timeout(
            Duration::from_secs(3),
            tokio::task::spawn_blocking(move || allowed(peer))
        )
        .await,
        Ok(Ok(true))
    )
}

struct Entrance {
    socket: TcpListener,
    allowed: Allowed,
    identity: Identity,
    app: Router,
}

impl Entrance {
    fn open(
        mut state: AppState,
        socket: TcpListener,
        allowed: Allowed,
    ) -> Result<(String, Self), Failure> {
        let local = socket.local_addr()?;
        let config = Arc::make_mut(&mut state.config);
        let folder = config
            .storage
            .folder
            .as_mut()
            .ok_or("missing Desktop folder")?;
        let origin = format!("https://{local}");
        config.server.web_app_url = origin.clone();
        config.server.direct_https = true;
        folder.address = origin.clone();
        // Avoid racing a backup on the first write of tls-key.der. Never wait here
        // while the control loop has sockets to close.
        let lock = std::fs::File::create(folder.folder.work_lock())?;
        lock.try_lock()?;
        let identity =
            Identity::start(&folder.folder, &mut config.server)?.ok_or("missing HTTPS identity")?;
        drop(lock);
        let address = door::device_address(&config.server);
        // Keep the same in-flight upload guards, including uploads via the in-process router.
        state.object_storage = Arc::new(
            state
                .object_storage
                .folder()
                .ok_or("missing files")?
                .at(origin),
        );
        let edge = EdgeHttpConfig::from_server_config(&config.server)?;
        Ok((
            address,
            Self {
                socket,
                allowed,
                identity,
                app: create_app(state, edge),
            },
        ))
    }

    async fn run(self) {
        let Ok(local) = self.socket.local_addr() else {
            return;
        };
        let mut connections = FuturesUnordered::new();
        let mut check = interval(Duration::from_secs(1));
        let mut renew = OffsetDateTime::now_utc();
        let mut tls = None;
        loop {
            tokio::select! {
                biased;
                _ = check.tick() => if !permitted(&self.allowed, local).await { return; },
                Some(()) = connections.next(), if !connections.is_empty() => {}
                accepted = self.socket.accept(), if connections.len() < 128 => {
                    let Ok((socket, peer)) = accepted else {
                        // A cancelled connection or temporary resource limit must not revoke a grant.
                        tokio::time::sleep(Duration::from_millis(100)).await;
                        continue;
                    };
                    if !permitted(&self.allowed, peer).await { continue; }
                    let now = OffsetDateTime::now_utc();
                    if now >= renew || tls.is_none() {
                        let Ok(issued) = self.identity.issue(now) else { return };
                        tls = Some(issued);
                        renew = now + time::Duration::days(180);
                    }
                    let tls = tls.clone().expect("certificate issued above");
                    let app = self.app.clone();
                    let allowed = self.allowed.clone();
                    connections.push(async move {
                        let Ok(Ok(stream)) = timeout(Duration::from_secs(10), tls.accept(socket)).await else { return };
                        let service = service_fn(move |mut request: hyper::Request<hyper::body::Incoming>| {
                            let app = app.clone();
                            let allowed = allowed.clone();
                            async move {
                                if !permitted(&allowed, peer).await {
                                    return Err(std::io::ErrorKind::PermissionDenied.into());
                                }
                                request.extensions_mut().insert(ConnectInfo(peer));
                                Ok::<_, std::io::Error>(app.oneshot(request).await.unwrap())
                            }
                        });
                        let _ = http1::Builder::new()
                            .timer(TokioTimer::new())
                            .header_read_timeout(Duration::from_secs(10))
                            .serve_connection(TokioIo::new(stream), service).await;
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        config::Config, data_folder::tests::TestFolder,
        integrations::storage::object_storage_from_config,
    };
    use rcgen::{CertificateParams, KeyPair};
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpStream,
    };
    use tokio_rustls::{
        rustls::{self, RootCertStore},
        TlsConnector,
    };

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn switch_off_drops_a_live_https_connection_before_returning() {
        let folder = TestFolder::ready();
        let _lock = folder.take().unwrap();
        let (secrets, _) = folder.take_secrets().unwrap();
        let desktop = crate::data_folder::DataFolder::desktop(
            folder.path().to_path_buf(),
            std::path::PathBuf::new(),
        );
        let config = Config::desktop(&desktop, &secrets).unwrap();
        let mut state = AppState::database_free_test();
        state.object_storage = object_storage_from_config(&config.storage).unwrap();
        state.config = Arc::new(config);
        let edge = EdgeHttpConfig::from_server_config(&state.config.server).unwrap();
        let mut request = axum::http::Request::builder()
            .uri("/api/meta")
            .body(axum::body::Body::empty())
            .unwrap();
        request.extensions_mut().insert(ConnectInfo(
            "127.0.0.1:57222".parse::<SocketAddr>().unwrap(),
        ));
        let reply = create_app(state.clone(), edge)
            .oneshot(request)
            .await
            .unwrap();
        let bytes = axum::body::to_bytes(reply.into_body(), 65536)
            .await
            .unwrap();
        let metadata: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert!(metadata["capabilities"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| entry == "desktop-server"));
        let server = PrivateServer::new(state);
        let access = server.access.clone();
        let task = tokio::spawn(server.run());
        let socket = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = socket.local_addr().unwrap();
        access
            .listen(socket, |peer| peer.ip().is_loopback())
            .await
            .unwrap();

        // The test owns its folder and trusts only a certificate for that temporary key.
        let key = KeyPair::try_from(
            std::fs::read(folder.path().join("tls-key.der"))
                .unwrap()
                .as_slice(),
        )
        .unwrap();
        let anchor = CertificateParams::default().self_signed(&key).unwrap();
        let mut roots = RootCertStore::empty();
        roots.add(anchor.der().clone()).unwrap();
        let client = rustls::ClientConfig::builder_with_provider(Arc::new(
            rustls::crypto::aws_lc_rs::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();
        let client = TlsConnector::from(Arc::new(client));
        let stream = TcpStream::connect(address).await.unwrap();
        let mut tls = client.connect(address.ip().into(), stream).await.unwrap();
        tls.write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .await
            .unwrap();
        let mut answer = Vec::new();
        while !answer.ends_with(b"\r\n\r\nOK") {
            answer.push(tls.read_u8().await.unwrap());
            assert!(answer.len() < 4096);
        }
        assert!(answer.starts_with(b"HTTP/1.1 200"));
        // An OS query for another adapter can stall. Switching off must close
        // this live connection and revoke the pending entrance before it returns.
        let second = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let pending = second.local_addr().unwrap();
        let (entered, started) = oneshot::channel();
        let entered = std::sync::Mutex::new(Some(entered));
        let (resume, paused) = std::sync::mpsc::channel::<()>();
        let paused = std::sync::Mutex::new(paused);
        let another = access.clone();
        let enabling = tokio::spawn(async move {
            another
                .listen(second, move |_| {
                    if let Some(entered) = entered.lock().unwrap().take() {
                        let _ = entered.send(());
                        let _ = paused.lock().unwrap().recv_timeout(Duration::from_secs(8));
                    }
                    true
                })
                .await
        });
        started.await.unwrap();
        let disabled = timeout(Duration::from_secs(1), access.disable()).await;
        let _ = resume.send(());
        disabled
            .expect("Off waited for an unrelated adapter")
            .unwrap();
        assert!(enabling.await.unwrap().is_err());
        assert!(TcpStream::connect(pending).await.is_err());
        assert!(TcpStream::connect(address).await.is_err());
        assert!(timeout(Duration::from_secs(2), tls.read_u8())
            .await
            .unwrap()
            .is_err());
        assert!(access.addresses().await.unwrap().is_empty());
        task.abort();
    }
}
