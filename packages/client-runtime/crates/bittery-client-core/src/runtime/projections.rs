//! What a host sees of the Accounts. Everything here runs under the mutex of `session.rs`.
use super::session::Access;
use super::*;
use crate::{
    replica::{AuthorityVaultRole, AuthorityVaultType, OperationRecord},
    AccountStatus, ItemsProjection, RuntimeStatusProjection, VaultProjection, VaultProjectionRole,
    VaultProjectionType, WritableVaultCatalogProjection, WritableVaultProjection,
};

impl Runtime {
    pub(super) fn projection(
        &self,
        access: &Access,
        request: &ObservationRequest,
    ) -> Result<RuntimeProjection, RuntimeError> {
        Ok(match request {
            ObservationRequest::TravelMode { account_id } => {
                let state = self.require_snapshot(account_id)?;
                let policy = state.travel_policy.as_ref();
                RuntimeProjection::TravelMode(crate::TravelModeProjection {
                    account_id: account_id.clone(),
                    revision: access.revision,
                    enforcement: travel_commands::travel_enforcement(&state),
                    last_verified_policy: policy.map(travel_commands::policy_projection),
                })
            }
            ObservationRequest::WritableVaultCatalog => {
                RuntimeProjection::WritableVaultCatalog(WritableVaultCatalogProjection {
                    revision: access.revision,
                    vaults: self.writable_vaults(access),
                })
            }
            ObservationRequest::Operations { account_id } => {
                let state = self.require_snapshot(account_id)?;
                RuntimeProjection::Operations(crate::OperationsProjection {
                    account_id: account_id.clone(),
                    replica_revision: state.revision,
                    operations: all_operations(&state),
                })
            }
            ObservationRequest::Items { account_id } => {
                RuntimeProjection::Items(self.items(access, account_id)?)
            }
            ObservationRequest::RuntimeStatus { account_id } => {
                let accounts = self.statuses(access, account_id.as_ref());
                if account_id.is_some() && accounts.is_empty() {
                    // The caller asks for one Account, and there is no empty answer about it.
                    self.require_snapshot(account_id.as_ref().expect("it is there"))?;
                }
                RuntimeProjection::RuntimeStatus(RuntimeStatusProjection {
                    account_id: account_id.clone(),
                    revision: access.revision,
                    accounts,
                    closed: self.is_closed(),
                })
            }
        })
    }

    fn items(
        &self,
        access: &Access,
        account_id: &AccountId,
    ) -> Result<ItemsProjection, RuntimeError> {
        let state = self.require_snapshot(account_id)?;
        let session = access.session(account_id).ok_or_else(|| {
            RuntimeError::new(
                RuntimeErrorCode::AuthenticationRequired,
                "the selected Account is signed out or locked",
            )
        })?;
        let shown = session.shown();
        // The plaintext may be one change behind. The frame says which state it shows, and nothing of
        // a Vault that is gone meanwhile.
        let is_here = |vault_id: &String| state.vaults.contains_key(vault_id);
        let items = shown.items.iter().filter(|item| is_here(&item.vault_id));
        let unreadable = shown.unreadable.iter();
        let unreadable = unreadable.filter(|item| is_here(&item.vault_id));
        let shown_state = shown.state.as_ref().unwrap_or(&state);
        let mut vaults = visible_vaults(shown_state);
        vaults.retain(|vault| is_here(&vault.vault_id));
        Ok(ItemsProjection {
            account_id: account_id.clone(),
            replica_revision: shown_state.revision,
            items: items.cloned().collect(),
            unreadable: unreadable.cloned().collect(),
            unsaved: shown.unsaved.clone(),
            vaults,
        })
    }

    fn writable_vaults(&self, access: &Access) -> Vec<WritableVaultProjection> {
        let mut vaults = Vec::new();
        for state in self.replica.snapshots() {
            if access.session(&state.account_id).is_none() {
                continue;
            }
            let visible = visible_vaults(&state).into_iter();
            let writable = visible.filter(|vault| vault.role != VaultProjectionRole::ReadOnly);
            vaults.extend(writable.map(|vault| WritableVaultProjection {
                account_id: state.account_id.clone(),
                vault_id: vault.vault_id,
                name: vault.name,
                vault_type: vault.vault_type,
                icon: vault.icon,
                image_url: vault.image_url,
                role: vault.role,
            }));
        }
        vaults
    }

