use crate::shared::format_timestamp;
use axum::{
    extract::{ConnectInfo, State},
    http::{header::HeaderName, HeaderValue, Request},
    middleware::Next,
    response::{IntoResponse, Response},
};
use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::{Arc, Mutex},
};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::{
    config::TrustProxyMode,
    domains::sessions::service::RequestMetadata,
    http::{error::ApiError, limits::CLIENT_ID_MAX_BYTES},
    shared::language::Language,
    AppState,
};

const AUTHORIZATION_HEADER: &str = "authorization";
const CLIENT_ID_HEADER: &str = "bittery-client-id";
const CLIENT_TAB_HEADER: &str = "bittery-client-tab";
const CLIENT_PLATFORM_HEADER: &str = "bittery-client-platform";
const SESSION_EXPIRY_HEADER: &str = "bittery-session-expires";
/// So many requests of one person at a time.
const REQUESTS_AT_A_TIME: usize = 3;

/// Whoever sends more at once waits, before the Server reads what they send. The event stream does not
/// count, because its turn ends when it begins to send.
#[derive(Clone, Default)]
pub struct RequestTurns(Arc<Mutex<HashMap<String, Arc<Semaphore>>>>);

impl RequestTurns {
    async fn next(&self, user_id: &str) -> Option<OwnedSemaphorePermit> {
        let turns = {
            let mut people = self.0.lock().expect("nothing panics with this lock");
            people.retain(|_, turns| Arc::strong_count(turns) > 1);
            let turns = people.entry(user_id.to_owned());
            turns
                .or_insert_with(|| Arc::new(Semaphore::new(REQUESTS_AT_A_TIME)))
                .clone()
        };
        turns.acquire_owned().await.ok()
    }
}

pub async fn request_context_middleware(
    State(state): State<AppState>,
    mut request: Request<axum::body::Body>,
    next: Next,
) -> Response {
    let metadata = RequestMetadata {
        auth_token: parse_bearer_token(&request),
        client_id: id_header(&request, CLIENT_ID_HEADER),
        client_tab: id_header(&request, CLIENT_TAB_HEADER),
        app_platform: header_value(&request, CLIENT_PLATFORM_HEADER),
        user_agent: header_value(&request, "user-agent"),
        ip_address: client_ip_address(state.config.server.trust_proxy_mode, &request),
        language: header_value(&request, "accept-language")
            .map(|header| Language::from_accept_language(&header))
            .unwrap_or_default(),
    };

    let auth_token = metadata.auth_token.clone();
    let verified_session = auth_token
        .as_deref()
        .map(|token| state.sessions.verify_token(token));

    let verified_session = match verified_session {
        Some(future) => future.await,
        None => Ok(None),
    };
    let verified_session = match verified_session {
        Ok(session) => session,
        Err(error) => return ApiError::from(error).into_response(),
    };

    if let (None, Some(token)) = (&verified_session, &metadata.auth_token) {
        match state.sessions.signed_out_because(token).await {
            Ok(Some(reason)) => {
                request.extensions_mut().insert(reason);
            }
            Ok(None) => {}
            Err(error) => return ApiError::from(error).into_response(),
        }
    }

    let _turn = match &verified_session {
        Some(session) => state.request_turns.next(&session.user_id).await,
        None => None,
    };
    request.extensions_mut().insert(metadata);
    if let Some(session) = verified_session.clone() {
        request.extensions_mut().insert(session);
    }

    let mut response = next.run(request).await;
    if let Some(session) = verified_session {
        if let Ok(value) = HeaderValue::from_str(&format_timestamp(session.expires_at)) {
            response
                .headers_mut()
                .insert(session_expiry_header_name(), value);
        }
    }

    response
}
pub(super) fn parse_bearer_token(request: &Request<axum::body::Body>) -> Option<String> {
    header_value(request, AUTHORIZATION_HEADER).and_then(|value| {
        value
            .strip_prefix("Bearer ")
            .or_else(|| value.strip_prefix("bearer "))
            .map(ToOwned::to_owned)
    })
}

pub(super) fn header_value(request: &Request<axum::body::Body>, name: &str) -> Option<String> {
    request
        .headers()
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
}

