//! Closed Vault membership reads and one exact-key Add-Member gesture.
use super::foreground_server::{ForegroundServerErrors, ForegroundServerFlow};
use super::team_page::TeamPageListKind;
use super::*;
use crate::{
    auth_http::{InvitationMutationAnswer, TeamPageHttpRoute},
    protocol::{AvailableVaultMember, CurrentVaultMember},
    replica::{AuthorityVaultRecord, AuthorityVaultRole, AuthorityVaultType},
    server_contract,
};
use bittery_crypto_core::encrypt_vault_key_for_member;
use std::collections::HashSet;

const ERRORS: ForegroundServerErrors = ForegroundServerErrors {
    cancelled,
    authentication_required,
    unreachable: RuntimeErrorCode::RetryableTransport,
};

impl Runtime {
    pub(super) async fn request_vault_membership(
        &self,
        request: RuntimeRequest,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let account_id = request
            .account_id()
            .expect("Vault member request is Account scoped")
            .clone();
        let mut flow = ForegroundServerFlow::open(self, &account_id, &cancellation, ERRORS).await?;
        match request {
            RuntimeRequest::ListAvailableVaultMembers { vault_id, .. } => {
                flow.current_vault(&vault_id).await?;
                let members = flow.available(&vault_id).await?;
                flow.publish(RuntimeResponse::AvailableVaultMembers { members })
            }
            RuntimeRequest::ListVaultMembers { vault_id, .. } => {
                if !flow
                    .runtime
                    .require_snapshot(&flow.expected.account_id)?
                    .vaults
                    .contains_key(&vault_id)
                {
                    return Err(authority_missing());
                }
                let members = flow.members(&vault_id).await?;
                flow.publish(RuntimeResponse::VaultMembers { members })
            }
            RuntimeRequest::AddVaultMember {
                vault_id,
                user_id,
                role,
                ..
            } => flow.add(&vault_id, &user_id, role).await,
            _ => unreachable!("only Vault member requests enter this module"),
        }
    }
}

