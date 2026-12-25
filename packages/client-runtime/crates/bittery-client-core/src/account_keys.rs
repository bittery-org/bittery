//! Creates an Account's keys, and opens and seals existing ones for new credentials.
//!
//! The algorithms and formats belong to `bittery-crypto-core`. This module only decides what is sealed
//! under what.

use bittery_crypto_core::{
    current_kdf_profile, decrypt, decrypt_master_key, decrypt_vault_key_with_muk,
    derive_keys_from_master_key, derive_master_key, encrypt, encrypt_master_key,
    encrypt_vault_key_with_muk, generate_encryption_key, EncryptedData, KdfProfile,
    VaultKeyWrapContext, WrappedVaultKeyData,
};
use zeroize::Zeroizing;

use crate::{
    authentication::{srp_client, srp_private_key},
    server_contract::EncryptedVaultKeyRequest,
    RuntimeError, RuntimeErrorCode,
};

pub(crate) type MasterUnlockKey = Zeroizing<[u8; 32]>;

/// Everything that follows from a master password and a Secret Key. It has no `Debug`, because it owns
/// the master unlock key.
pub(crate) struct AccountCredentials {
    pub(crate) kdf_profile: KdfProfile,
    pub(crate) srp_salt: String,
    pub(crate) srp_verifier: String,
    pub(crate) master_unlock_key: MasterUnlockKey,
    master_key: Zeroizing<[u8; 32]>,
}

impl AccountCredentials {
    pub(crate) fn create(
        email: &str,
        master_password: &str,
        secret_key: &str,
    ) -> Result<Self, RuntimeError> {
        Self::with_profile(email, master_password, secret_key, current_kdf_profile())
    }

    pub(crate) fn with_profile(
        email: &str,
        master_password: &str,
        secret_key: &str,
        kdf_profile: KdfProfile,
    ) -> Result<Self, RuntimeError> {
        let master_key = account_master_key(email, master_password, secret_key, &kdf_profile)?;
        let keys = derive_keys_from_master_key(master_key.as_slice(), email)
            .map_err(|_| RuntimeError::invariant("Account keys could not be derived"))?;
        let srp = srp_client();
        let srp_salt = srp.generate_salt();
        let srp_verifier = srp_private_key(&srp, &srp_salt, &keys.auth_key)
            .and_then(|private_key| srp.derive_verifier(&private_key))
            .map_err(|_| RuntimeError::invariant("SRP verifier could not be derived"))?;
        Ok(Self {
            kdf_profile,
            srp_salt,
            srp_verifier,
            master_unlock_key: Zeroizing::new(keys.master_unlock_key),
            master_key,
        })
    }

    /// What the Server keeps for a recovery: the master key, sealed under the Recovery Key.
    pub(crate) fn seal_for_recovery(
        &self,
        recovery_key: &str,
        email: &str,
    ) -> Result<String, RuntimeError> {
        seal_master_key(&self.master_key, recovery_key, email)
    }
}

/// The same for the credentials that an Account already has.
pub(crate) fn seal_existing_for_recovery(
    email: &str,
    master_password: &str,
    secret_key: &str,
    kdf_profile: &KdfProfile,
    recovery_key: &str,
) -> Result<String, RuntimeError> {
    let master_key = account_master_key(email, master_password, secret_key, kdf_profile)?;
    seal_master_key(&master_key, recovery_key, email)
}

fn account_master_key(
    email: &str,
    master_password: &str,
    secret_key: &str,
    kdf_profile: &KdfProfile,
) -> Result<Zeroizing<[u8; 32]>, RuntimeError> {
    derive_master_key(master_password, secret_key, email, kdf_profile)
        .map(Zeroizing::new)
        .map_err(|_| RuntimeError::invariant("Account keys could not be derived"))
}

