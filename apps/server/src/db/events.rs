use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex},
};

use rand::random;
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::{query, query_as, PgPool, Postgres, Transaction};
use time::OffsetDateTime;
use tokio::sync::Semaphore;

use crate::{
    db::{
        enums::{SyncEntityType, SyncEventType},
        models::DbScopedItemAccessRow,
    },
    error::AppError,
    shared::transaction::database_error,
};

const SYNC_EVENT_ORDER_LOCK_NAMESPACE: &str = "bittery:sync-event";
const SYNC_EVENT_ORDER_LOCK_KEY: &str = "commit-order";

/// Begin a transaction that may emit sync events.
///
/// The global transaction lock is deliberately acquired before any Domain read, row lock or
/// mutation. This conservative ordering makes sequence allocation follow commit visibility without
/// introducing row/advisory lock cycles. It serializes sync-producing writes until a future buffered
/// event tail can narrow the critical section.
///
/// Each statement has a deadline. Without it, a request that nobody waits for any more goes on in the
/// database.
pub async fn begin_sync_event_transaction(
    pool: &PgPool,
) -> Result<Transaction<'_, Postgres>, sqlx::Error> {
    let _next = next_in_order(pool).acquire_owned().await;
    let mut transaction = pool.begin().await?;
    query("SET LOCAL statement_timeout = '30s'")
        .execute(&mut *transaction)
        .await?;
    lock_sync_event_order(&mut transaction).await?;
    Ok(transaction)
}

/// Only one transaction has the write order. Two more wait for it in the database, which is enough that no
/// time is lost, and all others wait here without a connection, so that everybody can go on reading.
fn next_in_order(pool: &PgPool) -> Arc<Semaphore> {
    static OF_DATABASE: LazyLock<Mutex<HashMap<String, Arc<Semaphore>>>> =
        LazyLock::new(Mutex::default);
    let options = pool.connect_options();
    let database = options.get_database().unwrap_or_default().to_owned();
    let mut of_database = OF_DATABASE.lock().expect("nothing panics with this lock");
    let next = of_database.entry(database);
    next.or_insert_with(|| Arc::new(Semaphore::new(2))).clone()
}

/// Assert/reacquire the global sync-event commit-order lock before allocating a sequence.
pub async fn lock_sync_event_order(
    transaction: &mut Transaction<'_, Postgres>,
) -> Result<(), sqlx::Error> {
    query("SELECT pg_advisory_xact_lock(hashtext($1), hashtext($2))")
        .bind(SYNC_EVENT_ORDER_LOCK_NAMESPACE)
        .bind(SYNC_EVENT_ORDER_LOCK_KEY)
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

/// Generate a prefixed random ID (e.g. `audit_0a1b2c3d4e5f6789`).
pub fn generate_resource_id(prefix: &str) -> String {
    format!("{prefix}_{:016x}", random::<u64>())
}

pub fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

/// An entry about a Vault or something in it. Only the administrators of a Team read the log, so there is
/// none about a personal Vault.
pub async fn insert_vault_audit_event<'e>(
    executor: impl sqlx::Executor<'e, Database = Postgres>,
    vault_id: &str,
    user_id: &str,
    action: &str,
    entity_type: &str,
    entity_id: &str,
    metadata: Option<Value>,
) -> Result<(), AppError> {
    query("INSERT INTO audit_log (id, user_id, action, entity_type, entity_id, metadata, created_at) SELECT $1, $2, $3, $4, $5, $6, $7 FROM vault WHERE id = $8 AND team_id IS NOT NULL")
        .bind(generate_resource_id("audit"))
        .bind(user_id)
        .bind(action)
        .bind(entity_type)
        .bind(entity_id)
        .bind(metadata.map(|metadata| metadata.to_string()))
        .bind(OffsetDateTime::now_utc())
        .bind(vault_id)
        .execute(executor)
        .await
        .map_err(|error| database_error(error, "Failed to insert audit log entry"))?;
    Ok(())
}