impl ForegroundServerFlow<'_> {
    async fn available(
        &mut self,
        vault_id: &str,
    ) -> Result<Vec<AvailableVaultMember>, RuntimeError> {
        let rows: Vec<server_contract::VaultAvailableMemberResponse> = self
            .pages(vault_id, TeamPageListKind::AvailableVaultMembers)
            .await?;
        let mut seen = HashSet::new();
        rows.into_iter()
            .map(|row| {
                if row.user_id.is_empty()
                    || row.public_key.is_empty()
                    || !seen.insert(row.user_id.clone())
                {
                    return Err(authority_missing());
                }
                Ok(AvailableVaultMember {
                    user_id: row.user_id,
                    name: row.name,
                    email: row.email,
                    public_key: row.public_key,
                })
            })
            .collect()
    }

    async fn members(&mut self, vault_id: &str) -> Result<Vec<CurrentVaultMember>, RuntimeError> {
        let rows: Vec<server_contract::VaultMemberResponse> =
            self.pages(vault_id, TeamPageListKind::VaultMembers).await?;
        let mut seen = HashSet::new();
        rows.into_iter()
            .map(|row| {
                if row.user_id.is_empty() || !seen.insert(row.user_id.clone()) {
                    return Err(authority_missing());
                }
                Ok(CurrentVaultMember {
                    user_id: row.user_id,
                    name: row.name,
                    email: row.email,
                    role: row.role,
                })
            })
            .collect()
    }

    async fn current_vault(
        &mut self,
        vault_id: &str,
    ) -> Result<AuthorityVaultRecord, RuntimeError> {
        if vault_id.is_empty() {
            return Err(authority_missing());
        }
        let user: server_contract::MeResponse = self
            .read(TeamPageHttpRoute::User)
            .await?
            .ok_or_else(authority_missing)?;
        if user.id != self.expected.user_id {
            return Err(authority_missing());
        }
        let team: server_contract::TeamSummaryResponse = self
            .read(TeamPageHttpRoute::CurrentTeam)
            .await?
            .ok_or_else(authority_missing)?;
        let vaults: Vec<server_contract::TeamVaultResponse> =
            self.pages(&team.id, TeamPageListKind::Vaults).await?;
        let mut matching = vaults.iter().filter(|v| v.id == vault_id);
        let server = matching.next().ok_or_else(authority_missing)?;
        if matching.next().is_some() {
            return Err(authority_missing());
        }
        let wrapped = server
            .encrypted_vault_key
            .as_deref()
            .ok_or_else(authority_missing)?;
        let state = self.runtime.require_snapshot(&self.expected.account_id)?;
        let local = state
            .vault(vault_id)
            .filter(|vault| {
                vault.vault_type == AuthorityVaultType::Team
                    && matches!(
                        vault.role,
                        AuthorityVaultRole::Owner | AuthorityVaultRole::Admin
                    )
            })
            .ok_or_else(authority_missing)?;
        if local.encrypted_vault_key != wrapped {
            return Err(super::vault_key::outdated_here());
        }
        Ok(local.clone())
    }

    async fn add(
        &mut self,
        vault_id: &str,
        user_id: &str,
        role: server_contract::VaultRole,
    ) -> Result<RuntimeResponse, RuntimeError> {
        if user_id.is_empty()
            || !matches!(
                role,
                server_contract::VaultRole::Admin
                    | server_contract::VaultRole::Member
                    | server_contract::VaultRole::ReadOnly
            )
        {
            return Err(authority_missing());
        }
        let candidate = self
            .available(vault_id)
            .await?
            .into_iter()
            .find(|member| member.user_id == user_id)
            .ok_or_else(authority_missing)?;
        let verified = self
            .runtime
            .platform_storage
            .load_verified_recipient_keys(&self.metadata)
            .await?;
        let approved = verified.approved_key(user_id, candidate.public_key.clone())?;
        if approved != candidate.public_key {
            return Err(authority_missing());
        }
        let vault = self.current_vault(vault_id).await?;
        let material = self
            .runtime
            .copy_live_vault_key_material(&self.expected.account_id, &self.expected.incarnation)
            .ok_or_else(authentication_required)?;
        let key = Zeroizing::new(super::vault_key::unwrap_vault_key(
            &vault,
            &self.expected.user_id,
            &material,
        )?);
        let encrypted =
            encrypt_vault_key_for_member(&key, &approved).map_err(|_| authority_missing())?;
        drop(key);
        drop(material);
        let current_candidate = self
            .available(vault_id)
            .await?
            .into_iter()
            .find(|member| member.user_id == user_id)
            .ok_or_else(authority_missing)?;
        if current_candidate != candidate || self.current_vault(vault_id).await? != vault {
            return Err(authority_missing());
        }
        self.require_current()?;
        let token = self.token().await?;
        let answer = self
            .http
            .add_vault_member(
                &token,
                vault_id,
                user_id,
                &server_contract::AddVaultMemberBody {
                    role,
                    encrypted_vault_key: encrypted,
                    vault_key_version: vault.key_version,
                },
                self.cancellation.clone(),
            )
            .await?;
        match answer {
            InvitationMutationAnswer::Confirmed(result) if result.success => {
                self.publish(RuntimeResponse::VaultMemberAdded {
                    vault_id: vault_id.into(),
                    user_id: user_id.into(),
                })
            }
            _ => self.membership_uncertain(vault_id, user_id).await,
        }
    }

    async fn membership_uncertain(
        &mut self,
        vault_id: &str,
        user_id: &str,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let current_role = self.members(vault_id).await.ok().and_then(|members| {
            members
                .into_iter()
                .find(|member| member.user_id == user_id)
                .map(|member| member.role)
        });
        self.publish(RuntimeResponse::VaultMemberAddUncertain {
            vault_id: vault_id.into(),
            user_id: user_id.into(),
            current_role,
        })
    }
}

fn cancelled() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::Cancelled,
        "Vault member request cancelled",
    )
}
fn authentication_required() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthenticationRequired,
        "Vault membership requires an unlocked Account and Session",
    )
}
fn authority_missing() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthorityMissing,
        "Vault member authority changed or is incomplete",
    )
}