fn seal_master_key(
    master_key: &[u8; 32],
    recovery_key: &str,
    email: &str,
) -> Result<String, RuntimeError> {
    let encrypted = encrypt_master_key(master_key, recovery_key, email)
        .map_err(|_| RuntimeError::invariant("Master key could not be sealed"))?;
    write_envelope(&encrypted)
}

/// An Account's private key and owned Vault keys, sealed for a new master unlock key.
pub(crate) struct ResealedAccountKeys {
    pub(crate) encrypted_private_key: String,
    pub(crate) encrypted_vault_keys: Vec<EncryptedVaultKeyRequest>,
}

impl ResealedAccountKeys {
    /// A member's Vault key is sealed for their public key and stays as it is.
    pub(crate) fn create<'a>(
        user_id: &str,
        encrypted_private_key: &str,
        vault_keys: impl IntoIterator<Item = (&'a str, &'a str)>,
        old_master_unlock_key: &[u8; 32],
        new_master_unlock_key: &[u8; 32],
    ) -> Result<Self, RuntimeError> {
        let private_key = open_private_key(encrypted_private_key, old_master_unlock_key)?;
        let encrypted_vault_keys = vault_keys
            .into_iter()
            .filter(|(_, encrypted_vault_key)| is_owner_vault_key(encrypted_vault_key))
            .map(|(vault_id, encrypted_vault_key)| {
                let (encrypted_vault_key, context) = reseal_owner_vault_key(
                    encrypted_vault_key,
                    vault_id,
                    user_id,
                    old_master_unlock_key,
                    new_master_unlock_key,
                )?;
                Ok(EncryptedVaultKeyRequest {
                    vault_id: context.vault_id,
                    encrypted_vault_key,
                    // The Server refuses a key that was replaced since it was read.
                    vault_key_version: i32::try_from(context.key_version).map_err(|_| {
                        RuntimeError::invariant("a Vault key names an impossible version")
                    })?,
                })
            })
            .collect::<Result<_, RuntimeError>>()?;
        Ok(Self {
            encrypted_private_key: seal_private_key(&private_key, new_master_unlock_key)?,
            encrypted_vault_keys,
        })
    }
}

/// The key pair and the first Vault key of a new Account, sealed under its master unlock key.
pub(crate) struct NewAccountKeys {
    pub(crate) public_key: String,
    pub(crate) encrypted_private_key: String,
    pub(crate) encrypted_vault_key: String,
}

impl NewAccountKeys {
    pub(crate) fn create(
        user_id: &str,
        vault_id: &str,
        master_unlock_key: &[u8; 32],
    ) -> Result<Self, RuntimeError> {
        let pair = new_key_pair()?;
        let vault_key = Zeroizing::new(generate_encryption_key());
        Ok(Self {
            public_key: pair.public_key.clone(),
            encrypted_private_key: seal_private_key(&pair.private_key, master_unlock_key)?,
            encrypted_vault_key: encrypt_vault_key_with_muk(
                vault_key.as_slice(),
                master_unlock_key,
                &VaultKeyWrapContext::new(vault_id, user_id, 1),
            )
            .map_err(|_| RuntimeError::invariant("Vault key could not be sealed"))?,
        })
    }
}

#[cfg(not(test))]
fn new_key_pair() -> Result<bittery_crypto_core::RsaKeyPair, RuntimeError> {
    bittery_crypto_core::generate_rsa_key_pair()
        .map_err(|_| RuntimeError::invariant("Key pair could not be created"))
}

/// Creating 4096-bit keys takes many seconds without optimisation.
#[cfg(test)]
fn new_key_pair() -> Result<bittery_crypto_core::RsaKeyPair, RuntimeError> {
    Ok(crate::test_fixtures::rsa_identity().clone())
}

