//! Key Derivation Functions
//!
//! Derives authentication and encryption keys from Account Password + Secret Key
//! using Argon2id for initial derivation and HKDF to split into two keys.

use argon2::{Algorithm, Argon2, Block, Params, Version};
use hkdf::Hkdf;
use sha2::{Digest, Sha256};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

use crate::error::CryptoError;
use crate::identity::{normalize_email, normalize_password};
use crate::kdf_policy::{validate_kdf_profile, KdfProfile};

/// Key length in bytes (256 bits)
const KEY_LENGTH: usize = 32;

/// Argon2 wants a salt of at least eight bytes, and an email address can be shorter. So its hash is the salt.
const SALT_LABEL: &[u8] = b"bittery-kdf-salt-v2\0";

/// Info string for auth key derivation via HKDF
const AUTH_KEY_INFO: &[u8] = b"bittery-auth-key";

/// Info string for master unlock key derivation via HKDF
const UNLOCK_KEY_INFO: &[u8] = b"bittery-unlock-key";

/// Derived keys from password and secret key
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct DerivedKeys {
    /// Authentication key for SRP protocol
    pub auth_key: [u8; KEY_LENGTH],
    /// Master unlock key for encrypting vault keys
    pub master_unlock_key: [u8; KEY_LENGTH],
}

impl std::fmt::Debug for DerivedKeys {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("DerivedKeys([redacted])")
    }
}

/// Derive authentication and master unlock keys from password + secret key
///
/// # Arguments
/// * `account_password` - User's account password
/// * `secret_key` - User's secret key (A3-XXXXXX format)
/// * `email` - User's email (used as salt)
/// * `profile` - KDF algorithm and its number of iterations
///
/// # Returns
/// `DerivedKeys` containing auth_key and master_unlock_key
///
/// # Algorithm
/// 1. Bring the password into one spelling, and combine with length prefixes to avoid concatenation
///    collisions
/// 2. Argon2id with the memory and iterations of the profile, and a hash of the normalized email as salt
/// 3. HKDF(SHA-256) with different info strings for each key
pub fn derive_keys(
    account_password: &str,
    secret_key: &str,
    email: &str,
    profile: &KdfProfile,
) -> Result<DerivedKeys, CryptoError> {
    let master_key = Zeroizing::new(derive_master_key(
        account_password,
        secret_key,
        email,
        profile,
    )?);
    derive_keys_from_master_key(master_key.as_slice(), email)
}

/// Derive the intermediate 32-byte master key from password + secret key
///
/// Every way to use a master password comes through here, so this is the one place that brings it into
/// one spelling. This is the slow step before HKDF splits the keys. The caller names the profile, and
/// `kdf_policy` says which ones there are.
pub fn derive_master_key(
    account_password: &str,
    secret_key: &str,
    email: &str,
    profile: &KdfProfile,
) -> Result<[u8; KEY_LENGTH], CryptoError> {
    validate_kdf_profile(profile, None)?;

    // Combine with length prefixes: [len(password)][password][len(secret)][secret]
    let account_password = normalize_password(account_password);
    let password_bytes = account_password.as_bytes();
    let secret_bytes = secret_key.as_bytes();
    let password_len = u32::try_from(password_bytes.len())
        .map_err(|_| CryptoError::InvalidInput("Password too long".to_string()))?;
    let secret_len = u32::try_from(secret_bytes.len())
        .map_err(|_| CryptoError::InvalidInput("Secret key too long".to_string()))?;

    let mut combined = Zeroizing::new(Vec::with_capacity(
        8 + password_bytes.len() + secret_bytes.len(),
    ));
    combined.extend_from_slice(&password_len.to_be_bytes());
    combined.extend_from_slice(password_bytes);
    combined.extend_from_slice(&secret_len.to_be_bytes());
    combined.extend_from_slice(secret_bytes);

    let salt = Sha256::new_with_prefix(SALT_LABEL).chain_update(normalize_email(email));
    let failed = |error: argon2::Error| CryptoError::KeyDerivation(error.to_string());
    let params = Params::new(
        profile.memory_kib,
        profile.iterations,
        profile.parallelism,
        Some(KEY_LENGTH),
    )
    .map_err(failed)?;
    // A phone may have no room for this. That is a failure to tell and no reason to end the app.
    let mut memory = Zeroizing::new(Vec::new());
    memory
        .try_reserve_exact(params.block_count())
        .map_err(|_| CryptoError::KeyDerivation("not enough memory".to_string()))?;
    memory.resize(params.block_count(), Block::default());
    let mut master_key = [0u8; KEY_LENGTH];
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into_with_memory(
            &combined,
            &salt.finalize(),
            &mut master_key,
            memory.as_mut_slice(),
        )
        .map_err(failed)?;
    Ok(master_key)
}

