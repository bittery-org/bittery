use axum::{
    http::{header::CONTENT_TYPE, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};

use crate::{
    domains::sessions::control::SignedOutBecause,
    error::{AppError, AppErrorCode},
};

use super::{dto::ProblemDetails, error_code::ErrorCode};

pub(crate) const MAX_RETRY_AFTER_SECONDS: u32 = 86_400;

#[derive(Clone, Copy, Debug)]
struct RetryAfter {
    seconds: u32,
}

impl RetryAfter {
    fn seconds(seconds: u32) -> Self {
        Self {
            seconds: seconds.clamp(1, MAX_RETRY_AFTER_SECONDS),
        }
    }

    fn header_value(self) -> HeaderValue {
        HeaderValue::from_str(&self.seconds.to_string())
            .expect("bounded retry delay should always be a valid header value")
    }
}

#[derive(Debug)]
pub(crate) struct ApiError {
    status: StatusCode,
    problem: Box<ProblemDetails>,
    retry_after: Option<RetryAfter>,
}

impl ApiError {
    pub(crate) fn internal() -> Self {
        AppError::internal("API contract processing failed").into()
    }

    #[cfg(test)]
    pub(crate) fn code(&self) -> ErrorCode {
        self.problem.code
    }

    pub(crate) fn bad_request(code: ErrorCode, detail: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, code, "Bad request", detail, false)
    }

    pub(crate) fn invalid_request(status: StatusCode, detail: impl Into<String>) -> Self {
        Self::new(
            status,
            ErrorCode::InvalidRequest,
            "Invalid request",
            detail,
            false,
        )
    }

    pub(crate) fn payload_too_large(detail: impl Into<String>) -> Self {
        Self::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            ErrorCode::PayloadTooLarge,
            "Payload too large",
            detail,
            false,
        )
    }

    pub(crate) fn unsupported_media_type(detail: impl Into<String>) -> Self {
        Self::new(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            ErrorCode::UnsupportedMediaType,
            "Unsupported media type",
            detail,
            false,
        )
    }

    pub(crate) fn precondition_required(detail: impl Into<String>) -> Self {
        Self::new(
            StatusCode::PRECONDITION_REQUIRED,
            ErrorCode::PreconditionRequired,
            "Precondition required",
            detail,
            false,
        )
    }

    pub(crate) fn unprocessable(code: ErrorCode, detail: impl Into<String>) -> Self {
        Self::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            code,
            "Unprocessable request",
            detail,
            false,
        )
    }

    pub(crate) fn not_found(code: ErrorCode, detail: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, code, "Not found", detail, false)
    }

    pub(crate) fn unauthorized(detail: impl Into<String>) -> Self {
        Self::no_session(ErrorCode::Unauthorized, detail)
    }

    /// For the token of a Session that somebody else ended.
    pub(crate) fn signed_out(reason: SignedOutBecause) -> Self {
        match reason {
            SignedOutBecause::SignedOut => Self::no_session(
                ErrorCode::DeviceSignedOut,
                "This device was signed out on another one.",
            ),
            SignedOutBecause::RemovedFromTeam => Self::no_session(
                ErrorCode::RemovedFromTeam,
                "The user was removed from their team.",
            ),
            SignedOutBecause::AccountDeleted => {
                Self::no_session(ErrorCode::AccountDeleted, "This account was deleted.")
            }
        }
    }

    /// For everybody who does not know the secret part of the address.
    pub(crate) fn server_closed() -> Self {
        Self::new(
            StatusCode::FORBIDDEN,
            ErrorCode::ServerClosed,
            "Server closed",
            "This server answers only people who have its whole address.",
            false,
        )
    }

    fn no_session(code: ErrorCode, detail: impl Into<String>) -> Self {
        Self::new(
            StatusCode::UNAUTHORIZED,
            code,
            "Authentication required",
            detail,
            false,
        )
    }

    pub(crate) fn account_deletion_confirmation_mismatch(request_id: &str) -> Self {
        Self::account_deletion_problem(
            StatusCode::BAD_REQUEST,
            ErrorCode::AccountDeletionConfirmationMismatch,
            "Account deletion confirmation mismatch",
            "The confirmation email does not match the Account.",
            request_id,
        )
    }

    pub(crate) fn account_deletion_blocked(request_id: &str) -> Self {
        Self::account_deletion_problem(
            StatusCode::CONFLICT,
            ErrorCode::AccountDeletionBlocked,
            "Account deletion blocked",
            "The Account cannot be deleted while it shares a Team with other members or the Team has Vaults.",
            request_id,
        )
    }

    fn account_deletion_problem(
        status: StatusCode,
        code: ErrorCode,
        title: &str,
        detail: &str,
        request_id: &str,
    ) -> Self {
        Self {
            status,
            retry_after: None,
            problem: Box::new(ProblemDetails {
                problem_type: code.problem_type(),
                title: title.to_owned(),
                status: status.as_u16(),
                code,
                detail: detail.to_owned(),
                instance: format!("urn:bittery:account-deletion:{request_id}"),
                request_id: request_id.to_owned(),
                retryable: false,
                errors: Vec::new(),
            }),
        }
    }

    pub(crate) fn api_route_not_found() -> Self {
        Self::new(
            StatusCode::NOT_FOUND,
            ErrorCode::ApiRouteNotFound,
            "API route not found",
            "The requested API route does not exist.",
            false,
        )
    }

    pub(crate) fn method_not_allowed() -> Self {
        Self::new(
            StatusCode::METHOD_NOT_ALLOWED,
            ErrorCode::MethodNotAllowed,
            "Method not allowed",
            "The requested method is not supported for this API route.",
            false,
        )
    }

    fn new(
        status: StatusCode,
        code: ErrorCode,
        title: &str,
        detail: impl Into<String>,
        retryable: bool,
    ) -> Self {
        let request_id = uuid::Uuid::new_v4().to_string();
        Self {
            status,
            retry_after: None,
            problem: Box::new(ProblemDetails {
                problem_type: code.problem_type(),
                title: title.to_string(),
                status: status.as_u16(),
                code,
                detail: detail.into(),
                instance: format!("urn:bittery:request:{request_id}"),
                request_id,
                retryable,
                errors: Vec::new(),
            }),
        }
    }
}

