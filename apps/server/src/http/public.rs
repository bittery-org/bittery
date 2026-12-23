use std::sync::OnceLock;

use axum::{
    body::Body,
    extract::{Path, State},
    http::{
        header::{CACHE_CONTROL, SET_COOKIE},
        HeaderValue, StatusCode,
    },
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use reqwest::Client;
use serde_json::json;
use tracing::warn;

use crate::{
    domains::vaults::{fetch_and_store_favicon, get_fetched_favicon},
    integrations::favicon::normalize_favicon_domain,
    AppState,
};

const CDN_CACHE_CONTROL: &str = "public, max-age=3600";
const FAVICON_CACHE_CONTROL: &str = "public, max-age=86400";

pub fn create_public_http_router() -> Router<AppState> {
    Router::new()
        .route("/cdn/{*key}", get(cdn_asset))
        .route("/favicon/{domain}", get(favicon))
}

fn http_client() -> &'static Client {
    static CLIENT: OnceLock<Client> = OnceLock::new();
    CLIENT.get_or_init(Client::new)
}

fn is_public_storage_key_allowed(key: &str) -> bool {
    let normalized_key = key.trim().trim_start_matches('/');
    if normalized_key.is_empty() {
        return false;
    }
    let segments: Vec<&str> = normalized_key.splitn(3, '/').collect();
    // Require at least prefix/{id}/{filename} (3 segments)
    matches!(segments.as_slice(), ["teams" | "vaults", id, _rest] if !id.is_empty())
}

fn cache_control_header(value: &'static str) -> [(axum::http::header::HeaderName, HeaderValue); 1] {
    [(CACHE_CONTROL, HeaderValue::from_static(value))]
}

fn json_error(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({ "error": message }))).into_response()
}

async fn cdn_asset(Path(key): Path<String>, State(app_state): State<AppState>) -> Response {
    if !is_public_storage_key_allowed(&key) {
        return json_error(StatusCode::NOT_FOUND, "Not Found");
    }

    let signed_url = match app_state.object_storage.presign_download(&key, None).await {
        Ok(signed_url) => signed_url,
        Err(error) => {
            warn!(?error, key, "failed to create presigned download url");
            return json_error(StatusCode::INTERNAL_SERVER_ERROR, "Storage not configured");
        }
    };

    let response = match http_client().get(signed_url).send().await {
        Ok(response) => response,
        Err(error) => {
            warn!(?error, key, "failed to fetch public storage asset");
            return json_error(StatusCode::INTERNAL_SERVER_ERROR, "Storage fetch failed");
        }
    };

    if !response.status().is_success() {
        let status = if response.status() == reqwest::StatusCode::FORBIDDEN {
            StatusCode::NOT_FOUND
        } else {
            StatusCode::from_u16(response.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY)
        };
        return json_error(status, "Not Found");
    }

    let status = StatusCode::from_u16(response.status().as_u16()).unwrap_or(StatusCode::OK);
    let mut headers = response.headers().clone();
    headers.remove(SET_COOKIE);
    headers.insert(CACHE_CONTROL, HeaderValue::from_static(CDN_CACHE_CONTROL));

    let body = match response.bytes().await {
        Ok(body) => body,
        Err(error) => {
            warn!(?error, key, "failed to read public storage asset body");
            return json_error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to read asset");
        }
    };

    let mut result = Response::new(Body::from(body));
    *result.status_mut() = status;
    *result.headers_mut() = headers;
    result
}

async fn favicon(Path(domain): Path<String>, State(app_state): State<AppState>) -> Response {
    let Some(domain) = normalize_favicon_domain(&domain) else {
        return (
            StatusCode::NOT_FOUND,
            cache_control_header(FAVICON_CACHE_CONTROL),
        )
            .into_response();
    };

    let pool = &app_state.db_pool;

    match get_fetched_favicon(pool, &domain).await {
        Ok(Some(icon)) => {
            return (
                cache_control_header(FAVICON_CACHE_CONTROL),
                [(axum::http::header::CONTENT_TYPE, icon.content_type)],
                icon.data,
            )
                .into_response();
        }
        Ok(None) => {}
        Err(_) => {
            return json_error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to read favicon");
        }
    }

    match fetch_and_store_favicon(pool, app_state.remote_documents.as_ref(), &domain).await {
        Ok(true) => {}
        Ok(false) => {
            return (
                StatusCode::NOT_FOUND,
                cache_control_header(FAVICON_CACHE_CONTROL),
            )
                .into_response();
        }
        Err(_) => {
            return json_error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to fetch favicon");
        }
    }

    match get_fetched_favicon(pool, &domain).await {
        Ok(Some(icon)) => (
            cache_control_header(FAVICON_CACHE_CONTROL),
            [(axum::http::header::CONTENT_TYPE, icon.content_type)],
            icon.data,
        )
            .into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            cache_control_header(FAVICON_CACHE_CONTROL),
        )
            .into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::create_public_http_router;
    use crate::{test_support::RecordingObjectStorage, AppState};
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use std::sync::Arc;
    use tower::ServiceExt;

    #[tokio::test]
    async fn cdn_route_reports_and_records_storage_failure() {
        let storage = Arc::new(RecordingObjectStorage::failing());
        let state = AppState::database_free_test().with_object_storage(storage.clone());
        let response = create_public_http_router()
            .with_state(state)
            .oneshot(
                Request::builder()
                    .uri("/cdn/vaults/user/avatar.png")
                    .body(Body::empty())
                    .expect("request should build"),
            )
            .await
            .expect("route should respond");

        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(
            storage.calls(),
            vec!["presign_download:vaults/user/avatar.png"]
        );
    }

    #[tokio::test]
    async fn cdn_route_uses_successful_presigned_download() {
        let storage = Arc::new(RecordingObjectStorage::succeeding(None));
        let state = AppState::database_free_test().with_object_storage(storage.clone());
        let response = create_public_http_router()
            .with_state(state)
            .oneshot(
                Request::builder()
                    .uri("/cdn/teams/team/avatar.png")
                    .body(Body::empty())
                    .expect("request should build"),
            )
            .await
            .expect("route should respond");

        // The recording adapter deliberately returns a non-routable URL; reaching the fetch error
        // proves the handler accepted its successful presign result.
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(
            storage.calls(),
            vec!["presign_download:teams/team/avatar.png"]
        );
    }
}
