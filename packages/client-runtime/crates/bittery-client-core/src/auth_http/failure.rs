//! What a request brought back instead of an answer.
use super::team_page::server_problem;
use super::*;

/// Only what Bittery's Server wrote itself counts as its word. A captive portal and a proxy answer
/// too, with any status they like.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Failure {
    /// No connection, no time left, or an answer of somebody else.
    NoAnswer,
    /// More than this Device reads.
    TooLarge,
    Refused {
        status: u16,
        code: ErrorCode,
    },
    Cancelled,
    /// Something on this Device, such as its storage.
    Local(RuntimeError),
}

impl From<RuntimeError> for Failure {
    fn from(error: RuntimeError) -> Self {
        match error.code {
            RuntimeErrorCode::Cancelled => Self::Cancelled,
            RuntimeErrorCode::ServerClosed => Self::Refused {
                status: 403,
                code: ErrorCode::ServerClosed,
            },
            _ => Self::Local(error),
        }
    }
}

/// For a person who waits for this one answer.
impl From<Failure> for RuntimeError {
    fn from(failure: Failure) -> Self {
        let (code, message) = match failure {
            Failure::Local(error) => return error,
            Failure::Cancelled => (RuntimeErrorCode::Cancelled, "the request was cancelled"),
            Failure::NoAnswer => (
                RuntimeErrorCode::RetryableTransport,
                "the Server did not answer",
            ),
            Failure::TooLarge => (
                RuntimeErrorCode::RetryableTransport,
                "the answer is too large",
            ),
            Failure::Refused {
                code: ErrorCode::ServerClosed,
                ..
            } => return server_closed(),
            Failure::Refused { status, .. } => {
                let code = match status {
                    401 => RuntimeErrorCode::AuthenticationRequired,
                    403 => RuntimeErrorCode::AccessDenied,
                    404 => RuntimeErrorCode::AuthorityMissing,
                    _ => RuntimeErrorCode::RetryableTransport,
                };
                (code, "the Server refused the request")
            }
        };
        Self::new(code, message)
    }
}

impl AuthHttpClient<'_> {
    /// Every request goes through here. When the Server refuses one because there were too many, it has
    /// done nothing. So this is neither a lost connection nor an open question.
    pub(super) async fn execute(
        &self,
        request: HttpDispatch,
        cancellation: RequestCancellation,
    ) -> Result<HttpResponse, RuntimeError> {
        let answer = self
            .transport
            .execute(
                request.with_tls_pin(self.tls_pin(), &self.routes),
                cancellation,
            )
            .await?;
        if let HttpResponse::Completed {
            status: 403,
            headers,
            body,
        } = &answer
        {
            let problem = server_problem(headers, body);
            match problem.map(|it| it.code) {
                Some(ErrorCode::ServerClosed) => return Err(server_closed()),
                Some(ErrorCode::ServerNameUnknown) => {
                    return Err(RuntimeError::new(
                        RuntimeErrorCode::ServerNameUnknown,
                        "the Server does not go by this address",
                    ))
                }
                _ => {}
            }
        }
        if let HttpResponse::Completed {
            status: 429,
            headers,
            body,
        } = &answer
        {
            let problem = server_problem(headers, body);
            if let Some(problem) = problem.filter(|it| it.code == ErrorCode::RateLimited) {
                let mut error =
                    RuntimeError::new(RuntimeErrorCode::RateLimited, "too many requests");
                error.team_page_problem = Some(Box::new(problem));
                return Err(error);
            }
        }
        Ok(answer)
    }

    pub(super) async fn ask<T: DeserializeOwned>(
        &self,
        request: HttpDispatch,
        cancellation: RequestCancellation,
    ) -> Result<T, Failure> {
        match self.execute(request, cancellation).await? {
            HttpResponse::Completed {
                status: 200,
                headers,
                body,
            } => {
                require_json_content_type(&headers).map_err(|_| Failure::NoAnswer)?;
                serde_json::from_slice(&body).map_err(|_| Failure::NoAnswer)
            }
            HttpResponse::Completed {
                status,
                headers,
                body,
            } => Err(refused(status, &headers, &body)),
            HttpResponse::NetworkFailure => Err(Failure::NoAnswer),
            HttpResponse::ResponseTooLarge => Err(Failure::TooLarge),
            HttpResponse::Cancelled => Err(Failure::Cancelled),
        }
    }

    pub(super) async fn read<T: DeserializeOwned>(
        &self,
        url: Url,
        token: &str,
        max_response_bytes: u32,
        cancellation: RequestCancellation,
    ) -> Result<T, Failure> {
        let headers = self.headers(Some(token))?;
        let request = HttpDispatch::new(
            HttpMethod::Get,
            url.into(),
            headers,
            Vec::new(),
            max_response_bytes,
        );
        self.ask(request, cancellation).await
    }
}

/// The Server looked at nothing else, so this says nothing about the Account or the request.
fn server_closed() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::ServerClosed,
        "the Server needs its whole address",
    )
}

fn refused(status: u16, headers: &[HttpHeader], body: &[u8]) -> Failure {
    match server_problem(headers, body) {
        // Another request got in the way, and the Server asks for the same one again. That says as much
        // about it as a Server that is busy.
        Some(problem) if status == 409 && problem.status == 409 && problem.retryable => {
            Failure::Refused {
                status: 503,
                code: problem.code,
            }
        }
        Some(problem) if problem.status == i32::from(status) => Failure::Refused {
            status,
            code: problem.code,
        },
        _ => Failure::NoAnswer,
    }
}
