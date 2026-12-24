use sqlx::{query_as, query_scalar, AssertSqlSafe, Postgres};

use crate::{
    db::events::insert_sync_event,
    db::{
        enums::{SyncEntityType, SyncEventType, VaultRole},
        models::{DbBootstrapItemRow, BOOTSTRAP_ITEM_COLUMNS},
    },
    error::AppError,
    shared::transaction::database_error,
};

#[derive(Debug, sqlx::FromRow)]
pub(super) struct VaultAccess {
    pub(super) role: VaultRole,
}

pub(super) async fn load_vault_access<'e>(
    executor: impl sqlx::Executor<'e, Database = Postgres>,
    vault_id: &str,
    user_id: &str,
) -> Result<VaultAccess, AppError> {
    query_vault_access(executor, vault_id, user_id)
        .await
        .map_err(|error| database_error(error, "Failed to verify vault access"))?
        .ok_or_else(|| AppError::forbidden("Access denied to this vault"))
}

pub(super) async fn find_vault_access<'e>(
    executor: impl sqlx::Executor<'e, Database = Postgres>,
    vault_id: &str,
    user_id: &str,
) -> Result<Option<VaultAccess>, AppError> {
    query_vault_access(executor, vault_id, user_id)
        .await
        .map_err(|error| database_error(error, "Failed to verify vault access"))
}

/// Whether the User may be sent anything about this Vault. They may still send what they did in it.
pub(super) async fn assert_read_access<'e>(
    executor: impl sqlx::Executor<'e, Database = Postgres>,
    vault_id: &str,
    user_id: &str,
) -> Result<(), AppError> {
    let sees_it: bool = query_scalar(
        "SELECT EXISTS (SELECT 1 FROM vault_key WHERE vault_id = $1 AND user_id = $2 AND stays_with(user_id, vault_id))",
    )
    .bind(vault_id)
    .bind(user_id)
    .fetch_one(executor)
    .await
    .map_err(|error| database_error(error, "Failed to verify vault access"))?;
    if sees_it {
        Ok(())
    } else {
        Err(AppError::forbidden("Access denied to this vault"))
    }
}

async fn query_vault_access<'e>(
    executor: impl sqlx::Executor<'e, Database = Postgres>,
    vault_id: &str,
    user_id: &str,
) -> Result<Option<VaultAccess>, sqlx::Error> {
    query_as::<_, VaultAccess>(
        "SELECT role::text AS role FROM vault_key WHERE vault_id = $1 AND user_id = $2 LIMIT 1",
    )
    .bind(vault_id)
    .bind(user_id)
    .fetch_optional(executor)
    .await
}

pub(super) fn assert_item_write_access(role: VaultRole, message: &str) -> Result<(), AppError> {
    if role.can_write() {
        Ok(())
    } else {
        Err(AppError::forbidden(message))
    }
}

pub(super) async fn load_item_row<'e>(
    executor: impl sqlx::Executor<'e, Database = Postgres>,
    item_id: &str,
    user_id: &str,
) -> Result<DbBootstrapItemRow, AppError> {
    find_item_row(executor, item_id, user_id)
        .await?
        .ok_or_else(|| AppError::not_found("Item not found"))
}

/// Reads one Item row without deciding that a missing Item is an error.
///
/// An Operation has to be able to prove "no such Item" as a retained semantic rejection, which a
/// `404`-shaped `AppError` cannot express.
pub(super) async fn find_item_row<'e>(
    executor: impl sqlx::Executor<'e, Database = Postgres>,
    item_id: &str,
    user_id: &str,
) -> Result<Option<DbBootstrapItemRow>, AppError> {
    query_as::<_, DbBootstrapItemRow>(AssertSqlSafe(format!(
        "SELECT {BOOTSTRAP_ITEM_COLUMNS} FROM item WHERE id = $1 LIMIT 1"
    )))
    .bind(item_id)
    .bind(user_id)
    .fetch_optional(executor)
    .await
    .map_err(|error| database_error(error, "Failed to load item"))
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn insert_item_sync_event(
    transaction: &mut sqlx::Transaction<'_, Postgres>,
    event_type: SyncEventType,
    item_id: &str,
    vault_id: &str,
    user_id: &str,
    client_id: Option<&str>,
    version: i32,
) -> Result<(), AppError> {
    insert_sync_event(
        transaction,
        event_type,
        item_id,
        SyncEntityType::Item,
        vault_id,
        user_id,
        version,
        client_id,
        None,
    )
    .await
}