/// Split a raw master key into auth key + master unlock key
///
/// This is the HKDF step used by the login/signup flows.
pub fn derive_keys_from_master_key(
    master_key: &[u8],
    email: &str,
) -> Result<DerivedKeys, CryptoError> {
    if master_key.len() != KEY_LENGTH {
        return Err(CryptoError::InvalidKeyLength {
            expected: KEY_LENGTH,
            actual: master_key.len(),
        });
    }

    // Split master key into auth key and master unlock key using HKDF
    let hkdf = Hkdf::<Sha256>::new(Some(normalize_email(email).as_bytes()), master_key);
    let mut keys = DerivedKeys {
        auth_key: [0u8; KEY_LENGTH],
        master_unlock_key: [0u8; KEY_LENGTH],
    };
    hkdf.expand(AUTH_KEY_INFO, &mut keys.auth_key)
        .and_then(|()| hkdf.expand(UNLOCK_KEY_INFO, &mut keys.master_unlock_key))
        .map_err(|error| CryptoError::KeyDerivation(error.to_string()))?;
    Ok(keys)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kdf_policy::current_kdf_profile;
    use crate::srp6a::{Ephemeral, Session};

    #[test]
    fn nothing_secret_is_in_the_debug_output() {
        let keys = DerivedKeys {
            auth_key: [211; KEY_LENGTH],
            master_unlock_key: [212; KEY_LENGTH],
        };
        let ephemeral = Ephemeral {
            public: "public-value".into(),
            secret: "secret-value".into(),
        };
        let session = Session {
            key: "secret-value".into(),
            proof: "proof-value".into(),
        };
        let shown = format!("{keys:?} {ephemeral:?} {session:?}");
        for secret in ["211", "212", "value"] {
            assert!(!shown.contains(secret), "{shown}");
        }
    }

    fn profile(memory_kib: u32, iterations: u32) -> KdfProfile {
        KdfProfile {
            memory_kib,
            iterations,
            ..current_kdf_profile()
        }
    }

    #[test]
    fn test_derive_keys_deterministic() {
        let password = "test_password";
        let secret_key = "A3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2";
        let email = "test@example.com";

        let keys1 = derive_keys(password, secret_key, email, &current_kdf_profile()).unwrap();
        let keys2 = derive_keys(password, secret_key, email, &current_kdf_profile()).unwrap();

        assert_eq!(keys1.auth_key, keys2.auth_key);
        assert_eq!(keys1.master_unlock_key, keys2.master_unlock_key);
    }

    /// Calculated with `crypto.argon2Sync` and `crypto.hkdfSync` of Node 24 from `docs/kdf-policy.md`.
    #[test]
    fn the_current_profile_matches_a_fixed_vector() {
        use base64::{engine::general_purpose::STANDARD, Engine};

        let keys = derive_keys(
            "testPassword123!",
            "A3-XXXXX-XXXXX-XXXXX-XXXXX-XXXXX-XXXXX",
            "test@example.com",
            &current_kdf_profile(),
        )
        .unwrap();

        assert_eq!(
            STANDARD.encode(keys.auth_key),
            "eK72GIhy+AkdpPMl5ecTKlvYSedpJCpWBhj6yWD/AH0="
        );
        assert_eq!(
            STANDARD.encode(keys.master_unlock_key),
            "gYuoT3pgfPXI+YtaUIS+ZXCZO73ki5M1eezKsRQG9jU="
        );
    }

    /// Calculated in the same way.
    #[test]
    fn both_spellings_of_a_password_give_the_same_fixed_keys() {
        use base64::{engine::general_purpose::STANDARD, Engine};

        for password in [
            " Gr\u{fc}\u{df}e aus K\u{f6}ln \u{c5} fi 12 ",
            " Gru\u{308}\u{df}e aus Ko\u{308}ln \u{212b} \u{fb01} \u{ff11}\u{ff12} ",
        ] {
            let keys = derive_keys(
                password,
                "A3-XXXXX-XXXXX-XXXXX-XXXXX-XXXXX-XXXXX",
                "test@example.com",
                &current_kdf_profile(),
            )
            .unwrap();
            assert_eq!(
                STANDARD.encode(keys.auth_key),
                "Jib8QLhu5n6z1BT3sNKYBcbC6jdhFiRlRakdHV92pXU=",
                "{password:?}"
            );
            assert_eq!(
                STANDARD.encode(keys.master_unlock_key),
                "gk8qCYQ99cfaxJDsreA/b1j/ee1S08Vh/Idq5s3qBb0=",
                "{password:?}"
            );
        }
    }

    #[test]
    fn test_derive_keys_different_inputs_different_outputs() {
        let password = "test_password";
        let secret_key = "A3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2";
        let email = "test@example.com";

        let keys1 = derive_keys(password, secret_key, email, &current_kdf_profile()).unwrap();
        let keys2 = derive_keys(
            "different_password",
            secret_key,
            email,
            &current_kdf_profile(),
        )
        .unwrap();

        assert_ne!(keys1.auth_key, keys2.auth_key);
        assert_ne!(keys1.master_unlock_key, keys2.master_unlock_key);
    }

    #[test]
    fn another_profile_gives_other_keys() {
        let password = "test_password";
        let secret_key = "A3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2";
        let email = "test@example.com";

        let keys = derive_keys(password, secret_key, email, &current_kdf_profile()).unwrap();
        for more in [profile(49_152, 7), profile(65_536, 6)] {
            let others = derive_keys(password, secret_key, email, &more).unwrap();
            assert_ne!(keys.auth_key, others.auth_key);
            assert_ne!(keys.master_unlock_key, others.master_unlock_key);
        }
    }

    #[test]
    fn test_derive_keys_rejects_unsupported_algorithm() {
        let result = derive_keys(
            "password",
            "A3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2",
            "test@example.com",
            &KdfProfile {
                algorithm: "pbkdf2-sha256".to_string(),
                ..current_kdf_profile()
            },
        );
        assert!(matches!(result, Err(CryptoError::InvalidInput(_))));
    }

    #[test]
    fn test_derive_keys_email_case_insensitive() {
        let password = "test_password";
        let secret_key = "A3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2";

        let keys1 = derive_keys(
            password,
            secret_key,
            "Test@Example.com",
            &current_kdf_profile(),
        )
        .unwrap();
        let keys2 = derive_keys(
            password,
            secret_key,
            "test@example.com",
            &current_kdf_profile(),
        )
        .unwrap();

        assert_eq!(keys1.auth_key, keys2.auth_key);
        assert_eq!(keys1.master_unlock_key, keys2.master_unlock_key);
    }

    #[test]
    fn test_derive_keys_nfkc_normalizes_email_salt() {
        let password = "test_password";
        let secret_key = "A3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2";
        let nfc = "müller@example.com";
        let nfd = "mu\u{0308}ller@example.com";

        let nfc_keys = derive_keys(password, secret_key, nfc, &current_kdf_profile()).unwrap();
        let nfd_keys = derive_keys(password, secret_key, nfd, &current_kdf_profile()).unwrap();

        assert_eq!(nfc_keys.auth_key, nfd_keys.auth_key);
        assert_eq!(nfc_keys.master_unlock_key, nfd_keys.master_unlock_key);
    }

    #[test]
    fn test_key_lengths() {
        let keys = derive_keys(
            "password",
            "secret",
            "email@test.com",
            &current_kdf_profile(),
        )
        .unwrap();
        assert_eq!(keys.auth_key.len(), 32);
        assert_eq!(keys.master_unlock_key.len(), 32);
    }

    #[test]
    fn test_length_prefixed_inputs_prevent_pipe_collisions() {
        let email = "test@example.com";
        let keys1 = derive_keys("a|b", "c", email, &current_kdf_profile()).unwrap();
        let keys2 = derive_keys("a", "b|c", email, &current_kdf_profile()).unwrap();

        assert_ne!(keys1.auth_key, keys2.auth_key);
        assert_ne!(keys1.master_unlock_key, keys2.master_unlock_key);
    }

    #[test]
    fn test_derive_keys_from_master_key_matches_derive_keys() {
        let password = "test_password";
        let secret_key = "A3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2";
        let email = "test@example.com";

        let derived_direct =
            derive_keys(password, secret_key, email, &current_kdf_profile()).unwrap();
        let master_key =
            derive_master_key(password, secret_key, email, &current_kdf_profile()).unwrap();
        let derived_from_master = derive_keys_from_master_key(&master_key, email).unwrap();

        assert_eq!(derived_direct.auth_key, derived_from_master.auth_key);
        assert_eq!(
            derived_direct.master_unlock_key,
            derived_from_master.master_unlock_key
        );
    }

    #[test]
    fn test_derive_keys_from_master_key_invalid_length() {
        let short_master_key = [0u8; 16];
        let result = derive_keys_from_master_key(&short_master_key, "test@example.com");
        assert!(matches!(result, Err(CryptoError::InvalidKeyLength { .. })));
    }
}
