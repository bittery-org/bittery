use std::sync::OnceLock;

use axum::{
    extract::{Path, Request, State},
    http::{
        header::{CACHE_CONTROL, CONTENT_SECURITY_POLICY, CONTENT_TYPE, X_CONTENT_TYPE_OPTIONS},
        StatusCode,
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
    http::{error::ApiError, extractors::PICTURE_LIMIT_BYTES},
    integrations::{favicon::normalize_favicon_domain, storage::is_plain_key},
    shared::rate_limit::{address_key, SCOPE_WEBSITE_ICON_IP, WEBSITE_ICON_LIMIT},
    AppState,
};

// A browser would keep the addresses readable on the disk, and they name the websites that somebody has a login
// for. That would outlive a Lock, a Sign-out and Travel mode. The clients keep pictures in memory instead.
const NOT_ON_THE_DISK: &str = "no-store";

pub fn create_public_http_router() -> Router<AppState> {
    Router::new()
        .route("/cdn/{*key}", get(cdn_asset))
        .route("/favicon/{domain}", get(favicon))
}

fn http_client() -> &'static Client {
    static CLIENT: OnceLock<Client> = OnceLock::new();
    CLIENT.get_or_init(Client::new)
}

/// The storage holds more than pictures, and it signs whatever it is asked for.
fn is_name_of_a_picture(key: &str) -> bool {
    let parts: Vec<&str> = key.split('/').collect();
    matches!(parts.as_slice(), ["teams" | "vaults", _id, _name]) && is_plain_key(key)
}

fn json_error(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({ "error": message }))).into_response()
}

async fn cdn_asset(Path(key): Path<String>, State(app_state): State<AppState>) -> Response {
    if !is_name_of_a_picture(&key) {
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
    let mut response = match http_client().get(signed_url).send().await {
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

    // What the service says about the type does not count. The bytes decide, as they did at the upload.
    match read_picture(&mut response).await {
        Ok(Some(picture)) => picture_response(picture),
        Ok(None) => json_error(StatusCode::NOT_FOUND, "Not Found"),
        Err(error) => {
            warn!(error = ?error.without_url(), key, "failed to read public storage asset body");
            json_error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to read asset")
        }
    }
}

async fn read_picture(response: &mut reqwest::Response) -> Result<Option<Picture>, reqwest::Error> {
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if bytes.len() + chunk.len() > PICTURE_LIMIT_BYTES {
            return Ok(None);
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(Picture::from_bytes(bytes.into()))
}

fn picture_response(picture: Picture) -> Response {
    let headers = [
        (CONTENT_TYPE, picture.content_type()),
        (CACHE_CONTROL, NOT_ON_THE_DISK),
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
        (CACHE_CONTROL, NOT_ON_THE_DISK),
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
        return (StatusCode::NOT_FOUND, [(CACHE_CONTROL, NOT_ON_THE_DISK)]).into_response();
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
            return (StatusCode::NOT_FOUND, [(CACHE_CONTROL, NOT_ON_THE_DISK)]).into_response();
        }
        Err(_) => {
            return json_error(StatusCode::INTERNAL_SERVER_ERROR, "Failed to fetch favicon");
        }
    }

    match get_fetched_favicon(pool, &domain).await {
        Ok(Some(icon)) => icon_response(icon),
        Ok(None) => (StatusCode::NOT_FOUND, [(CACHE_CONTROL, NOT_ON_THE_DISK)]).into_response(),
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
            // A browser would write down which websites somebody has a login for.
            assert_eq!(icon.headers()["cache-control"], "no-store");
            let no_name = get("not_a_name").await;
            assert_eq!(no_name.status(), StatusCode::NOT_FOUND);
            assert_eq!(no_name.headers()["cache-control"], "no-store");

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

    /// Everything in the bucket is behind the same signature, and a person chooses what is in a file.
    #[tokio::test]
    async fn the_picture_route_reaches_only_pictures_in_the_storage_service() {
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
        let asked = Arc::new(std::sync::Mutex::new(Vec::new()));
        let heard = Arc::clone(&asked);
        tokio::spawn(async move {
            loop {
                let (mut connection, _) = service.accept().await.unwrap();
                let mut request = [0; 4096];
                let length = connection.read(&mut request).await.unwrap();
                let request = String::from_utf8_lossy(&request[..length]).into_owned();
                let path = request.split([' ', '?']).nth(1).unwrap().to_owned();
                let body: &[u8] = match path.as_str() {
                    "/bucket/vaults/vault/picture" => b"\x89PNG\r\n\x1a\npicture",
                    "/bucket/vaults/vault/large" => &[b"GIF89a".as_slice(), &[0; 3 << 20]].concat(),
                    _ => b"<script>alert(1)</script>",
                };
                heard.lock().unwrap().push(path);
                let head = format!(
                    "HTTP/1.1 200 OK\r\ncontent-type: text/html\r\nconnection: close\r\ncontent-length: {}\r\n\r\n",
                    body.len()
                );
                let _ = connection.write_all(head.as_bytes()).await;
                let _ = connection.write_all(body).await;
            }
        });
        let state = AppState::database_free_test().with_object_storage(storage.unwrap());
        let router = create_public_http_router().with_state(state);
        let get = |path: &str| {
            let request = Request::builder().uri(path).body(Body::empty()).unwrap();
            router.clone().oneshot(request)
        };

        let picture = get("/cdn/vaults/vault/picture").await.unwrap();
        assert_eq!(picture.status(), StatusCode::OK);
        assert_eq!(picture.headers()["content-type"], "image/png");
        assert_eq!(picture.headers()["x-content-type-options"], "nosniff");
        assert_eq!(picture.headers()["cache-control"], "no-store");
        let policy = picture.headers()["content-security-policy"].to_str();
        assert!(policy.unwrap().contains("sandbox"));

        // A page is no picture, whatever the service says about it, and neither is something this large.
        for path in ["/cdn/vaults/vault/page", "/cdn/vaults/vault/large"] {
            assert_eq!(get(path).await.unwrap().status(), StatusCode::NOT_FOUND);
        }

        // An address drops tabs and line breaks, so these two dots would lead out of the pictures.
        asked.lock().unwrap().clear();
        for path in [
            "/cdn/vaults/.%09./attachments/user/item/file",
            "/cdn/vaults/.%0A./.%0D.",
            "/cdn/vaults/%2E%2E/attachments/user/item/file",
            "/cdn/vaults/vault/..%5C..%5Cattachments/file",
            "/cdn/vaults//file",
            "/cdn/attachments/user/item/file",
        ] {
            let status = get(path).await.unwrap().status();
            assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
        }
        assert_eq!(*asked.lock().unwrap(), Vec::<String>::new());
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
