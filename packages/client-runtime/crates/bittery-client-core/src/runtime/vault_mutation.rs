//! Renaming and deleting a Vault. Both are stored first and sent like every other change.
use super::create_vault::{vault_operation, VAULT_ICON_MAX_CHARS, VAULT_NAME_MAX_CHARS};
use super::*;
use crate::{
    http_transport::HttpMethod,
    replica::{AuthorityVaultRole, OperationKind},
    VaultIconPatch,
};

impl Runtime {
    pub(super) async fn accept_vault_deletion(
        &self,
        account_id: AccountId,
        vault_id: String,
        cancellation: RequestCancellation,
        accepted: impl FnOnce(),
    ) -> Result<RuntimeResponse, RuntimeError> {
        let work = self
            .accept_work(&account_id, &cancellation, accepted, |state, _, now| {
                require_vault_manager(state, &vault_id, true)?;
                let operation = vault_operation(
                    OperationKind::DeleteVault,
                    &vault_id,
                    HttpMethod::Post,
                    format!("/api/v1/vaults/{vault_id}/deletions"),
                    b"{}".to_vec(),
                    None,
                    now,
                );
                Ok((operation, ()))
            })
            .await?;
        Ok(RuntimeResponse::VaultDeletionAccepted {
            operation_id: work.operation_id,
            vault_id,
            replica_revision: work.replica_revision,
        })
    }

    pub(super) async fn accept_vault_update(
        &self,
        account_id: AccountId,
        vault_id: String,
        name: Option<String>,
        icon: VaultIconPatch,
        cancellation: RequestCancellation,
        accepted: impl FnOnce(),
    ) -> Result<RuntimeResponse, RuntimeError> {
        let body = update_body(name.as_deref().map(str::trim), &icon)?;
        let work = self
            .accept_work(&account_id, &cancellation, accepted, |state, _, now| {
                require_vault_manager(state, &vault_id, false)?;
                let operation = vault_operation(
                    OperationKind::UpdateVault,
                    &vault_id,
                    HttpMethod::Post,
                    format!("/api/v1/vaults/{vault_id}/metadata-updates"),
                    body.clone(),
                    None,
                    now,
                );
                Ok((operation, ()))
            })
            .await?;
        Ok(RuntimeResponse::VaultUpdateAccepted {
            operation_id: work.operation_id,
            vault_id,
            replica_revision: work.replica_revision,
        })
    }
}

fn require_vault_manager(
    state: &AccountState,
    vault_id: &str,
    owner_only: bool,
) -> Result<(), RuntimeError> {
    let denied = |message| Err(RuntimeError::new(RuntimeErrorCode::AccessDenied, message));
    state.require_vault_accepting_work(vault_id)?;
    match state.vault(vault_id).map(|vault| &vault.role) {
        None => denied("Vault is not visible"),
        Some(AuthorityVaultRole::Owner) => Ok(()),
        Some(AuthorityVaultRole::Admin) if !owner_only => Ok(()),
        Some(_) => denied("Vault management is not permitted"),
    }
}

fn update_body(name: Option<&str>, icon: &VaultIconPatch) -> Result<Vec<u8>, RuntimeError> {
    let mut fields = serde_json::Map::new();
    if let Some(name) = name {
        if !(2..=VAULT_NAME_MAX_CHARS).contains(&name.chars().count()) {
            return Err(outside_the_bounds());
        }
        fields.insert("name".into(), name.into());
    }
    match icon {
        VaultIconPatch::Unchanged => {}
        VaultIconPatch::Clear => {
            fields.insert("icon".into(), serde_json::Value::Null);
        }
        VaultIconPatch::Set { value } if value.chars().count() <= VAULT_ICON_MAX_CHARS => {
            fields.insert("icon".into(), value.clone().into());
        }
        VaultIconPatch::Set { .. } => return Err(outside_the_bounds()),
    }
    Ok(serde_json::Value::Object(fields).to_string().into_bytes())
}

fn outside_the_bounds() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::InvariantViolation,
        "Vault metadata is outside the shared bounds",
    )
}