    fn statuses(&self, access: &Access, only: Option<&AccountId>) -> Vec<AccountStatus> {
        let states = self.replica.snapshots().into_iter();
        let states = states.filter(|state| only.is_none_or(|only| *only == state.account_id));
        let status = |state: Arc<AccountState>| {
            let account = access.accounts.get(&state.account_id);
            AccountStatus {
                account_id: state.account_id.clone(),
                replica_revision: state.revision,
                access: account.map_or(AccountAccessState::SignedOut, |account| account.state()),
                display_identity: account.and_then(|account| account.identity.clone()),
                waiting_reason: account.and_then(|account| account.waiting_reason),
                lost_changes: state.lost_changes,
                unsaved_changes: u32::try_from(state.unsaved().count()).unwrap_or(u32::MAX),
            }
        };
        states.map(status).collect()
    }
}

fn all_operations(state: &AccountState) -> Vec<crate::OperationProjection> {
    let known = state.operations.values();
    let mut operations: Vec<_> = known
        .flat_map(|operation| shown_operations(operation))
        .collect();
    // The Server has these, so their rows are gone. A host may still wait for one.
    operations.extend(
        state
            .applied
            .iter()
            .map(|applied| crate::OperationProjection {
                operation_id: applied.given_id.clone(),
                kind: applied.kind.into(),
                resolution: crate::OperationResolution::Applied,
                imported_count: applied.imported_count,
                rejection_code: None,
            }),
    );
    operations.sort_by(|left, right| left.operation_id.cmp(&right.operation_id));
    operations
}

/// In the spelling of the Server, which hosts turn into words.
pub(super) fn spelled(code: crate::replica::RejectionCode) -> String {
    let code = serde_json::to_value(code).ok();
    let code = code.as_ref().and_then(|code| code.as_str());
    code.unwrap_or_default().to_owned()
}

/// One answer for every identity that a host was given.
fn shown_operations(operation: &OperationRecord) -> Vec<crate::OperationProjection> {
    let shown = shown_operation(operation);
    let others = operation.stands_for.iter().map(|given_id| {
        let operation_id = given_id.clone();
        crate::OperationProjection {
            operation_id,
            ..shown.clone()
        }
    });
    others.chain([shown.clone()]).collect()
}

pub(super) fn shown_operation(operation: &OperationRecord) -> crate::OperationProjection {
    crate::OperationProjection {
        operation_id: operation.given_id().to_owned(),
        kind: operation.kind.into(),
        resolution: match operation.rejected {
            None => crate::OperationResolution::Pending,
            Some(_) => crate::OperationResolution::Rejected,
        },
        imported_count: None,
        rejection_code: operation.rejected.map(spelled),
    }
}

/// The Vaults of an Account, in the order a host can rely on. Their names were never ciphertext.
pub(super) fn visible_vaults(state: &AccountState) -> Vec<VaultProjection> {
    let vaults = state.vaults.values();
    vaults
        .map(|vault| VaultProjection {
            vault_id: vault.id.clone(),
            name: vault.name.clone(),
            vault_type: match vault.vault_type {
                AuthorityVaultType::Personal => VaultProjectionType::Personal,
                AuthorityVaultType::Team => VaultProjectionType::Team,
            },
            icon: vault.icon.clone(),
            image_url: vault.image_url.clone(),
            key_rotation_due: vault.key_rotation_due,
            unconfirmed_key_id: (!state.is_key_confirmed(vault)).then(|| vault.key_id()),
            role: match vault.role {
                AuthorityVaultRole::Owner => VaultProjectionRole::Owner,
                AuthorityVaultRole::Admin => VaultProjectionRole::Admin,
                AuthorityVaultRole::Member => VaultProjectionRole::Member,
                AuthorityVaultRole::ReadOnly => VaultProjectionRole::ReadOnly,
            },
        })
        .collect()
}
