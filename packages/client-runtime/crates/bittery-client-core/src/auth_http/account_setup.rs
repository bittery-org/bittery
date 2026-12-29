//! Signup, Account recovery and the changes to an Account's credentials.
use super::team_page::{refused_server_answer, server_problem};
use super::*;
use crate::server_contract::{
    ApiMetadata, DeleteAccountRequest, DeleteAccountResponse, EmailChangeCodeRequest,
    EmailChangeCodeResponse, EmailChangeRequest, EmailCheckRequest, EmailCheckResponse, ErrorCode,
    PasswordChangeRequest, PasswordProofRequest, RecoveryDataResponse, RecoveryKeyRequest,
    RecoverySessionRequest, RecoveryVerificationRequest, RecoveryVerificationResponse,
    ResetPasswordRequest, SecretKeyRotationRequest, ServerAddressResponse, SignupRequest,
    VerifyRecoveryRequest, VerifyRecoveryResponse,
};
use zeroize::{Zeroize, Zeroizing};

/// What the Server's answer to a signup, a password reset or a credential change proves. Its body is
/// not used: the sign-in that follows proves the same and more.
pub(crate) enum SubmissionAnswer {
    Accepted,
    /// The network may deliver a request twice, and the Server refuses the second delivery of one that
    /// it has applied.
    Refused(RuntimeError),
    /// The Server may or may not have applied the request.
    Unanswered,
}

pub(crate) enum CredentialChangeRequest {
    MasterPassword(PasswordChangeRequest),
    Email(EmailChangeRequest),
    SecretKey(SecretKeyRotationRequest),
    RecoveryKey(RecoveryKeyRequest),
}

pub(crate) enum DeletionAnswer {
    Deleted,
    ConfirmationEmailMismatch,
    Blocked,
    /// The Server deleted nothing.
    Refused(RuntimeError),
    /// The Server may or may not have deleted the Account.
    Unanswered,
}

impl ApiMetadata {
    pub(crate) fn is_desktop_server(&self) -> bool {
        self.capabilities
            .iter()
            .any(|name| name == "desktop-server")
    }
}