/// The ID that a device or a tab gives itself. It is in every Sync event, so one that is too long counts as none.
fn id_header(request: &Request<axum::body::Body>, name: &str) -> Option<String> {
    header_value(request, name).filter(|id| id.len() <= CLIENT_ID_MAX_BYTES)
}

/// Resolves the client address the per-IP rate limits key on.
///
/// The forwarded-for headers are only consulted when `TRUST_PROXY_MODE` says the
/// server sits behind a proxy that overwrites them; otherwise they are
/// caller-controlled and a spoofed value would hand out a fresh limiter budget
/// per request. Without that opt-in we use the TCP peer address, which the
/// caller cannot forge.
pub(crate) fn client_ip_address(
    mode: TrustProxyMode,
    request: &Request<axum::body::Body>,
) -> Option<String> {
    if mode == TrustProxyMode::Cloudflare {
        if let Some(connecting_ip) = header_value(request, "cf-connecting-ip") {
            return Some(connecting_ip);
        }
    }

    if mode != TrustProxyMode::None {
        // Many proxies add the address they see to what they were sent. So only the last one is from the proxy.
        let forwarded = request.headers().get_all("x-forwarded-for");
        if let Some(forwarded) = forwarded
            .iter()
            .next_back()
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.rsplit(',').next())
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty())
            .or_else(|| header_value(request, "x-real-ip"))
        {
            return Some(forwarded);
        }
    }

    request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ConnectInfo(addr)| addr.ip().to_string())
}

fn session_expiry_header_name() -> HeaderName {
    HeaderName::from_static(SESSION_EXPIRY_HEADER)
}

#[cfg(test)]
mod tests {
    use axum::{
        body::{to_bytes, Body},
        http::{Request, StatusCode},
        middleware,
        routing::get,
        Router,
    };
    use serde_json::Value;
    use sqlx::postgres::PgPoolOptions;
    use tower::ServiceExt;

    use crate::AppState;

    use super::{client_ip_address, request_context_middleware};
    use crate::config::TrustProxyMode;

    #[test]
    fn the_address_of_a_visitor_is_the_one_that_the_proxy_has_seen() {
        let address = |mode, headers: &[(&str, &str)]| {
            let mut request = Request::builder();
            for (name, value) in headers {
                request = request.header(*name, *value);
            }
            client_ip_address(mode, &request.body(Body::empty()).unwrap())
        };
        let seen = Some("203.0.113.7".to_owned());
        for headers in [
            // Caddy and Tailscale replace it, nginx adds to it, and some write a line of their own.
            &[("x-forwarded-for", "203.0.113.7")][..],
            &[("x-forwarded-for", "192.0.2.1, 203.0.113.7")],
            &[
                ("x-forwarded-for", "192.0.2.1"),
                ("x-forwarded-for", "203.0.113.7"),
            ],
            &[("x-real-ip", "203.0.113.7")],
        ] {
            assert_eq!(address(TrustProxyMode::Forwarded, headers), seen);
            assert_eq!(address(TrustProxyMode::None, headers), None);
        }
    }

    #[tokio::test]
    async fn session_store_failure_returns_internal_error_instead_of_unauthorized() {
        let pool = PgPoolOptions::new()
            .connect_lazy("postgres://test:test@127.0.0.1:1/bittery_auth_context_failure")
            .expect("fixed unavailable database URL should parse");
        let state = AppState::from_pool(pool.clone());
        pool.close().await;
        let app = Router::new()
            .route("/", get(|| async { StatusCode::NO_CONTENT }))
            .layer(middleware::from_fn_with_state(
                state,
                request_context_middleware,
            ));

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/")
                    .header("authorization", "Bearer token")
                    .body(Body::empty())
                    .expect("request should build"),
            )
            .await
            .expect("middleware should respond");

        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let body: Value = serde_json::from_slice(
            &to_bytes(response.into_body(), usize::MAX)
                .await
                .expect("problem body should be readable"),
        )
        .expect("problem body should be JSON");
        assert_eq!(body["code"], "INTERNAL_ERROR");
    }
}
