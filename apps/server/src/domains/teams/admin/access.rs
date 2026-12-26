use crate::shared::format_timestamp;
use serde::Serialize;
use sqlx::{query_as, query_scalar, PgPool};
use time::OffsetDateTime;
use utoipa::ToSchema;

use crate::{
    db::enums::{ShareLinkAccessMode, ShareLinkStatus, VaultRole, VaultType},
    error::AppError,
    shared::transaction::database_error,
};

use super::authorize_team_admin;
use crate::domains::teams::audit::mask_ip;

/// Newest-first caps. The console shows a member's footprint, not an archive.
const MAX_SHARE_LINKS: i64 = 100;
const MAX_SESSIONS: i64 = 50;

#[derive(Debug, Clone, sqlx::FromRow)]
struct MemberVaultRow {
    id: String,
    name: String,
    vault_type: VaultType,
    role: VaultRole,
    granted_at: OffsetDateTime,
    item_count: i64,
}

#[derive(Debug, Clone, sqlx::FromRow)]
struct MemberSessionRow {
    id: String,
    device_name: Option<String>,
    platform: Option<String>,
    browser_name: Option<String>,
    os_name: Option<String>,
    ip_address: Option<String>,
    created_at: OffsetDateTime,
    last_active_at: OffsetDateTime,
    expires_at: OffsetDateTime,
}

#[derive(Debug, Clone, sqlx::FromRow)]
struct MemberShareLinkRow {
    id: String,
    item_id: String,
    status: ShareLinkStatus,
    access_mode: ShareLinkAccessMode,
    access_count: i32,
    max_access_count: Option<i32>,
    expires_at: OffsetDateTime,
    created_at: OffsetDateTime,
    last_accessed_at: Option<OffsetDateTime>,
    allowed_email: Option<String>,
}

/// Team vaults the member can decrypt, i.e. the vaults they hold a wrapped key for.
///
/// Scoped to `team_id`: a member's personal vaults are deliberately invisible to admins.
async fn load_member_vaults(
    pool: &PgPool,
    team_id: &str,
    user_id: &str,
    admin_id: &str,
) -> Result<Vec<MemberVaultRow>, AppError> {
    query_as::<_, MemberVaultRow>(
        "SELECT v.id,
                v.name,
                v.type::text AS vault_type,
                vk.role::text AS role,
                vk.created_at AS granted_at,
                (SELECT COUNT(*) FROM item i WHERE i.vault_id = v.id AND i.deleted_at IS NULL) AS item_count
         FROM vault_key vk
         INNER JOIN vault v ON vk.vault_id = v.id
         WHERE vk.user_id = $1 AND v.team_id = $2 AND stays_with($3, v.id)
         ORDER BY v.name ASC",
    )
    .bind(user_id)
    .bind(team_id)
    .bind(admin_id)
    .fetch_all(pool)
    .await
    .map_err(|error| database_error(error, "Failed to load member vaults"))
}

/// The member's devices: the most recent unexpired Session of each. Every tab of a browser has its own.
async fn load_member_sessions(
    pool: &PgPool,
    user_id: &str,
) -> Result<Vec<MemberSessionRow>, AppError> {
    query_as::<_, MemberSessionRow>(
        "SELECT * FROM (
             SELECT DISTINCT ON (platform, COALESCE(client_id, id))
                    id, device_name, platform, browser_name, os_name, ip_address,
                    created_at, last_active_at, expires_at
             FROM session
             WHERE user_id = $1 AND expires_at > now()
             ORDER BY platform, COALESCE(client_id, id), last_active_at DESC
         ) AS device
         ORDER BY last_active_at DESC
         LIMIT $2",
    )
    .bind(user_id)
    .bind(MAX_SESSIONS)
    .fetch_all(pool)
    .await
    .map_err(|error| database_error(error, "Failed to load member sessions"))
}

