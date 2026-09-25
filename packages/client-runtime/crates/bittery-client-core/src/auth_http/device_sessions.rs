//! Fixed Session-management mutations. They are online-only foreground commands, never queued.
use super::team_page::{refused_server_answer, server_problem};
use super::*;
use crate::server_contract;

const DEVICE_SESSION_RESPONSE_BYTES: u32 = 64 * 1024;

#[derive(Clone, Copy)]
pub(crate) enum DeviceSessionMutation<'a> {
    Rename {
        session_id: &'a str,
        device_name: &'a str,
    },
    Revoke {
        session_id: &'a str,
    },
}

impl AuthHttpClient<'_> {
    /// Both mutations are idempotent on the Server, so an unreachable Server or a lost reply
    /// is reported as the connection it needs rather than an uncertain effect; the host may
    /// simply repeat the command.
    pub(crate) async fn device_session_mutation(
        &self,
        token: &str,
        mutation: DeviceSessionMutation<'_>,
        cancellation: RequestCancellation,
    ) -> Result<TeamPageHttpAnswer<()>, RuntimeError> {
        let (method, session_id, body) = match mutation {
            DeviceSessionMutation::Rename {
                session_id,
                device_name,
            } => (
                HttpMethod::Patch,
                session_id,
                serde_json::to_vec(&server_contract::RenameSessionRequest {
                    device_name: device_name.to_owned(),
                })
                .map_err(|_| invariant("Session rename request could not be serialized"))?,
            ),
            DeviceSessionMutation::Revoke { session_id } => {
                (HttpMethod::Delete, session_id, Vec::new())
            }
        };
        if session_id.is_empty() {
            return Err(invariant("Session identity is empty"));
        }
        let mut headers = self.headers(Some(token))?;
        if !body.is_empty() {
            headers.insert(
                0,
                HttpHeader {
                    name: "Content-Type".to_owned(),
                    value: "application/merge-patch+json".to_owned(),
                },
            );
        }
        let answer = self
            .transport
            .execute(
                HttpDispatch::new(
                    method,
                    self.endpoint(&["api", "v1", "sessions", session_id])?
                        .into(),
                    headers,
                    body,
                    DEVICE_SESSION_RESPONSE_BYTES,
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
                let response: server_contract::SuccessResponse = serde_json::from_slice(&body)
                    .map_err(|_| {
                        RuntimeError::new(
                            RuntimeErrorCode::AuthenticationUnavailable,
                            "Session response is invalid",
                        )
                    })?;
                if response.success {
                    Ok(TeamPageHttpAnswer::Present(()))
                } else {
                    Err(RuntimeError::new(
                        RuntimeErrorCode::AuthorityMissing,
                        "Session change was not applied",
                    ))
                }
            }
            HttpResponse::Completed {
                status,
                headers,
                body,
            } => {
                let problem = server_problem(&headers, &body);
                if status == 401 {
                    return Ok(TeamPageHttpAnswer::ReauthenticationRequired(problem));
                }
                Err(refused_server_answer(
                    status,
                    problem,
                    "Session change failed",
                ))
            }
            HttpResponse::Cancelled => Err(RuntimeError::new(
                RuntimeErrorCode::Cancelled,
                "Session change cancelled",
            )),
            HttpResponse::NetworkFailure => Err(RuntimeError::new(
                RuntimeErrorCode::ConnectionRequired,
                "Server is unreachable",
            )),
            HttpResponse::ResponseTooLarge => Err(RuntimeError::new(
                RuntimeErrorCode::RetryableTransport,
                "Session change answer is unavailable",
            )),
        }
    }
}
