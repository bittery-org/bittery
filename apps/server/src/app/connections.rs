//! The one loop that takes connections. `axum::serve` waits for ever for a request that somebody never ends, and
//! takes any number of connections.
use std::{
    collections::HashMap,
    future::Future,
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{extract::ConnectInfo, Router};
use hyper::{body::Incoming, server::conn::http1, service::service_fn, Request};
use hyper_util::rt::{TokioIo, TokioTimer};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::TcpListener,
    sync::watch,
    task::JoinSet,
    time::timeout,
};
use tower::ServiceExt;

use crate::{
    config::TrustProxyMode, data_folder::https::Certificate, shared::rate_limit::address_key,
};

const HANDSHAKE: Duration = Duration::from_secs(10);

#[derive(Clone, Copy)]
pub(super) struct Limits {
    /// Every open tab and every device keeps one for its events.
    pub(super) connections: usize,
    /// So that one visitor cannot take them all. A whole office may share one address.
    pub(super) from_one_address: usize,
    /// How long a connection may say nothing, before its first request, in the middle of one or after it.
    pub(super) silence: Duration,
}

impl Limits {
    /// For a listener that visitors reach themselves.
    pub(super) const DIRECT: Self = Self {
        connections: 4096,
        from_one_address: 512,
        silence: Duration::from_secs(30),
    };
    /// Everybody comes from the address of the proxy. It has waited for the whole head of a request itself, and it
    /// keeps connections for later. If the Server ended them first, a request could get lost, and Caddy keeps
    /// them for two minutes.
    pub(super) const BEHIND_PROXY: Self = Self {
        connections: 4096,
        from_one_address: 4096,
        silence: Duration::from_secs(150),
    };

    pub(super) fn of(proxy: TrustProxyMode) -> Self {
        match proxy {
            TrustProxyMode::None => Self::DIRECT,
            _ => Self::BEHIND_PROXY,
        }
    }
}

/// How many connections each address has.
#[derive(Clone, Default)]
struct Visitors(Arc<Mutex<HashMap<String, usize>>>);

struct Visitor(Visitors, String);

impl Visitors {
    fn admit(&self, peer: SocketAddr, limit: usize) -> Option<Visitor> {
        let address = address_key(Some(&peer.ip().to_string()));
        let mut open = self.0.lock().unwrap_or_else(|it| it.into_inner());
        let count = open.entry(address.clone()).or_default();
        if *count >= limit {
            return None;
        }
        *count += 1;
        Some(Visitor(self.clone(), address))
    }
}

impl Drop for Visitor {
    fn drop(&mut self) {
        let mut open = self.0 .0.lock().unwrap_or_else(|it| it.into_inner());
        if let Some(count) = open.get_mut(&self.1) {
            *count -= 1;
            if *count == 0 {
                open.remove(&self.1);
            }
        }
    }
}

/// Serves `app` until `end`, and then until every request that has begun is answered. Dropping this ends all of
/// them at once.
pub(super) async fn serve(
    listener: TcpListener,
    mut certificate: Option<Certificate>,
    app: Router,
    limits: Limits,
    end: impl Future<Output = ()>,
) {
    let (ending, ends) = watch::channel(false);
    let visitors = Visitors::default();
    let mut open = JoinSet::new();
    tokio::pin!(end);
    loop {
        tokio::select! {
            biased;
            () = &mut end => break,
            Some(_) = open.join_next(), if !open.is_empty() => {}
            accepted = listener.accept(), if open.len() < limits.connections => {
                let Ok((stream, peer)) = accepted else {
                    // A visitor who is gone already, or no room for another file at the moment.
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    continue;
                };
                let Some(visitor) = visitors.admit(peer, limits.from_one_address) else {
                    continue;
                };
                let _ = stream.set_nodelay(true);
                let tls = certificate.as_mut().map(Certificate::current);
                let (app, ends) = (app.clone(), ends.clone());
                open.spawn(async move {
                    let _visitor = visitor;
                    match tls {
                        None => answer(stream, peer, app, limits.silence, ends).await,
                        Some(tls) => {
                            if let Ok(Ok(stream)) = timeout(HANDSHAKE, tls.accept(stream)).await {
                                answer(stream, peer, app, limits.silence, ends).await;
                            }
                        }
                    }
                });
            }
        }
    }
    drop(listener);
    ending.send_replace(true);
    while open.join_next().await.is_some() {}
}

async fn answer(
    stream: impl AsyncRead + AsyncWrite + Unpin + Send + 'static,
    peer: SocketAddr,
    app: Router,
    silence: Duration,
    mut ends: watch::Receiver<bool>,
) {
    let service = service_fn(move |mut request: Request<Incoming>| {
        request.extensions_mut().insert(ConnectInfo(peer));
        app.clone().oneshot(request)
    });
    let connection = http1::Builder::new()
        .timer(TokioTimer::new())
        .header_read_timeout(silence)
        .serve_connection(TokioIo::new(stream), service);
    tokio::pin!(connection);
    tokio::select! {
        _ = connection.as_mut() => return,
        _ = ends.wait_for(|ends| *ends) => connection.as_mut().graceful_shutdown(),
    }
    let _ = connection.await;
}

#[cfg(test)]
mod tests {
    use axum::routing::get;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpStream,
    };

    use super::*;

    async fn start(limits: Limits) -> SocketAddr {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let app = Router::new().route("/", get(|| async { "OK" }));
        tokio::spawn(serve(listener, None, app, limits, std::future::pending()));
        address
    }

    async fn is_answered(address: SocketAddr) -> bool {
        let mut connection = TcpStream::connect(address).await.unwrap();
        let request = b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n";
        if connection.write_all(request).await.is_err() {
            return false;
        }
        let mut answer = Vec::new();
        let read = timeout(Duration::from_secs(5), connection.read_to_end(&mut answer)).await;
        read.is_ok_and(|read| read.is_ok()) && answer.starts_with(b"HTTP/1.1 200")
    }

    #[tokio::test]
    async fn one_address_cannot_take_every_connection() {
        let address = start(Limits {
            connections: 8,
            from_one_address: 2,
            silence: Duration::from_secs(60),
        })
        .await;
        let mut silent = Vec::new();
        for _ in 0..2 {
            silent.push(TcpStream::connect(address).await.unwrap());
        }
        assert!(!is_answered(address).await);
        silent.pop();
        let again = async {
            while !is_answered(address).await {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        timeout(Duration::from_secs(5), again).await.unwrap();
    }

    /// Those who say nothing make room for the next one.
    #[tokio::test]
    async fn silent_connections_do_not_keep_everybody_else_out() {
        let address = start(Limits {
            connections: 3,
            from_one_address: 3,
            silence: Duration::from_millis(200),
        })
        .await;
        let mut silent = Vec::new();
        for _ in 0..3 {
            silent.push(TcpStream::connect(address).await.unwrap());
        }
        assert!(is_answered(address).await);
    }
}
