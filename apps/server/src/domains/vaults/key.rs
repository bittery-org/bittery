use sqlx::{query_scalar, Postgres, Transaction};

use crate::{error::AppError, shared::transaction::database_error};

pub(crate) const ENCRYPTED_VAULT_KEY_MAX_BYTES: usize = 64 * 1024;

pub(crate) fn validate_encrypted_vault_key(value: &str) -> Result<(), AppError> {
    // Our own encryption writes JSON or Base64. Other signs would grow when a page is written as JSON.
    let is_written_by_us = value.bytes().all(|byte| (b' '..=b'~').contains(&byte));
    if value.trim().is_empty() || value.len() > ENCRYPTED_VAULT_KEY_MAX_BYTES || !is_written_by_us {
        return Err(AppError::bad_request("Invalid encrypted vault key"));
    }
    Ok(())
}

/// The name of a file, or its kind. A file system allows 255 signs, which fit in here several times.
pub(super) const FILE_NAME_CIPHERTEXT_MAX_BYTES: usize = 4096;

/// An IV and an algorithm name are a few characters long.
const CIPHERTEXT_LABEL_MAX_BYTES: usize = 64;

/// Whether a ciphertext can be stored: Base64 of a bounded size, with an IV and the name of the
/// algorithm. So it takes the same space in every answer and fits into a rotation again.
pub(crate) fn is_storable_ciphertext(data: &str, limit: usize, labels: [&str; 2]) -> bool {
    let is_ours = |value: &str, limit: usize| {
        (1..=limit).contains(&value.len())
            && value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"+/=-".contains(&byte))
    };
    is_ours(data, limit)
        && labels
            .iter()
            .all(|label| is_ours(label, CIPHERTEXT_LABEL_MAX_BYTES))
}

/// Whether something sealed or wrapped under this version of the Vault's key may still be stored.
///
/// Every writer asks this in the transaction that writes. That transaction and the one that
/// replaces a key both begin with the Sync order, so the answer holds until the writer commits.
pub(crate) async fn is_current_vault_key(
    transaction: &mut Transaction<'_, Postgres>,
    vault_id: &str,
    key_version: i32,
) -> Result<bool, AppError> {
    let current = query_scalar::<_, i32>("SELECT key_version FROM vault WHERE id = $1")
        .bind(vault_id)
        .fetch_optional(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to load the Vault key version"))?;
    Ok(current == Some(key_version))
}

/// The answer for a request that a person waits for. Nothing of it is stored.
pub(crate) async fn require_current_vault_key(
    transaction: &mut Transaction<'_, Postgres>,
    vault_id: &str,
    key_version: i32,
) -> Result<(), AppError> {
    if is_current_vault_key(transaction, vault_id, key_version).await? {
        Ok(())
    } else {
        Err(AppError::vault_key_superseded())
    }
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
        assert!(validate_encrypted_vault_key("{\"ciphertext\":\"ab+/=\"}").is_ok());
        assert!(validate_encrypted_vault_key("key\u{1}").is_err());
        assert!(validate_encrypted_vault_key("schlüssel").is_err());
    }

    #[test]
    fn a_ciphertext_has_only_the_signs_that_our_encryption_writes() {
        let labels = ["aXY=", "AES-GCM-AAD-V1"];
        assert!(is_storable_ciphertext("ab+/09==", 8, labels));
        assert!(!is_storable_ciphertext("ab+/09==", 7, labels));
        for foreign in ["", "a b", "a\u{1}", "a\"", "ä"] {
            assert!(!is_storable_ciphertext(foreign, 8, labels), "{foreign:?}");
            assert!(!is_storable_ciphertext("ab", 8, [foreign, "AES"]));
            assert!(!is_storable_ciphertext("ab", 8, ["aXY=", foreign]));
        }
    }
}