impl From<AppError> for ApiError {
    fn from(error: AppError) -> Self {
        let (status, code, title, detail, retryable) = match error.code {
            AppErrorCode::InternalServerError => (
                StatusCode::INTERNAL_SERVER_ERROR,
                ErrorCode::InternalError,
                "Internal server error",
                "The server could not complete the request.".to_string(),
                false,
            ),
            AppErrorCode::BadRequest => (
                StatusCode::BAD_REQUEST,
                ErrorCode::BadRequest,
                "Bad request",
                error.message,
                false,
            ),
            AppErrorCode::NotFound => (
                StatusCode::NOT_FOUND,
                ErrorCode::NotFound,
                "Not found",
                error.message,
                false,
            ),
            AppErrorCode::Forbidden => (
                StatusCode::FORBIDDEN,
                ErrorCode::Forbidden,
                "Forbidden",
                error.message,
                false,
            ),
            AppErrorCode::Unauthorized => (
                StatusCode::UNAUTHORIZED,
                ErrorCode::Unauthorized,
                "Authentication required",
                error.message,
                false,
            ),
            AppErrorCode::Conflict => (
                StatusCode::CONFLICT,
                ErrorCode::Conflict,
                "Conflict",
                error.message,
                false,
            ),
            AppErrorCode::RetryableConflict => (
                StatusCode::CONFLICT,
                ErrorCode::Conflict,
                "Conflict",
                error.message,
                true,
            ),
            AppErrorCode::VaultKeySuperseded => (
                StatusCode::CONFLICT,
                ErrorCode::VaultKeySuperseded,
                "Vault key superseded",
                error.message,
                false,
            ),
            AppErrorCode::AlreadyVaultMember => (
                StatusCode::CONFLICT,
                ErrorCode::AlreadyVaultMember,
                "Already a vault member",
                error.message,
                false,
            ),
            AppErrorCode::RecentSignInRequired => (
                StatusCode::FORBIDDEN,
                ErrorCode::RecentSignInRequired,
                "Recent sign-in required",
                error.message,
                false,
            ),
            AppErrorCode::AccountLocked => (
                StatusCode::FORBIDDEN,
                ErrorCode::AccountLocked,
                "Account locked",
                error.message,
                false,
            ),
            AppErrorCode::TooManyRequests => (
                StatusCode::TOO_MANY_REQUESTS,
                ErrorCode::RateLimited,
                "Too many requests",
                error.message,
                true,
            ),
            AppErrorCode::PayloadTooLarge => (
                StatusCode::PAYLOAD_TOO_LARGE,
                ErrorCode::PayloadTooLarge,
                "Payload too large",
                error.message,
                false,
            ),
        };

        let mut api_error = Self::new(status, code, title, detail, retryable);
        // Rounded up, because a moment too early is refused again.
        let again_in = error
            .again_in
            .map(|again_in| again_in.as_millis().div_ceil(1000));
        api_error.retry_after =
            again_in.map(|seconds| RetryAfter::seconds(u32::try_from(seconds).unwrap_or(u32::MAX)));
        api_error
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let request_id = self.problem.request_id.clone();
        let mut response = (self.status, Json(self.problem)).into_response();
        response.headers_mut().insert(
            CONTENT_TYPE,
            HeaderValue::from_static("application/problem+json"),
        );
        if let Ok(value) = HeaderValue::from_str(&request_id) {
            response.headers_mut().insert("bittery-request-id", value);
        }
        if let Some(retry_after) = self.retry_after {
            response
                .headers_mut()
                .insert("retry-after", retry_after.header_value());
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use axum::{
        body::to_bytes,
        http::{header::CONTENT_TYPE, StatusCode},
        response::IntoResponse,
    };
    use serde_json::Value;

    use crate::{error::AppError, http::error_code::ErrorCode};

    #[tokio::test]
    async fn internal_errors_are_redacted_as_problem_json() {
        let response =
            super::ApiError::from(AppError::internal("database password leaked")).into_response();
        assert_eq!(response.status(), 500);
        assert_eq!(
            response.headers().get(CONTENT_TYPE).unwrap(),
            "application/problem+json"
        );
        assert!(response.headers().contains_key("bittery-request-id"));

        let body: Value = serde_json::from_slice(
            &to_bytes(response.into_body(), usize::MAX)
                .await
                .expect("problem body should be readable"),
        )
        .expect("problem body should be JSON");
        assert_eq!(body["code"], "INTERNAL_ERROR");
        assert!(!body.to_string().contains("database password"));
    }

    #[test]
    fn a_rate_limit_says_when_it_works_again_if_that_is_known() {
        let header = |again_in| {
            let error = AppError::too_many_requests("slow down", again_in);
            let answer = super::ApiError::from(error).into_response();
            assert_eq!(answer.status(), StatusCode::TOO_MANY_REQUESTS);
            let header = answer.headers().get("retry-after");
            header.map(|seconds| seconds.to_str().unwrap().to_owned())
        };
        assert_eq!(header(Some(Duration::from_millis(1_500))).unwrap(), "2");
        assert_eq!(header(None), None);
    }

    #[test]
    fn retry_delays_are_bounded_for_safe_delta_seconds_headers() {
        let minimum = super::RetryAfter::seconds(0);
        let maximum = super::RetryAfter::seconds(u32::MAX);

        assert_eq!(minimum.seconds, 1);
        assert_eq!(maximum.seconds, super::MAX_RETRY_AFTER_SECONDS);
    }

    #[test]
    fn transaction_conflicts_are_exposed_as_retryable() {
        let error = super::ApiError::from(AppError::retryable_conflict("retry"));
        assert_eq!(error.status, StatusCode::CONFLICT);
        assert!(error.problem.retryable);
        assert_eq!(error.problem.code, ErrorCode::Conflict);
    }
}
