//! The registry of stable Bittery error codes.
//!
//! [ADR 0011](../../../../docs/adr/0011-axum-rest-openapi-replaces-qubit.md) makes the code, not the
//! human-readable `detail`, the part of a refusal that clients may branch on. So every code lives here, and
//! the contract lists them.
use axum::http::StatusCode;
use serde::Serialize;
use utoipa::ToSchema;

/// A stable, machine-readable Bittery error code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    // Status-shaped codes, produced by mapping an `AppError` onto HTTP.
    /// 500 — the request failed for a reason the client cannot act on.
    InternalError,
    /// 400 — the request was rejected by domain validation.
    BadRequest,
    /// 404 — the addressed resource does not exist, or is not visible to the caller.
    NotFound,
    /// 403 — the caller is authenticated but not permitted.
    Forbidden,
    /// 401 — no usable credential was presented.
    Unauthorized,
    /// 401 — the User signed this device out on another one, so it gives up what it has of them.
    DeviceSignedOut,
    /// 401 — the User was removed from their Team, so every device gives up what it has of them.
    RemovedFromTeam,
    /// 401 — the User deleted their Account, so every device gives up what it has of them.
    AccountDeleted,
    /// 403 — the request lacks the secret part of the Server's address, so nothing else was looked at.
    ServerClosed,
    /// 403 — the client means another Server, or this one under an address that it was not told.
    ServerNameUnknown,
    /// 403 — an administrator turned off share links.
    ShareLinksDisabled,
    /// 409 — the request conflicts with the current state of the resource.
    Conflict,
    /// 429 — the caller exceeded a rate limit. `Retry-After` says when it works again, if that is known.
    RateLimited,
    /// 413 — the request body exceeded a protocol limit.
    PayloadTooLarge,
    /// 409 — the files of the person would have more megabytes together than `limitMegabytes`.
    FileLimitReached,

    // Transport-level codes, produced before a handler runs.
    /// 4xx — the request could not be parsed into the operation's input.
    InvalidRequest,
    /// 415 — the request media type is not supported for this operation.
    UnsupportedMediaType,
    /// 428 — the operation requires `If-Match`.
    PreconditionRequired,
    /// 404 — no route is registered under `/api`.
    ApiRouteNotFound,
    /// 405 — the route exists but does not support this method.
    MethodNotAllowed,

    // Request-shape codes.
    /// The query string could not be deserialized.
    InvalidQuery,
    /// `limit` is outside the documented pagination bounds.
    InvalidPageLimit,
    /// `limit` is outside the bounds of a non-cursor listing.
    InvalidLimit,
    /// The opaque page cursor is malformed, or was minted for a different query.
    InvalidCursor,
    /// `If-Match` is not a single strong item-version ETag.
    InvalidIfMatch,
    /// An item version could not be rendered as an ETag.
    InvalidVersion,
    /// An email address exceeds the documented length.
    InvalidEmail,
    /// The supplied email did not confirm Account deletion.
    AccountDeletionConfirmationMismatch,
    /// Account deletion is blocked by surviving Team ownership.
    AccountDeletionBlocked,
    /// A JSON Merge Patch set a field to `null` that cannot be cleared.
    FieldCannotBeCleared,
    /// The audit search term exceeds the documented length.
    SearchTooLong,

    // Idempotency codes.
    /// `Idempotency-Key` is not 1 to 255 visible ASCII characters.
    InvalidIdempotencyKey,
    /// `Idempotency-Key` is not accepted because the response carries a one-time secret.
    IdempotencyNotAllowed,
    /// The stable Operation ID is missing or malformed.
    InvalidOperationId,
    /// An Operation ID was already bound to different immutable request bytes.
    OperationIdReused,
    /// No retained outcome exists for this User and Operation ID.
    OperationOutcomeNotFound,
    /// 409 — the request was sealed or wrapped under a Vault key that has been replaced.
    VaultKeySuperseded,
    /// 409 — the person has this Vault already. Their role stays as it is.
    AlreadyVaultMember,
    /// 403 — a credential change needs a recent sign-in, and this Session's is too old.
    RecentSignInRequired,
    /// 403 — the password was right, and an administrator has locked the Account.
    AccountLocked,
}

