//! Giving Vaults to people.
//!
//! Only a person does that, with a request that names everybody and every Vault. The Server says who is
//! in the Team and which Vaults wait for whom, and nothing here acts on that by itself (ADR 0017).
use super::changes::AccountScope;
use super::foreground_server::ForegroundServerFlow;
use super::team_admin::require_identifier;
use super::*;
use crate::{
    auth_http::{ServerList, TeamAdminMutationRoute, TeamPageHttpRoute},
    replica::{AuthorityVaultRecord, AuthorityVaultRole, AuthorityVaultType},
    server_contract::{
        AddVaultMemberBody, ErrorCode, RequestedVault, TeamMemberResponse, TeamSummaryResponse,
    },
    GivenAccess, NamedVaultAccess, VaultAccess,
};
use bittery_crypto_core::{encrypt_vault_key_for_member, VaultKeyWrapContext};

const UNREACHABLE: RuntimeErrorCode = RuntimeErrorCode::ConnectionRequired;

impl Runtime {
    /// Every person gets every Vault, one after the other. What fails says so and stops nothing else,
    /// and the same request can be sent again: whoever has a Vault by then keeps it, with their role.
    pub(super) async fn give_access(
        &self,
        account_id: AccountId,
        user_ids: Vec<String>,
        vaults: Vec<VaultAccess>,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let vault_ids = vaults.iter().map(|vault| &vault.vault_id);
        user_ids
            .iter()
            .chain(vault_ids)
            .try_for_each(|id| require_identifier(id))?;
        let of_the_vaults = |change: &OperationRecord| change.changes_a_vault(&vaults);
        let flow = ForegroundServerFlow::open_after(
            self,
            &account_id,
            of_the_vaults,
            &cancellation,
            UNREACHABLE,
        )
        .await?;
        let people = flow.team_members().await?.into_iter();
        let people = people.filter(|person| user_ids.contains(&person.user_id));
        let people = people.map(|person| (person.user_id, person.public_key));
        let keys = self.keys_to_use(&flow.metadata, people).await?;
        let is_for_somebody = keys.values().any(Result::is_ok);

        let mut results = Vec::with_capacity(vaults.len() * user_ids.len());
        let mut unreachable = None;
        for vault in &vaults {
            let ready = match &unreachable {
                None if is_for_somebody => flow.share_first(&vault.vault_id).await,
                _ => Ok(()),
            };
            for user_id in &user_ids {
                let given = match (&unreachable, &ready, keys.get(user_id)) {
                    (Some(error), ..) | (_, Err(error), _) | (.., Some(Err(error))) => {
                        Err(RuntimeError::clone(error))
                    }
                    (.., None) => Err(missing("this User is not in the Team")),
                    (.., Some(Ok(public_key))) => {
                        let give = || flow.give(vault, user_id, public_key);
                        self.with_current_vault_keys(&account_id, &cancellation, give)
                            .await
                    }
                };
                let refused = given.err();
                match &refused {
                    Some(error) if error.code == RuntimeErrorCode::Cancelled => {
                        return Err(error.clone())
                    }
                    Some(error) if error.code == RuntimeErrorCode::ConnectionRequired => {
                        unreachable = Some(error.clone());
                    }
                    _ => {}
                }
                results.push(GivenAccess {
                    user_id: user_id.clone(),
                    vault_id: vault.vault_id.clone(),
                    refused: refused.map(|error| error.code),
                });
            }
        }
        flow.refresh_authority().await;
        // After the refresh, because one that began before them would take them for somebody who has left.
        let given = results.iter().filter(|it| it.refused.is_none());
        let scope = AccountScope::from(&*flow.expected);
        let confirmed = self.change_account(&scope, |state| {
            for pair in given.clone() {
                state.confirm_members(&pair.vault_id, [pair.user_id.clone()]);
            }
            Ok(())
        });
        // They have the Vault either way. Without this the person is asked about them once more.
        let _ = confirmed.await;
        Ok(RuntimeResponse::AccessGiven { results })
    }
}

/// With the name that this Device shows for a Vault, so nobody gives another one than they think.
pub(super) fn vaults_here(
    state: &AccountState,
    vaults: Vec<RequestedVault>,
) -> Vec<NamedVaultAccess> {
    let here = vaults.into_iter().filter_map(|waiting| {
        let name = state.vault(&waiting.vault_id)?.name.clone();
        Some(NamedVaultAccess {
            vault_id: waiting.vault_id,
            name,
            role: waiting.role,
        })
    });
    here.collect()
}

impl ForegroundServerFlow<'_> {
    /// Everybody in the Team, with their keys.
    pub(super) async fn team_members(&self) -> Result<Vec<TeamMemberResponse>, RuntimeError> {
        let team: Option<TeamSummaryResponse> = self.read(TeamPageHttpRoute::CurrentTeam).await?;
        match team {
            Some(team) => self.pages(ServerList::Members(&team.id)).await,
            None => Ok(Vec::new()),
        }
    }

    fn managed_vault(&self, vault_id: &str) -> Result<AuthorityVaultRecord, RuntimeError> {
        let state = self.runtime.require_snapshot(&self.expected.account_id)?;
        let vault = state.vault(vault_id);
        let vault = vault.ok_or_else(|| missing("the Vault is not here"))?;
        match vault.role {
            AuthorityVaultRole::Owner | AuthorityVaultRole::Admin => Ok(vault.clone()),
            _ => Err(RuntimeError::new(
                RuntimeErrorCode::AccessDenied,
                "only who manages a Vault gives access to it",
            )),
        }
    }

    /// Makes a personal Vault a shared one of the Team. Its key stays the same.
    pub(super) async fn share_first(&self, vault_id: &str) -> Result<(), RuntimeError> {
        if self.managed_vault(vault_id)?.vault_type == AuthorityVaultType::Personal {
            let target_type = "team";
            let route = TeamAdminMutationRoute::ConvertVaultType {
                vault_id,
                target_type,
            };
            self.send(&route).await?;
        }
        Ok(())
    }

    async fn give(
        &self,
        access: &VaultAccess,
        user_id: &str,
        public_key: &str,
    ) -> Result<(), RuntimeError> {
        let vault_id = &access.vault_id;
        let vault = self.managed_vault(vault_id)?;
        let state = self.runtime.require_snapshot(&self.expected.account_id)?;
        let key = super::vault_key::sealing_key(&state, &vault, &self.session.keys)?;
        let version = u64::try_from(vault.key_version)
            .map_err(|_| RuntimeError::invariant("a Vault key names an impossible version"))?;
        let context = VaultKeyWrapContext::new(vault_id, user_id, version);
        let encrypted_vault_key = encrypt_vault_key_for_member(&key, public_key, &context)
            .map_err(|_| missing("the Vault key could not be wrapped"))?;
        let body = &AddVaultMemberBody {
            role: access.role,
            encrypted_vault_key,
            vault_key_version: vault.key_version,
        };
        let route = TeamAdminMutationRoute::AddVaultMember {
            vault_id,
            user_id,
            body,
        };
        match self.send(&route).await {
            // An earlier request arrived although its answer did not, or somebody else was faster.
            Err(error) if is_member_already(&error) => Ok(()),
            answer => answer.map(drop),
        }
    }
}

fn is_member_already(error: &RuntimeError) -> bool {
    let problem = error.team_page_problem.as_ref();
    problem.is_some_and(|problem| problem.code == ErrorCode::AlreadyVaultMember)
}

fn missing(message: &'static str) -> RuntimeError {
    RuntimeError::new(RuntimeErrorCode::AuthorityMissing, message)
}
