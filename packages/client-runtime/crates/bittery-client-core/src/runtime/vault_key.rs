//! Existing Vault wrappers opened under one live Account key lifetime.

use crate::{
    account_keys::{is_owner_vault_key, open_owner_vault_key},
    replica::AuthorityVaultRecord,
    RuntimeError, RuntimeErrorCode,
};
use bittery_crypto_core::{decrypt_rsa_wrapped_key, EncryptedData};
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
    let encrypted_private_key: EncryptedData = serde_json::from_str(
        material
            .encrypted_private_key
            .as_deref()
            .ok_or_else(unavailable)?,
    )
    .map_err(|_| unavailable())?;
    decrypt_rsa_wrapped_key(
        &vault.encrypted_vault_key,
        &encrypted_private_key,
        &*material.master_unlock_key,
        None,
    )
    .map_err(|_| unavailable())
}

fn unavailable() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthenticationRequired,
        "Vault key could not be unwrapped",
    )
}
