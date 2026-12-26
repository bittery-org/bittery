use sqlx::FromRow;
use time::OffsetDateTime;

use crate::db::enums::{ItemCategory, SyncEntityType, SyncEventType};

#[derive(Clone, Debug, FromRow)]
pub struct DbVaultAccessRow {
    pub vault_id: String,
}

#[derive(Clone, Debug, FromRow)]
pub struct DbSyncEventRow {
    pub id: String,
    pub seq: i64,
    pub event_type: SyncEventType,
    pub entity_id: String,
    pub entity_type: SyncEntityType,
    pub created_at: OffsetDateTime,
}

/// Column list for `item` SELECTs that populate `DbBootstrapItemRow`.
/// Must stay in sync with that struct's field order and casts. `$2` is the User who looks, because
/// everybody has their own Favorites.
pub(crate) const BOOTSTRAP_ITEM_COLUMNS: &str = "id, vault_id, category::text AS category, EXISTS (SELECT 1 FROM item_favorite WHERE item_favorite.item_id = item.id AND item_favorite.user_id = $2) AS favorite, encrypted_data, encryption_iv, encryption_algorithm, version, encryption_version, encrypted_by_user_id, last_modified_by, created_at, updated_at, deleted_at, in_vault_since";

#[derive(Clone, Debug, FromRow)]
pub struct DbBootstrapItemRow {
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
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
    pub deleted_at: Option<OffsetDateTime>,
    pub in_vault_since: OffsetDateTime,
}

#[derive(Clone, Debug, FromRow)]
pub struct DbBootstrapAttachmentRow {
    pub id: String,
    pub item_id: String,
    pub vault_id: String,
    pub blob_vault_id: String,
    pub storage_key: String,
    pub encrypted_attachment_key: String,
    pub attachment_key_iv: String,
    pub attachment_key_algorithm: String,
    pub envelope_version: i32,
    pub encrypted_name: String,
    pub encrypted_content_type: String,
    pub encryption_iv: String,
    pub encrypted_content_type_iv: String,
    pub encryption_algorithm: String,
    pub file_size: i32,
    pub uploaded_by: String,
    pub created_at: OffsetDateTime,
}
