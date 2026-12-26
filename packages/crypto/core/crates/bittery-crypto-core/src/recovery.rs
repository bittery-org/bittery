//! Recovery Key Management
//!
//! Provides a secondary high-entropy recovery key used to encrypt/decrypt
//! the intermediate password-derived master key for account recovery flows.

use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use hkdf::Hkdf;
use pbkdf2::pbkdf2_hmac;
use sha2::Sha256;
use zeroize::Zeroizing;

use crate::identity::normalize_email;
use crate::secret_key::KeyForm;
use crate::{decrypt, encrypt, CryptoError, EncryptedData};

/// R1-XXXXXX-XXXXXX-XXXXX-XXXXX-XXXXX-XXXXX-XXXXX
const FORM: KeyForm = KeyForm {
    version: "R1",
    segments: &[6, 6, 5, 5, 5, 5, 5],
};

/// Number of PBKDF2 iterations for recovery key encryption key derivation
const RECOVERY_PBKDF2_ITERATIONS: u32 = 100_000;

/// HKDF info of the value that proves a Recovery Key to the Server
const PROOF_INFO: &[u8] = b"bittery-recovery-key-proof-v1";

/// Master key length in bytes (256 bits)
const MASTER_KEY_LENGTH: usize = 32;

/// Generate a cryptographically secure Recovery Key
pub fn generate_recovery_key() -> String {
    FORM.generate()
}

/// Whether this has the format of a Recovery Key
pub fn validate_recovery_key(recovery_key: &str) -> bool {
    FORM.matches(recovery_key)
}

/// Derive a 32-byte encryption key from Recovery Key + email
///
/// Uses PBKDF2(SHA-256, 100k iterations) with lowercase email as salt.
pub fn derive_recovery_encryption_key(
    recovery_key: &str,
    email: &str,
) -> Result<[u8; MASTER_KEY_LENGTH], CryptoError> {
    if !validate_recovery_key(recovery_key) {
        return Err(CryptoError::InvalidInput(
            "Invalid recovery key format".to_string(),
        ));
    }

    let mut derived_key = [0u8; MASTER_KEY_LENGTH];
    pbkdf2_hmac::<Sha256>(
        recovery_key.as_bytes(),
        normalize_email(email).as_bytes(),
        RECOVERY_PBKDF2_ITERATIONS,
        &mut derived_key,
    );
    Ok(derived_key)
}

/// The value that proves to the Server that somebody has the Recovery Key: HKDF-SHA256 without a salt,
/// as 64 hexadecimal characters. A Recovery Key has 185 random bits, so nobody finds it from the proof,
/// and the proof opens nothing.
pub fn derive_recovery_key_proof(recovery_key: &str) -> Result<Zeroizing<String>, CryptoError> {
    if !validate_recovery_key(recovery_key) {
        return Err(CryptoError::InvalidInput(
            "Invalid recovery key format".to_string(),
        ));
    }
    let mut proof = Zeroizing::new([0u8; MASTER_KEY_LENGTH]);
    Hkdf::<Sha256>::new(None, recovery_key.as_bytes())
        .expand(PROOF_INFO, proof.as_mut())
        .map_err(|error| CryptoError::KeyDerivation(error.to_string()))?;
    Ok(Zeroizing::new(hex::encode(proof.as_ref())))
}

/// Encrypt a raw 32-byte master key with a recovery key
pub fn encrypt_master_key(
    master_key: &[u8],
    recovery_key: &str,
    email: &str,
) -> Result<EncryptedData, CryptoError> {
    if master_key.len() != MASTER_KEY_LENGTH {
        return Err(CryptoError::InvalidKeyLength {
            expected: MASTER_KEY_LENGTH,
            actual: master_key.len(),
        });
    }

    let encryption_key = Zeroizing::new(derive_recovery_encryption_key(recovery_key, email)?);
    let encoded_master_key = Zeroizing::new(BASE64.encode(master_key));
    encrypt(&encoded_master_key, encryption_key.as_slice())
}

