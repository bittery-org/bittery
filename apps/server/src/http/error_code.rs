//! The registry of stable Bittery error codes.
//!
//! [ADR 0011](../../../../../docs/adr/0011-axum-rest-openapi-replaces-qubit.md) makes the code
//! — not the human-readable `detail` — the part of a problem response clients are allowed to
//! branch on. That only holds if the set is closed, so every code lives here and
//! [`ProblemDetails::code`](super::dto::ProblemDetails) is this type rather than a `String`.
//!
//! The wire spelling is `SCREAMING_SNAKE_CASE`, and it also determines the RFC 9457 `type` URI:
//! `INVALID_QUERY` becomes `https://bittery.com/problems/invalid-query`. Both are contract, and
//! `error_code_tests.rs` pins them.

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
    /// 409 — the request conflicts with the current state of the resource.
    Conflict,
    /// 429 — the caller exceeded a rate limit. `Retry-After` says when it works again, if that is known.
    RateLimited,
    /// 413 — the request body exceeded a protocol limit.
    PayloadTooLarge,

    // Transport-level codes, produced before a handler runs.
    /// 4xx — the request could not be parsed into the operation's input.
    InvalidRequest,
    /// 415 — the request media type is not supported for this operation.
    UnsupportedMediaType,
    /// 428 — the operation requires `If-Match`.
    PreconditionRequired,
    /// 412 — `If-Match` did not match the current resource version.
    VersionConflict,
    /// 404 — no route is registered under `/api`.
    ApiRouteNotFound,
    /// 405 — the route exists but does not support this method.
    MethodNotAllowed,
    /// 503 — a dependency is temporarily unavailable. Accompanied by `Retry-After`.
    ServiceUnavailable,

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
    /// `state` is not one of the supported item states.
    InvalidItemState,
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
    /// Every code, in declaration order. Used by the contract tests.
    #[cfg(test)]
    pub(crate) const ALL: &'static [Self] = &[
        Self::InternalError,
        Self::BadRequest,
        Self::NotFound,
        Self::Forbidden,
        Self::Unauthorized,
        Self::DeviceSignedOut,
        Self::RemovedFromTeam,
        Self::AccountDeleted,
        Self::ServerClosed,
        Self::Conflict,
        Self::RateLimited,
        Self::PayloadTooLarge,
        Self::InvalidRequest,
        Self::UnsupportedMediaType,
        Self::PreconditionRequired,
        Self::VersionConflict,
        Self::ApiRouteNotFound,
        Self::MethodNotAllowed,
        Self::ServiceUnavailable,
        Self::InvalidQuery,
        Self::InvalidPageLimit,
        Self::InvalidLimit,
        Self::InvalidCursor,
        Self::InvalidIfMatch,
        Self::InvalidVersion,
        Self::InvalidItemState,
        Self::InvalidEmail,
        Self::AccountDeletionConfirmationMismatch,
        Self::AccountDeletionBlocked,
        Self::FieldCannotBeCleared,
        Self::SearchTooLong,
        Self::InvalidIdempotencyKey,
        Self::IdempotencyNotAllowed,
        Self::InvalidOperationId,
        Self::OperationIdReused,
        Self::OperationOutcomeNotFound,
        Self::VaultKeySuperseded,
        Self::AlreadyVaultMember,
        Self::RecentSignInRequired,
        Self::AccountLocked,
    ];

    pub(crate) const fn as_str(&self) -> &'static str {
        match self {
            Self::InternalError => "INTERNAL_ERROR",
            Self::BadRequest => "BAD_REQUEST",
            Self::NotFound => "NOT_FOUND",
            Self::Forbidden => "FORBIDDEN",
            Self::Unauthorized => "UNAUTHORIZED",
            Self::DeviceSignedOut => "DEVICE_SIGNED_OUT",
            Self::RemovedFromTeam => "REMOVED_FROM_TEAM",
            Self::AccountDeleted => "ACCOUNT_DELETED",
            Self::ServerClosed => "SERVER_CLOSED",
            Self::Conflict => "CONFLICT",
            Self::RateLimited => "RATE_LIMITED",
            Self::PayloadTooLarge => "PAYLOAD_TOO_LARGE",
            Self::InvalidRequest => "INVALID_REQUEST",
            Self::UnsupportedMediaType => "UNSUPPORTED_MEDIA_TYPE",
            Self::PreconditionRequired => "PRECONDITION_REQUIRED",
            Self::VersionConflict => "VERSION_CONFLICT",
            Self::ApiRouteNotFound => "API_ROUTE_NOT_FOUND",
            Self::MethodNotAllowed => "METHOD_NOT_ALLOWED",
            Self::ServiceUnavailable => "SERVICE_UNAVAILABLE",
            Self::InvalidQuery => "INVALID_QUERY",
            Self::InvalidPageLimit => "INVALID_PAGE_LIMIT",
            Self::InvalidLimit => "INVALID_LIMIT",
            Self::InvalidCursor => "INVALID_CURSOR",
            Self::InvalidIfMatch => "INVALID_IF_MATCH",
            Self::InvalidVersion => "INVALID_VERSION",
            Self::InvalidItemState => "INVALID_ITEM_STATE",
            Self::InvalidEmail => "INVALID_EMAIL",
            Self::AccountDeletionConfirmationMismatch => "ACCOUNT_DELETION_CONFIRMATION_MISMATCH",
            Self::AccountDeletionBlocked => "ACCOUNT_DELETION_BLOCKED",
            Self::FieldCannotBeCleared => "FIELD_CANNOT_BE_CLEARED",
            Self::SearchTooLong => "SEARCH_TOO_LONG",
            Self::InvalidIdempotencyKey => "INVALID_IDEMPOTENCY_KEY",
            Self::IdempotencyNotAllowed => "IDEMPOTENCY_NOT_ALLOWED",
            Self::InvalidOperationId => "INVALID_OPERATION_ID",
            Self::OperationIdReused => "OPERATION_ID_REUSED",
            Self::OperationOutcomeNotFound => "OPERATION_OUTCOME_NOT_FOUND",
            Self::VaultKeySuperseded => "VAULT_KEY_SUPERSEDED",
            Self::AlreadyVaultMember => "ALREADY_VAULT_MEMBER",
            Self::RecentSignInRequired => "RECENT_SIGN_IN_REQUIRED",
            Self::AccountLocked => "ACCOUNT_LOCKED",
        }
    }

    /// The RFC 9457 `type` URI for this code.
    pub(crate) fn problem_type(&self) -> String {
        format!(
            "https://bittery.com/problems/{}",
            self.as_str().to_ascii_lowercase().replace('_', "-")
        )
    }
}

impl std::fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
#[path = "error_code_tests.rs"]
mod tests;
