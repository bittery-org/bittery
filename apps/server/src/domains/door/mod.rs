//! The first door of the Server: without the secret part of its address nobody gets further than a
//! share link. See ADR 0018.
//!
//! [`door_middleware`] stands around the whole router. It decides on the route that the router matched
//! and never on the text of the path, and what [`outside`] does not name is closed. So a new route is
//! closed by itself.
use axum::{
    body::Body,
    extract::{MatchedPath, State},
    http::{
        header::{ALLOW, CACHE_CONTROL, COOKIE, SET_COOKIE},
        HeaderMap, HeaderValue, Method, Request,
    },
    middleware::Next,
    response::{IntoResponse, Response},
};
use hmac::{Hmac, KeyInit, Mac};
use rand::RngExt;
use sha2::Sha256;
use sqlx::{query, query_scalar, PgPool};
use subtle::ConstantTimeEq;

use crate::shared::error_code::ErrorCode;
use crate::{
    config::ServerConfig,
    db::events::insert_audit_event,
    domains::teams::admin::authorize_server_admin,
    error::AppError,
    http::{error::ApiError, files},
    shared::transaction::database_error,
    AppState,
};

pub(crate) mod http;

pub(crate) const DOOR_HEADER: &str = "bittery-door";
const DOOR_COOKIE: &str = "__Host-bittery-door";
/// The longest that a browser keeps a cookie.
const COOKIE_SECONDS: u32 = 400 * 24 * 60 * 60;

/// No sign that looks like another one. Twenty of these are 99 bits.
const ALPHABET: &[u8] = b"23456789abcdefghjkmnpqrstuvwxyz";
const LENGTH: usize = 20;
const GROUP: usize = 4;
/// Clients derive the same key, so this text must not change.
const PICTURES: &[u8] = b"bittery-door-pictures-v1";

/// The secret part of the address. It is in no log, so it has no `Debug`.
#[derive(Clone)]
pub(crate) struct DoorKey {
    secret: [u8; LENGTH],
    pictures: String,
}

impl DoorKey {
    /// `None` when this cannot be the secret of a Server. Hyphens and capitals make no difference.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let secret = canonical(text)?;
        let mut pictures =
            Hmac::<Sha256>::new_from_slice(&secret).expect("HMAC takes a key of any length");
        pictures.update(PICTURES);
        Some(Self {
            secret,
            pictures: hex::encode(pictures.finalize().into_bytes()),
        })
    }

    /// For a Server that has none yet, as people see it.
    pub(crate) fn new_secret() -> String {
        let mut signs = rand::rng();
        let secret = std::array::from_fn(|_| ALPHABET[signs.random_range(0..ALPHABET.len())]);
        Self {
            secret,
            pictures: String::new(),
        }
        .shown()
    }

    pub(crate) fn opens(&self, text: &str) -> bool {
        canonical(text).is_some_and(|given| bool::from(given.ct_eq(&self.secret)))
    }

    /// The key in the address of a picture. It opens nothing else.
    fn opens_pictures(&self, query: &str) -> bool {
        query
            .split('&')
            .filter_map(|pair| pair.strip_prefix("k="))
            .any(|given| bool::from(given.as_bytes().ct_eq(self.pictures.as_bytes())))
    }

    /// As people see it: `k7qm-x2pd-9rtw-h4vz-c3nb`.
    fn shown(&self) -> String {
        self.secret
            .chunks(GROUP)
            .map(|group| std::str::from_utf8(group).expect("the alphabet is ASCII"))
            .collect::<Vec<_>>()
            .join("-")
    }

    fn cookie(&self) -> HeaderValue {
        let secret = self.shown();
        HeaderValue::from_str(&format!(
            "{DOOR_COOKIE}={secret}; Path=/; Max-Age={COOKIE_SECONDS}; Secure; HttpOnly; SameSite=Lax"
        ))
        .expect("the alphabet fits into a header")
    }
}

fn canonical(text: &str) -> Option<[u8; LENGTH]> {
    let mut secret = [0; LENGTH];
    let mut length = 0;
    for byte in text.trim().bytes().filter(|byte| *byte != b'-') {
        let byte = byte.to_ascii_lowercase();
        if !ALPHABET.contains(&byte) {
            return None;
        }
        *secret.get_mut(length)? = byte;
        length += 1;
    }
    (length == LENGTH).then_some(secret)
}

/// The whole address of this Server, as people pass it on.
pub(crate) fn whole_address(server: &ServerConfig) -> String {
    let base = server.web_app_url.trim_end_matches('/');
    format!("{base}/open#{}", server.door.shown())
}

/// The trusted terminal and the admin page can pair devices. Invitations have their own suffix.
pub(crate) fn device_address(server: &ServerConfig) -> String {
    let mut address = whole_address(server);
    if let Some(pin) = &server.tls_spki_sha256 {
        address.push_str("?pin=");
        address.push_str(pin);
    }
    address
}

/// Who may come in without the secret.
enum Outside {
    Everybody,
    /// Whoever has a share link, as long as the administrators leave those open.
    ShareLinks,
    /// A picture whose address carries the key for pictures.
    Pictures,
    /// Whoever has an address that this Server has signed for exactly this request.
    SignedFiles,
    Nobody,
}

