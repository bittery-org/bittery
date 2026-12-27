use std::sync::OnceLock;

use axum::{
    body::Body,
    extract::{Path, Request, State},
    http::{
        header::{
            CACHE_CONTROL, CONTENT_SECURITY_POLICY, CONTENT_TYPE, SET_COOKIE,
            X_CONTENT_TYPE_OPTIONS,
        },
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
    domains::{
        auth::{client_ip_address, enforce_window_limit},
        stored_objects::Picture,
        vaults::{fetch_and_store_favicon, get_fetched_favicon, FaviconImage},
    },
    http::error::ApiError,
    integrations::favicon::normalize_favicon_domain,
    shared::rate_limit::{address_key, SCOPE_WEBSITE_ICON_IP, WEBSITE_ICON_LIMIT},
    AppState,
};

// Private, because a cache on the way does not ask for the secret part of the address.
const CDN_CACHE_CONTROL: &str = "private, max-age=3600";
const FAVICON_CACHE_CONTROL: &str = "private, max-age=86400";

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

    if let Some(folder) = app_state.object_storage.folder() {
        return match folder.read(&key).await {
            Ok(bytes) => match bytes.and_then(Picture::from_bytes) {
                Some(picture) => picture_response(picture),
                None => json_error(StatusCode::NOT_FOUND, "Not Found"),
            },
            Err(error) => {
                warn!(%error, key, "failed to read a stored picture");
                json_error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to read asset")
            }
        };
    }

    let signed_url = match app_state.object_storage.presign_download(&key, None).await {
        Ok(signed_url) => signed_url,
        Err(error) => {
            warn!(?error, key, "failed to create presigned download url");
            return json_error(StatusCode::INTERNAL_SERVER_ERROR, "Storage not configured");
        }
    };

    // An error names the address, and with this one anybody can fetch the picture. So the log gets it without.
    let response = match http_client().get(signed_url).send().await {
        Ok(response) => response,
        Err(error) => {
            warn!(error = ?error.without_url(), key, "failed to fetch public storage asset");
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
            warn!(error = ?error.without_url(), key, "failed to read public storage asset body");
            return json_error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to read asset");
        }
    };

    let mut result = Response::new(Body::from(body));
    *result.status_mut() = status;
    *result.headers_mut() = headers;
    result
}

fn picture_response(picture: Picture) -> Response {
    let headers = [
        (CONTENT_TYPE, picture.content_type()),
        (CACHE_CONTROL, CDN_CACHE_CONTROL),
        (CONTENT_SECURITY_POLICY, FAVICON_CONTENT_SECURITY),
        (X_CONTENT_TYPE_OPTIONS, "nosniff"),
    ];
    (headers, picture.into_bytes()).into_response()
}

/// An SVG that somebody opens on its own shows its picture and does nothing else.
const FAVICON_CONTENT_SECURITY: &str = "default-src 'none'; style-src 'unsafe-inline'; sandbox";

fn icon_response(icon: FaviconImage) -> Response {
    let headers = [
        (CONTENT_TYPE, icon.content_type.as_str()),
        (CACHE_CONTROL, FAVICON_CACHE_CONTROL),
        (CONTENT_SECURITY_POLICY, FAVICON_CONTENT_SECURITY),
        (X_CONTENT_TYPE_OPTIONS, "nosniff"),
    ];
    (headers, icon.data).into_response()
}

