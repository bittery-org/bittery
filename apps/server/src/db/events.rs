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
    db::{enums::SyncEventType, models::DbScopedItemAccessRow},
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

/// An entry about a Vault or something in it, for the Team that has the Vault. Only the administrators of a
/// Team read the log, so there is none about a personal Vault.
pub async fn insert_vault_audit_event<'e>(
    executor: impl sqlx::Executor<'e, Database = Postgres>,
    vault_id: &str,
    user_id: &str,
    action: &str,
    entity_type: &str,
    entity_id: &str,
    metadata: Option<Value>,
) -> Result<(), AppError> {
    query("INSERT INTO audit_log (id, user_id, user_name, team_id, action, entity_type, entity_id, metadata, created_at) SELECT $1, $2, (SELECT name FROM \"user\" WHERE id = $2), team_id, $3, $4, $5, $6, $7 FROM vault WHERE id = $8 AND team_id IS NOT NULL")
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

/// An entry that is not about a Vault, for the Team in which the person is now.
pub async fn insert_audit_event<'e>(
    executor: impl sqlx::Executor<'e, Database = Postgres>,
    user_id: &str,
    action: &str,
    entity_type: &str,
    entity_id: &str,
    metadata: Option<Value>,
) -> Result<(), AppError> {
    query("INSERT INTO audit_log (id, user_id, user_name, team_id, action, entity_type, entity_id, metadata, created_at) VALUES ($1, $2, (SELECT name FROM \"user\" WHERE id = $2), (SELECT team_id FROM \"user\" WHERE id = $2), $3, $4, $5, $6, $7)")
        .bind(generate_resource_id("audit"))
        .bind(user_id)
        .bind(action)
        .bind(entity_type)
        .bind(entity_id)
        .bind(metadata.map(|metadata| metadata.to_string()))
        .bind(OffsetDateTime::now_utc())
        .execute(executor)
        .await
        .map_err(|error| database_error(error, "Failed to record audit event"))?;
    Ok(())
}

/// Tells devices that something changed. They ask what is true now, so the event names only what.
///
/// Everybody sees it who is in the Vault when they read, also the devices of whoever wrote it, but nobody
/// sees a Vault that they left behind on a journey. Five types are only for `user_id`: a deleted Vault,
/// lost access, Travel mode, an Operation and a Favorite. `VISIBLE` in `sync/records.rs` decides that.
///
/// | What happens | Events |
/// |---|---|
/// | An Item is created, changed, trashed, restored or deleted for good | `item_*` |
/// | A file or a share link of an Item is new, or a file is renamed or deleted | `item_updated` |
/// | An Item moves | `item_moved`, once for each of the two Vaults |
/// | Items are imported | `items_imported`, once for each batch that is not empty |
/// | A Vault changes its name, look or type, a role in it, or its former members | `vault_updated` |
/// | Somebody changes their name or email address | `vault_updated` for each of their Vaults |
/// | Somebody joins or leaves a Team | `vault_updated` for each Vault that leaves the Team with them |
/// | Somebody loses a Vault | `vault_member_removed` for the others, `vault_access_revoked` for them |
/// | A Vault is deleted | `vault_deleted` for its owner, `vault_access_revoked` for each other member |
/// | Travel mode changes, or a new Vault comes along | `travel_mode_updated` |
/// | An Operation is applied or refused | `operation_resolved`, after the event of its effect |
pub async fn insert_sync_event(
    transaction: &mut Transaction<'_, Postgres>,
    event_type: SyncEventType,
    entity_id: &str,
    vault_id: Option<&str>,
    user_id: &str,
) -> Result<(), AppError> {
    lock_sync_event_order(transaction)
        .await
        .map_err(|error| database_error(error, "Failed to serialize sync event order"))?;
    query("INSERT INTO sync_event (id, event_type, entity_id, entity_type, vault_id, user_id, created_at) VALUES ($1, $2::sync_event_type, $3, $4::sync_entity_type, $5, $6, $7)")
        .bind(generate_resource_id("sync"))
        .bind(event_type)
        .bind(entity_id)
        .bind(event_type.entity_type())
        .bind(vault_id)
        .bind(user_id)
        .bind(OffsetDateTime::now_utc())
        .execute(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to create sync event"))?;
    Ok(())
}

/// The same event for each of these Vaults, in one statement. It is about `entity_id`, or else about the
/// Vault itself.
pub async fn insert_sync_event_for_vaults(
    transaction: &mut Transaction<'_, Postgres>,
    event_type: SyncEventType,
    entity_id: Option<&str>,
    vault_ids: &[String],
    user_id: &str,
) -> Result<(), AppError> {
    lock_sync_event_order(transaction)
        .await
        .map_err(|error| database_error(error, "Failed to serialize sync event order"))?;
    let ids: Vec<String> = vault_ids
        .iter()
        .map(|_| generate_resource_id("sync"))
        .collect();
    query("INSERT INTO sync_event (id, event_type, entity_id, entity_type, vault_id, user_id, created_at) SELECT event.id, $3::sync_event_type, coalesce($4, event.vault_id), $5::sync_entity_type, event.vault_id, $6, $7 FROM unnest($1::text[], $2::text[]) WITH ORDINALITY AS event(id, vault_id, position) ORDER BY event.position")
        .bind(&ids)
        .bind(vault_ids)
        .bind(event_type)
        .bind(entity_id)
        .bind(event_type.entity_type())
        .bind(user_id)
        .bind(OffsetDateTime::now_utc())
        .execute(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to create sync events"))?;
    Ok(())
}

/// Load a user's scoped access to a vault item (returns the item's vault_id and the user's role).
pub async fn load_scoped_item_access(
    pool: &PgPool,
    actor_user_id: &str,
    item_id: &str,
) -> Result<Option<DbScopedItemAccessRow>, AppError> {
    query_as::<_, DbScopedItemAccessRow>(
        "SELECT i.id AS item_id, vk.role::text AS role FROM item i INNER JOIN vault_key vk ON vk.vault_id = i.vault_id AND vk.user_id = $1 WHERE i.id = $2 AND stays_with($1, i.vault_id) LIMIT 1",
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