/// `route` is the template that the router matched, or `None` when it knows no such path.
fn outside(method: &Method, route: Option<&str>) -> Outside {
    let reads = matches!(*method, Method::GET | Method::HEAD);
    match route {
        Some("/" | "/healthz" | "/api/meta") if reads => Outside::Everybody,
        Some("/api/v1/public/share-links/{token}") if reads => Outside::ShareLinks,
        Some(
            "/api/v1/public/share-links/{token}/accesses"
            | "/api/v1/public/share-links/{token}/email-verifications"
            | "/api/v1/public/share-links/{token}/email-accesses",
        ) if *method == Method::POST => Outside::ShareLinks,
        Some("/cdn/{*key}" | "/favicon/{domain}") if reads => Outside::Pictures,
        Some(files::ROUTE) => Outside::SignedFiles,
        _ => Outside::Nobody,
    }
}

/// Stands before everything that reads a body or asks the database.
pub(crate) async fn door_middleware(
    State(state): State<AppState>,
    request: Request<Body>,
    next: Next,
) -> Response {
    let route = request
        .extensions()
        .get::<MatchedPath>()
        .map(MatchedPath::as_str);

    let door = &state.config.server.door;
    let has_cookie = cookies(request.headers()).any(|secret| door.opens(secret));
    let knows_secret = has_cookie || header(request.headers()).is_some_and(|it| door.opens(it));
    let is_open = match outside(request.method(), route) {
        Outside::ShareLinks => return admit_recipient(State(state), request, next).await,
        _ if knows_secret => true,
        Outside::Everybody => true,
        Outside::Pictures => request
            .uri()
            .query()
            .is_some_and(|query| door.opens_pictures(query)),
        Outside::SignedFiles => files::signed_until(&state, &request).is_some(),
        Outside::Nobody => false,
    };
    if !is_open {
        return closed();
    }

    // A browser that somebody uses never forgets the Server.
    let renews = has_cookie && route == Some("/api/v1/sessions/current/refresh");
    let mut response = next.run(request).await;
    if renews && response.status().is_success() {
        response.headers_mut().append(SET_COOKIE, door.cookie());
    }
    response
}

/// Both addresses check the same switch. A door cookie or header cannot open a closed link.
pub(crate) async fn admit_recipient(
    State(state): State<AppState>,
    request: Request<Body>,
    next: Next,
) -> Response {
    let route = request
        .extensions()
        .get::<MatchedPath>()
        .map(MatchedPath::as_str);
    if !matches!(outside(request.method(), route), Outside::ShareLinks) {
        return axum::http::StatusCode::NOT_FOUND.into_response();
    }
    match are_share_links_open(&state.db_pool).await {
        Ok(true) => next.run(request).await,
        Ok(false) => refusal("Share links are turned off on this server."),
        Err(error) => ApiError::from(error).into_response(),
    }
}

/// The same for every route and for paths that do not exist.
fn closed() -> Response {
    refusal("This server answers only people who have its whole address.")
}

fn refusal(detail: &'static str) -> Response {
    let mut response = ApiError::new(ErrorCode::ServerClosed, detail).into_response();
    let headers = response.headers_mut();
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    // The router adds the methods of the path behind this, unless there is an answer already.
    headers.insert(ALLOW, HeaderValue::from_static(""));
    response
}

fn header(headers: &HeaderMap) -> Option<&str> {
    headers.get(DOOR_HEADER)?.to_str().ok()
}

fn cookies(headers: &HeaderMap) -> impl Iterator<Item = &str> {
    headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().strip_prefix(DOOR_COOKIE)?.strip_prefix('='))
}

/// Without a row nobody has changed it.
pub(crate) async fn are_share_links_open(pool: &PgPool) -> Result<bool, AppError> {
    let is_open: Option<bool> = query_scalar("SELECT share_links_open FROM server_setting")
        .fetch_optional(pool)
        .await
        .map_err(|error| database_error(error, "Failed to read whether share links are open"))?;
    Ok(is_open.unwrap_or(true))
}

pub(crate) async fn set_share_links_open(
    pool: &PgPool,
    user_id: &str,
    is_open: bool,
) -> Result<(), AppError> {
    authorize_server_admin(pool, user_id).await?;
    if are_share_links_open(pool).await? == is_open {
        return Ok(());
    }
    let failed = |error| database_error(error, "Failed to change whether share links are open");
    let mut transaction = pool.begin().await.map_err(failed)?;
    query(
        "INSERT INTO server_setting (share_links_open) VALUES ($1) ON CONFLICT (only_row) DO UPDATE SET share_links_open = excluded.share_links_open",
    )
    .bind(is_open)
    .execute(&mut *transaction)
    .await
    .map_err(failed)?;
    let action = if is_open {
        "share_links_opened"
    } else {
        "share_links_closed"
    };
    insert_audit_event(
        &mut *transaction,
        user_id,
        action,
        "server",
        "share_links",
        None,
    )
    .await?;
    transaction.commit().await.map_err(failed)
}

#[cfg(test)]
#[path = "door_tests.rs"]
mod tests;
