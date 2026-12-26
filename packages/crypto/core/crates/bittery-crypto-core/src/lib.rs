//! Bittery Crypto Core
//!
//! Core cryptographic primitives for the Bittery password manager.
//! Implements zero-knowledge authentication and end-to-end encryption.

use rand::rand_core::UnwrapErr;
use rand::rngs::SysRng;

pub mod account_handover;
pub mod attachment_blob;
#[cfg(feature = "bitwarden-import")]
pub mod bitwarden_export;
pub mod encryption;
pub mod error;
#[cfg(test)]
mod format_vectors;
mod identity;
pub mod kdf_policy;
pub mod key_derivation;
pub mod key_rotation;
pub mod passkey;
pub mod recovery;
pub mod secret_key;
pub mod sharing_key;
pub mod srp6a;
pub mod totp;
pub mod unlock_handover;
pub mod uuid;

pub use account_handover::{open_account, seal_account};
pub use encryption::{
    decrypt, decrypt_with_aad, encrypt, encrypt_with_aad, generate_encryption_key, AadContext,
    EncryptedData,
};
pub use error::CryptoError;
pub use identity::{is_same_password, normalize_email};
pub use kdf_policy::{
    current_kdf_profile, is_current_kdf_profile, maximum_iterations, minimum_iterations,
    validate_kdf_profile, KdfProfile,
};
pub use key_derivation::{
    derive_keys, derive_keys_from_master_key, derive_master_key, DerivedKeys,
};
pub use key_rotation::{
    decrypt_vault_key_for_member, decrypt_vault_key_with_muk, encrypt_vault_key_for_member,
    encrypt_vault_key_with_muk, is_muk_wrapped_vault_key, re_encrypt_item, rewrap_attachment_key,
    ItemData, ReEncryptedItem, VaultKeyWrapContext, WrappedVaultKeyData,
    VAULT_KEY_WRAP_ENTITY_TYPE, VAULT_KEY_WRAP_PURPOSE,
};
pub use passkey::{
    build_attestation_object, build_authenticator_data, build_passkey_attestation_object,
    generate_credential_id, generate_passkey_keypair, sign_assertion, sign_passkey_assertion,
    AttestedCredentialData, PasskeyAssertion, PasskeyAttestation, PasskeyKeypair, FLAG_AT, FLAG_BE,
    FLAG_BS, FLAG_UP, FLAG_UV, PASSKEY_AAGUID,
};
pub use recovery::{
    decrypt_master_key, derive_recovery_encryption_key, derive_recovery_key_proof,
    encrypt_master_key, generate_recovery_key, validate_recovery_key,
};
pub use secret_key::{generate_secret_key, get_secret_key_hint, validate_secret_key};
pub use sharing_key::{
    generate_sharing_key_pair, is_public_key, is_wrapped_key, public_key_fingerprint,
    public_key_from_private, SharingKeyPair,
};
pub use srp6a::{SrpClient, SrpServer};
pub use totp::generate_totp_at;
pub use unlock_handover::{open_unlock_key, seal_unlock_key, Handover, HandoverKey};
pub use uuid::generate_uuid;

/// The system CSPRNG used by every randomised primitive in this crate.
///
/// `rand` 0.10 renamed `OsRng` to `SysRng` and moved it behind the fallible
/// [`rand::rand_core::TryRng`] trait, whereas `rand` 0.8's `OsRng` implemented
/// the infallible `RngCore` and panicked internally when the OS entropy source
/// failed. Wrapping it in [`UnwrapErr`] preserves that behaviour exactly: a
/// failure of the operating system RNG panics instead of silently yielding weak
/// or empty key material.
///
/// This must always be the OS entropy source. Never substitute a seeded or
/// userspace PRNG (`StdRng`, `SmallRng`, `rand::rng()`, ...) here.
pub(crate) fn system_rng() -> UnwrapErr<SysRng> {
    UnwrapErr(SysRng)
}
