//! RSA-4096 Key Generation and Encryption
//!
//! RSA-OAEP with SHA-256 for encrypting vault keys when sharing with team members.

use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use rsa::{
    pkcs8::{DecodePrivateKey, DecodePublicKey, EncodePrivateKey, EncodePublicKey, LineEnding},
    PrivateKey, PublicKey,
};
use sha2::{Digest, Sha256};
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::error::CryptoError;
use crate::system_rng;

/// RSA key size in bits
const RSA_KEY_SIZE: usize = 4096;

/// Full, versioned recipient fingerprint over canonical SPKI DER, not PEM spelling.
pub fn rsa_public_key_fingerprint(pem: &str) -> Result<String, CryptoError> {
    if pem.len() > 16_384 {
        return Err(CryptoError::InvalidPem("Public key is too large".into()));
    }
    let public = parse_public_key_pem(pem)?;
    let der = public
        .to_public_key_der()
        .map_err(|_| CryptoError::InvalidPem("Public key export failed".into()))?;
    let mut digest = Sha256::new();
    digest.update(b"bittery-recipient-key-v1\0");
    digest.update(der.as_bytes());
    use std::fmt::Write;
    let mut fingerprint = String::from("BVK1-");
    for byte in digest.finalize() {
        write!(fingerprint, "{byte:02X}").expect("String formatting is infallible");
    }
    Ok(fingerprint)
}

/// Derive one's public identity from the private key, independently of the key directory.
pub fn rsa_public_key_from_private(pem: &str) -> Result<String, CryptoError> {
    let private = parse_private_key_pem(pem)?;
    private
        .as_public_key()
        .to_public_key_pem(LineEnding::LF)
        .map_err(|_| CryptoError::InvalidPem("Public key export failed".into()))
}

/// RSA key pair in PEM format
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct RsaKeyPair {
    /// Public key in SPKI PEM format
    pub public_key: String,
    /// Private key in PKCS8 PEM format
    pub private_key: String,
}

// Hand-written so that `{:?}` (or a stray `dbg!`) can never print the PKCS#8
// private-key PEM. A derived `Debug` would.
impl std::fmt::Debug for RsaKeyPair {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RsaKeyPair")
            .field("public_key", &self.public_key)
            .field("private_key", &"[redacted]")
            .finish()
    }
}

/// Generate an RSA-4096 key pair for vault sharing
///
/// # Returns
/// `RsaKeyPair` containing PEM-encoded public and private keys
pub fn generate_rsa_key_pair() -> Result<RsaKeyPair, CryptoError> {
    let private_key = PrivateKey::new(&mut system_rng(), RSA_KEY_SIZE)
        .map_err(|e| CryptoError::Rsa(format!("Key generation failed: {}", e)))?;

    // Export to PEM format
    let public_key_pem = private_key
        .as_public_key()
        .to_public_key_pem(LineEnding::LF)
        .map_err(|e| CryptoError::Rsa(format!("Public key export failed: {}", e)))?;

    let private_key_pem = private_key
        .to_pkcs8_pem(LineEnding::LF)
        .map_err(|e| CryptoError::Rsa(format!("Private key export failed: {}", e)))?;

    Ok(RsaKeyPair {
        public_key: public_key_pem,
        private_key: private_key_pem.to_string(),
    })
}

/// Encrypt data with RSA public key using OAEP padding
///
/// # Arguments
/// * `plaintext` - The string to encrypt
/// * `public_key_pem` - PEM-encoded public key (SPKI format)
///
/// # Returns
/// Base64-encoded ciphertext
pub fn rsa_encrypt(plaintext: &str, public_key_pem: &str) -> Result<String, CryptoError> {
    let public_key = parse_public_key_pem(public_key_pem)?;

    let ciphertext = public_key
        .oaep_encrypt_with_rng::<Sha256, _>(&mut system_rng(), plaintext.as_bytes())
        .map_err(|e| CryptoError::Rsa(format!("Encryption failed: {}", e)))?;

    Ok(BASE64.encode(&ciphertext))
}

/// Decrypt data with RSA private key using OAEP padding
///
/// # Arguments
/// * `ciphertext` - Base64-encoded ciphertext
/// * `private_key_pem` - PEM-encoded private key (PKCS8 format)
///
/// # Returns
/// Decrypted plaintext string
pub fn rsa_decrypt(ciphertext: &str, private_key_pem: &str) -> Result<String, CryptoError> {
    let private_key = parse_private_key_pem(private_key_pem)?;

    let ciphertext_bytes = BASE64.decode(ciphertext)?;

    // The variant with an RNG always blinds the private-key operation. The one without decrypts
    // unblinded when `rsa` is built without its `getrandom` feature.
    let plaintext_bytes = private_key
        .oaep_decrypt_with_rng::<Sha256, _>(&mut system_rng(), &ciphertext_bytes)
        .map_err(|e| CryptoError::Rsa(format!("Decryption failed: {}", e)))?;

    String::from_utf8(plaintext_bytes).map_err(|e| CryptoError::Utf8Error(e.to_string()))
}

