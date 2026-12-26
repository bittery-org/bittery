//! People who lost access to a Vault that others still use. They may have copied what was in it, so its
//! owners and admins see who that is until they hide it.
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{query, PgPool, Postgres, Transaction};
use utoipa::ToSchema;

use super::{
    catalog::insert_vault_audit_log_with_metadata, members::begin_managed_vault_change,
    SuccessResponse,
};
use crate::{
    db::{enums::SyncEventType, events::insert_sync_event},
    error::AppError,
    shared::transaction::database_error,
};

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct FormerVaultMember {
    pub user_id: String,
    /// The name at the time when the access ended.
    pub name: String,
    pub access_ended_at: String,
}

/// The caller ends the access in the same transaction, while the User still exists.
pub(super) async fn note_former_member(
    transaction: &mut Transaction<'_, Postgres>,
    user_id: &str,
    vault_ids: &[String],
) -> Result<(), AppError> {
    query("INSERT INTO vault_former_member (vault_id, user_id, name, access_ended_at) SELECT vault_id, u.id, u.name, clock_timestamp() FROM unnest($2::text[]) AS vault_id JOIN \"user\" u ON u.id = $1 ON CONFLICT (vault_id, user_id) DO UPDATE SET name = EXCLUDED.name, access_ended_at = EXCLUDED.access_ended_at")
        .bind(user_id)
        .bind(vault_ids)
        .execute(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to note a former member"))?;
    Ok(())
}

/// Whether there was an entry. Somebody who is in the Vault again has none.
pub(crate) async fn forget_former_member(
    transaction: &mut Transaction<'_, Postgres>,
    user_id: &str,
    vault_id: &str,
) -> Result<bool, AppError> {
    let forgotten = query("DELETE FROM vault_former_member WHERE vault_id = $1 AND user_id = $2")
        .bind(vault_id)
        .bind(user_id)
        .execute(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to forget a former member"))?;
    Ok(forgotten.rows_affected() > 0)
}

/// Ends the entry for everybody who manages the Vault.
pub(crate) async fn hide_former_member(
    pool: &PgPool,
    actor_id: &str,
    vault_id: &str,
    user_id: &str,
) -> Result<SuccessResponse, AppError> {
    let mut transaction = begin_managed_vault_change(pool, vault_id, actor_id).await?;
    if forget_former_member(&mut transaction, user_id, vault_id).await? {
        insert_sync_event(
            &mut transaction,
            SyncEventType::VaultUpdated,
            vault_id,
            Some(vault_id),
            actor_id,
        )
        .await?;
        insert_vault_audit_log_with_metadata(
            &mut *transaction,
            "vault_former_member_hidden",
            vault_id,
            actor_id,
            json!({ "formerUserId": user_id }),
        )
        .await?;
    }
    transaction
        .commit()
        .await
        .map_err(|error| database_error(error, "Failed to hide a former member"))?;
    Ok(SuccessResponse { success: true })
}

#[cfg(test)]
#[path = "former_members_tests.rs"]
mod tests;
