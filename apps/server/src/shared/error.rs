use std::time::Duration;

use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum AppErrorCode {
    #[serde(rename = "INTERNAL_SERVER_ERROR")]
    InternalServerError,
    #[serde(rename = "BAD_REQUEST")]
    BadRequest,
    #[serde(rename = "NOT_FOUND")]
    NotFound,
    #[serde(rename = "FORBIDDEN")]
    Forbidden,
    #[serde(rename = "UNAUTHORIZED")]
    Unauthorized,
    #[serde(rename = "CONFLICT")]
    Conflict,
    #[serde(rename = "CONFLICT")]
    RetryableConflict,
    VaultKeySuperseded,
    AlreadyVaultMember,
    RecentSignInRequired,
    AccountLocked,
    #[serde(rename = "TOO_MANY_REQUESTS")]
    TooManyRequests,
    #[serde(rename = "PAYLOAD_TOO_LARGE")]
    PayloadTooLarge,
}

#[derive(Clone, Debug, Serialize)]
pub struct AppError {
    pub code: AppErrorCode,
    pub message: String,
    /// When a request like this works again, if that is known.
    #[serde(skip)]
    pub(crate) again_in: Option<Duration>,
}

impl AppError {
    fn new(code: AppErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            again_in: None,
        }
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(AppErrorCode::InternalServerError, message)
    }

    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::new(AppErrorCode::BadRequest, message)
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(AppErrorCode::NotFound, message)
    }

    pub fn forbidden(message: impl Into<String>) -> Self {
        Self::new(AppErrorCode::Forbidden, message)
    }

    pub fn unauthorized(message: impl Into<String>) -> Self {
        Self::new(AppErrorCode::Unauthorized, message)
    }

    pub fn conflict(message: impl Into<String>) -> Self {
        Self::new(AppErrorCode::Conflict, message)
    }

    pub(crate) fn retryable_conflict(message: impl Into<String>) -> Self {
        Self::new(AppErrorCode::RetryableConflict, message)
    }

    /// The request carries something sealed or wrapped under a Vault key that has been replaced.
    pub(crate) fn vault_key_superseded() -> Self {
        Self::new(
            AppErrorCode::VaultKeySuperseded,
            "The key of this vault was replaced. Refresh and try again.".to_owned(),
        )
    }

    /// The person has the Vault already. Their role stays as it is.
    pub(crate) fn already_vault_member() -> Self {
        Self::new(
            AppErrorCode::AlreadyVaultMember,
            "User is already a member of this vault".to_owned(),
        )
    }

    /// Only for somebody who has just proved the master password.
    pub(crate) fn account_locked() -> Self {
        Self::new(
            AppErrorCode::AccountLocked,
            "An administrator has locked this account.".to_owned(),
        )
    }

    pub(crate) fn recent_sign_in_required() -> Self {
        Self::new(
            AppErrorCode::RecentSignInRequired,
            "Sign in again before you change how your account is opened.".to_owned(),
        )
    }

    pub(crate) fn too_many_requests(
        message: impl Into<String>,
        again_in: Option<Duration>,
    ) -> Self {
        Self {
            again_in,
            ..Self::new(AppErrorCode::TooManyRequests, message)
        }
    }

    pub fn payload_too_large(message: impl Into<String>) -> Self {
        Self::new(AppErrorCode::PayloadTooLarge, message)
    }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}: {}", self.code, self.message)
    }
}

impl std::error::Error for AppError {}
