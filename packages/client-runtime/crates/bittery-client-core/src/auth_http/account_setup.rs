//! Signup and Account recovery, the requests that carry no Session.
use super::team_page::{refused_server_answer, server_problem};
use super::*;
use crate::server_contract::{
    RecoveryDataResponse, RecoverySessionRequest, ResetPasswordRequest, SignupRequest,
    VerifyRecoveryRequest, VerifyRecoveryResponse,
};
use zeroize::{Zeroize, Zeroizing};

/// What the Server's answer to a signup or a password reset proves. Its body is not used: the sign-in
/// that follows proves the same and more.
pub(crate) enum SubmissionAnswer {
    Accepted,
    /// The network may deliver a request twice, and the Server refuses the second delivery of one that
    /// it has applied.
    Refused(RuntimeError),
    /// The Server may or may not have applied the request.
    Unanswered,
}

impl AuthHttpClient<'_> {
    /// `None` means that the code is wrong or has expired.
    pub(crate) async fn verify_recovery(
        &self,
        email: &str,
        code: String,
        cancellation: RequestCancellation,
    ) -> Result<Option<Zeroizing<String>>, RuntimeError> {
        let answer: VerifyRecoveryResponse = self
            .recovery_read(
                &["api", "v1", "auth", "recovery-verifications", "verify"],
                &VerifyRecoveryRequest {
                    email: email.to_owned(),
                    code,
                },
                cancellation,
            )
            .await?;
        Ok(answer
            .recovery_token
            .map(Zeroizing::new)
            .filter(|token| answer.success && !token.is_empty()))
    }

    pub(crate) async fn recovery_data(
        &self,
        recovery_token: &str,
        cancellation: RequestCancellation,
    ) -> Result<RecoveryDataResponse, RuntimeError> {
        let mut request = RecoverySessionRequest {
            recovery_token: recovery_token.to_owned(),
        };
        let answer = self
            .recovery_read(
                &["api", "v1", "auth", "recovery-sessions", "data"],
                &request,
                cancellation,
            )
            .await;
        request.recovery_token.zeroize();
        answer
    }

    pub(crate) async fn sign_up(
        &self,
        request: &SignupRequest,
        cancellation: RequestCancellation,
    ) -> Result<SubmissionAnswer, RuntimeError> {
        self.submit(&["api", "v1", "auth", "signups"], request, cancellation)
            .await
    }

    pub(crate) async fn reset_password(
        &self,
        request: &ResetPasswordRequest,
        cancellation: RequestCancellation,
    ) -> Result<SubmissionAnswer, RuntimeError> {
        self.submit(
            &["api", "v1", "auth", "recovery-sessions", "reset-password"],
            request,
            cancellation,
        )
        .await
    }

    async fn submit<Request: Serialize>(
        &self,
        path: &[&str],
        request: &Request,
        cancellation: RequestCancellation,
    ) -> Result<SubmissionAnswer, RuntimeError> {
        let dispatch = self.sessionless_post(path, request)?;
        Ok(match self.transport.execute(dispatch, cancellation).await {
            Ok(HttpResponse::Completed {
                status: 200..=299,
                body,
                ..
            }) => {
                // It carries a Session. The sign-in replaces it.
                drop(Zeroizing::new(body));
                SubmissionAnswer::Accepted
            }
            Ok(HttpResponse::Completed {
                status: status @ 400..=499,
                headers,
                body,
            }) if status != 408 => SubmissionAnswer::Refused(refusal(status, &headers, &body)),
            _ => SubmissionAnswer::Unanswered,
        })
    }

    async fn recovery_read<Request: Serialize, Response: DeserializeOwned>(
        &self,
        path: &[&str],
        request: &Request,
        cancellation: RequestCancellation,
    ) -> Result<Response, RuntimeError> {
        let dispatch = self.sessionless_post(path, request)?;
        match self.transport.execute(dispatch, cancellation).await? {
            HttpResponse::Completed {
                status: 200,
                headers,
                body,
            } => {
                let body = Zeroizing::new(body);
                require_json_content_type(&headers)?;
                serde_json::from_slice(&body)
                    .map_err(|_| authentication_failure("Account recovery answer is invalid"))
            }
            HttpResponse::Completed {
                status,
                headers,
                body,
            } => Err(refusal(status, &headers, &body)),
            HttpResponse::Cancelled => Err(RuntimeError::new(
                RuntimeErrorCode::Cancelled,
                "Account recovery was cancelled",
            )),
            HttpResponse::NetworkFailure => Err(RuntimeError::new(
                RuntimeErrorCode::ConnectionRequired,
                "Server is unreachable",
            )),
            HttpResponse::ResponseTooLarge => Err(authentication_failure(
                "Account recovery answer is too large",
            )),
        }
    }

    fn sessionless_post<Request: Serialize>(
        &self,
        path: &[&str],
        request: &Request,
    ) -> Result<HttpDispatch, RuntimeError> {
        let body = serde_json::to_vec(request)
            .map_err(|_| invariant("Account request could not be serialized"))?;
        let mut headers = self.headers(None)?;
        headers.push(HttpHeader {
            name: "Content-Type".to_owned(),
            value: "application/json".to_owned(),
        });
        Ok(HttpDispatch::new(
            HttpMethod::Post,
            self.endpoint(path)?.into(),
            headers,
            body,
            VAULT_KEY_RESPONSE_BYTES,
        ))
    }
}

fn refusal(status: u16, headers: &[HttpHeader], body: &[u8]) -> RuntimeError {
    refused_server_answer(
        status,
        server_problem(headers, body),
        "The Server refused the request",
    )
}
