use super::item_content::{decrypt_item, SealedItem};
use super::*;
use crate::protocol::{DuplicateSourceGuard, ItemDuplicateGuard};
use crate::ItemDraft;

fn stale_duplicate_source() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::InvariantViolation,
        "the selected Duplicate source is stale or unavailable",
    )
}

impl Runtime {
    pub(super) async fn accept_duplicate_item(
        &self,
        account_id: AccountId,
        source_item_id: String,
        source_guard: ItemDuplicateGuard,
        title: String,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.accept_new_item(account_id, cancellation, |state, session| {
            let title = title.clone();
            Self::select_private_duplicate_source(
                state,
                session,
                &source_item_id,
                &source_guard,
                title,
            )
        })
        .await
    }

    /// The selection and the ciphertext still have to describe the same revision.
    fn select_private_duplicate_source(
        state: &AccountState,
        session: &Session,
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
        let is_shown = session.shown().items.iter().any(|item| {
            item.item_id == source_item_id && item.duplicate_source_guard.as_ref() == Some(guard)
        });
        let material = &session.keys;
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