/// Insert an audit log entry.
///
/// The `metadata` field is optional — when `None`, the column is omitted from the insert.
pub async fn insert_audit_event<'e>(
    executor: impl sqlx::Executor<'e, Database = Postgres>,
    id: &str,
    user_id: &str,
    action: &str,
    entity_type: &str,
    entity_id: &str,
    metadata: Option<Value>,
) -> Result<(), AppError> {
    match metadata {
        Some(metadata) => {
            query(
                "INSERT INTO audit_log (id, user_id, action, entity_type, entity_id, metadata, created_at) VALUES ($1, $2, $3, $4, $5, $6, $7)",
            )
            .bind(id)
            .bind(user_id)
            .bind(action)
            .bind(entity_type)
            .bind(entity_id)
            .bind(metadata)
            .bind(OffsetDateTime::now_utc())
            .execute(executor)
            .await
        }
        None => {
            query(
                "INSERT INTO audit_log (id, user_id, action, entity_type, entity_id, created_at) VALUES ($1, $2, $3, $4, $5, $6)",
            )
            .bind(id)
            .bind(user_id)
            .bind(action)
            .bind(entity_type)
            .bind(entity_id)
            .bind(OffsetDateTime::now_utc())
            .execute(executor)
            .await
        }
    }
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to record audit event");
        AppError::internal("Failed to record audit event")
    })?;
    Ok(())
}

/// Insert a sync event.
///
/// The `metadata` field is optional — when `None`, the column is omitted from the insert.
#[allow(clippy::too_many_arguments)]
pub async fn insert_sync_event(
    transaction: &mut Transaction<'_, Postgres>,
    event_type: SyncEventType,
    entity_id: &str,
    entity_type: SyncEntityType,
    vault_id: &str,
    user_id: &str,
    version: i32,
    client_id: Option<&str>,
    metadata: Option<&str>,
) -> Result<(), AppError> {
    lock_sync_event_order(transaction)
        .await
        .map_err(|error| database_error(error, "Failed to serialize sync event order"))?;
    let id = generate_resource_id("sync");
    match metadata {
        Some(metadata) => {
            query(
                "INSERT INTO sync_event (id, event_type, entity_id, entity_type, vault_id, user_id, version, client_id, metadata, created_at) VALUES ($1, $2::sync_event_type, $3, $4::sync_entity_type, $5, $6, $7, $8, $9, $10)",
            )
            .bind(&id)
            .bind(event_type)
            .bind(entity_id)
            .bind(entity_type)
            .bind(vault_id)
            .bind(user_id)
            .bind(version)
            .bind(client_id)
            .bind(metadata)
            .bind(OffsetDateTime::now_utc())
            .execute(&mut **transaction)
            .await
        }
        None => {
            query(
                "INSERT INTO sync_event (id, event_type, entity_id, entity_type, vault_id, user_id, version, client_id, created_at) VALUES ($1, $2::sync_event_type, $3, $4::sync_entity_type, $5, $6, $7, $8, $9)",
            )
            .bind(&id)
            .bind(event_type)
            .bind(entity_id)
            .bind(entity_type)
            .bind(vault_id)
            .bind(user_id)
            .bind(version)
            .bind(client_id)
            .bind(OffsetDateTime::now_utc())
            .execute(&mut **transaction)
            .await
        }
    }
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to create sync event");
        AppError::internal("Failed to create sync event")
    })?;
    Ok(())
}

