use axum::response::sse::Event;
use rand::random;
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;

use crate::{
    config::format_timestamp,
    db::models::*,
    domains::sync::records::{
        begin_consistent_read, fetch_bootstrap_item, fetch_bootstrap_items, fetch_bootstrap_vaults,
        fetch_user_vault_ids, fetch_visible_events_since, load_bootstrap_attachment_rows,
        load_sync_history, FoundPlace,
    },
    domains::vaults::VaultMemberResponse,
    error::AppError,
    integrations::storage,
    shapes::{
        attachment_shape, bootstrap_vault_summary_shape, item_shape, sync_changes_shape,
        sync_cursor_shape, sync_event_shape,
    },
    shared::validate_resource_id,
};

pub(crate) const SSE_EVENTS_PATH: &str = "/api/v1/sync/events";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct GetEventsSinceInput {
    pub since_id: Option<String>,
    pub vault_ids: Option<Vec<String>>,
    pub limit: Option<i32>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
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

sync_event_shape!(service_struct {
    #[derive(Debug, Clone, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct SyncEventDto
}, timestamp = i64);

sync_cursor_shape!(service_struct {
    #[derive(Debug, Clone, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct SyncCursorResponse
});

sync_changes_shape!(service_struct {
    #[derive(Debug, Clone, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct GetEventsSinceResponse
}, event = SyncEventDto);

bootstrap_vault_summary_shape!(service_struct {
    #[derive(Debug, Clone, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct BootstrapVaultSummary
}, member = VaultMemberResponse);

attachment_shape! {
    #[derive(Debug, Clone, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct BootstrapAttachmentResponse {}
}

item_shape! {
    #[derive(Debug, Clone, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct BootstrapItemResponse {
        attachments: Vec<BootstrapAttachmentResponse>,
        in_vault_since: String,
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "phase", rename_all = "snake_case")]
pub enum BootstrapItemsResponse {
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

pub(crate) const DEFAULT_EVENTS_LIMIT: i32 = 100;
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
) -> Result<GetEventsSinceResponse, AppError> {
    let since_id = input.since_id.as_deref();
    since_id.map_or(Ok(()), validate_sync_cursor)?;
    if let Some(vault_ids) = &input.vault_ids {
        if vault_ids.len() > 200 {
            return Err(AppError::bad_request("Invalid params"));
        }
        for vault_id in vault_ids {
            validate_resource_id(vault_id)?;
        }
    }
    let limit = input.limit.unwrap_or(DEFAULT_EVENTS_LIMIT);
    if !(1..=1000).contains(&limit) {
        return Err(AppError::bad_request("Invalid params"));
    }
    let mut read = begin_consistent_read(pool).await?;
    let history = load_sync_history(&mut read).await?;
    let since = match history.find(&mut read, since_id).await? {
        FoundPlace::Here(since) => since,
        FoundPlace::Gone { was_restored } => {
            return Ok(GetEventsSinceResponse {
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
    let user_vault_ids = fetch_user_vault_ids(&mut read, user_id).await?;
    let target_vault_ids = match input.vault_ids {
        Some(vault_ids) => vault_ids
            .into_iter()
            .filter(|vault_id| user_vault_ids.contains(vault_id))
            .collect::<Vec<_>>(),
        None => user_vault_ids,
    };

    let events =
        fetch_visible_events_since(&mut read, user_id, &target_vault_ids, since.seq, limit).await?;
    let count_has_more = events.rows.len() > limit as usize;
    let has_more = events.has_more || count_has_more;
    let result_events = if count_has_more {
        events
            .rows
            .into_iter()
            .take(limit as usize)
            .collect::<Vec<_>>()
    } else {
        events.rows
    };
    let cursor = match result_events.last() {
        Some(event) => history.cursor(event.seq, &event.id),
        None => history.cursor(since.seq, &since.event_id),
    };
    let mapped_events = result_events
        .into_iter()
        .map(sync_event_dto)
        .collect::<Result<Vec<_>, _>>()?;

    Ok(GetEventsSinceResponse {
        events: mapped_events,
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
            FoundPlace::Here(place) if history.is_current(pinned) => {
                history.cursor(place.seq, &place.event_id)
            }
            _ => return Err(AppError::bad_request("Invalid params")),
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
            let in_vault_since = format_timestamp(item.in_vault_since);
            BootstrapItemResponse::compose(item.into(), attachments, in_vault_since)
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

fn sync_event_dto(event: DbSyncEventRow) -> Result<SyncEventDto, AppError> {
    let metadata = match event.metadata {
        Some(value) => Some(
            serde_json::from_str::<serde_json::Value>(&value).map_err(|e| {
                tracing::error!(error = %e, "Failed to parse sync event metadata");
                AppError::internal("Failed to parse sync event metadata")
            })?,
        ),
        None => None,
    };

    Ok(SyncEventDto {
        id: event.id,
        event_type: event.event_type,
        entity_id: event.entity_id,
        entity_type: event.entity_type,
        vault_id: event.vault_id,
        version: event.version,
        client_id: event.client_id,
        user_id: event.user_id,
        metadata,
        timestamp: timestamp_millis(event.created_at),
    })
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
) -> Result<std::collections::HashMap<String, Vec<BootstrapAttachmentResponse>>, AppError> {
    let item_ids: Vec<String> = items.iter().map(|item| item.id.clone()).collect();
    let attachment_rows = load_bootstrap_attachment_rows(connection, &item_ids).await?;

    let mut grouped = std::collections::HashMap::<String, Vec<BootstrapAttachmentResponse>>::new();
    for attachment in attachment_rows {
        grouped
            .entry(attachment.item_id.clone())
            .or_default()
            .push(BootstrapAttachmentResponse::compose(attachment.into()));
    }

    Ok(grouped)
}

pub(crate) mod http;
#[cfg(test)]
mod members_tests;
pub(crate) mod pubsub;
pub(crate) mod records;
pub(crate) mod shape;
pub(crate) mod sse;
#[cfg(test)]
#[path = "tests.rs"]
mod tests;
