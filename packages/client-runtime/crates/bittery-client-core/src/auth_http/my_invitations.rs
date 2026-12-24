//! Fixed current-User Invitation mutations; ambiguous effects are never replayed.
use super::*;
use crate::server_contract::InvitationTokenRequest;

const MY_INVITATION_RESPONSE_BYTES: u32 = 64 * 1024;

pub(crate) enum MyInvitationMutationAnswer<T> {
    Confirmed(T),
    ReauthenticationRequired,
    Uncertain,
}

impl<T> MyInvitationMutationAnswer<T> {
    pub(crate) fn map<U>(self, map: impl FnOnce(T) -> U) -> MyInvitationMutationAnswer<U> {
        match self {
            Self::Confirmed(value) => MyInvitationMutationAnswer::Confirmed(map(value)),
            Self::ReauthenticationRequired => MyInvitationMutationAnswer::ReauthenticationRequired,
            Self::Uncertain => MyInvitationMutationAnswer::Uncertain,
        }
    }
}

/// What lets the User answer an Invitation.
#[derive(Clone, Copy)]
pub(crate) enum InvitationAccess<'a> {
    Listed { invitation_id: &'a str },
    Link { token: &'a str },
}

impl AuthHttpClient<'_> {
    pub(crate) async fn my_invitation_mutation<T: DeserializeOwned>(
        &self,
        token: &str,
        invitation: InvitationAccess<'_>,
        action: crate::protocol::MyInvitationAction,
        cancellation: RequestCancellation,
    ) -> Result<MyInvitationMutationAnswer<T>, RuntimeError> {
        let action_segment = match action {
            crate::protocol::MyInvitationAction::Accept => "accept",
            crate::protocol::MyInvitationAction::Decline => "decline",
        };
        let (url, body) = match invitation {
            InvitationAccess::Listed { invitation_id } => (
                self.endpoint(&[
                    "api",
                    "v1",
                    "users",
                    "me",
                    "team-invitations",
                    invitation_id,
                    action_segment,
                ])?,
                Vec::new(),
            ),
            InvitationAccess::Link { token } => (
                self.endpoint(&["api", "v1", "public", "team-invitations", action_segment])?,
                serde_json::to_vec(&InvitationTokenRequest {
                    token: token.to_owned(),
                })
                .map_err(|_| {
                    RuntimeError::new(
                        RuntimeErrorCode::InvariantViolation,
                        "the Invitation request is invalid",
                    )
                })?,
            ),
        };
        let mut headers = self.headers(Some(token))?;
        if !body.is_empty() {
            headers.push(HttpHeader {
                name: "Content-Type".into(),
                value: "application/json".into(),
            });
        }
        let answer = match self
            .execute(
                HttpDispatch::new(
                    HttpMethod::Post,
                    url.into(),
                    headers,
                    body,
                    MY_INVITATION_RESPONSE_BYTES,
                ),
                cancellation.clone(),
            )
            .await
        {
            Ok(answer) => answer,
            Err(_) if cancellation.is_cancelled() => {
                return Err(RuntimeError::new(
                    RuntimeErrorCode::Cancelled,
                    "Invitation request was cancelled",
                ));
            }
            Err(error) if error.code == RuntimeErrorCode::RateLimited => return Err(error),
            Err(_) => return Ok(MyInvitationMutationAnswer::Uncertain),
        };
        match answer {
            HttpResponse::Completed {
                status: 200,
                headers,
                body,
            } => {
                if require_json_content_type(&headers).is_err() {
                    return Ok(MyInvitationMutationAnswer::Uncertain);
                }
                match serde_json::from_slice(&body) {
                    Ok(result) => Ok(MyInvitationMutationAnswer::Confirmed(result)),
                    Err(_) => Ok(MyInvitationMutationAnswer::Uncertain),
                }
            }
            HttpResponse::Completed { status: 401, .. } => {
                Ok(MyInvitationMutationAnswer::ReauthenticationRequired)
            }
            HttpResponse::Completed {
                status: 500..=599, ..
            }
            | HttpResponse::NetworkFailure
            | HttpResponse::ResponseTooLarge => Ok(MyInvitationMutationAnswer::Uncertain),
            HttpResponse::Completed { status, .. } => {
                let code = match status {
                    403 => RuntimeErrorCode::AccessDenied,
                    404 => RuntimeErrorCode::AuthorityMissing,
                    _ => RuntimeErrorCode::AuthenticationUnavailable,
                };
                Err(RuntimeError::new(code, "Invitation request was refused"))
            }
            HttpResponse::Cancelled if cancellation.is_cancelled() => Err(RuntimeError::new(
                RuntimeErrorCode::Cancelled,
                "Invitation request was cancelled",
            )),
            HttpResponse::Cancelled => Ok(MyInvitationMutationAnswer::Uncertain),
        }
    }
}
