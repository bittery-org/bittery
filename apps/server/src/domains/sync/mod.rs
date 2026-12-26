use axum::response::sse::Event;
use rand::random;
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use utoipa::ToSchema;

use crate::{
    db::enums::{ItemCategory, SyncEntityType, SyncEventType, VaultColor, VaultRole, VaultType},
    db::models::*,
    domains::sync::records::{
        begin_consistent_read, fetch_bootstrap_item, fetch_bootstrap_items, fetch_bootstrap_vaults,
        fetch_user_vault_ids, fetch_visible_events_since, load_bootstrap_attachment_rows,
        load_sync_history, FoundPlace,
    },
    domains::vaults::{FormerVaultMember, VaultAttachmentResponse, VaultMemberResponse},
    error::AppError,
    http::dto::DecimalString,
    integrations::storage,
    shared::format_timestamp,
    shared::validate_resource_id,
};

pub(crate) const SSE_EVENTS_PATH: &str = "/api/v1/sync/events";

#[derive(Debug, Clone)]
pub struct GetEventsSinceInput {
    pub since_id: Option<String>,
    pub limit: u16,
}

#[derive(Debug, Clone)]
pub struct BootstrapItemsInput {
    pub phase: BootstrapPhase,
    pub cursor: Option<String>,
    pub sync_cursor: Option<String>,
    pub limit: Option<i32>,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BootstrapPhase {
    Vaults,
    Items,
}

// `timestamp` is in milliseconds, which a number in JavaScript cannot always hold.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SyncEventResponse {
    #[serde(rename = "type")]
    pub event_type: SyncEventType,
    pub entity_id: String,
    pub entity_type: SyncEntityType,
    pub timestamp: DecimalString,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SyncCursorResponse {
    pub id: String,
}

// `requires_full_refresh` reports a cursor that the Server cannot find any more, and the client loads everything
// again. With `was_restored` the Server was restored from a backup, and the client may have what it has lost. The
// `cursor` is before the whole log then, which says what has ended since.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SyncChangesResponse {
    #[schema(max_items = 500)]
    pub events: Vec<SyncEventResponse>,
    pub cursor: SyncCursorResponse,
    pub has_more: bool,
    pub requires_full_refresh: bool,
    pub was_restored: bool,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BootstrapVaultSummary {
    pub id: String,
    pub name: String,
    pub vault_type: VaultType,
    pub icon: Option<String>,
    pub image_url: Option<String>,
    pub short_form: Option<String>,
    pub color: Option<VaultColor>,
    pub encrypted_vault_key: String,
    pub role: VaultRole,
    #[schema(minimum = 1)]
    pub key_version: i32,
    // Somebody lost access since the last new key.
    pub key_rotation_due: bool,
    // Everybody who is in the Vault, the reader too.
    pub members: Vec<VaultMemberResponse>,
    // Who lost access while others stayed. Only for owners and admins, empty for everybody else.
    pub former_members: Vec<FormerVaultMember>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BootstrapItemResponse {
    pub id: String,
    pub vault_id: String,
    pub category: ItemCategory,
    pub favorite: bool,
    pub encrypted_data: String,
    pub encryption_iv: String,
    pub encryption_algorithm: String,
    pub version: i32,
    pub encryption_version: i32,
    pub encrypted_by_user_id: String,
    pub last_modified_by: String,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
    pub attachments: Vec<VaultAttachmentResponse>,
    /// When the Item was made in its Vault or moved into it.
    pub in_vault_since: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(tag = "phase", rename_all = "snake_case")]
pub(crate) enum BootstrapItemsResponse {
    Vaults {
        vaults: Vec<BootstrapVaultSummary>,
        #[serde(rename = "nextCursor")]
        next_cursor: Option<String>,
        #[serde(rename = "syncCursor")]
        sync_cursor: SyncCursorResponse,
        #[serde(rename = "hasMore")]
        has_more: bool,
    },
    Items {
        items: Vec<BootstrapItemResponse>,
        #[serde(rename = "nextCursor")]
        next_cursor: Option<String>,
        #[serde(rename = "syncCursor")]
        sync_cursor: SyncCursorResponse,
        #[serde(rename = "hasMore")]
        has_more: bool,
    },
}

const DEFAULT_BOOTSTRAP_LIMIT: i32 = 500;
pub(crate) const SYNC_STREAM_HEARTBEAT_INTERVAL_MS: u64 = 15_000;

/// A history, a number and the ID of an event.
fn validate_sync_cursor(cursor: &str) -> Result<(), AppError> {
    let is_sign = |byte: u8| byte.is_ascii_alphanumeric() || b"-_".contains(&byte);
    if (1..=128).contains(&cursor.len()) && cursor.bytes().all(is_sign) {
        Ok(())
    } else {
        Err(AppError::bad_request("Invalid sync cursor"))
    }
}

pub(crate) async fn get_events_since(
    pool: &PgPool,
    user_id: &str,
    input: GetEventsSinceInput,
) -> Result<SyncChangesResponse, AppError> {
    let since_id = input.since_id.as_deref();
    since_id.map_or(Ok(()), validate_sync_cursor)?;
    let mut read = begin_consistent_read(pool).await?;
    let history = load_sync_history(&mut read).await?;
    let since = match history.find(&mut read, since_id).await? {
        FoundPlace::Here(since) => since,
        FoundPlace::Gone { was_restored } => {
            return Ok(SyncChangesResponse {
                events: Vec::new(),
                cursor: if was_restored {
                    history.beginning()
                } else {
                    history.latest()
                },
                has_more: false,
                requires_full_refresh: true,
                was_restored,
            });
        }
    };
    let vault_ids = fetch_user_vault_ids(&mut read, user_id).await?;
    let limit = usize::from(input.limit);
    let mut events =
        fetch_visible_events_since(&mut read, user_id, &vault_ids, since.seq, limit + 1).await?;
    let has_more = events.len() > limit;
    events.truncate(limit);
    let cursor = match events.last() {
        Some(event) => history.cursor(event.seq, &event.id),
        None => history.cursor(since.seq, &since.event_id),
    };

    Ok(SyncChangesResponse {
        events: events.into_iter().map(sync_event_dto).collect(),
        cursor,
        has_more,
        requires_full_refresh: false,
        was_restored: false,
    })
}

pub(crate) async fn bootstrap_items(
    pool: &PgPool,
    object_storage: &dyn storage::ObjectStorage,
    user_id: &str,
    input: BootstrapItemsInput,
) -> Result<BootstrapItemsResponse, AppError> {
    if let Some(cursor) = &input.cursor {
        validate_resource_id(cursor)?;
    }
    let sync_cursor = input.sync_cursor.as_deref();
    sync_cursor.map_or(Ok(()), validate_sync_cursor)?;
    let limit = input.limit.unwrap_or(DEFAULT_BOOTSTRAP_LIMIT);
    if !(1..=1000).contains(&limit) {
        return Err(AppError::bad_request("Invalid params"));
    }

    let mut read = begin_consistent_read(pool).await?;
    let history = load_sync_history(&mut read).await?;
    let sync_cursor = match sync_cursor {
        // The pages belong together, so all of them come from before a restore or after it.
        Some(pinned) => match history.find(&mut read, Some(pinned)).await? {
            FoundPlace::Here(place) => history.cursor(place.seq, &place.event_id),
            FoundPlace::Gone { .. } => return Err(AppError::bad_request("Invalid params")),
        },
        None => history.latest(),
    };

    match input.phase {
        BootstrapPhase::Vaults => {
            let paged_vaults =
                fetch_bootstrap_vaults(&mut read, user_id, input.cursor.as_deref(), limit).await?;
            let count_has_more = paged_vaults.rows.len() > limit as usize;
            let has_more = paged_vaults.has_more || count_has_more;
            let paged_vaults = paged_vaults.rows;
            let result_vaults = if has_more {
                paged_vaults
                    .into_iter()
                    .take(limit as usize)
                    .collect::<Vec<_>>()
            } else {
                paged_vaults
            };
            let next_cursor = if has_more {
                result_vaults.last().map(|vault| vault.vault_id.clone())
            } else {
                None
            };
            let vaults = result_vaults
                .into_iter()
                .map(|vault| BootstrapVaultSummary {
                    id: vault.vault_id,
                    name: vault.vault_name,
                    vault_type: vault.vault_type,
                    icon: vault.vault_icon,
                    image_url: vault
                        .vault_image_key
                        .as_deref()
                        .and_then(|key| object_storage.public_url(key)),
                    short_form: vault.short_form,
                    color: vault.color,
                    encrypted_vault_key: vault.encrypted_vault_key,
                    role: vault.role,
                    key_version: vault.key_version,
                    key_rotation_due: vault.key_rotation_due,
                    members: vault.members.0,
                    former_members: vault.former_members.0,
                })
                .collect();
            return Ok(BootstrapItemsResponse::Vaults {
                vaults,
                next_cursor,
                sync_cursor,
                has_more,
            });
        }
        BootstrapPhase::Items => {}
    }

    let paged_items =
        fetch_bootstrap_items(&mut read, user_id, input.cursor.as_deref(), limit).await?;
    let count_has_more = paged_items.rows.len() > limit as usize;
    let has_more = paged_items.has_more || count_has_more;
    let paged_items = paged_items.rows;
    let result_items = if has_more {
        paged_items
            .into_iter()
            .take(limit as usize)
            .collect::<Vec<_>>()
    } else {
        paged_items
    };
    let next_cursor = if has_more {
        result_items.last().map(|item| item.id.clone())
    } else {
        None
    };

    Ok(BootstrapItemsResponse::Items {
        items: compose_bootstrap_items(&mut read, result_items).await?,
        next_cursor,
        sync_cursor,
        has_more,
    })
}

/// Complete authority for one changed Item, with the same visibility as Bootstrap.
pub(crate) async fn item_authority(
    pool: &PgPool,
    user_id: &str,
    item_id: &str,
) -> Result<BootstrapItemResponse, AppError> {
    validate_resource_id(item_id)?;
    let mut read = begin_consistent_read(pool).await?;
    let item = fetch_bootstrap_item(&mut read, user_id, item_id).await?;
    compose_bootstrap_items(&mut read, vec![item])
        .await?
        .pop()
        .ok_or_else(|| AppError::not_found("Item not found"))
}

async fn compose_bootstrap_items(
    connection: &mut PgConnection,
    items: Vec<DbBootstrapItemRow>,
) -> Result<Vec<BootstrapItemResponse>, AppError> {
    let attachments_by_item = if items.is_empty() {
        std::collections::HashMap::new()
    } else {
        load_bootstrap_attachments(connection, &items).await?
    };
    Ok(items
        .into_iter()
        .map(|item| {
            let attachments = attachments_by_item
                .get(&item.id)
                .cloned()
                .unwrap_or_default();
            BootstrapItemResponse {
                id: item.id,
                vault_id: item.vault_id,
                category: item.category,
                favorite: item.favorite,
                encrypted_data: item.encrypted_data,
                encryption_iv: item.encryption_iv,
                encryption_algorithm: item.encryption_algorithm,
                version: item.version,
                encryption_version: item.encryption_version,
                encrypted_by_user_id: item.encrypted_by_user_id,
                last_modified_by: item.last_modified_by,
                created_at: format_timestamp(item.created_at),
                updated_at: format_timestamp(item.updated_at),
                deleted_at: item.deleted_at.map(format_timestamp),
                attachments,
                in_vault_since: format_timestamp(item.in_vault_since),
            }
        })
        .collect())
}

pub(crate) fn timestamp_millis(value: OffsetDateTime) -> i64 {
    (value.unix_timestamp_nanos() / 1_000_000) as i64
}

pub(crate) fn generate_sync_connection_id() -> String {
    format!(
        "{}-{:016x}",
        timestamp_millis(OffsetDateTime::now_utc()),
        random::<u64>()
    )
}

fn sync_event_dto(event: DbSyncEventRow) -> SyncEventResponse {
    SyncEventResponse {
        event_type: event.event_type,
        entity_id: event.entity_id,
        entity_type: event.entity_type,
        timestamp: timestamp_millis(event.created_at).into(),
    }
}

pub(crate) fn sse_json_event<T: Serialize>(
    event_name: &str,
    payload: &T,
) -> Result<Event, AppError> {
    let data = serde_json::to_string(payload).map_err(|e| {
        tracing::error!(error = %e, "Failed to serialize sync event");
        AppError::internal("Failed to serialize sync event")
    })?;
    Ok(Event::default().event(event_name).data(data))
}

pub(crate) fn sse_heartbeat_event() -> Result<Event, AppError> {
    Ok(Event::default().comment(format!(
        "heartbeat {}",
        timestamp_millis(OffsetDateTime::now_utc())
    )))
}

async fn load_bootstrap_attachments(
    connection: &mut PgConnection,
    items: &[DbBootstrapItemRow],
) -> Result<std::collections::HashMap<String, Vec<VaultAttachmentResponse>>, AppError> {
    let item_ids: Vec<String> = items.iter().map(|item| item.id.clone()).collect();
    let attachment_rows = load_bootstrap_attachment_rows(connection, &item_ids).await?;

    let mut grouped = std::collections::HashMap::<String, Vec<VaultAttachmentResponse>>::new();
    for attachment in attachment_rows {
        grouped
            .entry(attachment.item_id.clone())
            .or_default()
            .push(attachment.into());
    }

    Ok(grouped)
}

pub(crate) mod http;
#[cfg(test)]
mod members_tests;
pub(crate) mod pubsub;
pub(crate) mod records;
pub(crate) mod sse;
#[cfg(test)]
#[path = "tests.rs"]
mod tests;
