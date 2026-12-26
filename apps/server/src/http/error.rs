use axum::{
    http::{header::CONTENT_TYPE, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};

use crate::{
    domains::sessions::control::SignedOutBecause, error::AppError, shared::error_code::ErrorCode,
};

use super::dto::ProblemDetails;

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
    #[cfg(test)]
    pub(crate) fn code(&self) -> ErrorCode {
        self.problem.code
    }

    pub(crate) fn new(code: ErrorCode, detail: impl Into<String>) -> Self {
        AppError::new(code, detail).into()
    }

    pub(crate) fn internal() -> Self {
        AppError::internal("API contract processing failed").into()
    }

    /// The parser of the request says which status fits.
    pub(crate) fn invalid_request(status: StatusCode, detail: impl Into<String>) -> Self {
        let mut error = Self::new(ErrorCode::InvalidRequest, detail);
        error.problem.status = status.as_u16();
        Self { status, ..error }
    }

    /// For the token of a Session that somebody else ended.
    pub(crate) fn signed_out(reason: SignedOutBecause) -> Self {
        let (code, detail) = match reason {
            SignedOutBecause::SignedOut => (
                ErrorCode::DeviceSignedOut,
                "This device was signed out on another one.",
            ),
            SignedOutBecause::RemovedFromTeam => (
                ErrorCode::RemovedFromTeam,
                "The user was removed from their team.",
            ),
            SignedOutBecause::AccountDeleted => {
                (ErrorCode::AccountDeleted, "This account was deleted.")
            }
        };
        Self::new(code, detail)
    }

    /// Names the request as the client did, so that both sides find it again.
    pub(crate) fn about_account_deletion(mut self, request_id: &str) -> Self {
        self.problem.instance = format!("urn:bittery:account-deletion:{request_id}");
        self.problem.request_id = request_id.to_owned();
        self
    }
}

impl From<AppError> for ApiError {
    fn from(error: AppError) -> Self {
        let (status, title) = error.code.status_and_title();
        let detail = match error.code {
            ErrorCode::InternalError => "The server could not complete the request.".to_owned(),
            _ => error.message,
        };
        // Rounded up, because a moment too early is refused again.
        let again_in = error
            .again_in
            .map(|again_in| again_in.as_millis().div_ceil(1000));
        let request_id = uuid::Uuid::new_v4().to_string();
        Self {
            status,
            retry_after: again_in
                .map(|seconds| RetryAfter::seconds(u32::try_from(seconds).unwrap_or(u32::MAX))),
            problem: Box::new(ProblemDetails {
                problem_type: error.code.problem_type(),
                title: title.to_owned(),
                status: status.as_u16(),
                code: error.code,
                detail,
                instance: format!("urn:bittery:request:{request_id}"),
                request_id,
                retryable: error.retryable,
                limit_megabytes: error.limit_megabytes,
            }),
        }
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

    use crate::{error::AppError, shared::error_code::ErrorCode};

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