/// Share links to Items of the Team that the member created since they joined, newest first, capped at
/// [`MAX_SHARE_LINKS`]. While the admin travels, only those to Items that stay with them.
async fn load_member_share_links(
    pool: &PgPool,
    team_id: &str,
    user_id: &str,
    admin_id: &str,
) -> Result<Vec<MemberShareLinkRow>, AppError> {
    query_as::<_, MemberShareLinkRow>(
        "SELECT sl.id, sl.item_id, sl.status::text AS status, sl.access_mode::text AS access_mode,
                sl.access_count, sl.max_access_count, sl.expires_at, sl.created_at, sl.last_accessed_at, sl.allowed_email
         FROM share_link sl
         INNER JOIN item i ON i.id = sl.item_id
         INNER JOIN vault v ON v.id = i.vault_id AND v.team_id = $4
         WHERE sl.created_by_id = $1
           AND sl.created_at >= (SELECT u.team_joined_at FROM \"user\" u WHERE u.id = $1)
           AND stays_with($3, i.vault_id)
         ORDER BY sl.created_at DESC
         LIMIT $2",
    )
    .bind(user_id)
    .bind(MAX_SHARE_LINKS)
    .bind(admin_id)
    .bind(team_id)
    .fetch_all(pool)
    .await
    .map_err(|error| database_error(error, "Failed to load member share links"))
}

/// Total share links created by the member since they joined, so the UI can say when its list is capped.
async fn count_member_share_links(
    pool: &PgPool,
    team_id: &str,
    user_id: &str,
    admin_id: &str,
) -> Result<i64, AppError> {
    query_scalar::<_, i64>("SELECT COUNT(*) FROM share_link sl INNER JOIN item i ON i.id = sl.item_id INNER JOIN vault v ON v.id = i.vault_id AND v.team_id = $3 WHERE sl.created_by_id = $1 AND sl.created_at >= (SELECT u.team_joined_at FROM \"user\" u WHERE u.id = $1) AND stays_with($2, i.vault_id)")
        .bind(user_id)
        .bind(admin_id)
        .bind(team_id)
        .fetch_one(pool)
        .await
        .map_err(|error| database_error(error, "Failed to count member share links"))
}

/// Whether `user_id` belongs to `team_id`. Guards cross-team lookups.
async fn is_team_member(pool: &PgPool, team_id: &str, user_id: &str) -> Result<bool, AppError> {
    query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM \"user\" WHERE id = $1 AND team_id = $2)")
        .bind(user_id)
        .bind(team_id)
        .fetch_one(pool)
        .await
        .map_err(|error| database_error(error, "Failed to verify team membership"))
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MemberVaultAccessResponse {
    pub id: String,
    pub name: String,
    pub vault_type: VaultType,
    pub role: VaultRole,
    pub granted_at: String,
    pub item_count: u32,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MemberDeviceResponse {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub platform: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub browser_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub os_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub masked_ip: Option<String>,
    pub created_at: String,
    pub last_active_at: String,
    pub expires_at: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MemberShareLinkResponse {
    pub id: String,
    pub item_id: String,
    pub status: ShareLinkStatus,
    pub access_mode: ShareLinkAccessMode,
    pub access_count: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_access_count: Option<u32>,
    pub expires_at: String,
    pub created_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_accessed_at: Option<String>,
    /// Whom an email-restricted link is for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allowed_email: Option<String>,
    pub is_expired: bool,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MemberAccessResponse {
    #[schema(max_items = 500)]
    pub vaults: Vec<MemberVaultAccessResponse>,
    #[schema(max_items = 500)]
    pub devices: Vec<MemberDeviceResponse>,
    #[schema(max_items = 100)]
    pub share_links: Vec<MemberShareLinkResponse>,
    pub share_link_total: u32,
    pub active_share_link_count: u32,
}

/// The effective access footprint of one team member: what they can decrypt, what
/// they are signed in from, and what they have shared outward.
///
/// Returns an empty footprint rather than an error when the target is outside the
/// caller's team, so the console cannot be used to probe for user existence.
pub(crate) async fn get_member_access(
    pool: &sqlx::PgPool,
    caller_user_id: &str,
    user_id: &str,
) -> Result<MemberAccessResponse, AppError> {
    let admin = authorize_team_admin(pool, caller_user_id).await?;

    if !is_team_member(pool, &admin.team_id, user_id).await? {
        return Ok(empty_access());
    }

    let now = OffsetDateTime::now_utc();
    let vaults = load_member_vaults(pool, &admin.team_id, user_id, caller_user_id).await?;
    let sessions = load_member_sessions(pool, user_id).await?;
    let share_rows = load_member_share_links(pool, &admin.team_id, user_id, caller_user_id).await?;
    let share_link_total =
        count_member_share_links(pool, &admin.team_id, user_id, caller_user_id).await?;

    let share_links: Vec<MemberShareLinkResponse> = share_rows
        .into_iter()
        .map(|row| to_share_link(row, now))
        .collect();
    let active_share_link_count = share_links
        .iter()
        .filter(|link| link.status == ShareLinkStatus::Active && !link.is_expired)
        .count();

    Ok(MemberAccessResponse {
        vaults: vaults.into_iter().map(to_vault_access).collect(),
        devices: sessions.into_iter().map(to_device).collect(),
        share_links,
        share_link_total: to_count(share_link_total),
        active_share_link_count: to_count(active_share_link_count as i64),
    })
}

fn empty_access() -> MemberAccessResponse {
    MemberAccessResponse {
        vaults: Vec::new(),
        devices: Vec::new(),
        share_links: Vec::new(),
        share_link_total: 0,
        active_share_link_count: 0,
    }
}

fn to_vault_access(row: MemberVaultRow) -> MemberVaultAccessResponse {
    MemberVaultAccessResponse {
        id: row.id,
        name: row.name,
        vault_type: row.vault_type,
        role: row.role,
        granted_at: format_timestamp(row.granted_at),
        item_count: to_count(row.item_count),
    }
}

fn to_device(row: MemberSessionRow) -> MemberDeviceResponse {
    MemberDeviceResponse {
        id: row.id,
        device_name: row.device_name,
        platform: row.platform,
        browser_name: row.browser_name,
        os_name: row.os_name,
        masked_ip: mask_ip(row.ip_address.as_deref()),
        created_at: format_timestamp(row.created_at),
        last_active_at: format_timestamp(row.last_active_at),
        expires_at: format_timestamp(row.expires_at),
    }
}

fn to_share_link(row: MemberShareLinkRow, now: OffsetDateTime) -> MemberShareLinkResponse {
    MemberShareLinkResponse {
        id: row.id,
        item_id: row.item_id,
        is_expired: row.status == ShareLinkStatus::Active && row.expires_at <= now,
        status: row.status,
        access_mode: row.access_mode,
        access_count: to_count(row.access_count as i64),
        max_access_count: row.max_access_count.map(|value| to_count(value as i64)),
        expires_at: format_timestamp(row.expires_at),
        created_at: format_timestamp(row.created_at),
        last_accessed_at: row.last_accessed_at.map(format_timestamp),
        allowed_email: row.allowed_email,
    }
}

fn to_count(value: i64) -> u32 {
    value.clamp(0, u32::MAX as i64) as u32
}

#[cfg(test)]
#[path = "access_tests.rs"]
mod tests;