async fn favicon(
    Path(domain): Path<String>,
    State(app_state): State<AppState>,
    request: Request,
) -> Response {
    let Some(domain) = normalize_favicon_domain(&domain) else {
        return (
            StatusCode::NOT_FOUND,
            cache_control_header(FAVICON_CACHE_CONTROL),
        )
            .into_response();
    };

    let pool = &app_state.db_pool;

    match get_fetched_favicon(pool, &domain).await {
        Ok(Some(icon)) => return icon_response(icon),
        Ok(None) => {}
        Err(_) => {
            return json_error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to read favicon");
        }
    }

    let ip = client_ip_address(app_state.config.server.trust_proxy_mode, &request);
    if let Err(error) = enforce_window_limit(
        app_state.rate_limiter.as_ref(),
        SCOPE_WEBSITE_ICON_IP,
        &address_key(ip.as_deref()),
        WEBSITE_ICON_LIMIT,
    )
    .await
    {
        return ApiError::from(error).into_response();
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
        Ok(Some(icon)) => icon_response(icon),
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
    use crate::{
        config::{S3Config, StorageConfig},
        integrations::{
            favicon::{RemoteDocument, RemoteDocumentFetcher, RemoteDocumentKind},
            storage::object_storage_from_config,
        },
        shared::rate_limit::{SCOPE_WEBSITE_ICON_IP, WEBSITE_ICON_LIMIT},
        test_support::{with_api_test_app_state, Log, RecordingObjectStorage},
        AppState,
    };
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use std::sync::Arc;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };
    use tower::ServiceExt;

    /// Every website has this icon.
    struct OneIcon;

    #[async_trait::async_trait]
    impl RemoteDocumentFetcher for OneIcon {
        async fn fetch(
            &self,
            _url: &str,
            kind: RemoteDocumentKind,
        ) -> Result<Option<RemoteDocument>, Box<dyn std::error::Error + Send + Sync>> {
            Ok(
                matches!(kind, RemoteDocumentKind::Image).then(|| RemoteDocument {
                    data: b"<svg/>".to_vec(),
                    content_type: "image/svg+xml".to_owned(),
                }),
            )
        }
    }

    #[tokio::test]
    async fn an_icon_is_only_a_picture_and_new_ones_are_limited() {
        let state = |state: AppState| state.with_remote_documents(Arc::new(OneIcon));
        with_api_test_app_state("website_icon", state, |app| async move {
            let get = |domain: &'static str| {
                let router = crate::test_support::create_test_router(app.state.clone());
                let uri = format!("/favicon/{domain}");
                async move {
                    let request = Request::builder().uri(uri).body(Body::empty()).unwrap();
                    router.oneshot(request).await.unwrap()
                }
            };
            let icon = get("example.com").await;
            assert_eq!(icon.status(), StatusCode::OK);
            assert_eq!(icon.headers()["content-type"], "image/svg+xml");
            assert_eq!(icon.headers()["x-content-type-options"], "nosniff");
            let policy = icon.headers()["content-security-policy"].to_str().unwrap();
            assert!(policy.contains("default-src 'none'") && policy.contains("sandbox"));

            for _ in 0..WEBSITE_ICON_LIMIT.max {
                app.state
                    .rate_limiter
                    .check_and_increment(
                        SCOPE_WEBSITE_ICON_IP,
                        "unknown",
                        WEBSITE_ICON_LIMIT.max,
                        WEBSITE_ICON_LIMIT.window,
                    )
                    .await
                    .unwrap();
            }
            let limited = get("example.org").await;
            assert_eq!(limited.status(), StatusCode::TOO_MANY_REQUESTS);
            // One that is stored needs no request.
            assert_eq!(get("example.com").await.status(), StatusCode::OK);
        })
        .await;
    }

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

    /// Whoever reads the log could fetch the picture with it for a few minutes.
    #[tokio::test]
    async fn a_picture_that_does_not_come_is_logged_without_its_signed_address() {
        let service = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let storage = object_storage_from_config(&StorageConfig {
            s3: Some(S3Config {
                endpoint: format!("http://{}", service.local_addr().unwrap()),
                region: "auto".to_owned(),
                bucket: "bucket".to_owned(),
                access_key_id: "key".to_owned(),
                secret_access_key: "secret".to_owned(),
                is_bucket_in_host: false,
            }),
            folder: None,
            cdn_url: None,
        });
        // The first answer breaks off in the middle, and after it nobody answers any more.
        tokio::spawn(async move {
            let (mut connection, _) = service.accept().await.unwrap();
            assert!(connection.read(&mut [0; 4096]).await.unwrap() > 0);
            let half = b"HTTP/1.1 200 OK\r\ncontent-length: 10\r\n\r\nhalf";
            connection.write_all(half).await.unwrap();
        });
        let state = AppState::database_free_test().with_object_storage(storage.unwrap());
        let router = create_public_http_router().with_state(state);

        for problem in [
            "failed to read public storage asset body",
            "failed to fetch public storage asset",
        ] {
            let (log, _guard) = Log::listen();
            let picture = Request::builder().uri("/cdn/teams/team/avatar.png");
            let request = picture.body(Body::empty()).unwrap();
            let answer = router.clone().oneshot(request).await.unwrap();

            assert_eq!(answer.status(), StatusCode::INTERNAL_SERVER_ERROR);
            let log = log.text();
            assert!(log.contains(problem), "{log}");
            assert!(log.contains("reqwest::Error { kind: "), "{log}");
            assert!(log.contains("teams/team/avatar.png"), "{log}");
            assert!(!log.contains("X-Amz-"), "{log}");
        }
    }
}
