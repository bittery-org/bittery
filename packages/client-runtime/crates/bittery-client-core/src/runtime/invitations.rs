//! Authenticated Team Invitation work stays inside one foreground Account lifetime.
use super::foreground_server::{ForegroundServerErrors, ForegroundServerFlow};
use super::team_admin::require_identifier;
use super::team_page::TeamPageListKind;
use super::*;
use crate::{
    auth_http::{InvitationMutationAnswer, TeamAdminMutationRoute, TeamPageHttpRoute},
    protocol::{InvitationAdminAction, InvitationToken},
    server_contract, VaultAccess,
};

const ERRORS: ForegroundServerErrors = ForegroundServerErrors {
    authentication_required: invitation_authentication_required,
    unreachable: RuntimeErrorCode::RetryableTransport,
};

impl Runtime {
    pub(super) async fn request_team_invitation(
        &self,
        request: RuntimeRequest,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let account_id = request
            .account_id()
            .expect("Invitation requests are Account scoped")
            .clone();
        let mut flow = match &request {
            RuntimeRequest::CreateTeamInvitation { vaults, .. }
            | RuntimeRequest::SetTeamInvitationVaults { vaults, .. }
                if !vaults.is_empty() =>
            {
                let of_the_vaults = |change: &OperationRecord| change.changes_a_vault(vaults);
                ForegroundServerFlow::open_after(
                    self,
                    &account_id,
                    of_the_vaults,
                    &cancellation,
                    ERRORS,
                )
                .await?
            }
            _ => ForegroundServerFlow::open(self, &account_id, &cancellation, ERRORS).await?,
        };
        match request {
            RuntimeRequest::CreateTeamInvitation {
                team_id,
                email,
                role,
                vaults,
                ..
            } => flow.create(&team_id, &email, role, vaults).await,
            RuntimeRequest::SetTeamInvitationVaults {
                team_id,
                invitation_id,
                vaults,
                ..
            } => flow.set_vaults(team_id, invitation_id, vaults).await,
            RuntimeRequest::CancelTeamInvitation {
                team_id,
                invitation_id,
                ..
            } => flow.cancel_admin(&team_id, &invitation_id).await,
            RuntimeRequest::ResendTeamInvitation {
                team_id,
                invitation_id,
                ..
            } => flow.resend_admin(&team_id, &invitation_id).await,
            _ => unreachable!("only Invitation requests enter this module"),
        }
    }
}

