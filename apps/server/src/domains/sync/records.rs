use sqlx::{
    query_as, query_scalar, types::Json, AssertSqlSafe, FromRow, PgConnection, PgPool, Postgres,
    Transaction,
};

use crate::{
    db::{
        enums::{VaultColor, VaultRole, VaultType},
        models::*,
        pages::{page_ids, Page, PageWeight, PAGE_QUERY_BYTES},
    },
    domains::sync::SyncCursorResponse,
    domains::vaults::{FormerVaultMember, VaultMemberResponse},
    error::AppError,
    shared::transaction::database_error,
};

/// What an Item counts at least, so no more than 204 of them fit into a page.
const BOOTSTRAP_ITEM_BYTES: i64 = 20 * 1024;

// Deleting a vault nulls sync_event.vault_id, so its owner-targeted tombstone stays user-scoped.
// Access revocations are already user-scoped for the same reason.

#[derive(FromRow)]
pub struct BootstrapVersionedVaultRow {
    pub vault_id: String,
    pub vault_name: String,
    pub vault_type: VaultType,
    pub vault_icon: Option<String>,
    pub vault_image_key: Option<String>,
    pub short_form: Option<String>,
    pub color: Option<VaultColor>,
    pub encrypted_vault_key: String,
    pub role: VaultRole,
    pub key_version: i32,
    pub key_rotation_due: bool,
    pub members: Json<Vec<VaultMemberResponse>>,
    pub former_members: Json<Vec<FormerVaultMember>>,
}

pub async fn fetch_user_vault_ids(
    connection: &mut PgConnection,
    user_id: &str,
) -> Result<Vec<String>, AppError> {
    let user_vaults = query_as::<_, DbVaultAccessRow>(
        "SELECT vault_id FROM vault_key WHERE user_id = $1 AND stays_with(user_id, vault_id)",
    )
    .bind(user_id)
    .fetch_all(&mut *connection)
    .await
    .map_err(|error| database_error(error, "Failed to load vault access"))?;

    Ok(user_vaults
        .into_iter()
        .map(|record| record.vault_id)
        .collect())
}

/// The events that this User ($1) may see: those of the Vaults ($2) they are in and not left behind on a
/// journey, and those that are about nobody else.
const VISIBLE: &str = r"(
    (vault_id = ANY($2) AND event_type NOT IN ('vault_deleted', 'vault_access_revoked',
        'travel_mode_updated', 'operation_resolved', 'item_favorite_updated'))
    OR (user_id = $1
        AND (vault_id IS NULL AND entity_type <> 'vault' OR stays_with($1, coalesce(vault_id, entity_id)))
        AND event_type IN ('vault_deleted', 'vault_access_revoked',
            'travel_mode_updated', 'operation_resolved', 'item_favorite_updated'))
)";

/// Everything that one answer reads belongs to the same moment. Otherwise a page could miss an event
/// that was deleted after its place in the log was checked.
pub async fn begin_consistent_read(pool: &PgPool) -> Result<Transaction<'_, Postgres>, AppError> {
    pool.begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .await
        .map_err(|error| database_error(error, "Failed to begin a consistent read"))
}

/// The event log as it is now.
#[derive(FromRow)]
pub struct SyncHistory {
    /// `./bittery restore` makes a new one, and no place from before counts any more. A Device can already
    /// have something whose event it has not read yet.
    id: String,
    /// Up to here the events are gone.
    pruned_through: i64,
    latest_seq: Option<i64>,
    latest_id: Option<String>,
}

/// Stands for the event before the first one.
const BEFORE_ALL_EVENTS: &str = "start";

/// The event that somebody has read up to. It counts for everybody, also for somebody who sees none of the
/// events. A Server that is restored from a backup, in whichever way, gives the same positions to other
/// events, and their IDs are random.
pub struct SyncPlace {
    pub seq: i64,
    pub event_id: String,
}

pub enum FoundPlace {
    Here(SyncPlace),
    /// The Server does not keep events for so long, or it was restored from a backup.
    Gone {
        was_restored: bool,
    },
}

impl SyncHistory {
    pub fn latest(&self) -> SyncCursorResponse {
        let latest = self.latest_seq.zip(self.latest_id.as_deref());
        latest.map_or_else(
            || self.beginning(),
            |(seq, event_id)| self.cursor(seq, event_id),
        )
    }

    /// Before every event that is still in the log.
    pub fn beginning(&self) -> SyncCursorResponse {
        self.cursor(self.pruned_through, BEFORE_ALL_EVENTS)
    }

    pub fn cursor(&self, seq: i64, event_id: &str) -> SyncCursorResponse {
        SyncCursorResponse {
            id: format!("{}_{seq}_{event_id}", self.id),
        }
    }

