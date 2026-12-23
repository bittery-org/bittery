use super::create::ExistingItemIntent;
use super::item_content::{decrypt_item, SealedItem};
use super::vault_key::VaultKeyMaterial;
use super::*;
use crate::protocol::{DuplicateSourceGuard, ItemDuplicateGuard, ItemEditGuard};
use crate::ItemDraft;

fn stale_duplicate_source() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::InvariantViolation,
        "the selected Duplicate source is stale or unavailable",
    )
}

/// The public credential identity selected for one semantic removal.
pub(super) struct PasskeyRemovalSelection {
    pub rp_id: String,
    pub credential_id: String,
    pub public_key_fingerprint: String,
}

impl Runtime {
    pub(super) async fn accept_remove_passkey(
        &self,
        account_id: AccountId,
        item_id: String,
        guard: ItemEditGuard,
        selection: PasskeyRemovalSelection,
        cancellation: RequestCancellation,
        accepted: impl FnOnce(),
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.accept_existing_item_operation(
            account_id,
            item_id,
            ExistingItemIntent::RemovePasskey {
                guard,
                rp_id: selection.rp_id,
                credential_id: selection.credential_id,
                public_key_fingerprint: selection.public_key_fingerprint,
            },
            cancellation,
            accepted,
        )
        .await
    }

    pub(super) async fn accept_duplicate_item(
        &self,
        account_id: AccountId,
        source_item_id: String,
        source_guard: ItemDuplicateGuard,
        title: String,
        cancellation: RequestCancellation,
        accepted: impl FnOnce(),
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.accept_new_item(account_id, cancellation, accepted, |state, material| {
            let title = title.clone();
            self.select_private_duplicate_source(
                state,
                material,
                &source_item_id,
                &source_guard,
                title,
            )
        })
        .await
    }

    /// The selection and the ciphertext still have to describe the same revision.
    fn select_private_duplicate_source(
        &self,
        state: &AccountState,
        material: &VaultKeyMaterial,
        source_item_id: &str,
        guard: &ItemDuplicateGuard,
        title: String,
    ) -> Result<(String, ItemDraft), RuntimeError> {
        if guard.account_id != state.account_id
            || guard.incarnation_id != state.incarnation
            || guard.lock_epoch != state.lock_epoch
            || guard.replica_revision != state.revision
            || guard.source_item_id != source_item_id
        {
            return Err(stale_duplicate_source());
        }
        // Only an Item in the list has such a guard, and it has to be there still.
        let is_shown = self
            .unlocked_items
            .lock()
            .expect("unlocked projection lock poisoned")
            .get(&state.account_id)
            .is_some_and(|shown| {
                shown.items.iter().any(|item| {
                    item.item_id == source_item_id
                        && item.duplicate_source_guard.as_ref() == Some(guard)
                })
            });
        let vault = state
            .vault(&guard.vault_id)
            .filter(|_| is_shown)
            .ok_or_else(stale_duplicate_source)?;
        let mut draft = match &guard.source {
            DuplicateSourceGuard::Authoritative { item_version } => {
                let source = state
                    .item(source_item_id)
                    .filter(|item| item.vault_id == guard.vault_id && item.version == *item_version)
                    .ok_or_else(stale_duplicate_source)?;
                decrypt_item(
                    material,
                    &state.user_id,
                    vault,
                    &SealedItem::from_authority(source),
                    &source.category,
                )?
            }
            DuplicateSourceGuard::AcceptedOverlay { operation_id } => {
                super::shown_items::open_shown_change(state, material, operation_id, source_item_id)
                    .ok_or_else(stale_duplicate_source)?
            }
        };
        match &mut draft {
            ItemDraft::Login(data) => data.title = title,
            ItemDraft::SecureNote(data) => data.title = title,
            ItemDraft::CreditCard(data) => data.title = title,
            ItemDraft::Identity(data) => data.title = title,
            ItemDraft::Authenticator(data) => data.title = title,
        }
        Ok((guard.vault_id.clone(), draft))
    }
}
