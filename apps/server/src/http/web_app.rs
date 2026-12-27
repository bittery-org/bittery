//! The Web app, for a Server that has no nginx beside it (ADR 0020). `BITTERY_WEB_DIR` holds its `files` and the
//! `headers.json` that the build of the Web app makes from the same source as the configuration of nginx.
use std::{collections::HashMap, fs, path::Path};

use axum::{
    body::Body,
    extract::{Request, State},
    http::{
        header::{
            CACHE_CONTROL, CONTENT_SECURITY_POLICY, ETAG, IF_MODIFIED_SINCE, IF_NONE_MATCH,
            IF_RANGE, LAST_MODIFIED, RANGE, STRICT_TRANSPORT_SECURITY,
        },
        HeaderMap, HeaderName, HeaderValue, StatusCode, Uri,
    },
    middleware::{self, Next},
    response::Response,
    Router,
};
use tower::ServiceExt;
use tower_http::services::ServeDir;

use crate::{config::Config, integrations::storage::storage_origin};

type Failure = Box<dyn std::error::Error + Send + Sync>;

/// Files with a hash in their name. A new version of them has a new name.
const HASHED: &str = "/assets/";
/// The first parts of every path that the Server answers itself, behind its door.
const OF_THE_SERVER: [&str; 5] = ["api", "cdn", "favicon", "files", "healthz"];

#[derive(Clone)]
struct WebApp {
    files: ServeDir,
    headers: HeaderMap,
}

/// Puts the Web app around the Server. It has only its own files, so whatever comes to it by mistake finds nothing.
pub(crate) fn around(server: Router, config: &Config) -> Result<Router, Failure> {
    let Some(folder) = &config.server.web_dir else {
        return Ok(server);
    };
    let web_app = WebApp {
        files: ServeDir::new(folder.join("files"))
            .append_index_html_on_directories(false)
            .precompressed_gzip(),
        headers: headers(folder, config).map_err(|error| {
            format!("The web app in {} is not usable: {error}", folder.display())
        })?,
    };
    Ok(server.layer(middleware::from_fn_with_state(web_app, answer)))
}

fn headers(folder: &Path, config: &Config) -> Result<HeaderMap, Failure> {
    let written: HashMap<String, String> =
        serde_json::from_slice(&fs::read(folder.join("headers.json"))?)?;
    let mut headers = HeaderMap::new();
    for (name, value) in written {
        headers.insert(
            HeaderName::from_bytes(name.as_bytes())?,
            HeaderValue::from_str(&value)?,
        );
    }
    let policy = headers
        .get(CONTENT_SECURITY_POLICY)
        .ok_or("headers.json has no Content-Security-Policy")?
        .to_str()?;
    // Files go straight to a storage service, so the page may connect to it and to no other place.
    if let Some(service) = &config.storage.s3 {
        let own = "connect-src 'self'";
        if !policy.contains(own) {
            return Err("its Content-Security-Policy names no connect-src".into());
        }
        let policy = policy.replace(own, &format!("{own} {}", storage_origin(service)?));
        headers.insert(CONTENT_SECURITY_POLICY, HeaderValue::from_str(&policy)?);
    }
    if config.server.web_app_url.starts_with("https://") {
        // Only for this host. The others of the domain belong to somebody else.
        headers.insert(
            STRICT_TRANSPORT_SECURITY,
            HeaderValue::from_static("max-age=31536000"),
        );
    }
    Ok(headers)
}

async fn answer(State(web_app): State<WebApp>, request: Request, next: Next) -> Response {
    let first = request.uri().path().split('/').nth(1).unwrap_or_default();
    if OF_THE_SERVER.contains(&first) {
        return next.run(request).await;
    }
    web_app.answer(request).await
}

impl WebApp {
    async fn answer(&self, request: Request) -> Response {
        let is_hashed = request.uri().path().starts_with(HASHED);
        let (mut parts, _) = request.into_parts();
        if !is_hashed {
            // Back at an older release, its page would count as unchanged because the browser has a newer one.
            for name in [IF_MODIFIED_SINCE, IF_NONE_MATCH, IF_RANGE, RANGE] {
                parts.headers.remove(name);
            }
        }
        let mut asked = Request::from_parts(parts.clone(), Body::empty());
        let mut response = self.file(asked).await;
        if response.status() == StatusCode::NOT_FOUND && !is_hashed {
            // The Web app itself knows its pages.
            asked = Request::from_parts(parts, Body::empty());
            *asked.uri_mut() = Uri::from_static("/index.html");
            response = self.file(asked).await;
        }
        let keep = if is_hashed && response.status() != StatusCode::NOT_FOUND {
            "public, max-age=31536000, immutable"
        } else {
            // The browser asks each time whether a page is still the current one.
            "no-cache"
        };
        let headers = response.headers_mut();
        if !is_hashed {
            headers.remove(LAST_MODIFIED);
            headers.remove(ETAG);
        }
        headers.extend(self.headers.clone());
        headers.insert(CACHE_CONTROL, HeaderValue::from_static(keep));
        response
    }

    async fn file(&self, request: Request) -> Response {
        let answer = self.files.clone().oneshot(request).await;
        answer
            .expect("a missing file is an answer as well")
            .map(Body::new)
    }
}

#[cfg(test)]
#[path = "web_app_tests.rs"]
mod tests;
