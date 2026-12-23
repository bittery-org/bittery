//! Shared incremental verification of streamed attachment ciphertext.

use sha2::{Digest, Sha256};

/// The most ciphertext or plaintext a host moves at once.
pub const BINARY_TRANSFER_CHUNK_BYTES: usize = 256 * 1024;

pub struct AttachmentUploadIntegrity {
    expected_length: u64,
    actual_length: u64,
    hasher: Sha256,
}

impl AttachmentUploadIntegrity {
    /// An upload learns Core's final digest after streaming its ciphertext.
    pub fn for_length(expected_length: u64) -> Self {
        Self {
            expected_length,
            actual_length: 0,
            hasher: Sha256::new(),
        }
    }

    pub fn push(&mut self, bytes: &[u8]) -> Result<(), &'static str> {
        if bytes.is_empty() || bytes.len() > BINARY_TRANSFER_CHUNK_BYTES {
            return Err("Binary transfer upload chunk length is invalid");
        }
        self.actual_length = self
            .actual_length
            .checked_add(bytes.len() as u64)
            .ok_or("Binary transfer upload length is invalid")?;
        if self.actual_length > self.expected_length {
            return Err("Binary transfer upload length is invalid");
        }
        self.hasher.update(bytes);
        Ok(())
    }

    pub fn finish_with_sha256(&self, expected_sha256: &str) -> Result<(), &'static str> {
        let actual_sha256 = hex::encode(self.hasher.clone().finalize());
        if self.actual_length != self.expected_length || actual_sha256 != expected_sha256 {
            return Err("Binary transfer upload does not match ciphertext authority");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn foreground_digest_arriving_after_ciphertext_must_match_actual_bytes() {
        let mut integrity = AttachmentUploadIntegrity::for_length(3);
        integrity.push(&[1, 2, 3]).unwrap();
        assert!(integrity
            .finish_with_sha256("039058c6f2c0cb492c533b0a4d14ef77cc0f78abccced5287d84a1a2011cfb81")
            .is_ok());
        assert!(integrity.finish_with_sha256(&"0".repeat(64)).is_err());
        assert!(integrity.finish_with_sha256("invalid").is_err());
        let mut short = AttachmentUploadIntegrity::for_length(4);
        short.push(&[1, 2, 3]).unwrap();
        assert!(short
            .finish_with_sha256("039058c6f2c0cb492c533b0a4d14ef77cc0f78abccced5287d84a1a2011cfb81")
            .is_err());
    }
}
