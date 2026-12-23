//! Changes that the Server refused. They stay on this Device until the person decides about them.
use super::changes::AccountScope;
use super::reseal::decrypt_overlay;
use super::shown_items::imported_overlays;
use super::vault_key::{unwrap_vault_key, VaultKeyMaterial};
use super::*;
use crate::{UnsavedChange, UnsavedItem};

impl Runtime {
    pub(super) fn list_unsaved_changes(
        &self,
        account_id: &AccountId,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let (state, material) = self.require_accepting_account(account_id)?;
        let mut refused: Vec<_> = state
            .operations
            .values()
            .filter(|operation| operation.rejected.is_some() && !state.is_hidden(operation))
            .collect();
        refused.sort_by_key(|operation| &operation.accepted_at);
        Ok(RuntimeResponse::UnsavedChanges {
            account_id: account_id.clone(),
            changes: refused
                .into_iter()
                .map(|operation| unsaved_change(&state, &material, operation))
                .collect(),
        })
    }

    /// The person lets a refused change go. Work that still waits is never given up this way.
    pub(super) async fn dismiss_unsaved_change(
        &self,
        account_id: AccountId,
        operation_id: String,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let execution = self.account_execution_lock(&account_id)?;
        let _execution = execution.lock().await;
        let (state, _) = self.require_accepting_account(&account_id)?;
        self.change_account(&AccountScope::from(&state), |state| {
            if state
                .waiting()
                .any(|operation| operation.given_id() == operation_id)
            {
                return Err(RuntimeError::new(
                    RuntimeErrorCode::InvariantViolation,
                    "this change still waits to be sent",
                ));
            }
            state
                .operations
                .retain(|_, operation| operation.given_id() != operation_id);
            Ok(())
        })
        .await?;
        Ok(RuntimeResponse::UnsavedChangeDismissed {
            account_id,
            operation_id,
        })
    }
}

fn unsaved_change(
    state: &AccountState,
    material: &VaultKeyMaterial,
    operation: &OperationRecord,
) -> UnsavedChange {
    let key = state.vault(operation.vault_id()).and_then(|vault| {
        let key = unwrap_vault_key(vault, &state.user_id, material);
        key.ok().map(Zeroizing::new)
    });
    let overlays = match (operation.target.item_id(), &operation.overlay) {
        (Some(item_id), Some(overlay)) => vec![(item_id.to_owned(), overlay.clone())],
        _ => imported_overlays(operation, &state.user_id),
    };
    let item = |(item_id, overlay): (String, crate::replica::ItemOverlay)| {
        let key = key.as_ref().map(|key| key.as_slice());
        let content = decrypt_overlay(material, key, operation, &item_id, &overlay);
        UnsavedItem {
            title: content.ok().map(|content| content.title().to_owned()),
            item_id,
        }
    };
    let shown = shown_operation(operation);
    UnsavedChange {
        operation_id: shown.operation_id,
        kind: shown.kind,
        vault_id: operation.vault_id().to_owned(),
        accepted_at: operation.accepted_at.clone(),
        rejection_code: shown.rejection_code.unwrap_or_default(),
        items: overlays.into_iter().map(item).collect(),
    }
}