    pub async fn find(
        &self,
        connection: &mut PgConnection,
        cursor: Option<&str>,
    ) -> Result<FoundPlace, AppError> {
        let named = cursor.map_or(Some((self.id.as_str(), 0, BEFORE_ALL_EVENTS)), |cursor| {
            let (history, place) = cursor.split_once('_')?;
            let (seq, event_id) = place.split_once('_')?;
            Some((history, seq.parse::<i64>().ok()?, event_id))
        });
        let Some((history, seq, event_id)) = named else {
            return Ok(FoundPlace::Gone {
                was_restored: false,
            });
        };
        let is_another_history = history != self.id;
        let is_here = if is_another_history {
            false
        } else if event_id == BEFORE_ALL_EVENTS {
            seq == self.pruned_through
        } else {
            query_scalar("SELECT EXISTS (SELECT 1 FROM sync_event WHERE seq = $1 AND id = $2)")
                .bind(seq)
                .bind(event_id)
                .fetch_one(connection)
                .await
                .map_err(|error| database_error(error, "Failed to find a place in the event log"))?
        };
        Ok(if is_here {
            FoundPlace::Here(SyncPlace {
                seq,
                event_id: event_id.to_owned(),
            })
        } else {
            FoundPlace::Gone {
                was_restored: is_another_history || seq > self.pruned_through,
            }
        })
    }
}

pub async fn load_sync_history(connection: &mut PgConnection) -> Result<SyncHistory, AppError> {
    query_as("SELECT history.id, history.pruned_through, latest.seq AS latest_seq, latest.id AS latest_id FROM sync_history history LEFT JOIN (SELECT seq, id FROM sync_event ORDER BY seq DESC LIMIT 1) latest ON true")
        .fetch_one(&mut *connection)
        .await
        .map_err(|error| database_error(error, "Failed to load the sync history"))
}

pub async fn fetch_visible_events_since(
    connection: &mut PgConnection,
    user_id: &str,
    target_vault_ids: &[String],
    cursor_seq: i64,
    limit: i32,
) -> Result<Page<DbSyncEventRow>, AppError> {
    let weights = query_as::<_, PageWeight>(AssertSqlSafe(format!(
        r#"WITH candidates AS (
            SELECT id, ROW_NUMBER() OVER (ORDER BY seq ASC)::bigint AS position,
                   (4096 + octet_length(id) + octet_length(event_type::text)
                    + octet_length(entity_id) + octet_length(entity_type::text)
                    + coalesce(octet_length(vault_id), 0) + coalesce(octet_length(client_id), 0)
                    + octet_length(user_id) + coalesce(octet_length(metadata), 0))::bigint AS estimated_bytes
            FROM sync_event
            WHERE {VISIBLE} AND seq > $3 ORDER BY seq ASC LIMIT $4
        ), weighted AS (
            SELECT id, position, count(*) OVER ()::bigint AS candidate_count,
                   sum(estimated_bytes) OVER (ORDER BY position)::bigint AS cumulative_bytes
            FROM candidates
        )
        SELECT id, position, candidate_count, cumulative_bytes FROM weighted
        WHERE cumulative_bytes <= $5 OR position = 1 ORDER BY position"#
    )))
    .bind(user_id)
    .bind(target_vault_ids)
    .bind(cursor_seq)
    .bind(limit + 1)
    .bind(PAGE_QUERY_BYTES)
    .fetch_all(&mut *connection)
    .await
    .map_err(|error| database_error(error, "Failed to size sync event page"))?;

    let Page {
        rows: event_ids,
        has_more,
    } = page_ids(weights)?;
    let rows = query_as::<_, DbSyncEventRow>(
        "SELECT id, seq, event_type::text AS event_type, entity_id, entity_type::text AS entity_type, vault_id, version, client_id, user_id, metadata, created_at FROM sync_event WHERE id = ANY($1) ORDER BY array_position($1::text[], id)",
    )
    .bind(&event_ids)
    .fetch_all(&mut *connection)
    .await
    .map_err(|error| database_error(error, "Failed to materialize bounded sync event page"))?;
    Ok(Page { rows, has_more })
}

pub async fn fetch_bootstrap_items(
    connection: &mut PgConnection,
    user_id: &str,
    cursor: Option<&str>,
    limit: i32,
) -> Result<Page<DbBootstrapItemRow>, AppError> {
    fetch_scoped_bootstrap_items(connection, user_id, cursor, limit, None).await
}

pub(super) async fn fetch_bootstrap_item(
    connection: &mut PgConnection,
    user_id: &str,
    item_id: &str,
) -> Result<DbBootstrapItemRow, AppError> {
    fetch_scoped_bootstrap_items(connection, user_id, None, 1, Some(item_id))
        .await?
        .rows
        .pop()
        .ok_or_else(|| AppError::not_found("Item not found"))
}

