//! The stored files of a Server that keeps them in a folder. An address with a signature opens one of them, and the
//! door lets nobody else through (ADR 0018, ADR 0020).
use axum::{
    body::Body,
    extract::{DefaultBodyLimit, Request, State},
    http::{
        header::{CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_SECURITY_POLICY},
        HeaderValue, StatusCode,
    },
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use time::OffsetDateTime;
use tower::ServiceExt;
use tower_http::services::ServeFile;
use tracing::error;

use crate::{integrations::folder_storage::UploadError, AppState};

pub(crate) const ROUTE: &str = "/files/{*key}";

pub(crate) fn router() -> Router<AppState> {
    Router::new().route(
        ROUTE,
        // The signature says how large a file is.
        get(download).put(upload).layer(DefaultBodyLimit::disable()),
    )
}

/// When the address of this request ends, or `None` if this Server has not signed exactly this request.
pub(crate) fn signed_until(state: &AppState, request: &Request) -> Option<OffsetDateTime> {
    let uri = request.uri();
    let method = request.method();
    let folder = state.object_storage.folder()?;
    folder.signed_until(method, uri.path(), uri.query(), request.headers())
}

/// Files are what people uploaded, on the address of the Web app. So a browser never shows one as a page.
async fn download(State(state): State<AppState>, request: Request) -> Response {
    let is_signed = signed_until(&state, &request).is_some();
    let folder = state.object_storage.folder().filter(|_| is_signed);
    let Some(file) = folder.and_then(|folder| folder.stored(request.uri().path())) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    let any_file = "application/octet-stream".parse().expect("a fixed type");
    let mut response = ServeFile::new_with_mime(file, &any_file)
        .oneshot(request)
        .await
        .expect("a missing file is an answer as well")
        .map(Body::new);
    for (name, value) in [
        (CACHE_CONTROL, "private, no-store"),
        (CONTENT_DISPOSITION, "attachment"),
        (CONTENT_SECURITY_POLICY, "sandbox; default-src 'none'"),
    ] {
        response
            .headers_mut()
            .insert(name, HeaderValue::from_static(value));
    }
    response
}

async fn upload(State(state): State<AppState>, request: Request) -> StatusCode {
    let Some((folder, until)) = state
        .object_storage
        .folder()
        .zip(signed_until(&state, &request))
    else {
        return StatusCode::FORBIDDEN;
    };
    let (parts, body) = request.into_parts();
    match folder
        .receive(parts.uri.path(), &parts.headers, body, until)
        .await
    {
        Ok(()) => StatusCode::OK,
        Err(UploadError::NotWhole) => StatusCode::BAD_REQUEST,
        Err(UploadError::Twice) => StatusCode::CONFLICT,
        Err(UploadError::Stored) => StatusCode::PRECONDITION_FAILED,
        Err(UploadError::Disk(error)) => {
            error!(%error, "An upload could not be written");
            StatusCode::INSUFFICIENT_STORAGE
        }
    }
}
