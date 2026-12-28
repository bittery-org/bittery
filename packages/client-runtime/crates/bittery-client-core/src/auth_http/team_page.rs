use super::*;
use crate::{protocol::TeamPageProblem, server_contract};

#[derive(Clone, Copy)]
pub(crate) enum TeamPageHttpRoute<'a> {
    User,
    CurrentTeam,
    Details(&'a str),
    /// One page of a list, from this cursor on.
    Page(ServerList<'a>, Option<&'a str>),
    MemberAccess(&'a str, &'a str),
    ServerAddress,
    BackupStatus,
    AuditEvents(AuditEventsFilter<'a>, Option<&'a str>, u32),
}

/// What the Server hands out in pages.
#[derive(Clone, Copy)]
pub(crate) enum ServerList<'a> {
    /// Of the Team with this ID, like the next two.
    Members(&'a str),
    Invitations(&'a str),
    LockedAccounts(&'a str),
    MyInvitations,
    DeviceSessions,
    OwnShareLinks,
}

impl ServerList<'_> {
    fn path(&self) -> Vec<&str> {
        match *self {
            Self::Members(team_id) => vec!["api", "v1", "teams", team_id, "members"],
            Self::Invitations(team_id) => vec!["api", "v1", "teams", team_id, "invitations"],
            Self::LockedAccounts(team_id) => {
                vec!["api", "v1", "teams", team_id, "locked-accounts"]
            }
            Self::MyInvitations => vec!["api", "v1", "users", "me", "team-invitations"],
            Self::DeviceSessions => vec!["api", "v1", "sessions"],
            Self::OwnShareLinks => vec!["api", "v1", "share-links"],
        }
    }
}

pub(crate) enum TeamPageHttpAnswer<T> {
    Present(T),
    Absent,
    ReauthenticationRequired(Option<TeamPageProblem>),
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct TeamPageHttpPage<T> {
    pub items: Vec<T>,
    pub has_more: bool,
    pub next_cursor: Option<String>,
}

impl AuthHttpClient<'_> {
    pub(crate) async fn read_server_resource<T: DeserializeOwned>(
        &self,
        token: &str,
        route: TeamPageHttpRoute<'_>,
        cancellation: RequestCancellation,
        unreachable: RuntimeErrorCode,
    ) -> Result<TeamPageHttpAnswer<T>, RuntimeError> {
        let (mut url, absent_allowed, cursor) = match route {
            TeamPageHttpRoute::User => (self.endpoint(&["api", "v1", "users", "me"])?, false, None),
            TeamPageHttpRoute::CurrentTeam => (
                self.endpoint(&["api", "v1", "teams", "current"])?,
                true,
                None,
            ),
            TeamPageHttpRoute::Details(id) => {
                (self.endpoint(&["api", "v1", "teams", id])?, false, None)
            }
            TeamPageHttpRoute::Page(list, cursor) => (self.endpoint(&list.path())?, false, cursor),
            TeamPageHttpRoute::MemberAccess(team_id, user_id) => (
                self.endpoint(&["api", "v1", "teams", team_id, "members", user_id, "access"])?,
                false,
                None,
            ),
            TeamPageHttpRoute::BackupStatus => {
                (self.endpoint(&["api", "v1", "backups"])?, false, None)
            }
            TeamPageHttpRoute::ServerAddress => {
                (self.endpoint(&["api", "v1", "door"])?, false, None)
            }
            TeamPageHttpRoute::AuditEvents(filter, cursor, limit) => {
                (self.audit_events_url(filter, limit)?, false, cursor)
            }
        };
        if let Some(cursor) = cursor {
            url.query_pairs_mut().append_pair("cursor", cursor);
        }
        let answer = self
            .execute(
                HttpDispatch::new(
                    HttpMethod::Get,
                    url.into(),
                    self.headers(Some(token))?,
                    Vec::new(),
                    PAGE_RESPONSE_BYTES,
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
                let value = serde_json::from_slice(&body).map_err(|_| {
                    RuntimeError::new(
                        RuntimeErrorCode::AuthenticationUnavailable,
                        "Server answer is invalid",
                    )
                })?;
                Ok(TeamPageHttpAnswer::Present(value))
            }
            HttpResponse::Completed { status: 404, .. } if absent_allowed => {
                Ok(TeamPageHttpAnswer::Absent)
            }
            HttpResponse::Completed {
                status,
                headers,
                body,
            } => {
                let problem = server_problem(&headers, &body);
                // Somebody else on the way to the Server may ask for a sign-in too.
                if status == 401 && problem.is_some() {
                    return Ok(TeamPageHttpAnswer::ReauthenticationRequired(problem));
                }
                Err(refused_server_answer(
                    status,
                    problem,
                    "Server refused the read",
                ))
            }
            HttpResponse::Cancelled => Err(RuntimeError::new(
                RuntimeErrorCode::Cancelled,
                "Server read cancelled",
            )),
            HttpResponse::NetworkFailure => {
                Err(RuntimeError::new(unreachable, "Server is unreachable"))
            }
            HttpResponse::ResponseTooLarge => Err(RuntimeError::new(
                RuntimeErrorCode::RetryableTransport,
                "Server answer was too large",
            )),
        }
    }
}

/// The typed problem a refused authenticated Server request carried, when it carried one.
pub(crate) fn server_problem(headers: &[HttpHeader], body: &[u8]) -> Option<TeamPageProblem> {
    require_problem_json_content_type(headers).ok()?;
    let problem = serde_json::from_slice::<server_contract::ProblemDetails>(body).ok()?;
    let retry_after_seconds = headers
        .iter()
        .find(|header| header.name.eq_ignore_ascii_case("retry-after"))
        .and_then(|header| header.value.parse::<u32>().ok());
    Some(TeamPageProblem {
        status: problem.status,
        code: problem.code,
        message: problem.detail,
        request_id: problem.request_id,
        retryable: problem.retryable,
        retry_after_seconds,
        limit_megabytes: problem
            .limit_megabytes
            .and_then(|it| u32::try_from(it).ok()),
    })
}

/// Maps a completed non-success, non-401 answer onto its Runtime code, keeping the problem.
pub(crate) fn refused_server_answer(
    status: u16,
    problem: Option<TeamPageProblem>,
    fallback: &str,
) -> RuntimeError {
    let says = |code| problem.as_ref().is_some_and(|problem| problem.code == code);
    let code = if status == 403 && says(server_contract::ErrorCode::AccountLocked) {
        RuntimeErrorCode::AccountLocked
    } else if status == 403 {
        RuntimeErrorCode::AccessDenied
    } else if status == 404 {
        RuntimeErrorCode::AuthorityMissing
    } else if says(server_contract::ErrorCode::VaultKeySuperseded) {
        RuntimeErrorCode::VaultKeySuperseded
    } else if says(server_contract::ErrorCode::FileLimitReached) {
        RuntimeErrorCode::FileLimitReached
    } else if status >= 500 || problem.as_ref().is_some_and(|problem| problem.retryable) {
        RuntimeErrorCode::RetryableTransport
    } else {
        RuntimeErrorCode::AuthenticationUnavailable
    };
    let mut error = RuntimeError::new(
        code,
        problem
            .as_ref()
            .map(|problem| problem.message.as_str())
            .unwrap_or(fallback),
    );
    error.team_page_problem = problem.map(Box::new);
    error
}
