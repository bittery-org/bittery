//! The entire HTTP surface for a recipient. No private router, SPA fallback, Session
//! lookup, CDN, storage, metadata, or path supplied by a visitor to the filesystem.
use std::{
    fs, io,
    net::{IpAddr, SocketAddr},
    path::Path,
};

use axum::{
    body::Bytes,
    extract::{ConnectInfo, Request, State},
    http::{header, HeaderValue, StatusCode},
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::get,
    Router,
};
use tower_http::timeout::TimeoutLayer;

use crate::{
    api_response_headers, catch_panic_layer,
    config::TrustProxyMode,
    domains::{auth::client_ip_address, door, sessions::service::RequestMetadata, shares},
    http_trace_layer,
    shared::{language::Language, validate_token},
    AppState,
};

const ASSETS: [(&str, &str); 6] = [
    ("recipient.js", "text/javascript"),
    ("recipient.css", "text/css"),
    ("index_bg.wasm", "application/wasm"),
    ("InterVariable.woff2", "font/woff2"),
    ("GeistMono-Latin.woff2", "font/woff2"),
    ("GeistMono-LatinExt.woff2", "font/woff2"),
];

const POLICY: &str = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; font-src 'self'; connect-src 'self'; img-src data:; frame-ancestors 'none'; base-uri 'none'; form-action 'none'";

pub(crate) fn router(state: &AppState, folder: &Path, proxy: Option<IpAddr>) -> io::Result<Router> {
    let visitors = shares::http::for_visitors()
        .split_for_parts()
        .0
        .route_layer(middleware::from_fn(api_response_headers))
        .route_layer(middleware::from_fn_with_state(proxy, visitor))
        .with_state(state.clone());

    let mail = state.config.sends_mail();
    let mut routes = Router::new()
        .nest("/api/v1", visitors)
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            door::admit_recipient,
        ))
        .route(
            "/share/{token}",
            get(move |request: Request| async move {
                let token = request.uri().path().trim_start_matches("/share/");
                if validate_token(token).is_err() {
                    return StatusCode::NOT_FOUND.into_response();
                }
                Html(format!(
                    r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Bittery</title>
  <link rel="icon" href="data:,">
  <link rel="stylesheet" href="/recipient/recipient.css">
  <script type="module" src="/recipient/recipient.js"></script>
</head>
<body data-mail="{mail}"></body>
</html>"#
                ))
                .into_response()
            }),
        );

    // Load these exact files once. A missing build is a startup error.
    for (name, content_type) in ASSETS {
        let bytes = Bytes::from(fs::read(folder.join(name))?);
        routes = routes.route(
            &format!("/recipient/{name}"),
            get(move || async move { ([(header::CONTENT_TYPE, content_type)], bytes) }),
        );
    }
    Ok(routes
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            state.config.server.request_timeout,
        ))
        .layer(catch_panic_layer())
        .layer(middleware::from_fn(headers))
        .layer(http_trace_layer()))
}

/// Only the immediate trusted peer may supply the last forwarded address. Do not
/// authenticate a bearer token, even if a browser happens to send one.
async fn visitor(
    State(proxy): State<Option<IpAddr>>,
    mut request: Request,
    next: Next,
) -> Response {
    let peer = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|addr| addr.0.ip().to_canonical());
    let forwarded = proxy
        .filter(|ip| Some(ip.to_canonical()) == peer)
        .and_then(|_| client_ip_address(TrustProxyMode::Forwarded, &request))
        .and_then(|address| address.parse::<IpAddr>().ok());
    let metadata = RequestMetadata {
        ip_address: forwarded.or(peer).map(|ip| ip.to_canonical().to_string()),
        language: request
            .headers()
            .get(header::ACCEPT_LANGUAGE)
            .and_then(|value| value.to_str().ok())
            .map(Language::from_accept_language)
            .unwrap_or_default(),
        ..Default::default()
    };
    request.extensions_mut().insert(metadata);
    next.run(request).await
}

async fn headers(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(POLICY),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(
        header::STRICT_TRANSPORT_SECURITY,
        HeaderValue::from_static("max-age=31536000"),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    response
}

#[cfg(test)]
pub(crate) fn fixture() -> crate::data_folder::tests::TestFolder {
    let folder = crate::data_folder::tests::TestFolder::ready();
    let assets = folder.path().join("recipient");
    fs::create_dir(&assets).unwrap();
    for (name, _) in ASSETS {
        fs::write(assets.join(name), name).unwrap();
    }
    folder
}
