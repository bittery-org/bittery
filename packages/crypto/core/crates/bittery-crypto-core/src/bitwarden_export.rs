//! Bitwarden password-protected JSON. The text of the salt is significant, including padding.
//! Reference: bitwarden/sdk-internal, crates/bitwarden-exporters/src/encrypted_json.rs.
use aes::cipher::{block_padding::Pkcs7, BlockModeDecrypt, KeyIvInit};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use hkdf::Hkdf;
use hmac::{Hmac, KeyInit, Mac};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Damaged,
    Limit,
    UnlockFailed,
    Unsupported,
}
use Error::*;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Export {
    encrypted: bool,
    password_protected: bool,
    salt: String,
    kdf_type: u32,
    kdf_iterations: u32,
    kdf_memory: Option<u32>,
    kdf_parallelism: Option<u32>,
    #[serde(rename = "encKeyValidation_DO_NOT_EDIT")]
    validation: String,
    data: String,
}

pub fn open(bytes: &[u8], password: &str) -> Result<Zeroizing<Vec<u8>>, Error> {
    let file: Export = serde_json::from_slice(bytes).map_err(|_| Damaged)?;
    if !file.encrypted || !file.password_protected {
        return Err(Unsupported);
    }
    let salt = file.salt.as_bytes();
    if salt.is_empty() || salt.len() > 256 || file.kdf_iterations == 0 {
        return Err(Damaged);
    }
    let mut key = Zeroizing::new([0u8; 32]);
    match file.kdf_type {
        0 => {
            if file.kdf_iterations > 2_000_000 {
                return Err(Limit);
            }
            pbkdf2::pbkdf2_hmac::<Sha256>(
                password.as_bytes(),
                salt,
                file.kdf_iterations,
                &mut *key,
            );
        }
        1 => {
            let memory = file.kdf_memory.ok_or(Damaged)?;
            let lanes = file.kdf_parallelism.ok_or(Damaged)?;
            if memory > 256
                || lanes > 16
                || file.kdf_iterations > 32
                || memory * file.kdf_iterations > 2048
            {
                return Err(Limit);
            }
            let params = Params::new(memory * 1024, file.kdf_iterations, lanes, Some(32))
                .map_err(|_| Damaged)?;
            Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
                .hash_password_into(password.as_bytes(), &Sha256::digest(salt), &mut *key)
                .map_err(|_| Damaged)?;
        }
        _ => return Err(Unsupported),
    }
    let stretch = Hkdf::<Sha256>::from_prk(&*key).map_err(|_| Damaged)?;
    let mut enc = Zeroizing::new([0u8; 32]);
    let mut mac = Zeroizing::new([0u8; 32]);
    stretch.expand(b"enc", &mut *enc).map_err(|_| Damaged)?;
    stretch.expand(b"mac", &mut *mac).map_err(|_| Damaged)?;
    let decrypt = |value: &str| -> Result<Zeroizing<Vec<u8>>, Error> {
        let mut parts = value.strip_prefix("2.").ok_or(Unsupported)?.split('|');
        let mut next = || {
            BASE64
                .decode(parts.next().ok_or(Damaged)?)
                .map_err(|_| Damaged)
        };
        let iv = next()?;
        let mut data = Zeroizing::new(next()?);
        let tag = next()?;
        if parts.next().is_some()
            || iv.len() != 16
            || tag.len() != 32
            || data.is_empty()
            || !data.len().is_multiple_of(16)
        {
            return Err(Damaged);
        }
        let mut check = <Hmac<Sha256> as KeyInit>::new_from_slice(&*mac).map_err(|_| Damaged)?;
        check.update(&iv);
        check.update(&data);
        check.verify_slice(&tag).map_err(|_| UnlockFailed)?;
        let len = cbc::Decryptor::<aes::Aes256>::new_from_slices(&*enc, &iv)
            .map_err(|_| Damaged)?
            .decrypt_padded::<Pkcs7>(&mut data)
            .map_err(|_| Damaged)?
            .len();
        data.truncate(len);
        Ok(data)
    };
    decrypt(&file.validation)?;
    decrypt(&file.data).map_err(|_| Damaged)
}