/// The master unlock key behind a Recovery Key. `None` means that this Recovery Key does not open the
/// Account.
pub(crate) fn open_with_recovery_key(
    encrypted_master_key: &str,
    recovery_key: &str,
    email: &str,
) -> Result<Option<MasterUnlockKey>, RuntimeError> {
    let encrypted = read_envelope(encrypted_master_key)?;
    let Ok(master_key) = decrypt_master_key(&encrypted, recovery_key, email).map(Zeroizing::new)
    else {
        return Ok(None);
    };
    let keys = derive_keys_from_master_key(master_key.as_slice(), email)
        .map_err(|_| RuntimeError::invariant("Account keys could not be derived"))?;
    Ok(Some(Zeroizing::new(keys.master_unlock_key)))
}

fn seal_private_key(
    private_key: &str,
    master_unlock_key: &[u8; 32],
) -> Result<String, RuntimeError> {
    let encrypted = encrypt(private_key, master_unlock_key)
        .map_err(|_| RuntimeError::invariant("Private key could not be sealed"))?;
    write_envelope(&encrypted)
}

pub(crate) fn open_private_key(
    encrypted_private_key: &str,
    master_unlock_key: &[u8; 32],
) -> Result<Zeroizing<String>, RuntimeError> {
    decrypt(&read_envelope(encrypted_private_key)?, master_unlock_key)
        .map(Zeroizing::new)
        .map_err(|_| RuntimeError::invariant("Private key could not be opened"))
}

/// An owner's Vault key is a JSON envelope. A member's is bare base64 for their public key, and does
/// not depend on the master unlock key.
pub(crate) fn is_owner_vault_key(encrypted_vault_key: &str) -> bool {
    encrypted_vault_key.trim_start().starts_with('{')
}

pub(crate) fn open_owner_vault_key(
    encrypted_vault_key: &str,
    vault_id: &str,
    user_id: &str,
    master_unlock_key: &[u8; 32],
) -> Result<(Zeroizing<Vec<u8>>, VaultKeyWrapContext), RuntimeError> {
    let wrapped: WrappedVaultKeyData = serde_json::from_str(encrypted_vault_key)
        .map_err(|_| RuntimeError::invariant("wrapped Vault key is invalid"))?;
    let expected = VaultKeyWrapContext::new(vault_id, user_id, wrapped.context.key_version);
    if wrapped.context != expected {
        return Err(RuntimeError::invariant(
            "wrapped Vault key context does not match",
        ));
    }
    let vault_key = decrypt_vault_key_with_muk(encrypted_vault_key, master_unlock_key, &expected)
        .map_err(|_| {
        RuntimeError::new(
            RuntimeErrorCode::AuthenticationRequired,
            "Vault key could not be unwrapped",
        )
    })?;
    Ok((Zeroizing::new(vault_key), expected))
}

/// Seals an owner's Vault key for a new master unlock key. The Vault, the User and the key version stay,
/// because the Vault is read with them. The context comes back with the key: it names that version.
fn reseal_owner_vault_key(
    encrypted_vault_key: &str,
    vault_id: &str,
    user_id: &str,
    old_master_unlock_key: &[u8; 32],
    new_master_unlock_key: &[u8; 32],
) -> Result<(String, VaultKeyWrapContext), RuntimeError> {
    let (vault_key, context) = open_owner_vault_key(
        encrypted_vault_key,
        vault_id,
        user_id,
        old_master_unlock_key,
    )?;
    let resealed = encrypt_vault_key_with_muk(&vault_key, new_master_unlock_key, &context)
        .map_err(|_| RuntimeError::invariant("Vault key could not be sealed"))?;
    Ok((resealed, context))
}

fn read_envelope(value: &str) -> Result<EncryptedData, RuntimeError> {
    serde_json::from_str(value).map_err(|_| RuntimeError::invariant("Encrypted key is malformed"))
}

fn write_envelope(value: &EncryptedData) -> Result<String, RuntimeError> {
    serde_json::to_string(value)
        .map_err(|_| RuntimeError::invariant("Encrypted key could not be written"))
}