/// Decrypt an encrypted master key blob using the recovery key
pub fn decrypt_master_key(
    encrypted: &EncryptedData,
    recovery_key: &str,
    email: &str,
) -> Result<[u8; MASTER_KEY_LENGTH], CryptoError> {
    let encryption_key = Zeroizing::new(derive_recovery_encryption_key(recovery_key, email)?);
    let encoded_master_key = Zeroizing::new(decrypt(encrypted, encryption_key.as_slice())?);
    let master_key = Zeroizing::new(BASE64.decode(encoded_master_key.as_bytes())?);
    master_key
        .as_slice()
        .try_into()
        .map_err(|_| CryptoError::InvalidKeyLength {
            expected: MASTER_KEY_LENGTH,
            actual: master_key.len(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_RECOVERY_KEY: &str = "R1-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2-BCDEF-GHIJK";

    #[test]
    fn test_generate_recovery_key_format() {
        let recovery_key = generate_recovery_key();

        assert!(recovery_key.starts_with("R1-"));

        let parts: Vec<&str> = recovery_key.split('-').collect();
        assert_eq!(parts.len(), 8);
        assert_eq!(parts[0], "R1");
        assert_eq!(parts[1].len(), 6);
        assert_eq!(parts[2].len(), 6);
        assert_eq!(parts[3].len(), 5);
        assert_eq!(parts[4].len(), 5);
        assert_eq!(parts[5].len(), 5);
        assert_eq!(parts[6].len(), 5);
        assert_eq!(parts[7].len(), 5);
    }

    #[test]
    fn test_validate_recovery_key_valid() {
        assert!(validate_recovery_key(TEST_RECOVERY_KEY));
        assert!(validate_recovery_key(&generate_recovery_key()));
    }

    #[test]
    fn test_validate_recovery_key_invalid() {
        assert!(!validate_recovery_key(
            "R2-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2-BCDEF-GHIJK"
        ));
        assert!(!validate_recovery_key(
            "R1-ABCDE-GHIJKL-MNOPQ-RSTUV-WXYZ2-BCDEF-GHIJK"
        ));
        assert!(!validate_recovery_key(
            "R1-ABC019-GHIJKL-MNOPQ-RSTUV-WXYZ2-BCDEF-GHIJK"
        ));
        assert!(!validate_recovery_key(""));
    }

    #[test]
    fn test_derive_recovery_encryption_key_email_case_insensitive() {
        let key1 = derive_recovery_encryption_key(TEST_RECOVERY_KEY, "Test@Example.com").unwrap();
        let key2 = derive_recovery_encryption_key(TEST_RECOVERY_KEY, "test@example.com").unwrap();
        assert_eq!(key1, key2);
    }

    #[test]
    fn test_derive_recovery_encryption_key_nfkc_normalizes_email_salt() {
        let nfc = derive_recovery_encryption_key(TEST_RECOVERY_KEY, "müller@example.com").unwrap();
        let nfd = derive_recovery_encryption_key(TEST_RECOVERY_KEY, "mu\u{0308}ller@example.com")
            .unwrap();

        assert_eq!(nfc, nfd);
    }

    #[test]
    fn test_recovery_key_proof_is_fixed_and_not_the_encryption_key() {
        let proof = derive_recovery_key_proof(TEST_RECOVERY_KEY).unwrap();
        assert_eq!(
            *proof,
            "cf568c3fbcd030894b2ec50c75fb5f59336212ebff467eb7a9378f0e7a623782"
        );
        let key = derive_recovery_encryption_key(TEST_RECOVERY_KEY, "test@example.com").unwrap();
        assert_ne!(*proof, hex::encode(key));
        assert!(derive_recovery_key_proof("R1-ABC").is_err());
    }

    #[test]
    fn test_encrypt_decrypt_master_key_roundtrip() {
        let master_key = [42u8; MASTER_KEY_LENGTH];
        let encrypted =
            encrypt_master_key(&master_key, TEST_RECOVERY_KEY, "test@example.com").unwrap();
        let decrypted =
            decrypt_master_key(&encrypted, TEST_RECOVERY_KEY, "test@example.com").unwrap();

        assert_eq!(master_key, decrypted);
    }

    #[test]
    fn test_decrypt_master_key_wrong_recovery_key_fails() {
        let master_key = [42u8; MASTER_KEY_LENGTH];
        let encrypted =
            encrypt_master_key(&master_key, TEST_RECOVERY_KEY, "test@example.com").unwrap();
        let wrong_key = "R1-ZYXWVU-TSRQPO-NMLKJ-HGFED-CBA23-UVWXY-ABCDE";

        let result = decrypt_master_key(&encrypted, wrong_key, "test@example.com");
        assert!(result.is_err());
    }

    #[test]
    fn test_encrypt_master_key_invalid_length() {
        let too_short = [7u8; 16];
        let result = encrypt_master_key(&too_short, TEST_RECOVERY_KEY, "test@example.com");
        assert!(matches!(result, Err(CryptoError::InvalidKeyLength { .. })));
    }
}
