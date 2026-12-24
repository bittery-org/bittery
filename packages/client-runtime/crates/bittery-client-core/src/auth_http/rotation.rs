//! The fixed routes that end a membership and replace the key of a Vault.
use super::team_page::{refused_server_answer, server_problem};
use super::*;
use crate::server_contract::StageRequest;

/// One Item of the largest allowed size is a page of its own. Its ciphertext is text the Server
/// never checked, and quoting that twice can make it seven times as long.
const ROTATION_RESPONSE_BYTES: u32 = 8 * 1024 * 1024;

#[derive(Clone, Copy)]
pub(crate) enum RotationRoute<'a> {
    RemoveTeamMember {
        team_id: &'a str,
        user_id: &'a str,
        lock_account: bool,
    },
    RemoveVaultMember {
        vault_id: &'a str,
        user_id: &'a str,
    },
    CreatePlan {
        vault_id: &'a str,
    },
    ReadPage {
        plan_id: &'a str,
        kind: &'a str,
        cursor: Option<&'a str>,
    },
    Stage {
        plan_id: &'a str,
        kind: &'a str,
        outputs: &'a StageRequest,
    },
    Finalize {
        plan_id: &'a str,
    },
}

impl AuthHttpClient<'_> {
    /// `Absent` means that the thing the request names is gone: the Member is not in the Team or
    /// Vault any more, or the plan can no longer be used and has to be created again.
    pub(crate) async fn rotation_request<T: DeserializeOwned>(
        &self,
        token: &str,
        route: RotationRoute<'_>,
        cancellation: RequestCancellation,
    ) -> Result<TeamPageHttpAnswer<T>, RuntimeError> {
        const PLANS: &str = "vault-key-rotation-plans";
        let mut body = Vec::new();
        let (method, url) = match route {
            RotationRoute::RemoveTeamMember {
                team_id,
                user_id,
                lock_account,
            } => {
                let mut url =
                    self.endpoint(&["api", "v1", "teams", team_id, "members", user_id])?;
                if lock_account {
                    url.query_pairs_mut().append_pair("lockAccount", "true");
                }
                (HttpMethod::Delete, url)
            }
            RotationRoute::RemoveVaultMember { vault_id, user_id } => (
                HttpMethod::Delete,
                self.endpoint(&["api", "v1", "vaults", vault_id, "members", user_id])?,
            ),
            RotationRoute::CreatePlan { vault_id } => (
                HttpMethod::Post,
                self.endpoint(&["api", "v1", "vaults", vault_id, "key-rotation-plans"])?,
            ),
            RotationRoute::ReadPage {
                plan_id,
                kind,
                cursor,
            } => {
                let mut url = self.endpoint(&["api", "v1", PLANS, plan_id, "preparation", kind])?;
                if let Some(cursor) = cursor {
                    url.query_pairs_mut().append_pair("cursor", cursor);
                }
                (HttpMethod::Get, url)
            }
            RotationRoute::Stage {
                plan_id,
                kind,
                outputs,
            } => {
                body = serde_json::to_vec(outputs).map_err(|_| {
                    RuntimeError::new(
                        RuntimeErrorCode::InvariantViolation,
                        "Key rotation outputs are invalid",
                    )
                })?;
                (
                    HttpMethod::Put,
                    self.endpoint(&["api", "v1", PLANS, plan_id, "staged", kind])?,
                )
            }
            RotationRoute::Finalize { plan_id } => (
                HttpMethod::Post,
                self.endpoint(&["api", "v1", PLANS, plan_id, "finalize"])?,
            ),
        };
        let mut headers = self.headers(Some(token))?;
        if !body.is_empty() {
            headers.push(HttpHeader {
                name: "Content-Type".into(),
                value: "application/json".into(),
            });
        }
        let answer = self
            .execute(
                HttpDispatch::new(method, url.into(), headers, body, ROTATION_RESPONSE_BYTES),
                cancellation,
            )
            .await?;
        let plan_step = matches!(
            route,
            RotationRoute::ReadPage { .. }
                | RotationRoute::Stage { .. }
                | RotationRoute::Finalize { .. }
        );
        match answer {
            HttpResponse::Completed {
                status: 200 | 204,
                headers,
                body,
            } => {
                let value = if body.is_empty() {
                    serde_json::from_slice(b"null")
                } else {
                    require_json_content_type(&headers)?;
                    serde_json::from_slice(&body)
                };
                value.map(TeamPageHttpAnswer::Present).map_err(|_| {
                    RuntimeError::new(
                        RuntimeErrorCode::AuthenticationUnavailable,
                        "Key rotation response is invalid",
                    )
                })
            }
            HttpResponse::Completed { status: 404, .. } => Ok(TeamPageHttpAnswer::Absent),
            HttpResponse::Completed { status: 409, .. } if plan_step => {
                Ok(TeamPageHttpAnswer::Absent)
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
                Err(refused_server_answer(
                    status,
                    problem,
                    "The Server refused the request",
                ))
            }
            HttpResponse::Cancelled => Err(RuntimeError::new(
                RuntimeErrorCode::Cancelled,
                "The request was cancelled",
            )),
            HttpResponse::NetworkFailure => Err(RuntimeError::new(
                RuntimeErrorCode::ConnectionRequired,
                "This needs a connection to the Server",
            )),
            HttpResponse::ResponseTooLarge => Err(RuntimeError::new(
                RuntimeErrorCode::RetryableTransport,
                "The Server answer was too large",
            )),
        }
    }
}
