//! What somebody is writing in a form, kept over a Lock. It is in memory only and ends with the process.
//!
//! Only the private key of the Account opens it. So nobody reads it while the Account is locked, Core
//! included.
use super::vault_key::{open_sealing_key, wrap_for_this_account};
use super::*;
use crate::{
    protocol::{DraftPlace, FormDraft},
    replica::SealedUnder,
    SecretString,
};
use bittery_crypto_core::{decrypt_with_aad, encrypt_with_aad, AadContext, EncryptedData};

/// More than a long note, and a file is never part of it.
const LONGEST: usize = 256 * 1024;

pub(super) struct KeptDraft {
    place: DraftPlace,
    vault_id: String,
    /// Where the Item was when somebody wrote this. Its content is in the form as well.
    came_from: Option<String>,
    sealed: EncryptedData,
    key: SealedUnder,
}

fn scope_of(state: &AccountState) -> AadContext {
    AadContext {
        vault_id: String::new(),
        entity_id: state.account_id.as_str().into(),
        entity_type: "form_draft".into(),
        version: 1,
        user_id: state.user_id.clone(),
    }
}

impl Runtime {
    pub(super) fn keep_draft(
        &self,
        session: &Session,
        place: DraftPlace,
        vault_id: String,
        content: &SecretString,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let account_id = &session.scope.account_id;
        let state = self.require_snapshot(account_id)?;
        let came_from = match &place {
            DraftPlace::Item { item_id } => {
                state.current_item(item_id).map(|(item, _)| item.vault_id)
            }
            DraftPlace::New { .. } => None,
        };
        let seal = || {
            let key = Zeroizing::new(bittery_crypto_core::generate_encryption_key());
            let sealed = encrypt_with_aad(content, key.as_slice(), &scope_of(&state)).ok()?;
            let encrypted_vault_key = wrap_for_this_account(key.as_slice(), &session.keys)?;
            Some(KeptDraft {
                place,
                vault_id,
                came_from,
                sealed,
                key: SealedUnder {
                    key_version: SealedUnder::A_KEY_OF_ITS_OWN,
                    encrypted_vault_key,
                },
            })
        };
        let kept = (content.len() <= LONGEST).then(seal).flatten();
        // The one before says something else by now, so it goes in any case.
        self.access().account(account_id).draft = kept;
        Ok(RuntimeResponse::Noted)
    }

    pub(super) fn read_draft(&self, session: &Session) -> Result<RuntimeResponse, RuntimeError> {
        let account_id = &session.scope.account_id;
        let state = self.require_snapshot(account_id)?;
        let mut access = self.access();
        let kept = &mut access.account(account_id).draft;
        let is_hidden = |kept: &mut KeptDraft| {
            !state.stays(&kept.vault_id) || kept.came_from.iter().any(|id| !state.stays(id))
        };
        // Nobody may learn on a journey what is in a Vault that stays at home.
        kept.take_if(is_hidden);
        let open = |kept: &KeptDraft| {
            let key = open_sealing_key(&kept.key, &session.keys).ok()?;
            let content = decrypt_with_aad(&kept.sealed, &key, &scope_of(&state)).ok()?;
            Some(FormDraft {
                place: kept.place.clone(),
                vault_id: kept.vault_id.clone(),
                content: content.into(),
            })
        };
        let draft = kept.as_ref().and_then(open);
        Ok(RuntimeResponse::DraftRead { draft })
    }

    pub(super) fn drop_draft(&self, session: &Session) -> RuntimeResponse {
        self.access().account(&session.scope.account_id).draft = None;
        RuntimeResponse::Noted
    }

    /// What was written there is saved now, or among what was not saved. Of a new Item only the host knows
    /// whether it was the one in the form.
    pub(super) fn end_draft(&self, account_id: &AccountId, saved: &DraftPlace) {
        let mut access = self.access();
        let draft = &mut access.account(account_id).draft;
        draft.take_if(|draft| draft.place == *saved);
    }
}
