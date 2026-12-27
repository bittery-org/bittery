//! One way out for Core's requests, Sync streams, files and the public questions before sign-in.
//! Desktop can also have the Server in this process. Its address stays the same across restarts
//! and never goes to the network, even while the database is unavailable.

use crate::http::exact_http_client;
use bittery_client_core::RuntimeError;
use reqwest::{Client, Request, RequestBuilder, Response};

#[derive(Clone)]
pub struct NativeHttpClient {
    network: Client,
    #[cfg(feature = "desktop")]
    local: tokio::sync::watch::Sender<Option<axum::Router>>,
}

impl NativeHttpClient {
    pub fn new() -> Result<Self, RuntimeError> {
        Ok(Self {
            network: exact_http_client()?,
            #[cfg(feature = "desktop")]
            local: Default::default(),
        })
    }

    #[cfg(feature = "desktop")]
    pub fn set_local_server(&self, router: Option<axum::Router>) {
        self.local.send_replace(router);
    }

    pub fn request(&self, method: reqwest::Method, url: reqwest::Url) -> RequestBuilder {
        self.network.request(method, url)
    }

    pub async fn send(&self, request: RequestBuilder) -> Option<Response> {
        self.execute(request.build().ok()?).await
    }

    pub(crate) async fn execute(&self, request: Request) -> Option<Response> {
        #[cfg(feature = "desktop")]
        if request.url().origin().ascii_serialization() == bittery_client_core::LOCAL_ORIGIN {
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
            return Some(response.into());
        }
        self.network.execute(request).await.ok()
    }
}
