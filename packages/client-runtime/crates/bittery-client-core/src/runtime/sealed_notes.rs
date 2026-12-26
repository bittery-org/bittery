//! What Core remembers about an Account on this Device only, sealed under the master unlock key. A new
//! master password makes it unreadable, and then it starts again empty.
use super::vault_key::VaultKeyMaterial;
use super::*;
use crate::wire::secret_json;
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
    sealed
        .and_then(|sealed| open_as(&scope_of(state, kind), &keys.master_unlock_key, sealed))
        .unwrap_or_default()
}

pub(super) fn seal(
    state: &AccountState,
    keys: &VaultKeyMaterial,
    kind: &str,
    notes: &impl Serialize,
) -> Result<String, RuntimeError> {
    seal_as(&scope_of(state, kind), &keys.master_unlock_key, notes)
}

/// For what does not belong to the whole Account.
pub(super) fn open_as<Notes: DeserializeOwned>(
    scope: &AadContext,
    master_unlock_key: &[u8; 32],
    sealed: &str,
) -> Option<Notes> {
    let sealed = serde_json::from_str(sealed).ok()?;
    let notes = Zeroizing::new(decrypt_with_aad(&sealed, master_unlock_key, scope).ok()?);
    serde_json::from_str(&notes).ok()
}

pub(super) fn seal_as(
    scope: &AadContext,
    master_unlock_key: &[u8; 32],
    notes: &impl Serialize,
) -> Result<String, RuntimeError> {
    let seal = || {
        let notes = Zeroizing::new(secret_json(notes).ok()?);
        let sealed = encrypt_with_aad(&notes, master_unlock_key, scope).ok()?;
        serde_json::to_string(&sealed).ok()
    };
    seal().ok_or_else(|| RuntimeError::invariant("a note was not sealed"))
}
