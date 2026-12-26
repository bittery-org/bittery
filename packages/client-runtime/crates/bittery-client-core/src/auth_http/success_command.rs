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
use serde::de::DeserializeOwned;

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

const ACCOUNT_PAGE_WORDING: SuccessCommandWording = SuccessCommandWording {
    invalid: "Account response is invalid",
    not_applied: "Account change was not applied",
    refused: "Account change was refused",
    cancelled: "Account change cancelled",
    unreachable: "Server is unreachable",
    too_large: "Account change answer is unavailable",
};

/// The small things on the page of an Account that need no new credentials.
#[derive(Clone, Copy)]
pub(crate) enum AccountPageCommand<'a> {
    ChangeName(&'a str),
    /// The person has shown that they have their Emergency Kit. The Server learns only that.
    RecordKitCheck,
    /// Whether share links open without the secret part of the address.
    SetShareLinksOpen(bool),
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
    pub(crate) async fn account_page_command(
        &self,
        token: &str,
        command: AccountPageCommand<'_>,
        cancellation: RequestCancellation,
    ) -> Result<TeamPageHttpAnswer<()>, RuntimeError> {
        let me = ["api", "v1", "users", "me", "kit-check"];
        let command = match command {
            AccountPageCommand::ChangeName(name) => SuccessCommand {
                method: HttpMethod::Patch,
                url: self.endpoint(&me[..4])?,
                body: Some((
                    MERGE_PATCH,
                    serde_json::json!({ "name": name }).to_string().into_bytes(),
                )),
                response_bytes: 64 * 1024,
                wording: &ACCOUNT_PAGE_WORDING,
            },
            AccountPageCommand::SetShareLinksOpen(open) => SuccessCommand {
                method: HttpMethod::Put,
                url: self.endpoint(&["api", "v1", "door", "share-links"])?,
                body: Some((
                    "application/json",
                    serde_json::to_vec(&crate::server_contract::ShareLinksOpenRequest { open })
                        .map_err(|_| RuntimeError::invariant("a switch is always JSON"))?,
                )),
                response_bytes: 64 * 1024,
                wording: &ACCOUNT_PAGE_WORDING,
            },
            AccountPageCommand::RecordKitCheck => SuccessCommand {
                method: HttpMethod::Put,
                url: self.endpoint(&me)?,
                body: None,
                response_bytes: 64 * 1024,
                wording: &ACCOUNT_PAGE_WORDING,
            },
        };
        self.success_command(token, &command, cancellation).await
    }

    /// `Present(())` is a confirmed success; `ReauthenticationRequired` a 401 that applied
    /// nothing. Every other answer is an error carrying the Server's typed problem.
    pub(crate) async fn success_command(
        &self,
        token: &str,
        command: &SuccessCommand<'_>,
        cancellation: RequestCancellation,
    ) -> Result<TeamPageHttpAnswer<()>, RuntimeError> {
        let answer = self
            .answered_command::<SuccessResponse>(token, command, cancellation)
            .await?;
        match answer {
            TeamPageHttpAnswer::Present(SuccessResponse { success: true }) => {
                Ok(TeamPageHttpAnswer::Present(()))
            }
            TeamPageHttpAnswer::Present(_) => Err(RuntimeError::new(
                RuntimeErrorCode::AuthorityMissing,
                command.wording.not_applied,
            )),
            TeamPageHttpAnswer::Absent => Ok(TeamPageHttpAnswer::Absent),
            TeamPageHttpAnswer::ReauthenticationRequired(problem) => {
                Ok(TeamPageHttpAnswer::ReauthenticationRequired(problem))
            }
        }
    }

    /// The same for a command whose 200 answer says more than that it worked.
    pub(crate) async fn answered_command<T: DeserializeOwned>(
        &self,
        token: &str,
        command: &SuccessCommand<'_>,
        cancellation: RequestCancellation,
    ) -> Result<TeamPageHttpAnswer<T>, RuntimeError> {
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
                serde_json::from_slice(&body)
                    .map(TeamPageHttpAnswer::Present)
                    .map_err(|_| {
                        RuntimeError::new(
                            RuntimeErrorCode::AuthenticationUnavailable,
                            wording.invalid,
                        )
                    })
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
