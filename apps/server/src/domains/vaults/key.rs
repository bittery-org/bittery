use sqlx::{query_scalar, Postgres, Transaction};

use crate::{error::AppError, shared::transaction::database_error};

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
    }
}
