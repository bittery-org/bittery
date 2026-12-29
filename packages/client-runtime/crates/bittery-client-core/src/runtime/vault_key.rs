//! Existing Vault wrappers opened under one live Account key lifetime.

use crate::{
    account_keys::{is_owner_vault_key, open_owner_vault_key, open_private_key},
    replica::{AccountState, AuthorityVaultRecord, SealedUnder},
    RuntimeError, RuntimeErrorCode,
};
use bittery_crypto_core::{
    decrypt_vault_key_for_member, encrypt_vault_key_for_member, public_key_from_private,
    VaultKeyWrapContext,
};
use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard},
};
use subtle::ConstantTimeEq;
use zeroize::Zeroizing;

/// What opens an Account, and the Vault keys that were opened with it. It is never copied.
pub(super) struct VaultKeyMaterial {
    pub(super) master_unlock_key: Zeroizing<[u8; 32]>,
    pub(super) encrypted_private_key: String,
    /// Every view and every Item asks for the key of its Vault again, so each is opened once.
    opened: Mutex<OpenedKeys>,
}

/// By Vault, version and wrapped key.
type OpenedKeys = HashMap<(String, i32, String), Zeroizing<Vec<u8>>>;

impl VaultKeyMaterial {
    pub(super) fn new(
        master_unlock_key: Zeroizing<[u8; 32]>,
        encrypted_private_key: String,
    ) -> Self {
        Self {
            master_unlock_key,
            encrypted_private_key,
            opened: Mutex::default(),
        }
    }

    pub(super) fn is_same(&self, other: &Self) -> bool {
        self.encrypted_private_key == other.encrypted_private_key
            && bool::from(self.master_unlock_key.ct_eq(&*other.master_unlock_key))
    }

    /// Forgets the opened key of every Vault that is gone or has another one by now.
    pub(super) fn keep_only(&self, state: &AccountState) {
        self.opened().retain(|(vault_id, _, wrapped), _| {
            let vault = state.vault(vault_id);
            vault.is_some_and(|vault| vault.encrypted_vault_key == *wrapped)
        });
    }

    #[cfg(test)]
    pub(super) fn holds(&self, vault_id: &str) -> bool {
        self.opened().keys().any(|(opened, ..)| opened == vault_id)
    }

    fn opened(&self) -> MutexGuard<'_, OpenedKeys> {
        self.opened.lock().expect("opened Vault keys lock poisoned")
    }
}

impl std::ops::Deref for VaultKeyMaterial {
    type Target = [u8; 32];
    fn deref(&self) -> &Self::Target {
        &self.master_unlock_key
    }
}

/// A Vault key that something may be sealed or shared under. Only `sealing_key` makes one.
pub(super) struct SealingKey(Zeroizing<Vec<u8>>);

