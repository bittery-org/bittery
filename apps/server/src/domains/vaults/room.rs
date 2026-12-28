//! How much one Vault and one person can hold. No person reaches this with what they have, and nobody can fill
//! the disk of everybody else. The limits stand in `configuration.md` of the guide as well.
//!
//! Every check holds the Sync order, so two writes never count at the same time. What does not fit is an answer
//! that stays, and the content waits on the device as not saved.
use sqlx::{query_as, query_scalar, Postgres, Transaction};

use crate::{error::AppError, shared::transaction::database_error};

const MEGABYTE: i64 = 1024 * 1024;
const ITEMS_OF_A_VAULT: i64 = 20_000;
const ITEM_BYTES_OF_A_VAULT: i64 = 200 * MEGABYTE;
/// Everything in the Vaults that somebody owns, because each Item has one Vault and each Vault one owner.
const ITEMS_OF_A_PERSON: i64 = 50_000;
const ITEM_BYTES_OF_A_PERSON: i64 = 1024 * MEGABYTE;
const VAULTS_OF_A_PERSON: i64 = 1_000;

/// What comes into a Vault.
pub(super) struct Arriving<'a> {
    pub(super) items: usize,
    pub(super) bytes: usize,
    /// The Item that this takes the place of, if it is here already or in another Vault.
    pub(super) instead_of: Option<&'a str>,
}

pub(super) async fn has_room_for(
    transaction: &mut Transaction<'_, Postgres>,
    vault_id: &str,
    arriving: Arriving<'_>,
) -> Result<bool, AppError> {
    let (items_here, bytes_here, items, bytes): (i64, i64, i64, i64) = query_as(
        "SELECT count(*) FILTER (WHERE item.vault_id = $1),
                coalesce(sum(octet_length(item.encrypted_data)) FILTER (WHERE item.vault_id = $1), 0)::bigint,
                count(*),
                coalesce(sum(octet_length(item.encrypted_data)), 0)::bigint
         FROM vault_key this
         JOIN vault_key own ON own.user_id = this.user_id AND own.role = 'owner'
         JOIN item ON item.vault_id = own.vault_id
         WHERE this.vault_id = $1 AND this.role = 'owner' AND item.id IS DISTINCT FROM $2",
    )
    .bind(vault_id)
    .bind(arriving.instead_of)
    .fetch_one(&mut **transaction)
    .await
    .map_err(|error| database_error(error, "Failed to count what is in a Vault"))?;
    let new_items = i64::try_from(arriving.items).unwrap_or(i64::MAX);
    let new_bytes = i64::try_from(arriving.bytes).unwrap_or(i64::MAX);
    Ok(items_here.saturating_add(new_items) <= ITEMS_OF_A_VAULT
        && bytes_here.saturating_add(new_bytes) <= ITEM_BYTES_OF_A_VAULT
        && items.saturating_add(new_items) <= ITEMS_OF_A_PERSON
        && bytes.saturating_add(new_bytes) <= ITEM_BYTES_OF_A_PERSON)
}

/// An edit that makes an Item no larger is always possible, however full its Vault is.
pub(super) async fn has_room_for_edit(
    transaction: &mut Transaction<'_, Postgres>,
    vault_id: &str,
    item_id: &str,
    encrypted_data: &str,
) -> Result<bool, AppError> {
    let bytes = encrypted_data.len();
    let grows: Option<bool> =
        query_scalar("SELECT $2 > octet_length(encrypted_data) FROM item WHERE id = $1")
            .bind(item_id)
            .bind(i64::try_from(bytes).unwrap_or(i64::MAX))
            .fetch_optional(&mut **transaction)
            .await
            .map_err(|error| database_error(error, "Failed to load the size of an Item"))?;
    if grows != Some(true) {
        return Ok(true);
    }
    let arriving = Arriving {
        items: 1,
        bytes,
        instead_of: Some(item_id),
    };
    has_room_for(transaction, vault_id, arriving).await
}

pub(super) async fn has_room_for_a_vault(
    transaction: &mut Transaction<'_, Postgres>,
    user_id: &str,
) -> Result<bool, AppError> {
    query_scalar("SELECT count(*) < $2 FROM vault_key WHERE user_id = $1 AND role = 'owner'")
        .bind(user_id)
        .bind(VAULTS_OF_A_PERSON)
        .fetch_one(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to count the Vaults of a person"))
}
