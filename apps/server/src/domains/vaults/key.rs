use crate::error::AppError;

pub(crate) const ENCRYPTED_VAULT_KEY_MAX_BYTES: usize = 64 * 1024;

pub(crate) fn validate_encrypted_vault_key(value: &str) -> Result<(), AppError> {
    if value.trim().is_empty() || value.len() > ENCRYPTED_VAULT_KEY_MAX_BYTES {
        return Err(AppError::bad_request("Invalid encrypted vault key"));
    }
    Ok(())
}

/// An IV and an algorithm name are a few characters long.
const CIPHERTEXT_LABEL_MAX_BYTES: usize = 64;

/// Whether a ciphertext can be stored. A rotation sends content that nobody can open back as it is,
/// so whatever the Server stores has to fit into a rotation again.
pub(crate) fn is_storable_ciphertext(data: &str, limit: usize, labels: [&str; 2]) -> bool {
    !data.is_empty()
        && data.len() <= limit
        && labels
            .iter()
            .all(|label| !label.is_empty() && label.len() <= CIPHERTEXT_LABEL_MAX_BYTES)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypted_vault_key_limit_is_byte_based_and_inclusive() {
        assert!(validate_encrypted_vault_key(&"k".repeat(ENCRYPTED_VAULT_KEY_MAX_BYTES)).is_ok());
        assert!(
            validate_encrypted_vault_key(&"k".repeat(ENCRYPTED_VAULT_KEY_MAX_BYTES + 1)).is_err()
        );
        assert!(validate_encrypted_vault_key("   ").is_err());
    }
}