impl std::ops::Deref for SealingKey {
    type Target = [u8];
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

/// The key of a Vault for everything that is written or shared. Reading uses `unwrap_vault_key`.
///
/// A Member gets the wrapped key from the Server as it is. So Core refuses one that replaced the key
/// this Device knew, until `confirmed_keys` or the person has confirmed it.
pub(super) fn sealing_key(
    state: &AccountState,
    vault: &AuthorityVaultRecord,
    material: &VaultKeyMaterial,
) -> Result<SealingKey, RuntimeError> {
    if !state.is_key_confirmed(vault) {
        return Err(unconfirmed());
    }
    unwrap_vault_key(vault, &state.user_id, material).map(SealingKey)
}

/// An owner wrapper names the version of its key, so an outdated one cannot pass for the current key.
/// The caller already holds current verified Vault authority for this Account incarnation.
pub(super) fn unwrap_vault_key(
    vault: &AuthorityVaultRecord,
    user_id: &str,
    material: &VaultKeyMaterial,
) -> Result<Zeroizing<Vec<u8>>, RuntimeError> {
    let wrapped = (
        vault.id.clone(),
        vault.key_version,
        vault.encrypted_vault_key.clone(),
    );
    if let Some(key) = material.opened().get(&wrapped) {
        return Ok(key.clone());
    }
    let key = open_vault_key(vault, user_id, material)?;
    material.opened().insert(wrapped, key.clone());
    Ok(key)
}

fn open_vault_key(
    vault: &AuthorityVaultRecord,
    user_id: &str,
    material: &VaultKeyMaterial,
) -> Result<Zeroizing<Vec<u8>>, RuntimeError> {
    if is_owner_vault_key(&vault.encrypted_vault_key) {
        let (vault_key, context) = open_owner_vault_key(
            &vault.encrypted_vault_key,
            &vault.id,
            user_id,
            &material.master_unlock_key,
        )?;
        if i32::try_from(context.key_version) != Ok(vault.key_version) {
            return Err(RuntimeError::new(
                RuntimeErrorCode::InvariantViolation,
                "wrapped Vault key belongs to another version",
            ));
        }
        return Ok(vault_key);
    }
    let of = (vault.id.as_str(), user_id, vault.key_version);
    unwrap_for_this_account(&vault.encrypted_vault_key, of, material)
}

/// A Vault, this User and the version of the key. A wrapped key opens for nothing else.
type KeyOf<'a> = (&'a str, &'a str, i32);

const NO_VAULT: &str = "";

fn context((vault_id, user_id, key_version): KeyOf<'_>) -> Option<VaultKeyWrapContext> {
    let key_version = u64::try_from(key_version).ok()?;
    Some(VaultKeyWrapContext::new(vault_id, user_id, key_version))
}

fn unwrap_for_this_account(
    wrapped: &str,
    of: KeyOf<'_>,
    material: &VaultKeyMaterial,
) -> Result<Zeroizing<Vec<u8>>, RuntimeError> {
    let private_key =
        open_private_key(&material.encrypted_private_key, &material.master_unlock_key)
            .map_err(|_| unavailable())?;
    let context = context(of).ok_or_else(unavailable)?;
    let key = decrypt_vault_key_for_member(wrapped, &private_key, &context);
    let key = key.map_err(|_| unavailable())?;
    Ok(Zeroizing::new(key.to_vec()))
}

/// The current Vault key as accepted work keeps it: wrapped for this Account's own public key, in
/// the format of a Member. A Member already has it like that.
///
/// `None` when the private key of this Account does not open. Its work is accepted all the same and
/// only cannot be sealed again.
pub(super) fn wrap_sealing_key(
    vault: &AuthorityVaultRecord,
    user_id: &str,
    vault_key: &SealingKey,
    material: &VaultKeyMaterial,
) -> Option<SealedUnder> {
    seal_for_this_account(vault, user_id, vault_key, material)
}

/// The same for content that is here already, whatever this Device thinks of its key.
pub(super) fn seal_for_this_account(
    vault: &AuthorityVaultRecord,
    user_id: &str,
    vault_key: &[u8],
    material: &VaultKeyMaterial,
) -> Option<SealedUnder> {
    if is_owner_vault_key(&vault.encrypted_vault_key) {
        return wrap_for_this_account(vault_key, (&vault.id, user_id, vault.key_version), material);
    }
    Some(SealedUnder {
        key_version: vault.key_version,
        encrypted_vault_key: vault.encrypted_vault_key.clone(),
    })
}

/// A key that belongs to no Vault, like that of a draft.
pub(super) fn wrap_key_of_its_own(
    key: &[u8],
    user_id: &str,
    material: &VaultKeyMaterial,
) -> Option<SealedUnder> {
    wrap_for_this_account(
        key,
        (NO_VAULT, user_id, SealedUnder::A_KEY_OF_ITS_OWN),
        material,
    )
}

pub(super) fn wrap_for_this_account(
    key: &[u8],
    of: KeyOf<'_>,
    material: &VaultKeyMaterial,
) -> Option<SealedUnder> {
    let private_key =
        open_private_key(&material.encrypted_private_key, &material.master_unlock_key).ok()?;
    let public_key = public_key_from_private(&private_key).ok()?;
    Some(SealedUnder {
        key_version: of.2,
        encrypted_vault_key: encrypt_vault_key_for_member(key, &public_key, &context(of)?).ok()?,
    })
}

/// `vault_id` is the Vault of the content. A key of its own is not bound to it.
pub(super) fn open_sealing_key(
    sealed_under: &SealedUnder,
    vault_id: &str,
    user_id: &str,
    material: &VaultKeyMaterial,
) -> Result<Zeroizing<Vec<u8>>, RuntimeError> {
    let vault_id = match sealed_under.key_version {
        SealedUnder::A_KEY_OF_ITS_OWN => NO_VAULT,
        _ => vault_id,
    };
    let of = (vault_id, user_id, sealed_under.key_version);
    unwrap_for_this_account(&sealed_under.encrypted_vault_key, of, material)
}

pub(super) fn unconfirmed() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::VaultKeyUnconfirmed,
        "the key of this Vault was replaced and nobody has confirmed the new one",
    )
}

/// The Server already has another wrapped key than this Device.
pub(super) fn outdated_here() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::VaultKeySuperseded,
        "The Vault key on this Device is not current",
    )
}

fn unavailable() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthenticationRequired,
        "Vault key could not be unwrapped",
    )
}
