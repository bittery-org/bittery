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
    #[serde(rename = "TOO_MANY_REQUESTS")]
    TooManyRequests,
    #[serde(rename = "PAYLOAD_TOO_LARGE")]
    PayloadTooLarge,
}

#[derive(Clone, Debug, Serialize)]
pub struct AppError {
    pub code: AppErrorCode,
    pub message: String,
}

impl AppError {
    pub fn internal(message: impl Into<String>) -> Self {
        Self {
            code: AppErrorCode::InternalServerError,
            message: message.into(),
        }
    }

    pub fn bad_request(message: impl Into<String>) -> Self {
        Self {
            code: AppErrorCode::BadRequest,
            message: message.into(),
        }
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self {
            code: AppErrorCode::NotFound,
            message: message.into(),
        }
    }

    pub fn forbidden(message: impl Into<String>) -> Self {
        Self {
            code: AppErrorCode::Forbidden,
            message: message.into(),
        }
    }

    pub fn unauthorized(message: impl Into<String>) -> Self {
        Self {
            code: AppErrorCode::Unauthorized,
            message: message.into(),
        }
    }

    pub fn conflict(message: impl Into<String>) -> Self {
        Self {
            code: AppErrorCode::Conflict,
            message: message.into(),
        }
    }

    pub(crate) fn retryable_conflict(message: impl Into<String>) -> Self {
        Self {
            code: AppErrorCode::RetryableConflict,
            message: message.into(),
        }
    }

    /// The request carries something sealed or wrapped under a Vault key that has been replaced.
    pub(crate) fn vault_key_superseded() -> Self {
        Self {
            code: AppErrorCode::VaultKeySuperseded,
            message: "The key of this vault was replaced. Refresh and try again.".to_owned(),
        }
    }

    /// The person has the Vault already. Their role stays as it is.
    pub(crate) fn already_vault_member() -> Self {
        Self {
            code: AppErrorCode::AlreadyVaultMember,
            message: "User is already a member of this vault".to_owned(),
        }
    }

    pub(crate) fn recent_sign_in_required() -> Self {
        Self {
            code: AppErrorCode::RecentSignInRequired,
            message: "Sign in again before you change how your account is opened.".to_owned(),
        }
    }

    pub fn too_many_requests(message: impl Into<String>) -> Self {
        Self {
            code: AppErrorCode::TooManyRequests,
            message: message.into(),
        }
    }

    pub fn payload_too_large(message: impl Into<String>) -> Self {
        Self {
            code: AppErrorCode::PayloadTooLarge,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}: {}", self.code, self.message)
    }
}

impl std::error::Error for AppError {}