impl AuthHttpClient<'_> {
    /// The Server decides each `request_id` once, and repeats that answer to the same Session. Without a proof of the
    /// master password this only asks for it and deletes nothing.
    pub(crate) async fn delete_account(
        &self,
        token: &str,
        request_id: &str,
        confirm_email: &str,
        proof: Option<PasswordProofRequest>,
        cancellation: RequestCancellation,
    ) -> Result<DeletionAnswer, RuntimeError> {
        let dispatch = self
            .account_dispatch(
                HttpMethod::Delete,
                &["api", "v1", "users", "me"],
                Some(token),
                &DeleteAccountRequest {
                    confirm_email: confirm_email.to_owned(),
                    proof,
                },
            )?
            .with_header("Idempotency-Key", request_id);
        let answer = self.execute(dispatch, cancellation).await;
        Ok(match answer {
            Ok(HttpResponse::Completed {
                status: 200,
                headers,
                body,
            }) if confirms_deletion(&headers, &body, request_id) => DeletionAnswer::Deleted,
            Ok(HttpResponse::Completed {
                status: status @ 400..=499,
                headers,
                body,
            }) if status != 408 => {
                let error = refusal(status, &headers, &body);
                match error
                    .team_page_problem
                    .as_ref()
                    .map(|problem| &problem.code)
                {
                    Some(ErrorCode::AccountDeletionConfirmationMismatch) => {
                        DeletionAnswer::ConfirmationEmailMismatch
                    }
                    Some(ErrorCode::AccountDeletionBlocked) => DeletionAnswer::Blocked,
                    _ => DeletionAnswer::Refused(error),
                }
            }
            Err(error) if error.proves_nothing_was_done() => DeletionAnswer::Refused(error),
            _ => DeletionAnswer::Unanswered,
        })
    }

    pub(crate) async fn change_credentials(
        &self,
        token: &str,
        request: &CredentialChangeRequest,
        cancellation: RequestCancellation,
    ) -> Result<SubmissionAnswer, RuntimeError> {
        let route = |name| ["api", "v1", "users", "me", name];
        let dispatch = match request {
            CredentialChangeRequest::MasterPassword(body) => self.account_dispatch(
                HttpMethod::Post,
                &route("password-changes"),
                Some(token),
                body,
            ),
            CredentialChangeRequest::Email(body) => {
                self.account_dispatch(HttpMethod::Post, &route("email-changes"), Some(token), body)
            }
            CredentialChangeRequest::SecretKey(body) => self.account_dispatch(
                HttpMethod::Post,
                &route("secret-key-rotations"),
                Some(token),
                body,
            ),
            CredentialChangeRequest::RecoveryKey(body) => {
                self.account_dispatch(HttpMethod::Put, &route("recovery-key"), Some(token), body)
            }
        }?;
        Ok(self.submit(dispatch, cancellation).await)
    }

    /// Whether the change of the address needs a code. It is on its way then.
    pub(crate) async fn request_email_change_code(
        &self,
        token: &str,
        proof: PasswordProofRequest,
        new_email: String,
        cancellation: RequestCancellation,
    ) -> Result<bool, RuntimeError> {
        let answer: EmailChangeCodeResponse = self
            .account_read(
                &["api", "v1", "users", "me", "email-change-codes"],
                Some(token),
                &EmailChangeCodeRequest { proof, new_email },
                cancellation,
            )
            .await?;
        Ok(answer.code_required)
    }

    pub(crate) async fn paired_desktop(
        &self,
        cancellation: RequestCancellation,
    ) -> Result<bool, RuntimeError> {
        if self.tls_pin().is_none() {
            return Ok(false);
        }
        let metadata = self.paired_metadata(cancellation).await?;
        Ok(metadata.is_desktop_server())
    }

    /// Safe while locked. Require the existing pin and send no Door, Session
    /// or Device identifier when asking for public metadata.
    pub(crate) async fn paired_metadata(
        &self,
        cancellation: RequestCancellation,
    ) -> Result<ApiMetadata, RuntimeError> {
        if self.tls_pin().is_none() {
            return Err(unexpected_authentication_status());
        }
        self.execute_json::<ApiMetadata>(
            HttpMethod::Get,
            self.endpoint(&["api", "meta"])?,
            Vec::new(),
            Vec::new(),
            200,
            SMALL_AUTH_RESPONSE_BYTES,
            cancellation,
        )
        .await?
        .ok_or_else(unexpected_authentication_status)
    }

    /// Only a Bittery answers in this shape.
    pub(crate) async fn server_metadata(
        &self,
        cancellation: RequestCancellation,
    ) -> Result<ApiMetadata, RuntimeError> {
        let url = self.endpoint(&["api", "meta"])?;
        self.get_json(url, 200, SMALL_AUTH_RESPONSE_BYTES, None, cancellation)
            .await
    }

    /// Everybody with the whole address may ask this, so it says whether that opens the Server.
    pub(crate) async fn registration_status(
        &self,
        cancellation: RequestCancellation,
    ) -> Result<(), RuntimeError> {
        let url = self.endpoint(&["api", "v1", "auth", "registration-status"])?;
        let _: serde_json::Value = self
            .get_json(url, 200, SMALL_AUTH_RESPONSE_BYTES, None, cancellation)
            .await?;
        Ok(())
    }

    pub(crate) async fn server_address(
        &self,
        cancellation: RequestCancellation,
    ) -> Result<ServerAddressResponse, RuntimeError> {
        let url = self.endpoint(&["api", "v1", "door"])?;
        self.get_json(url, 200, SMALL_AUTH_RESPONSE_BYTES, None, cancellation)
            .await
    }

    /// The Server says one for every address, so nobody learns who has an Account.
    pub(crate) async fn secret_key_hint(
        &self,
        email: &str,
        cancellation: RequestCancellation,
    ) -> Result<String, RuntimeError> {
        let request = EmailCheckRequest {
            email: email.to_owned(),
        };
        let path = ["api", "v1", "auth", "email-checks"];
        let answer: EmailCheckResponse = self
            .account_read(&path, None, &request, cancellation)
            .await?;
        Ok(answer.secret_key_hint)
    }

    /// Answers whether a code is on its way. The Server answers the same whether or not somebody has an
    /// Account with this address.
    pub(crate) async fn send_recovery_code(
        &self,
        email: &str,
        cancellation: RequestCancellation,
    ) -> Result<bool, RuntimeError> {
        let answer: RecoveryVerificationResponse = self
            .account_read(
                &["api", "v1", "auth", "recovery-verifications"],
                None,
                &RecoveryVerificationRequest {
                    email: email.to_owned(),
                },
                cancellation,
            )
            .await?;
        Ok(answer.code_required)
    }

    /// The code is the one from the email, or the proof of the Recovery Key where the Server asks for none.
    /// `None` means that it is wrong or has expired.
    pub(crate) async fn verify_recovery(
        &self,
        email: &str,
        code: String,
        cancellation: RequestCancellation,
    ) -> Result<Option<Zeroizing<String>>, RuntimeError> {
        let answer: VerifyRecoveryResponse = self
            .account_read(
                &["api", "v1", "auth", "recovery-verifications", "verify"],
                None,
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
            .account_read(
                &["api", "v1", "auth", "recovery-sessions", "data"],
                None,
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
        let dispatch = self.account_dispatch(
            HttpMethod::Post,
            &["api", "v1", "auth", "signups"],
            None,
            request,
        )?;
        Ok(self.submit(dispatch, cancellation).await)
    }

    pub(crate) async fn reset_password(
        &self,
        request: &ResetPasswordRequest,
        cancellation: RequestCancellation,
    ) -> Result<SubmissionAnswer, RuntimeError> {
        let dispatch = self.account_dispatch(
            HttpMethod::Post,
            &["api", "v1", "auth", "recovery-sessions", "reset-password"],
            None,
            request,
        )?;
        Ok(self.submit(dispatch, cancellation).await)
    }

    async fn submit(
        &self,
        dispatch: HttpDispatch,
        cancellation: RequestCancellation,
    ) -> SubmissionAnswer {
        match self.execute(dispatch, cancellation).await {
            Ok(HttpResponse::Completed {
                status: 200..=299, ..
            }) => SubmissionAnswer::Accepted,
            Ok(HttpResponse::Completed {
                status: status @ 400..=499,
                headers,
                body,
            }) if status != 408 => SubmissionAnswer::Refused(refusal(status, &headers, &body)),
            Err(error) if error.proves_nothing_was_done() => SubmissionAnswer::Refused(error),
            _ => SubmissionAnswer::Unanswered,
        }
    }

    async fn account_read<Request: Serialize, Response: DeserializeOwned>(
        &self,
        path: &[&str],
        token: Option<&str>,
        request: &Request,
        cancellation: RequestCancellation,
    ) -> Result<Response, RuntimeError> {
        let dispatch = self.account_dispatch(HttpMethod::Post, path, token, request)?;
        match self.execute(dispatch, cancellation).await? {
            HttpResponse::Completed {
                status: 200 | 202,
                headers,
                body,
            } => {
                let body = Zeroizing::new(body);
                require_json_content_type(&headers)?;
                serde_json::from_slice(&body)
                    .map_err(|_| authentication_failure("The answer about the Account is invalid"))
            }
            HttpResponse::Completed {
                status,
                headers,
                body,
            } => Err(refusal(status, &headers, &body)),
            HttpResponse::Cancelled => Err(RuntimeError::new(
                RuntimeErrorCode::Cancelled,
                "The request about the Account was cancelled",
            )),
            HttpResponse::NetworkFailure => Err(RuntimeError::new(
                RuntimeErrorCode::ConnectionRequired,
                "Server is unreachable",
            )),
            HttpResponse::ResponseTooLarge => Err(authentication_failure(
                "The answer about the Account is too large",
            )),
        }
    }

    fn account_dispatch<Request: Serialize>(
        &self,
        method: HttpMethod,
        path: &[&str],
        token: Option<&str>,
        request: &Request,
    ) -> Result<HttpDispatch, RuntimeError> {
        let body = serde_json::to_vec(request)
            .map_err(|_| RuntimeError::invariant("Account request could not be serialized"))?;
        let mut headers = self.headers(token)?;
        headers.push(HttpHeader {
            name: "Content-Type".to_owned(),
            value: "application/json".to_owned(),
        });
        Ok(HttpDispatch::new(
            method,
            self.endpoint(path)?.into(),
            headers,
            body,
            PAGE_RESPONSE_BYTES,
        ))
    }
}

/// This Device deletes its data after this answer, so nothing else may pass for it.
fn confirms_deletion(headers: &[HttpHeader], body: &[u8], request_id: &str) -> bool {
    require_json_content_type(headers).is_ok()
        && serde_json::from_slice::<DeleteAccountResponse>(body)
            .is_ok_and(|answer| answer.outcome == "deleted" && answer.request_id == request_id)
}

fn refusal(status: u16, headers: &[HttpHeader], body: &[u8]) -> RuntimeError {
    refused_server_answer(
        status,
        server_problem(headers, body),
        "The Server refused the request",
    )
}
