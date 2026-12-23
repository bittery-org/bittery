//! Existing Vault wrappers opened under one live Account key lifetime.

use crate::{
    replica::{AuthorityVaultRecord, SealedUnder},
    RuntimeError, RuntimeErrorCode,
};
use bittery_crypto_core::{
    decrypt, decrypt_rsa_wrapped_key, decrypt_vault_key_with_muk, encrypt_vault_key_for_member,
    rsa::rsa_public_key_from_private, EncryptedData, WrappedVaultKeyData,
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

/// RSA member wrappers are bare base64; owner wrappers are JSON with authenticated context. That
/// context names the version of the key, so an outdated one cannot pass for the current key.
/// The caller already holds current verified Vault authority for this Account incarnation.
pub(super) fn unwrap_vault_key(
    vault: &AuthorityVaultRecord,
    user_id: &str,
    material: &VaultKeyMaterial,
) -> Result<Vec<u8>, RuntimeError> {
    if is_owner_wrapped(vault) {
        let wrapped: WrappedVaultKeyData = serde_json::from_str(&vault.encrypted_vault_key)
            .map_err(|_| invalid("wrapped Vault key is invalid"))?;
        if wrapped.context.vault_id != vault.id || wrapped.context.user_id != user_id {
            return Err(invalid("wrapped Vault key context does not match"));
        }
        if i32::try_from(wrapped.context.key_version) != Ok(vault.key_version) {
            return Err(invalid("wrapped Vault key belongs to another version"));
        }
        return decrypt_vault_key_with_muk(
            &vault.encrypted_vault_key,
            &*material.master_unlock_key,
            &wrapped.context,
        )
        .map_err(|_| unavailable());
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

/// Whether the wrapped key is authenticated by the master unlock key of this Account.
pub(super) fn is_owner_wrapped(vault: &AuthorityVaultRecord) -> bool {
    vault.encrypted_vault_key.trim_start().starts_with('{')
}

/// The current Vault key as accepted work keeps it: wrapped for this Account's own public key, in
/// the format of a Member. A Member already has it like that.
///
/// `None` when the private key of this Account does not open. Its work is accepted all the same and
/// only cannot be sealed again.
pub(super) fn wrap_sealing_key(
    vault: &AuthorityVaultRecord,
    vault_key: &[u8],
    material: &VaultKeyMaterial,
) -> Option<SealedUnder> {
    let encrypted_vault_key = if is_owner_wrapped(vault) {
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
    let encrypted_private_key: EncryptedData =
        serde_json::from_str(material.encrypted_private_key.as_deref()?).ok()?;
    let private_key =
        Zeroizing::new(decrypt(&encrypted_private_key, &*material.master_unlock_key).ok()?);
    let public_key = rsa_public_key_from_private(&private_key).ok()?;
    encrypt_vault_key_for_member(vault_key, &public_key).ok()
}

pub(super) fn open_sealing_key(
    sealed_under: &SealedUnder,
    material: &VaultKeyMaterial,
) -> Result<Zeroizing<Vec<u8>>, RuntimeError> {
    unwrap_for_this_account(&sealed_under.encrypted_vault_key, material).map(Zeroizing::new)
}

fn invalid(message: &str) -> RuntimeError {
    RuntimeError::new(RuntimeErrorCode::InvariantViolation, message)
}

fn unavailable() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthenticationRequired,
        "Vault key could not be unwrapped",
    )
}
