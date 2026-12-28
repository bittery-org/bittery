use std::time::Duration;

use super::error_code::ErrorCode;

/// A refusal or a failure. Of an internal one only the log says what it was.
#[derive(Clone, Debug)]
pub struct AppError {
    pub(crate) code: ErrorCode,
    pub message: String,
    /// The same request may work a moment later.
    pub(crate) retryable: bool,
    /// When a request like this works again, if that is known.
    pub(crate) again_in: Option<Duration>,
    pub(crate) limit_megabytes: Option<u32>,
}

impl AppError {
    pub(crate) fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            retryable: false,
            again_in: None,
            limit_megabytes: None,
        }
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::InternalError, message)
    }

    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::BadRequest, message)
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::NotFound, message)
    }

    pub fn forbidden(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Forbidden, message)
    }

    pub fn unauthorized(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Unauthorized, message)
    }

    pub fn conflict(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Conflict, message)
    }

    pub(crate) fn retryable_conflict(message: impl Into<String>) -> Self {
        Self {
            retryable: true,
            ..Self::conflict(message)
        }
    }

    /// The request carries something sealed or wrapped under a Vault key that has been replaced.
    pub(crate) fn vault_key_superseded() -> Self {
        Self::new(
            ErrorCode::VaultKeySuperseded,
            "The key of this vault was replaced. Refresh and try again.".to_owned(),
        )
    }

    /// The person has the Vault already. Their role stays as it is.
    pub(crate) fn already_vault_member() -> Self {
        Self::new(
            ErrorCode::AlreadyVaultMember,
            "User is already a member of this vault".to_owned(),
        )
    }

    /// Only for somebody who has just proved the master password.
    pub(crate) fn account_locked() -> Self {
        Self::new(
            ErrorCode::AccountLocked,
            "An administrator has locked this account.".to_owned(),
        )
    }

    pub(crate) fn another_server() -> Self {
        Self::new(
            ErrorCode::ServerNameUnknown,
            "This server is not known under the address that the client uses.".to_owned(),
        )
    }

    pub(crate) fn recent_sign_in_required() -> Self {
        Self::new(
            ErrorCode::RecentSignInRequired,
            "Sign in again before you change how your account is opened.".to_owned(),
        )
    }

    pub(crate) fn too_many_requests(
        message: impl Into<String>,
        again_in: Option<Duration>,
    ) -> Self {
        Self {
            retryable: true,
            again_in,
            ..Self::new(ErrorCode::RateLimited, message)
        }
    }

    /// Everything that the person has uploaded has no room for one more file.
    pub(crate) fn file_limit_reached(limit_megabytes: u32) -> Self {
        Self {
            limit_megabytes: Some(limit_megabytes),
            ..Self::new(
                ErrorCode::FileLimitReached,
                format!("The files of one person can have {limit_megabytes} MB together."),
            )
        }
    }

    pub fn payload_too_large(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::PayloadTooLarge, message)
    }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}: {}", self.code, self.message)
    }
}

impl std::error::Error for AppError {}