async fn fetch_scoped_bootstrap_items(
    connection: &mut PgConnection,
    user_id: &str,
    cursor: Option<&str>,
    limit: i32,
    item_id: Option<&str>,
) -> Result<Page<DbBootstrapItemRow>, AppError> {
    // No Item can become larger than a page. If one is all the same, the others still arrive.
    // Keep the exact-identity query indexable even when PostgreSQL chooses a generic plan.
    let item_filter = if item_id.is_some() {
        "i.id = $5"
    } else {
        "$5::text IS NULL"
    };
    // The Items come in their order, and measuring them ends as soon as the page is full: `OFFSET 0` keeps
    // PostgreSQL from measuring all of them first.
    let weights = query_as::<_, PageWeight>(AssertSqlSafe(format!(r#"WITH sized AS (
            SELECT visible.id, size.estimated_bytes
            FROM (SELECT i.id FROM item i
                WHERE EXISTS (SELECT 1 FROM vault_key access WHERE access.vault_id = i.vault_id AND access.user_id = $1
                    AND stays_with(access.user_id, access.vault_id))
                  AND ($2::text IS NULL OR i.id > $2)
                  AND {item_filter}
                ORDER BY i.id ASC OFFSET 0) visible
            CROSS JOIN LATERAL (SELECT ({BOOTSTRAP_ITEM_BYTES} + octet_length(i.id) + octet_length(i.vault_id) + octet_length(i.category::text)
                    + octet_length(i.encrypted_data) + octet_length(i.encryption_iv)
                    + octet_length(i.encryption_algorithm) + octet_length(i.last_modified_by)
                    + coalesce((SELECT sum(1024 + octet_length(a.id) + octet_length(a.item_id)
                        + octet_length(a.vault_id) + octet_length(a.blob_vault_id) + octet_length(a.storage_key) + octet_length(a.encrypted_name)
                        + octet_length(a.encrypted_content_type) + octet_length(a.encryption_iv)
                        + coalesce(octet_length(a.encrypted_content_type_iv), 0)
                        + octet_length(a.encryption_algorithm) + coalesce(octet_length(a.uploaded_by), 0))
                      FROM item_attachment a WHERE a.item_id = i.id), 0)
                    + coalesce((SELECT octet_length(v.name) + octet_length(v.type::text)
                        + coalesce(octet_length(v.icon), 0) + coalesce(octet_length(v.image_key), 0)
                        + octet_length(vk.encrypted_vault_key) + octet_length(vk.role::text)
                      FROM vault v JOIN vault_key vk ON vk.vault_id = v.id
                      WHERE v.id = i.vault_id AND vk.user_id = $1 LIMIT 1), 4096))::bigint AS estimated_bytes
                FROM item i WHERE i.id = visible.id OFFSET 0) size
            WHERE $5::text IS NOT NULL OR size.estimated_bytes <= $4
            ORDER BY visible.id ASC LIMIT $3
        ), candidates AS (
            SELECT id, ROW_NUMBER() OVER (ORDER BY id ASC)::bigint AS position, estimated_bytes FROM sized
        ), weighted AS (
            SELECT id, position, count(*) OVER ()::bigint AS candidate_count,
                   sum(estimated_bytes) OVER (ORDER BY position)::bigint AS cumulative_bytes
            FROM candidates
        )
        SELECT id, position, candidate_count, cumulative_bytes FROM weighted
        WHERE cumulative_bytes <= $4 OR position = 1 ORDER BY position"#)),
    )
    .bind(user_id)
    .bind(cursor)
    // One more says whether another page follows.
    .bind(i64::from(limit).min(PAGE_QUERY_BYTES / BOOTSTRAP_ITEM_BYTES) + 1)
    .bind(PAGE_QUERY_BYTES)
    .bind(item_id)
    .fetch_all(&mut *connection)
    .await
    .map_err(|error| database_error(error, "Failed to size bootstrap item page"))?;
    let Page {
        rows: item_ids,
        has_more,
    } = page_ids(weights)?;
    let rows = query_as::<_, DbBootstrapItemRow>(AssertSqlSafe(format!(
        "SELECT {BOOTSTRAP_ITEM_COLUMNS} FROM item WHERE id = ANY($1) ORDER BY array_position($1::text[], id)"
    )))
    .bind(&item_ids)
    .bind(user_id)
    .fetch_all(&mut *connection)
    .await
    .map_err(|error| database_error(error, "Failed to materialize bounded bootstrap item page"))?;
    Ok(Page { rows, has_more })
}

pub async fn fetch_bootstrap_vaults(
    connection: &mut PgConnection,
    user_id: &str,
    cursor: Option<&str>,
    limit: i32,
) -> Result<Page<BootstrapVersionedVaultRow>, AppError> {
    let weights = query_as::<_, PageWeight>(
        r#"WITH candidates AS (
            SELECT vk.vault_id AS id, ROW_NUMBER() OVER (ORDER BY vk.vault_id ASC)::bigint AS position,
                   (4096 + octet_length(vk.vault_id) + octet_length(v.name) + octet_length(v.type::text)
                    + coalesce(octet_length(v.icon), 0) + coalesce(octet_length(v.image_key), 0)
                    + octet_length(vk.encrypted_vault_key) + octet_length(vk.role::text)
                    + (SELECT sum(128 + octet_length(u.id) + octet_length(u.name) + octet_length(u.email))
                       FROM vault_key member JOIN "user" u ON u.id = member.user_id
                       WHERE member.vault_id = vk.vault_id)
                    + (SELECT coalesce(sum(128 + octet_length(former.user_id) + octet_length(former.name)), 0)
                       FROM vault_former_member former WHERE former.vault_id = vk.vault_id))::bigint AS estimated_bytes
            FROM vault_key vk
            INNER JOIN vault v ON v.id = vk.vault_id
            WHERE vk.user_id = $1 AND stays_with(vk.user_id, vk.vault_id)
              AND ($2::text IS NULL OR vk.vault_id > $2)
            ORDER BY vk.vault_id ASC LIMIT $3
        ), weighted AS (
            SELECT id, position, count(*) OVER ()::bigint AS candidate_count,
                   sum(estimated_bytes) OVER (ORDER BY position)::bigint AS cumulative_bytes
            FROM candidates
        )
        SELECT id, position, candidate_count, cumulative_bytes FROM weighted
        WHERE cumulative_bytes <= $4 OR position = 1 ORDER BY position"#,
    )
    .bind(user_id)
    .bind(cursor)
    .bind(limit + 1)
    .bind(PAGE_QUERY_BYTES)
    .fetch_all(&mut *connection)
    .await
    .map_err(|error| database_error(error, "Failed to size bootstrap vault page"))?;
    let Page {
        rows: vault_ids,
        has_more,
    } = page_ids(weights)?;
    let rows = query_as::<_, BootstrapVersionedVaultRow>(
        "SELECT vk.vault_id, v.name AS vault_name, v.type::text AS vault_type, v.icon AS vault_icon, v.image_key AS vault_image_key, v.short_form, v.color, vk.encrypted_vault_key, vk.role::text AS role, v.key_version, v.key_rotation_due, (SELECT jsonb_agg(jsonb_build_object('userId', u.id, 'name', u.name, 'email', u.email, 'role', member.role) ORDER BY member.created_at, u.id) FROM vault_key member JOIN \"user\" u ON u.id = member.user_id WHERE member.vault_id = v.id) AS members, CASE WHEN vk.role IN ('owner', 'admin') THEN (SELECT coalesce(jsonb_agg(jsonb_build_object('userId', former.user_id, 'name', former.name, 'accessEndedAt', to_char(former.access_ended_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"')) ORDER BY former.access_ended_at DESC, former.user_id), '[]') FROM vault_former_member former WHERE former.vault_id = v.id) ELSE '[]' END AS former_members FROM vault_key vk INNER JOIN vault v ON vk.vault_id = v.id WHERE vk.user_id = $1 AND vk.vault_id = ANY($2) ORDER BY array_position($2::text[], vk.vault_id)",
    )
    .bind(user_id)
    .bind(&vault_ids)
    .fetch_all(&mut *connection)
    .await
    .map_err(|error| database_error(error, "Failed to materialize bounded bootstrap vault page"))?;
    Ok(Page { rows, has_more })
}

pub async fn load_bootstrap_attachment_rows(
    connection: &mut PgConnection,
    item_ids: &[String],
) -> Result<Vec<DbBootstrapAttachmentRow>, AppError> {
    query_as::<_, DbBootstrapAttachmentRow>(
		"SELECT id, item_id, vault_id, blob_vault_id, storage_key, encrypted_attachment_key, attachment_key_iv, attachment_key_algorithm, envelope_version, encrypted_name, encrypted_content_type, encryption_iv, encrypted_content_type_iv, encryption_algorithm, file_size, uploaded_by, created_at FROM item_attachment WHERE item_id = ANY($1) ORDER BY created_at ASC",
	)
	.bind(item_ids)
	.fetch_all(&mut *connection)
	.await
	.map_err(|error| database_error(error, "Failed to load bootstrap attachments"))
}
