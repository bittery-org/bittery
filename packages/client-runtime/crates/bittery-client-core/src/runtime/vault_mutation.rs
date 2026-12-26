//! Renaming and deleting a Vault. Both are stored first and sent like every other change.
use super::create_vault::{
    is_short_form, vault_operation, VAULT_ICON_MAX_CHARS, VAULT_NAME_MAX_CHARS,
};
use super::*;
use crate::{
    http_transport::HttpMethod,
    replica::{AuthorityVaultRole, OperationKind},
    server_contract::VaultColor,
    VaultTextPatch,
};

/// What a person changed about a Vault.
pub(super) struct VaultChange {
    pub(super) name: Option<String>,
    pub(super) icon: VaultTextPatch,
    pub(super) short_form: VaultTextPatch,
    pub(super) color: Option<VaultColor>,
}

impl Runtime {
    pub(super) async fn accept_vault_deletion(
        &self,
        account_id: AccountId,
        vault_id: String,
        (items, trashed): (u32, u32),
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let body = serde_json::json!({ "items": items, "trashed": trashed }).to_string();
        let work = self
            .accept_work(&account_id, &cancellation, |state, _, now| {
                require_vault_manager(state, &vault_id, true)?;
                let (items_here, trashed_here) = state.count_content(&vault_id);
                if items_here > items || trashed_here > trashed {
                    return Err(RuntimeError::new(
                        RuntimeErrorCode::VaultHasChanged,
                        "there is more in the Vault than was confirmed",
                    ));
                }
                let operation = vault_operation(
                    OperationKind::DeleteVault,
                    &vault_id,
                    HttpMethod::Post,
                    format!("/api/v1/vaults/{vault_id}/deletions"),
                    body.clone().into_bytes(),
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
        change: VaultChange,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let body = update_body(&change)?;
        let work = self
            .accept_work(&account_id, &cancellation, |state, _, now| {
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

fn update_body(change: &VaultChange) -> Result<Vec<u8>, RuntimeError> {
    let mut fields = serde_json::Map::new();
    if let Some(name) = change.name.as_deref().map(str::trim) {
        if !(1..=VAULT_NAME_MAX_CHARS).contains(&name.chars().count()) {
            return Err(outside_the_bounds());
        }
        fields.insert("name".into(), name.into());
    }
    let is_icon = |icon: &str| icon.chars().count() <= VAULT_ICON_MAX_CHARS;
    let texts = [
        ("icon", &change.icon, is_icon as fn(&str) -> bool),
        ("shortForm", &change.short_form, is_short_form),
    ];
    for (field, patch, is_valid) in texts {
        let value = match patch {
            VaultTextPatch::Unchanged => continue,
            VaultTextPatch::Clear => serde_json::Value::Null,
            VaultTextPatch::Set { value } if is_valid(value.trim()) => value.trim().into(),
            VaultTextPatch::Set { .. } => return Err(outside_the_bounds()),
        };
        fields.insert(field.into(), value);
    }
    if let Some(color) = &change.color {
        fields.insert("color".into(), serde_json::json!(color));
    }
    Ok(serde_json::Value::Object(fields).to_string().into_bytes())
}

fn outside_the_bounds() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::InvariantViolation,
        "Vault metadata is outside the shared bounds",
    )
}