impl ForegroundServerFlow<'_> {
    async fn require_team_role(&mut self, team_id: &str) -> Result<(), RuntimeError> {
        let user: server_contract::MeResponse = self
            .read(TeamPageHttpRoute::User)
            .await?
            .ok_or_else(invitation_authority_missing)?;
        if user.id != self.expected.user_id {
            return Err(invitation_authority_missing());
        }
        let current: server_contract::TeamSummaryResponse = self
            .read(TeamPageHttpRoute::CurrentTeam)
            .await?
            .ok_or_else(invitation_authority_missing)?;
        if current.id != team_id {
            return Err(invitation_authority_missing());
        }
        let details: server_contract::TeamDetailsResponse = self
            .read(TeamPageHttpRoute::Details(team_id))
            .await?
            .ok_or_else(invitation_authority_missing)?;
        if details.id != current.id || details.owner_id != current.owner_id {
            return Err(invitation_authority_missing());
        }
        if !matches!(
            details.user_role,
            server_contract::TeamRole::Owner | server_contract::TeamRole::Admin
        ) {
            return Err(invitation_access_denied());
        }
        Ok(())
    }

    async fn require_admin_invitation(
        &mut self,
        team_id: &str,
        invitation_id: &str,
    ) -> Result<(), RuntimeError> {
        if invitation_id.is_empty() {
            return Err(invitation_authority_missing());
        }
        self.require_team_role(team_id).await?;
        let invitations: Vec<server_contract::InvitationListResponse> =
            self.pages(team_id, TeamPageListKind::Invitations).await?;
        if invitations
            .iter()
            .filter(|invitation| {
                invitation.id == invitation_id
                    && invitation.status == server_contract::InvitationStatus::Pending
            })
            .count()
            != 1
        {
            return Err(invitation_authority_missing());
        }
        Ok(())
    }

    async fn cancel_admin(
        &mut self,
        team_id: &str,
        invitation_id: &str,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.require_admin_invitation(team_id, invitation_id)
            .await?;
        let token = self.token().await?;
        let answer = self
            .http
            .cancel_team_invitation(&token, team_id, invitation_id, self.cancellation.clone())
            .await?;
        match answer {
            InvitationMutationAnswer::Confirmed(result) if result.success => {
                Ok(RuntimeResponse::TeamInvitationCancelled {
                    invitation_id: invitation_id.to_owned(),
                })
            }
            _ => {
                self.admin_uncertain(team_id, invitation_id, InvitationAdminAction::Cancel)
                    .await
            }
        }
    }

    async fn resend_admin(
        &mut self,
        team_id: &str,
        invitation_id: &str,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.require_team_role(team_id).await?;
        self.require_admin_invitation(team_id, invitation_id)
            .await?;
        let token = self.token().await?;
        let answer = self
            .http
            .resend_team_invitation(&token, team_id, invitation_id, self.cancellation.clone())
            .await?;
        match answer {
            InvitationMutationAnswer::Confirmed(result) => {
                let token = InvitationToken::from(result.token);
                if result.invitation_id != invitation_id || token.is_empty() {
                    return self
                        .admin_uncertain(team_id, invitation_id, InvitationAdminAction::Resend)
                        .await;
                }
                Ok(RuntimeResponse::TeamInvitationResent {
                    invitation_id: result.invitation_id,
                    token,
                })
            }
            InvitationMutationAnswer::Uncertain => {
                self.admin_uncertain(team_id, invitation_id, InvitationAdminAction::Resend)
                    .await
            }
        }
    }

    async fn admin_uncertain(
        &mut self,
        team_id: &str,
        invitation_id: &str,
        action: InvitationAdminAction,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let pending = self
            .pages::<server_contract::InvitationListResponse>(
                team_id,
                TeamPageListKind::Invitations,
            )
            .await
            .ok()
            .map(|invitations| {
                invitations
                    .iter()
                    .any(|invitation| invitation.id == invitation_id)
            });
        Ok(RuntimeResponse::TeamInvitationAdminUncertain {
            action,
            invitation_id: invitation_id.to_owned(),
            pending,
        })
    }

    async fn create(
        &mut self,
        team_id: &str,
        email: &str,
        role: server_contract::TeamRole,
        vaults: Vec<VaultAccess>,
    ) -> Result<RuntimeResponse, RuntimeError> {
        // The Server stores and compares Invitation email verbatim. Use the same
        // identity normalization as Account registration before the first send.
        let email = bittery_crypto_core::normalize_email(email);
        if email.is_empty() || email.len() > 320 || matches!(role, server_contract::TeamRole::Owner)
        {
            return Err(invitation_invalid_input());
        }
        self.require_team_role(team_id).await?;
        let requested = self.requested(vaults).await?;
        let token = self.token().await?;
        let answer = self
            .http
            .send_team_invitation(
                &token,
                team_id,
                &server_contract::SendInvitationRequest {
                    email: email.to_owned(),
                    role: Some(role),
                    requested_vaults: Some(requested),
                },
                self.cancellation.clone(),
            )
            .await?;
        let InvitationMutationAnswer::Confirmed(created) = answer else {
            return Ok(RuntimeResponse::TeamInvitationUncertain);
        };
        let token = InvitationToken::from(created.token);
        if created.invitation_id.is_empty() || token.is_empty() {
            return Ok(RuntimeResponse::TeamInvitationUncertain);
        }
        Ok(RuntimeResponse::TeamInvitationCreated {
            invitation_id: created.invitation_id,
            token,
        })
    }

    async fn set_vaults(
        &self,
        team_id: String,
        invitation_id: String,
        vaults: Vec<VaultAccess>,
    ) -> Result<RuntimeResponse, RuntimeError> {
        require_identifier(&team_id)?;
        require_identifier(&invitation_id)?;
        let invitations: Vec<server_contract::InvitationListResponse> =
            self.pages(&team_id, TeamPageListKind::Invitations).await?;
        let mut invitations = invitations.into_iter();
        let invitation = invitations.find(|invitation| invitation.id == invitation_id);
        let before = invitation.ok_or_else(invitation_authority_missing)?;
        let mut requested = self.requested(vaults).await?;
        // The page does not show a Vault that Travel mode hides, so it cannot mean to take it away.
        let before = before.requested_vaults.into_iter();
        let hidden = before.filter(|vault| self.expected.vault(&vault.vault_id).is_none());
        requested.extend(hidden.map(|vault| server_contract::RequestedVaultRequest {
            vault_id: vault.vault_id,
            role: vault.role,
        }));
        self.send(&TeamAdminMutationRoute::SetInvitationVaults {
            team_id: &team_id,
            invitation_id: &invitation_id,
            vaults: &requested,
        })
        .await?;
        Ok(RuntimeResponse::TeamInvitationVaultsSet { invitation_id })
    }

    /// The Server takes only shared Vaults, so a personal one becomes one.
    async fn requested(
        &self,
        vaults: Vec<VaultAccess>,
    ) -> Result<Vec<server_contract::RequestedVaultRequest>, RuntimeError> {
        let mut requested = Vec::with_capacity(vaults.len());
        for vault in vaults {
            require_identifier(&vault.vault_id)?;
            self.share_first(&vault.vault_id).await?;
            requested.push(server_contract::RequestedVaultRequest {
                vault_id: vault.vault_id,
                role: vault.role,
            });
        }
        Ok(requested)
    }
}

fn invitation_authentication_required() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthenticationRequired,
        "Invitation requires an unlocked Account and Session",
    )
}
fn invitation_authority_missing() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthorityMissing,
        "Invitation authority changed or is incomplete",
    )
}
fn invitation_access_denied() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AccessDenied,
        "Team Invitation access is unavailable",
    )
}
fn invitation_invalid_input() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::InvariantViolation,
        "Invitation email or role is invalid",
    )
}
