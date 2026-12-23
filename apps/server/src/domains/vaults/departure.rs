//! The one place where a User loses the Vaults that others keep using.
use serde_json::json;
use sqlx::{query, Postgres, Transaction};

use crate::{
    db::{
        enums::{SyncEntityType, SyncEventType},
        events::insert_sync_event,
    },
    error::AppError,
    shared::transaction::database_error,
};

/// Ends one User's access to Vaults that somebody else is in. The caller holds the Sync order and
/// has decided that the actor may do this.
///
/// Nothing here depends on keys or Items, so nothing about them can refuse or delay it. The User
/// may have kept a copy of the key, so each Vault is due for a new one. Links to Items that the User
/// shared end too, because the User can no longer revoke them.
pub(crate) async fn end_vault_access(
    transaction: &mut Transaction<'_, Postgres>,
    actor_id: &str,
    user_id: &str,
    vault_ids: &[String],
    client_id: Option<&str>,
) -> Result<(), AppError> {
    query("DELETE FROM vault_key WHERE user_id = $1 AND vault_id = ANY($2)")
        .bind(user_id)
        .bind(vault_ids)
        .execute(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to end Vault access"))?;
    query("UPDATE share_link SET status = 'revoked' FROM item WHERE item.id = share_link.item_id AND item.vault_id = ANY($2) AND share_link.created_by_id = $1 AND share_link.status = 'active'")
        .bind(user_id)
        .bind(vault_ids)
        .execute(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to end share links"))?;
    // Every Vault keeps an owner: the one who stays, or else the Member with the highest role. The
    // enum order of `vault_role` runs from owner down to read-only.
    query("UPDATE vault_key SET role = 'owner' WHERE id IN (SELECT DISTINCT ON (vault_id) id FROM vault_key WHERE vault_id = ANY($1) ORDER BY vault_id, role, created_at, id)")
        .bind(vault_ids)
        .execute(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to hand over Vaults"))?;
    query("UPDATE vault SET key_rotation_due = true WHERE id = ANY($1)")
        .bind(vault_ids)
        .execute(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to mark Vaults as due for a new key"))?;
    let metadata = json!({ "removedUserId": user_id }).to_string();
    for vault_id in vault_ids {
        insert_sync_event(
            transaction,
            SyncEventType::VaultMemberRemoved,
            user_id,
            SyncEntityType::VaultMember,
            vault_id,
            actor_id,
            1,
            client_id,
            Some(&metadata),
        )
        .await?;
        insert_sync_event(
            transaction,
            SyncEventType::VaultAccessRevoked,
            vault_id,
            SyncEntityType::Vault,
            vault_id,
            user_id,
            1,
            client_id,
            None,
        )
        .await?;
    }
    Ok(())
}
