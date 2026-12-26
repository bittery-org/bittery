use bittery_crypto_core::{is_muk_wrapped_vault_key, is_wrapped_key};
use sqlx::{query_scalar, Postgres, Transaction};

use crate::{error::AppError, shared::transaction::database_error};

/// Room for both forms of a wrapped Vault key, and for the key of a file under one.
pub(crate) const ENCRYPTED_VAULT_KEY_MAX_BYTES: usize = 2048;

fn require(is_valid: bool) -> Result<(), AppError> {
    is_valid
        .then_some(())
        .ok_or_else(|| AppError::bad_request("Invalid encrypted vault key"))
}

/// A Vault key as its owner keeps it, under their master unlock key.
pub(crate) fn validate_own_vault_key(value: &str) -> Result<(), AppError> {
    // The size first, because the IDs in it have any length.
    require(value.len() <= ENCRYPTED_VAULT_KEY_MAX_BYTES && is_muk_wrapped_vault_key(value))
}

/// A Vault key that is wrapped for the public key of another person (ADR 0019).
pub(crate) fn validate_vault_key_for_member(value: &str) -> Result<(), AppError> {
    require(is_wrapped_key(value))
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
    use crate::test_support::{own_vault_key, vault_key_for_member};

    #[test]
    fn a_wrapped_key_counts_only_where_its_form_belongs() {
        let own = own_vault_key("vault-1", "user-1", 1);
        let for_member = vault_key_for_member("key");
        assert!(validate_own_vault_key(&own).is_ok());
        assert!(validate_vault_key_for_member(&for_member).is_ok());
        assert!(validate_own_vault_key(&for_member).is_err());
        assert!(validate_vault_key_for_member(&own).is_err());
        for foreign in ["", "   ", "{}", "wrapped", &for_member[..1564], "schlüssel"] {
            assert!(validate_own_vault_key(foreign).is_err(), "{foreign}");
            assert!(validate_vault_key_for_member(foreign).is_err(), "{foreign}");
        }
        let long_id = "v".repeat(ENCRYPTED_VAULT_KEY_MAX_BYTES);
        assert!(validate_own_vault_key(&own_vault_key(&long_id, "user-1", 1)).is_err());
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
