//! Everything in some Vaults in the clear, for a file that the person keeps.
use super::item_content::{decrypt_item, SealedItem};
use super::shown_items::open_shown_change;
use super::*;
use crate::{protocol::DuplicateSourceGuard, ItemDraft, VaultExport, VaultExportItem};

impl Runtime {
    /// The Items as the list shows them, with everything that a list leaves out. One that cannot be
    /// opened ends the export, so nobody relies on a file that lacks something.
    pub(super) fn export_vaults(
        &self,
        session: &Session,
        vault_ids: &[String],
    ) -> Result<RuntimeResponse, RuntimeError> {
        let shown = session.shown();
        let state = shown.state.as_ref().ok_or_else(gone)?;
        let mut vaults = visible_vaults(state);
        vaults.retain(|vault| vault_ids.contains(&vault.vault_id));
        if vaults.len() != vault_ids.len() {
            return Err(gone());
        }
        // Whatever is opened is wiped when this ends early, and after the answer was handed over.
        let mut export = VaultExport {
            vaults,
            items: Vec::new(),
        };
        let selected = shown.items.iter().filter(|item| item.deleted_at.is_none());
        for item in selected.filter(|item| vault_ids.contains(&item.vault_id)) {
            export.items.push(VaultExportItem {
                item_id: item.item_id.clone(),
                vault_id: item.vault_id.clone(),
                data: open_whole(state, session, item)?,
                favorite: item.favorite,
                attachments: item.attachments.clone(),
                created_at: item.created_at.clone(),
                updated_at: item.updated_at.clone(),
            });
        }
        Ok(RuntimeResponse::VaultsExported { export })
    }
}

/// An Item of the list with everything that the list leaves out.
pub(super) fn open_whole(
    state: &AccountState,
    session: &Session,
    shown: &ItemProjection,
) -> Result<ItemDraft, RuntimeError> {
    let source = shown.duplicate_source_guard.as_ref();
    match source.map(|guard| &guard.source) {
        Some(DuplicateSourceGuard::AcceptedOverlay { operation_id }) => {
            open_shown_change(state, &session.keys, operation_id, &shown.item_id).ok_or_else(gone)
        }
        _ => {
            let item = state.item(&shown.item_id).ok_or_else(gone)?;
            let vault = state.vault(&item.vault_id).ok_or_else(gone)?;
            let sealed = SealedItem::from_authority(item);
            decrypt_item(
                &session.keys,
                &state.user_id,
                vault,
                &sealed,
                &item.category,
            )
        }
    }
}

fn gone() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthorityMissing,
        "a Vault or an Item of the export is not there any more",
    )
}