impl ErrorCode {
    pub(crate) fn status_and_title(self) -> (StatusCode, &'static str) {
        match self {
            Self::InternalError => (StatusCode::INTERNAL_SERVER_ERROR, "Internal server error"),
            Self::BadRequest
            | Self::InvalidQuery
            | Self::InvalidPageLimit
            | Self::InvalidLimit
            | Self::InvalidCursor
            | Self::InvalidIfMatch
            | Self::InvalidVersion
            | Self::InvalidEmail
            | Self::FieldCannotBeCleared
            | Self::SearchTooLong
            | Self::InvalidIdempotencyKey
            | Self::InvalidOperationId => (StatusCode::BAD_REQUEST, "Bad request"),
            Self::InvalidRequest => (StatusCode::BAD_REQUEST, "Invalid request"),
            Self::AccountDeletionConfirmationMismatch => (
                StatusCode::BAD_REQUEST,
                "Account deletion confirmation mismatch",
            ),
            Self::Unauthorized
            | Self::DeviceSignedOut
            | Self::RemovedFromTeam
            | Self::AccountDeleted => (StatusCode::UNAUTHORIZED, "Authentication required"),
            Self::Forbidden => (StatusCode::FORBIDDEN, "Forbidden"),
            Self::ServerClosed => (StatusCode::FORBIDDEN, "Server closed"),
            Self::ServerNameUnknown => (StatusCode::FORBIDDEN, "Another server"),
            Self::ShareLinksDisabled => (StatusCode::FORBIDDEN, "Share links are disabled"),
            Self::RecentSignInRequired => (StatusCode::FORBIDDEN, "Recent sign-in required"),
            Self::AccountLocked => (StatusCode::FORBIDDEN, "Account locked"),
            Self::NotFound | Self::OperationOutcomeNotFound => (StatusCode::NOT_FOUND, "Not found"),
            Self::ApiRouteNotFound => (StatusCode::NOT_FOUND, "API route not found"),
            Self::MethodNotAllowed => (StatusCode::METHOD_NOT_ALLOWED, "Method not allowed"),
            Self::Conflict => (StatusCode::CONFLICT, "Conflict"),
            Self::FileLimitReached => (StatusCode::CONFLICT, "File limit reached"),
            Self::VaultKeySuperseded => (StatusCode::CONFLICT, "Vault key superseded"),
            Self::AlreadyVaultMember => (StatusCode::CONFLICT, "Already a vault member"),
            Self::AccountDeletionBlocked => (StatusCode::CONFLICT, "Account deletion blocked"),
            Self::PayloadTooLarge => (StatusCode::PAYLOAD_TOO_LARGE, "Payload too large"),
            Self::UnsupportedMediaType => {
                (StatusCode::UNSUPPORTED_MEDIA_TYPE, "Unsupported media type")
            }
            Self::IdempotencyNotAllowed | Self::OperationIdReused => {
                (StatusCode::UNPROCESSABLE_ENTITY, "Unprocessable request")
            }
            Self::PreconditionRequired => {
                (StatusCode::PRECONDITION_REQUIRED, "Precondition required")
            }
            Self::RateLimited => (StatusCode::TOO_MANY_REQUESTS, "Too many requests"),
        }
    }

    /// The RFC 9457 `type` of a refusal: `INVALID_QUERY` is `https://bittery.com/problems/invalid-query`.
    pub(crate) fn problem_type(self) -> String {
        let code = serde_json::to_value(self).expect("a code is a string");
        let name = code.as_str().unwrap_or_default().to_ascii_lowercase();
        format!("https://bittery.com/problems/{}", name.replace('_', "-"))
    }
}

#[cfg(test)]
mod tests {
    use super::ErrorCode;

    #[test]
    fn the_type_of_a_problem_is_its_code_as_an_address() {
        assert_eq!(
            ErrorCode::OperationIdReused.problem_type(),
            "https://bittery.com/problems/operation-id-reused"
        );
    }
}