/// The same event for each of these Vaults, in one statement. It is about `entity_id`, or else about the
/// Vault itself.
#[allow(clippy::too_many_arguments)]
pub async fn insert_sync_event_for_vaults(
    transaction: &mut Transaction<'_, Postgres>,
    event_type: SyncEventType,
    entity_id: Option<&str>,
    entity_type: SyncEntityType,
    vault_ids: &[String],
    user_id: &str,
    client_id: Option<&str>,
    metadata: Option<&str>,
) -> Result<(), AppError> {
    lock_sync_event_order(transaction)
        .await
        .map_err(|error| database_error(error, "Failed to serialize sync event order"))?;
    let ids: Vec<String> = vault_ids
        .iter()
        .map(|_| generate_resource_id("sync"))
        .collect();
    query(
        "INSERT INTO sync_event (id, event_type, entity_id, entity_type, vault_id, user_id, version, client_id, metadata, created_at) SELECT event.id, $3::sync_event_type, coalesce($4, event.vault_id), $5::sync_entity_type, event.vault_id, $6, 1, $7, $8, $9 FROM unnest($1::text[], $2::text[]) WITH ORDINALITY AS event(id, vault_id, position) ORDER BY event.position",
    )
    .bind(&ids)
    .bind(vault_ids)
    .bind(event_type)
    .bind(entity_id)
    .bind(entity_type)
    .bind(user_id)
    .bind(client_id)
    .bind(metadata)
    .bind(OffsetDateTime::now_utc())
    .execute(&mut **transaction)
    .await
    .map_err(|error| database_error(error, "Failed to create sync events"))?;
    Ok(())
}

/// Insert a user-scoped sync event without a vault association.
#[allow(clippy::too_many_arguments)]
pub async fn insert_user_sync_event(
    transaction: &mut Transaction<'_, Postgres>,
    event_type: SyncEventType,
    entity_id: &str,
    entity_type: SyncEntityType,
    user_id: &str,
    version: i32,
    client_id: Option<&str>,
    metadata: Option<&str>,
) -> Result<(), AppError> {
    lock_sync_event_order(transaction)
        .await
        .map_err(|error| database_error(error, "Failed to serialize sync event order"))?;
    let id = generate_resource_id("sync");
    match metadata {
        Some(metadata) => {
            query(
                "INSERT INTO sync_event (id, event_type, entity_id, entity_type, vault_id, user_id, version, client_id, metadata, created_at) VALUES ($1, $2::sync_event_type, $3, $4::sync_entity_type, NULL, $5, $6, $7, $8, $9)",
            )
            .bind(&id)
            .bind(event_type)
            .bind(entity_id)
            .bind(entity_type)
            .bind(user_id)
            .bind(version)
            .bind(client_id)
            .bind(metadata)
            .bind(OffsetDateTime::now_utc())
            .execute(&mut **transaction)
            .await
        }
        None => {
            query(
                "INSERT INTO sync_event (id, event_type, entity_id, entity_type, vault_id, user_id, version, client_id, created_at) VALUES ($1, $2::sync_event_type, $3, $4::sync_entity_type, NULL, $5, $6, $7, $8)",
            )
            .bind(&id)
            .bind(event_type)
            .bind(entity_id)
            .bind(entity_type)
            .bind(user_id)
            .bind(version)
            .bind(client_id)
            .bind(OffsetDateTime::now_utc())
            .execute(&mut **transaction)
            .await
        }
    }
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to create sync event");
        AppError::internal("Failed to create sync event")
    })?;
    Ok(())
}

/// Load a user's scoped access to a vault item (returns the item's vault_id and the user's role).
pub async fn load_scoped_item_access(
    pool: &PgPool,
    actor_user_id: &str,
    item_id: &str,
) -> Result<Option<DbScopedItemAccessRow>, AppError> {
    query_as::<_, DbScopedItemAccessRow>(
        "SELECT i.id AS item_id, i.vault_id, vk.role::text AS role FROM item i INNER JOIN vault_key vk ON vk.vault_id = i.vault_id AND vk.user_id = $1 WHERE i.id = $2 AND stays_with($1, i.vault_id) LIMIT 1",
    )
    .bind(actor_user_id)
    .bind(item_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to load scoped item access");
        AppError::internal("Failed to load scoped item access")
    })
}
