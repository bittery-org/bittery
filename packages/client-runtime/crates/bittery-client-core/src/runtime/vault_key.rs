//! Existing Vault wrappers opened under one live Account key lifetime.

use crate::{
    account_keys::{is_owner_vault_key, open_owner_vault_key, open_private_key},
    replica::{AccountState, AuthorityVaultRecord, SealedUnder},
    RuntimeError, RuntimeErrorCode,
};
use bittery_crypto_core::{
    decrypt_rsa_wrapped_key, encrypt_vault_key_for_member, rsa::rsa_public_key_from_private,
    EncryptedData,
};
use zeroize::Zeroizing;

pub(super) struct VaultKeyMaterial {
    pub(super) master_unlock_key: Zeroizing<[u8; 32]>,
    pub(super) encrypted_private_key: Option<String>,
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
        return Err(RuntimeError::new(
            RuntimeErrorCode::VaultKeyUnconfirmed,
            "the key of this Vault was replaced and nobody has confirmed the new one",
        ));
    }
    let key = unwrap_vault_key(vault, &state.user_id, material)?;
    Ok(SealingKey(Zeroizing::new(key)))
}

/// An owner wrapper names the version of its key, so an outdated one cannot pass for the current key.
/// The caller already holds current verified Vault authority for this Account incarnation.
pub(super) fn unwrap_vault_key(
    vault: &AuthorityVaultRecord,
    user_id: &str,
    material: &VaultKeyMaterial,
) -> Result<Vec<u8>, RuntimeError> {
    if is_owner_vault_key(&vault.encrypted_vault_key) {
        let (mut vault_key, context) = open_owner_vault_key(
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
        return Ok(std::mem::take(&mut *vault_key));
    }
    unwrap_for_this_account(&vault.encrypted_vault_key, material)
}

fn unwrap_for_this_account(
    wrapped: &str,
    material: &VaultKeyMaterial,
) -> Result<Vec<u8>, RuntimeError> {
    let encrypted_private_key: EncryptedData = serde_json::from_str(
        material
            .encrypted_private_key
            .as_deref()
            .ok_or_else(unavailable)?,
    )
    .map_err(|_| unavailable())?;
    decrypt_rsa_wrapped_key(
        wrapped,
        &encrypted_private_key,
        &*material.master_unlock_key,
        None,
    )
    .map_err(|_| unavailable())
}

/// The current Vault key as accepted work keeps it: wrapped for this Account's own public key, in
/// the format of a Member. A Member already has it like that.
///
/// `None` when the private key of this Account does not open. Its work is accepted all the same and
/// only cannot be sealed again.
pub(super) fn wrap_sealing_key(
    vault: &AuthorityVaultRecord,
    vault_key: &SealingKey,
    material: &VaultKeyMaterial,
) -> Option<SealedUnder> {
    let encrypted_vault_key = if is_owner_vault_key(&vault.encrypted_vault_key) {
        wrap_for_this_account(vault_key, material)?
    } else {
        vault.encrypted_vault_key.clone()
    };
    Some(SealedUnder {
        key_version: vault.key_version,
        encrypted_vault_key,
    })
}

pub(super) fn wrap_for_this_account(
    vault_key: &[u8],
    material: &VaultKeyMaterial,
) -> Option<String> {
    let private_key = open_private_key(
        material.encrypted_private_key.as_deref()?,
        &material.master_unlock_key,
    )
    .ok()?;
    let public_key = rsa_public_key_from_private(&private_key).ok()?;
    encrypt_vault_key_for_member(vault_key, &public_key).ok()
}

pub(super) fn open_sealing_key(
    sealed_under: &SealedUnder,
    material: &VaultKeyMaterial,
) -> Result<Zeroizing<Vec<u8>>, RuntimeError> {
    unwrap_for_this_account(&sealed_under.encrypted_vault_key, material).map(Zeroizing::new)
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
