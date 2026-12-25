//! What Core remembers about an Account on this Device only, sealed under the master unlock key. A new
//! master password makes it unreadable, and then it starts again empty.
use super::vault_key::VaultKeyMaterial;
use super::*;
use bittery_crypto_core::{decrypt_with_aad, encrypt_with_aad, AadContext};
use serde::{de::DeserializeOwned, Serialize};

fn scope_of(state: &AccountState, kind: &str) -> AadContext {
    AadContext {
        vault_id: String::new(),
        entity_id: state.account_id.as_str().into(),
        entity_type: kind.into(),
        version: 1,
        user_id: state.user_id.clone(),
    }
}

pub(super) fn open<Notes: DeserializeOwned + Default>(
    state: &AccountState,
    keys: &VaultKeyMaterial,
    kind: &str,
    sealed: Option<&String>,
) -> Notes {
    let notes = sealed.and_then(|sealed| {
        let sealed = serde_json::from_str(sealed).ok()?;
        let key = keys.master_unlock_key.as_slice();
        let notes = decrypt_with_aad(&sealed, key, &scope_of(state, kind)).ok()?;
        serde_json::from_str(&Zeroizing::new(notes)).ok()
    });
    notes.unwrap_or_default()
}

pub(super) fn seal(
    state: &AccountState,
    keys: &VaultKeyMaterial,
    kind: &str,
    notes: &impl Serialize,
) -> Result<String, RuntimeError> {
    let seal = || {
        let notes = Zeroizing::new(serde_json::to_string(notes).ok()?);
        let key = keys.master_unlock_key.as_slice();
        let sealed = encrypt_with_aad(&notes, key, &scope_of(state, kind)).ok()?;
        serde_json::to_string(&sealed).ok()
    };
    seal().ok_or_else(|| RuntimeError::invariant("a note was not sealed"))
}
