//! Current-User Invitation reads and writes are bound to the unlocked Account and its Session.
use super::foreground_server::{ForegroundServerErrors, ForegroundServerFlow};
use super::team_page::TeamPageListKind;
use super::*;
use crate::{
    auth_http::{InvitationAccess, MyInvitationMutationAnswer, TeamPageHttpRoute},
    protocol::{InvitationToken, MyInvitationAction, MyTeamInvitation},
    server_contract,
};
use std::collections::HashSet;

const ERRORS: ForegroundServerErrors = ForegroundServerErrors {
    cancelled: my_invitation_cancelled,
    authentication_required: my_invitation_authentication_required,
    unreachable: RuntimeErrorCode::RetryableTransport,
};

enum ConfirmedMutation {
    Accepted(server_contract::AcceptInvitationResponse),
    Declined(server_contract::SuccessResponse),
}

impl Runtime {
    pub(super) async fn request_my_team_invitation(
        &self,
        request: RuntimeRequest,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let account_id = request
            .account_id()
            .expect("current-User Invitation requests are Account scoped")
            .clone();
        let mut flow = ForegroundServerFlow::open(self, &account_id, &cancellation, ERRORS).await?;
        match request {
            RuntimeRequest::ListMyTeamInvitations { .. } => {
                let invitations = flow.pending().await?;
                flow.publish(RuntimeResponse::MyTeamInvitations { invitations })
            }
            RuntimeRequest::AcceptMyTeamInvitation {
                invitation_id,
                link_token,
                ..
            } => {
                flow.mutate(&invitation_id, link_token, MyInvitationAction::Accept)
                    .await
            }
            RuntimeRequest::DeclineMyTeamInvitation {
                invitation_id,
                link_token,
                ..
            } => {
                flow.mutate(&invitation_id, link_token, MyInvitationAction::Decline)
                    .await
            }
            _ => unreachable!("only current-User Invitation requests enter this module"),
        }
    }
}

impl ForegroundServerFlow<'_> {
    async fn pending(&mut self) -> Result<Vec<MyTeamInvitation>, RuntimeError> {
        let entries: Vec<server_contract::PendingInvitationResponse> =
            self.pages("", TeamPageListKind::MyInvitations).await?;
        let mut seen = HashSet::new();
        entries
            .into_iter()
            .map(|entry| {
                if entry.id.is_empty() || entry.team_id.is_empty() || !seen.insert(entry.id.clone())
                {
                    return Err(my_invitation_authority_missing());
                }
                Ok(MyTeamInvitation {
                    id: entry.id,
                    team_id: entry.team_id,
                    team_name: entry.team_name,
                    role: entry.role,
                    invited_by: entry.invited_by,
                    expires_at: entry.expires_at,
                })
            })
            .collect()
    }

    async fn mutate(
        &mut self,
        invitation_id: &str,
        link_token: Option<InvitationToken>,
        action: MyInvitationAction,
    ) -> Result<RuntimeResponse, RuntimeError> {
        if invitation_id.is_empty() {
            return Err(my_invitation_authority_missing());
        }
        // The Server checks that a link belongs to the User's address.
        let (access, listed_team_id) = match &link_token {
            Some(token) => {
                let token = token.expose_for_delivery();
                (InvitationAccess::Link { token }, None)
            }
            None => {
                let listed = self
                    .pending()
                    .await?
                    .into_iter()
                    .find(|candidate| candidate.id == invitation_id)
                    .ok_or_else(my_invitation_authority_missing)?;
                (
                    InvitationAccess::Listed { invitation_id },
                    Some(listed.team_id),
                )
            }
        };
        let is_listed = listed_team_id.is_some();
        if action == MyInvitationAction::Accept {
            // The Vaults of the Team have to be here when the person sees that they joined, also if
            // the answer is lost. So the duty to refresh is stored before the request.
            let account_id = &self.expected.account_id;
            self.runtime.require_authority_refresh(account_id).await?;
        }
        self.require_current()?;
        let token = self.token().await?;
        let cancellation = self.cancellation.clone();
        let answer = match action {
            MyInvitationAction::Accept => self
                .http
                .my_invitation_mutation(&token, access, action, cancellation)
                .await
                .map(|answer| answer.map(ConfirmedMutation::Accepted)),
            MyInvitationAction::Decline => self
                .http
                .my_invitation_mutation(&token, access, action, cancellation)
                .await
                .map(|answer| answer.map(ConfirmedMutation::Declined)),
        };
        self.require_current()?;
        match answer? {
            MyInvitationMutationAnswer::Confirmed(ConfirmedMutation::Accepted(response)) => {
                let is_another_team = listed_team_id.is_some_and(|id| id != response.team_id);
                if is_another_team || response.team_name.is_empty() {
                    return self.uncertain(invitation_id, is_listed, action).await;
                }
                let refreshed = self.refresh_authority().await;
                self.publish(if refreshed {
                    RuntimeResponse::MyTeamInvitationAccepted {
                        team_id: response.team_id,
                        team_name: response.team_name,
                    }
                } else {
                    RuntimeResponse::MyTeamInvitationAcceptRefreshRequired {
                        team_id: response.team_id,
                        team_name: response.team_name,
                    }
                })
            }
            MyInvitationMutationAnswer::Confirmed(ConfirmedMutation::Declined(response)) => {
                if response.success {
                    self.publish(RuntimeResponse::MyTeamInvitationDeclined)
                } else {
                    self.uncertain(invitation_id, is_listed, action).await
                }
            }
            MyInvitationMutationAnswer::Uncertain => {
                self.uncertain(invitation_id, is_listed, action).await
            }
            MyInvitationMutationAnswer::ReauthenticationRequired => {
                self.newer_token(&token, None).await?;
                Err(my_invitation_authentication_required())
            }
        }
    }

    async fn uncertain(
        &mut self,
        invitation_id: &str,
        is_listed: bool,
        action: MyInvitationAction,
    ) -> Result<RuntimeResponse, RuntimeError> {
        // The list says nothing about an Invitation that only the link opens.
        let pending = self
            .pending()
            .await
            .ok()
            .filter(|_| is_listed)
            .map(|entries| entries.iter().any(|entry| entry.id == invitation_id));
        let current_team_id = match self
            .read::<server_contract::MeResponse>(TeamPageHttpRoute::User)
            .await
        {
            Ok(Some(user)) if user.id == self.expected.user_id => user.team_id,
            _ => None,
        };
        if action == MyInvitationAction::Accept {
            let _ = self.refresh_authority().await;
        }
        self.publish(RuntimeResponse::MyTeamInvitationUncertain {
            action,
            invitation_id: invitation_id.to_owned(),
            pending,
            current_team_id,
        })
    }
}

fn my_invitation_cancelled() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::Cancelled,
        "Invitation request was cancelled",
    )
}

fn my_invitation_authentication_required() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthenticationRequired,
        "Invitation Session is unavailable",
    )
}

fn my_invitation_authority_missing() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthorityMissing,
        "Invitation authority is unavailable",
    )
}