/// Parse a PEM-encoded public key (strict SPKI PEM only)
fn parse_public_key_pem(pem: &str) -> Result<PublicKey, CryptoError> {
    PublicKey::from_public_key_pem(pem)
        .map_err(|e| CryptoError::InvalidPem(format!("Invalid public key PEM: {}", e)))
}

/// Parse a PEM-encoded private key (strict PKCS8 PEM only)
fn parse_private_key_pem(pem: &str) -> Result<PrivateKey, CryptoError> {
    PrivateKey::from_pkcs8_pem(pem)
        .map_err(|e| CryptoError::InvalidPem(format!("Invalid private key PEM: {}", e)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recipient_fingerprint_is_canonical_and_derived_from_private_identity() {
        let pair = generate_rsa_key_pair().unwrap();
        let fingerprint = rsa_public_key_fingerprint(&pair.public_key).unwrap();
        assert_eq!(fingerprint.len(), 69); // BVK1- plus all 256 digest bits.
        assert_eq!(
            fingerprint,
            rsa_public_key_fingerprint(&pair.public_key.replace('\n', "\r\n")).unwrap()
        );
        let derived = rsa_public_key_from_private(&pair.private_key).unwrap();
        assert_eq!(fingerprint, rsa_public_key_fingerprint(&derived).unwrap());
        let attacker = generate_rsa_key_pair().unwrap();
        assert_ne!(
            fingerprint,
            rsa_public_key_fingerprint(&attacker.public_key).unwrap()
        );
        assert!(rsa_public_key_fingerprint("not a key").is_err());
        assert!(rsa_public_key_from_private(&pair.public_key).is_err());
    }

    #[test]
    fn test_generate_key_pair() {
        let key_pair = generate_rsa_key_pair().unwrap();

        assert!(key_pair.public_key.contains("-----BEGIN PUBLIC KEY-----"));
        assert!(key_pair.public_key.contains("-----END PUBLIC KEY-----"));
        assert!(key_pair.private_key.contains("-----BEGIN PRIVATE KEY-----"));
        assert!(key_pair.private_key.contains("-----END PRIVATE KEY-----"));
    }

    #[test]
    fn test_encrypt_decrypt_roundtrip() {
        let key_pair = generate_rsa_key_pair().unwrap();
        let plaintext = "Hello, World! This is a secret vault key.";

        let ciphertext = rsa_encrypt(plaintext, &key_pair.public_key).unwrap();
        let decrypted = rsa_decrypt(&ciphertext, &key_pair.private_key).unwrap();

        assert_eq!(plaintext, decrypted);
    }

    #[test]
    fn test_different_encryptions_produce_different_ciphertext() {
        let key_pair = generate_rsa_key_pair().unwrap();
        let plaintext = "Test message";

        let ciphertext1 = rsa_encrypt(plaintext, &key_pair.public_key).unwrap();
        let ciphertext2 = rsa_encrypt(plaintext, &key_pair.public_key).unwrap();

        // OAEP padding is randomized
        assert_ne!(ciphertext1, ciphertext2);
    }

    #[test]
    fn test_wrong_key_fails_decryption() {
        let key_pair1 = generate_rsa_key_pair().unwrap();
        let key_pair2 = generate_rsa_key_pair().unwrap();
        let plaintext = "Secret";

        let ciphertext = rsa_encrypt(plaintext, &key_pair1.public_key).unwrap();
        let result = rsa_decrypt(&ciphertext, &key_pair2.private_key);

        assert!(result.is_err());
    }

    #[test]
    fn test_unicode_plaintext() {
        let key_pair = generate_rsa_key_pair().unwrap();
        let plaintext = "密码 🔐 Contraseña";

        let ciphertext = rsa_encrypt(plaintext, &key_pair.public_key).unwrap();
        let decrypted = rsa_decrypt(&ciphertext, &key_pair.private_key).unwrap();

        assert_eq!(plaintext, decrypted);
    }

    #[test]
    fn test_debug_does_not_leak_private_key() {
        let key_pair = generate_rsa_key_pair().unwrap();
        let rendered = format!("{key_pair:?}");

        assert!(!rendered.contains("-----BEGIN PRIVATE KEY-----"));
        assert!(!rendered.contains(key_pair.private_key.trim()));
        assert!(rendered.contains("[redacted]"));
        // The public half stays visible — it is not secret and is useful in logs.
        assert!(rendered.contains("-----BEGIN PUBLIC KEY-----"));
    }

    #[test]
    fn test_parse_rejects_non_pem_public_key() {
        let key_pair = generate_rsa_key_pair().unwrap();
        let non_pem = key_pair
            .public_key
            .replace("-----BEGIN PUBLIC KEY-----", "")
            .replace("-----END PUBLIC KEY-----", "")
            .replace(['\n', '\r'], "");

        let result = rsa_encrypt("test", &non_pem);
        assert!(result.is_err());
    }
}
