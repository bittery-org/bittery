pub mod error;
pub(crate) mod error_code;
pub mod language;
pub(crate) mod rate_limit;
pub(crate) mod transaction;

use std::sync::LazyLock;

use hmac::{Hmac, KeyInit, Mac};
use rand::RngExt;
use regex::Regex;
use sha2::Sha256;
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

use crate::error::AppError;

pub(crate) fn generate_secure_token() -> String {
    const ALPHABET: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    let mut rng = rand::rng();
    (0..32)
        .map(|_| {
            let index = rng.random_range(0..ALPHABET.len());
            ALPHABET[index] as char
        })
        .collect()
}

/// What only this Server can calculate, and something else for each purpose. Every part goes in with its length, so no
/// two lists of parts look the same.
pub(crate) fn keyed_digest(secret: &str, purpose: &str, parts: &[&str]) -> [u8; 32] {
    let mut mac =
        Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC takes a key of any length");
    for part in [purpose].iter().chain(parts) {
        mac.update(&(part.len() as u64).to_be_bytes());
        mac.update(part.as_bytes());
    }
    mac.finalize().into_bytes().into()
}

/// As every answer spells a time.
pub(crate) fn format_timestamp(value: OffsetDateTime) -> String {
    value
        .format(&Rfc3339)
        .expect("a time of the database is in the range of RFC 3339")
}

/// The token of an Invitation or a share link.
pub(crate) fn validate_token(token: &str) -> Result<(), AppError> {
    let is_sign = |byte: u8| byte.is_ascii_alphanumeric() || b"-_".contains(&byte);
    if token.len() == 32 && token.bytes().all(is_sign) {
        Ok(())
    } else {
        Err(AppError::bad_request("Invalid token"))
    }
}

pub(crate) fn validate_resource_id(value: &str) -> Result<(), AppError> {
    static RESOURCE_ID: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"^(?:[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[1-8][0-9a-fA-F]{3}-[89abAB][0-9a-fA-F]{3}-[0-9a-fA-F]{12}|[A-Za-z0-9_-]{10,64})$",
        )
        .expect("resource id regex should be valid")
    });

    if value.len() <= 64 && RESOURCE_ID.is_match(value) {
        Ok(())
    } else {
        Err(AppError::bad_request("Invalid resource ID"))
    }
}
