//! Authenticated Team Invitation work stays inside one foreground Account lifetime.
use super::foreground_server::{ForegroundServerErrors, ForegroundServerFlow};
use super::team_page::TeamPageListKind;
use super::*;
use crate::{
    auth_http::{InvitationMutationAnswer, TeamPageHttpRoute},
    protocol::{
        InvitationAdminAction, InvitationCandidate, InvitationToken, InvitationUncertainPhase,
    },
    replica::{AuthorityVaultRecord, AuthorityVaultRole, AuthorityVaultType},
    server_contract,
};
use bittery_crypto_core::{encrypt_vault_key_for_member, rsa::rsa_public_key_fingerprint};
use std::collections::{HashMap, HashSet};

const ERRORS: ForegroundServerErrors = ForegroundServerErrors {
    authentication_required: invitation_authentication_required,
    unreachable: RuntimeErrorCode::RetryableTransport,
};

const MAX_PENDING_VAULT_KEYS: usize = 100;

/// An invitation of somebody who has an Account already. The person compares the fingerprint of
/// their key first, and then the Vault keys go with a second invitation. It waits in the Session.
pub(super) struct InvitationContinuation {
    team_id: String,
    invitation_id: String,
    email: String,
    role: server_contract::TeamRole,
    recipient_user_id: String,
    public_key: String,
}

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
        let mut flow = ForegroundServerFlow::open(self, &account_id, &cancellation, ERRORS).await?;
        match request {
            RuntimeRequest::CreateTeamInvitation {
                team_id,
                email,
                role,
                ..
            } => flow.create(&team_id, &email, role).await,
            RuntimeRequest::ProvisionTeamInvitation {
                continuation_id, ..
            } => flow.provision(&continuation_id).await,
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

    pub(super) fn release_invitation(&self, account_id: &AccountId, continuation_id: &str) {
        if let Some(session) = self.opened(account_id) {
            session.invitations().remove(continuation_id);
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
    ) -> Result<RuntimeResponse, RuntimeError> {
        // The Server stores and compares Invitation email verbatim. Use the same
        // identity normalization as Account registration before the first send.
        let email = bittery_crypto_core::normalize_email(email);
        if email.is_empty() || email.len() > 320 || matches!(role, server_contract::TeamRole::Owner)
        {
            return Err(invitation_invalid_input());
        }
        self.require_team_role(team_id).await?;
        let token = self.token().await?;
        let answer = self
            .http
            .send_team_invitation(
                &token,
                team_id,
                &server_contract::SendInvitationRequest {
                    email: email.to_owned(),
                    role: Some(role.clone()),
                    pending_vault_keys: None,
                    requested_vaults: None,
                },
                self.cancellation.clone(),
            )
            .await?;
        let InvitationMutationAnswer::Confirmed(created) = answer else {
            return Ok(RuntimeResponse::TeamInvitationUncertain {
                phase: InvitationUncertainPhase::FirstSend,
                original_invitation_id: None,
            });
        };
        let token = InvitationToken::from(created.token);
        if created.invitation_id.is_empty() || token.is_empty() {
            return Ok(RuntimeResponse::TeamInvitationUncertain {
                phase: InvitationUncertainPhase::FirstSend,
                original_invitation_id: None,
            });
        }
        let candidate = match (created.existing_user_id, created.existing_user_public_key) {
            (Some(recipient_user_id), Some(public_key))
                if !recipient_user_id.is_empty() && !public_key.is_empty() =>
            {
                let Ok(fingerprint) = rsa_public_key_fingerprint(&public_key) else {
                    return Ok(RuntimeResponse::TeamInvitationUncertain {
                        phase: InvitationUncertainPhase::FirstSend,
                        original_invitation_id: None,
                    });
                };
                Some(InvitationCandidate {
                    recipient_user_id,
                    public_key,
                    fingerprint,
                })
            }
            (None, None) => None,
            _ => {
                return Ok(RuntimeResponse::TeamInvitationUncertain {
                    phase: InvitationUncertainPhase::FirstSend,
                    original_invitation_id: None,
                });
            }
        };
        let continuation_id = candidate.as_ref().map(|candidate| {
            let continuation = InvitationContinuation {
                team_id: team_id.to_owned(),
                invitation_id: created.invitation_id.clone(),
                email,
                role,
                recipient_user_id: candidate.recipient_user_id.clone(),
                public_key: candidate.public_key.clone(),
            };
            let id = bittery_crypto_core::generate_uuid();
            self.session.invitations().insert(id.clone(), continuation);
            id
        });
        Ok(RuntimeResponse::TeamInvitationCreated {
            invitation_id: created.invitation_id,
            token,
            candidate,
            continuation_id,
        })
    }

    /// Until the first invitation is cancelled, a failure changes nothing and may be tried again.
    async fn provision(&mut self, continuation_id: &str) -> Result<RuntimeResponse, RuntimeError> {
        let binding = self.session.invitations().remove(continuation_id);
        let binding = binding.ok_or_else(invitation_authority_missing)?;
        let prepared = self.prepare_vault_keys(&binding).await;
        let (evidence, pending_vault_keys) = match prepared {
            Ok(prepared) => prepared,
            Err(error) => {
                let mut waiting = self.session.invitations();
                waiting.insert(continuation_id.to_owned(), binding);
                return Err(error);
            }
        };
        if pending_vault_keys.is_empty() {
            return Ok(RuntimeResponse::TeamInvitationProvisioningNotRequired {
                invitation_id: binding.invitation_id,
            });
        }
        self.replace_invitation(binding, evidence, pending_vault_keys)
            .await
    }

    async fn prepare_vault_keys(
        &mut self,
        binding: &InvitationContinuation,
    ) -> Result<PreparedVaultKeys, RuntimeError> {
        self.require_team_role(&binding.team_id).await?;
        let invitations: Vec<server_contract::InvitationListResponse> = self
            .pages(&binding.team_id, TeamPageListKind::Invitations)
            .await?;
        let matching = invitations
            .iter()
            .filter(|invitation| invitation.id == binding.invitation_id)
            .collect::<Vec<_>>();
        if matching.len() != 1
            || matching[0].status != server_contract::InvitationStatus::Pending
            || matching[0].email != binding.email
            || matching[0].role != binding.role
        {
            return Err(invitation_authority_missing());
        }
        let verified = self
            .runtime
            .platform_storage
            .load_verified_recipient_keys(&self.metadata)
            .await?;
        let approved_key =
            verified.approved_key(&binding.recipient_user_id, binding.public_key.clone())?;
        if approved_key != binding.public_key {
            return Err(invitation_authority_missing());
        }
        let vaults: Vec<server_contract::TeamVaultResponse> = self
            .pages(&binding.team_id, TeamPageListKind::Vaults)
            .await?;
        let evidence = vault_evidence(&vaults)?;
        let pending_vault_keys = self.seal_current_team_vaults(&vaults, &approved_key)?;
        if pending_vault_keys.is_empty() {
            return Ok((evidence, pending_vault_keys));
        }
        self.require_team_role(&binding.team_id).await?;
        let latest: Vec<server_contract::TeamVaultResponse> = self
            .pages(&binding.team_id, TeamPageListKind::Vaults)
            .await?;
        if vault_evidence(&latest)? != evidence {
            return Err(invitation_authority_missing());
        }
        Ok((evidence, pending_vault_keys))
    }

    /// Cancels the first invitation and sends one with the Vault keys.
    async fn replace_invitation(
        &mut self,
        binding: InvitationContinuation,
        evidence: VaultEvidence,
        pending_vault_keys: Vec<server_contract::PendingVaultKeyRequest>,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let token = self.token().await?;
        let cancelled = self
            .http
            .cancel_team_invitation(
                &token,
                &binding.team_id,
                &binding.invitation_id,
                self.cancellation.clone(),
            )
            .await?;
        let InvitationMutationAnswer::Confirmed(cancelled) = cancelled else {
            return Ok(RuntimeResponse::TeamInvitationUncertain {
                phase: InvitationUncertainPhase::CancelOriginal,
                original_invitation_id: Some(binding.invitation_id),
            });
        };
        if !cancelled.success {
            return self.incomplete_after_cancel(&binding.invitation_id).await;
        }
        if self.require_team_role(&binding.team_id).await.is_err() {
            return self.incomplete_after_cancel(&binding.invitation_id).await;
        }
        let latest: Vec<server_contract::TeamVaultResponse> =
            match self.pages(&binding.team_id, TeamPageListKind::Vaults).await {
                Ok(vaults) => vaults,
                Err(_) => return self.incomplete_after_cancel(&binding.invitation_id).await,
            };
        if vault_evidence(&latest).ok().as_ref() != Some(&evidence) {
            return self.incomplete_after_cancel(&binding.invitation_id).await;
        }
        let token = self.token().await?;
        let replacement = self
            .http
            .send_team_invitation(
                &token,
                &binding.team_id,
                &server_contract::SendInvitationRequest {
                    email: binding.email,
                    role: Some(binding.role),
                    pending_vault_keys: Some(pending_vault_keys),
                    requested_vaults: None,
                },
                self.cancellation.clone(),
            )
            .await;
        let Ok(replacement) = replacement else {
            return self.incomplete_after_cancel(&binding.invitation_id).await;
        };
        match replacement {
            InvitationMutationAnswer::Confirmed(replacement) => {
                let token = InvitationToken::from(replacement.token);
                if replacement.invitation_id.is_empty()
                    || token.is_empty()
                    || replacement.existing_user_id.as_deref()
                        != Some(binding.recipient_user_id.as_str())
                    || replacement.existing_user_public_key.as_deref()
                        != Some(binding.public_key.as_str())
                {
                    return self.incomplete_after_cancel(&binding.invitation_id).await;
                }
                Ok(RuntimeResponse::TeamInvitationProvisioned {
                    invitation_id: replacement.invitation_id,
                    token,
                })
            }
            _ => self.incomplete_after_cancel(&binding.invitation_id).await,
        }
    }

    async fn incomplete_after_cancel(
        &self,
        invitation_id: &str,
    ) -> Result<RuntimeResponse, RuntimeError> {
        Ok(RuntimeResponse::TeamInvitationUncertain {
            phase: InvitationUncertainPhase::ReplacementSend,
            original_invitation_id: Some(invitation_id.to_owned()),
        })
    }

    fn seal_current_team_vaults(
        &self,
        vaults: &[server_contract::TeamVaultResponse],
        public_key: &str,
    ) -> Result<Vec<server_contract::PendingVaultKeyRequest>, RuntimeError> {
        let accessible_count = vaults
            .iter()
            .filter(|vault| vault.encrypted_vault_key.is_some())
            .count();
        if accessible_count > MAX_PENDING_VAULT_KEYS {
            return Err(RuntimeError::new(
                RuntimeErrorCode::QuotaExceeded,
                "Invitation exceeds the Server Vault wrapper limit",
            ));
        }
        let state = self.runtime.require_snapshot(&self.expected.account_id)?;
        let mut current = state
            .vaults
            .values()
            .filter(|vault| vault.vault_type == AuthorityVaultType::Team)
            .map(|vault| (vault.id.clone(), AuthorityVaultRecord::clone(vault)))
            .collect::<HashMap<String, AuthorityVaultRecord>>();
        let mut pending = Vec::with_capacity(accessible_count);
        for vault in vaults {
            // The Team list includes Vaults this admin has not joined. Only a
            // current member wrapper grants access to provision that Vault.
            let Some(wrapped) = &vault.encrypted_vault_key else {
                if current.contains_key(&vault.id) {
                    return Err(invitation_authority_missing());
                }
                continue;
            };
            let local = current
                .remove(&vault.id)
                .ok_or_else(invitation_authority_missing)?;
            if wrapped != &local.encrypted_vault_key {
                return Err(super::vault_key::outdated_here());
            }
            // Only its owner or an admin gives access to a Vault. The Server refuses anybody else.
            if !matches!(
                local.role,
                AuthorityVaultRole::Owner | AuthorityVaultRole::Admin
            ) {
                continue;
            }
            let key = super::vault_key::sealing_key(&state, &local, &self.session.keys)?;
            let encrypted_vault_key = encrypt_vault_key_for_member(&key, public_key)
                .map_err(|_| invitation_authority_missing())?;
            pending.push(server_contract::PendingVaultKeyRequest {
                vault_id: vault.id.clone(),
                encrypted_vault_key,
                vault_key_version: local.key_version,
            });
        }
        if !current.is_empty() {
            return Err(invitation_authority_missing());
        }
        Ok(pending)
    }
}

/// The Vaults of the Team with the wrapped key of each, to see whether anything changed.
type VaultEvidence = Vec<(String, Option<String>)>;
type PreparedVaultKeys = (VaultEvidence, Vec<server_contract::PendingVaultKeyRequest>);

fn vault_evidence(
    vaults: &[server_contract::TeamVaultResponse],
) -> Result<VaultEvidence, RuntimeError> {
    let mut seen = HashSet::new();
    let mut result = vaults
        .iter()
        .map(|vault| {
            if !seen.insert(vault.id.clone()) {
                return Err(invitation_authority_missing());
            }
            Ok((vault.id.clone(), vault.encrypted_vault_key.clone()))
        })
        .collect::<Result<Vec<_>, _>>()?;
    result.sort();
    Ok(result)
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
