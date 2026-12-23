//! Changes that the Server refused. They stay on this Device until the person decides about them.
use super::changes::AccountScope;
use super::reseal::decrypt_overlay;
use super::shown_items::imported_overlays;
use super::vault_key::{unwrap_vault_key, VaultKeyMaterial};
use super::*;
use super::{create::prepare_create, import::prepare_import};
use crate::{replica::ItemOverlay, ImportItemDraft, UnsavedChange, UnsavedItem};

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
        refused.sort_by_key(|operation| operation.position);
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
                .any(|operation| operation.answers_for(&operation_id))
            {
                return Err(RuntimeError::new(
                    RuntimeErrorCode::InvariantViolation,
                    "this change still waits to be sent",
                ));
            }
            state
                .operations
                .retain(|_, operation| !operation.answers_for(&operation_id));
            Ok(())
        })
        .await?;
        Ok(RuntimeResponse::UnsavedChangeDismissed {
            account_id,
            operation_id,
        })
    }

    /// The refused change goes in the same step that accepts the new one, so its content is never in
    /// two places and never in none.
    pub(super) async fn save_unsaved_change(
        &self,
        account_id: AccountId,
        operation_id: String,
        vault_id: String,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let work = self
            .accept_work(
                &account_id,
                &cancellation,
                || {},
                |state, material, now| {
                    let refused = state
                        .operations
                        .values()
                        .find(|it| it.rejected.is_some() && it.answers_for(&operation_id))
                        .filter(|it| it.has_content() && !state.is_hidden(it))
                        .cloned()
                        .ok_or_else(|| {
                            RuntimeError::new(
                                RuntimeErrorCode::AuthorityMissing,
                                "there is no such change to save",
                            )
                        })?;
                    let drafts = refused_drafts(state, material, &refused)?;
                    let new = prepare_new_items(state, material, &vault_id, &drafts, now)?;
                    state.operations.remove(&refused.operation_id);
                    Ok(new)
                },
            )
            .await?;
        Ok(RuntimeResponse::ImportBatchAccepted {
            operation_id: work.operation_id,
            vault_id,
            item_ids: work.value,
            replica_revision: work.replica_revision,
        })
    }
}

/// Everything that the person wrote with this change.
fn refused_drafts(
    state: &AccountState,
    material: &VaultKeyMaterial,
    refused: &OperationRecord,
) -> Result<Vec<ImportItemDraft>, RuntimeError> {
    let key = vault_key_of(state, material, refused);
    overlays_of(state, refused)
        .into_iter()
        .map(|(item_id, overlay)| {
            let key = key.as_ref().map(|key| key.as_slice());
            Ok(ImportItemDraft {
                draft: decrypt_overlay(material, key, refused, &item_id, &overlay)?,
                favorite: overlay.favorite,
            })
        })
        .collect()
}

/// One Item is in the list at once, like any other new one. Several are an Import.
fn prepare_new_items(
    state: &AccountState,
    material: &VaultKeyMaterial,
    vault_id: &str,
    drafts: &[ImportItemDraft],
    now: &str,
) -> Result<(OperationRecord, Vec<String>), RuntimeError> {
    let [only] = drafts else {
        return prepare_import(state, material, vault_id, drafts, now);
    };
    let creation = prepare_create(state, material, vault_id, &only.draft, now)?;
    let item_ids = creation.target.item_id().map(str::to_owned);
    Ok((creation, item_ids.into_iter().collect()))
}

fn vault_key_of(
    state: &AccountState,
    material: &VaultKeyMaterial,
    operation: &OperationRecord,
) -> Option<Zeroizing<Vec<u8>>> {
    let vault = state.vault(operation.vault_id())?;
    let key = unwrap_vault_key(vault, &state.user_id, material);
    key.ok().map(Zeroizing::new)
}

fn overlays_of(state: &AccountState, operation: &OperationRecord) -> Vec<(String, ItemOverlay)> {
    match (operation.target.item_id(), &operation.overlay) {
        (Some(item_id), Some(overlay)) => vec![(item_id.to_owned(), overlay.clone())],
        _ => imported_overlays(operation, &state.user_id),
    }
}

fn unsaved_change(
    state: &AccountState,
    material: &VaultKeyMaterial,
    operation: &OperationRecord,
) -> UnsavedChange {
    let key = vault_key_of(state, material, operation);
    let overlays = overlays_of(state, operation);
    let item = |(item_id, overlay): (String, ItemOverlay)| {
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
        has_content: operation.has_content(),
        items: overlays.into_iter().map(item).collect(),
    }
}
