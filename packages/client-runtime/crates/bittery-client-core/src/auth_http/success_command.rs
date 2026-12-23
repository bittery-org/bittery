//! One authenticated command on a fixed route whose success the Server confirms with
//! `{"success": true}`. Shared by the Device Session, Team and online Vault commands.
//!
//! Every such command sets one value or removes one resource, so the Server applies it at
//! most once in effect: a 401 applied nothing and may be sent again after one renewal, and an
//! unreachable Server is `ConnectionRequired` rather than an uncertain effect. Nothing is
//! queued.
use super::team_page::{refused_server_answer, server_problem};
use super::*;
use crate::server_contract::SuccessResponse;

/// How one command family words its failures.
pub(crate) struct SuccessCommandWording {
    /// The 200 answer is not a `SuccessResponse`.
    pub invalid: &'static str,
    /// The Server answered `{"success": false}`.
    pub not_applied: &'static str,
    /// Fallback for a refused answer without a problem body.
    pub refused: &'static str,
    pub cancelled: &'static str,
    pub unreachable: &'static str,
    pub too_large: &'static str,
}

pub(crate) const MERGE_PATCH: &str = "application/merge-patch+json";

pub(crate) struct SuccessCommand<'w> {
    pub method: HttpMethod,
    pub url: Url,
    /// The content type and the bytes, or `None` for a command without a body.
    pub body: Option<(&'static str, Vec<u8>)>,
    pub response_bytes: u32,
    pub wording: &'w SuccessCommandWording,
}

impl AuthHttpClient<'_> {
    /// `Present(())` is a confirmed success; `ReauthenticationRequired` a 401 that applied
    /// nothing. Every other answer is an error carrying the Server's typed problem.
    pub(crate) async fn success_command(
        &self,
        token: &str,
        command: &SuccessCommand<'_>,
        cancellation: RequestCancellation,
    ) -> Result<TeamPageHttpAnswer<()>, RuntimeError> {
        let wording = command.wording;
        let mut headers = self.headers(Some(token))?;
        let body = match &command.body {
            Some((content_type, bytes)) => {
                headers.insert(
                    0,
                    HttpHeader {
                        name: "Content-Type".to_owned(),
                        value: (*content_type).to_owned(),
                    },
                );
                bytes.clone()
            }
            None => Vec::new(),
        };
        let answer = self
            .transport
            .execute(
                HttpDispatch::new(
                    command.method,
                    command.url.clone().into(),
                    headers,
                    body,
                    command.response_bytes,
                ),
                cancellation,
            )
            .await?;
        match answer {
            HttpResponse::Completed {
                status: 200,
                headers,
                body,
            } => {
                require_json_content_type(&headers)?;
                let response: SuccessResponse = serde_json::from_slice(&body).map_err(|_| {
                    RuntimeError::new(RuntimeErrorCode::AuthenticationUnavailable, wording.invalid)
                })?;
                if response.success {
                    Ok(TeamPageHttpAnswer::Present(()))
                } else {
                    Err(RuntimeError::new(
                        RuntimeErrorCode::AuthorityMissing,
                        wording.not_applied,
                    ))
                }
            }
            HttpResponse::Completed {
                status,
                headers,
                body,
            } => {
                let problem = server_problem(&headers, &body);
                if status == 401 && problem.is_some() {
                    return Ok(TeamPageHttpAnswer::ReauthenticationRequired(problem));
                }
                Err(refused_server_answer(status, problem, wording.refused))
            }
            HttpResponse::Cancelled => Err(RuntimeError::new(
                RuntimeErrorCode::Cancelled,
                wording.cancelled,
            )),
            HttpResponse::NetworkFailure => Err(RuntimeError::new(
                RuntimeErrorCode::ConnectionRequired,
                wording.unreachable,
            )),
            HttpResponse::ResponseTooLarge => Err(RuntimeError::new(
                RuntimeErrorCode::RetryableTransport,
                wording.too_large,
            )),
        }
    }
}
