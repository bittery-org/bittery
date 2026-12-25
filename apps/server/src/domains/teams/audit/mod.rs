use std::collections::HashMap;

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{query_as, PgPool};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

use crate::{db::enums::TeamRole, error::AppError, shared::transaction::database_error};

use super::admin::authorize_team_admin;

pub(crate) mod routes;

#[derive(Debug, sqlx::FromRow)]
pub(super) struct AuditActorRow {
    pub(super) team_id: Option<String>,
    pub(super) role: TeamRole,
}

#[derive(Debug, Clone, sqlx::FromRow)]
struct TeamMemberRow {
    id: String,
    name: Option<String>,
    email: Option<String>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
struct AuditEventRow {
    id: String,
    user_id: String,
    action: String,
    entity_type: Option<String>,
    entity_id: Option<String>,
    ip_address: Option<String>,
    user_agent: Option<String>,
    metadata: Option<String>,
    failed: bool,
    created_at: OffsetDateTime,
}

#[derive(Debug, Clone, sqlx::FromRow)]
struct ShareAccessEventRow {
    id: String,
    share_link_id: String,
    created_by_id: String,
    accessed_by_email: Option<String>,
    ip_address: Option<String>,
    user_agent: Option<String>,
    success: bool,
    failure_reason: Option<String>,
    tries: i32,
    accessed_at: OffsetDateTime,
}

/// Flat filter for audit/share-access event queries. The database applies all of it, so a page is only
/// short when there is nothing more to find.
struct AuditEventFilter<'a> {
    /// Who reads the log. While they travel, they hear of nothing that does not stay with them.
    reader_id: &'a str,
    member_ids: &'a [String],
    actor_user_id: Option<&'a str>,
    from: Option<OffsetDateTime>,
    to: Option<OffsetDateTime>,
    search_pattern: Option<&'a str>,
    after: Option<&'a Place>,
    /// One more than the page has, to know whether there is another one.
    limit: i64,
}

/// Where the page before ended. The newest event comes first, and of two at one time the one of the log
/// comes before the opened link.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Place {
    at: OffsetDateTime,
    source: EventSource,
    id: String,
}

pub(super) async fn load_actor(pool: &PgPool, user_id: &str) -> Result<AuditActorRow, AppError> {
    query_as::<_, AuditActorRow>(
        "SELECT team_id, role::text AS role FROM \"user\" WHERE id = $1 LIMIT 1",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await
    .map_err(|error| database_error(error, "Failed to load team actor"))?
    .ok_or_else(|| AppError::not_found("Team not found"))
}

async fn load_team_members(pool: &PgPool, team_id: &str) -> Result<Vec<TeamMemberRow>, AppError> {
    query_as::<_, TeamMemberRow>("SELECT id, name, email FROM \"user\" WHERE team_id = $1")
        .bind(team_id)
        .fetch_all(pool)
        .await
        .map_err(|error| database_error(error, "Failed to load team members"))
}

/// What a Member did before they joined is not the Team's to see.
async fn load_audit_events(
    pool: &PgPool,
    filter: &AuditEventFilter<'_>,
    action_group: &str,
    result_filter: &str,
) -> Result<Vec<AuditEventRow>, AppError> {
    query_as::<_, AuditEventRow>(
		"SELECT *
		 FROM (
		   SELECT id, user_id, action, entity_type, entity_id, ip_address, user_agent, metadata, created_at,
		     action LIKE '%\\_rejected' OR action LIKE '%\\_failed' OR action = 'recovery_verification_locked' AS failed
		   FROM audit_log
		 ) AS event
		 WHERE user_id = ANY($1)
		   AND created_at >= (SELECT u.team_joined_at FROM \"user\" u WHERE u.id = event.user_id)
		   AND ($2::text IS NULL OR user_id = $2)
		   AND ($3::timestamptz IS NULL OR created_at >= $3)
		   AND ($4::timestamptz IS NULL OR created_at <= $4)
		   AND (
		     $5::text IS NULL
		     OR action ILIKE $5
		     OR COALESCE(entity_type, '') ILIKE $5
		     OR COALESCE(entity_id, '') ILIKE $5
		     OR user_id ILIKE $5
		     OR COALESCE(metadata, '') ILIKE $5
		   )
		   AND (
		     $6::text = 'all'
		     OR ($6::text = 'other' AND action NOT ILIKE ALL(ARRAY['team\\_%', 'vault\\_%', 'item\\_%', 'share\\_%']) AND action <> ALL($7))
		     OR ($6::text = 'team' AND action ILIKE 'team_%')
		     OR ($6::text = 'vault' AND action ILIKE 'vault_%')
		     OR ($6::text = 'item' AND action ILIKE 'item_%')
		     OR ($6::text = 'share' AND action ILIKE 'share_%')
		     OR ($6::text = 'auth' AND action = ANY($7))
		   )
		   AND ($8::text = 'all' OR failed = ($8::text = 'failure'))
		   AND ($9::timestamptz IS NULL OR created_at < $9 OR (created_at = $9 AND $10 AND id COLLATE \"C\" < $11))
		   AND (
		     NOT EXISTS (SELECT 1 FROM user_travel_mode WHERE user_id = $12)
		     OR CASE entity_type
		       WHEN 'vault' THEN stays_with($12, entity_id)
		       WHEN 'item' THEN stays_with($12, metadata::jsonb->>'vaultId') AND NOT EXISTS (SELECT 1 FROM item i WHERE i.id = entity_id AND NOT stays_with($12, i.vault_id))
		       WHEN 'share_link' THEN EXISTS (SELECT 1 FROM share_link sl JOIN item i ON i.id = sl.item_id WHERE sl.id = entity_id AND stays_with($12, i.vault_id))
		       ELSE metadata IS NULL OR stays_with($12, metadata::jsonb->>'vaultId')
		     END
		   )
		 ORDER BY created_at DESC, id COLLATE \"C\" DESC
		 LIMIT $13",
	)
	.bind(filter.member_ids)
	.bind(filter.actor_user_id)
	.bind(filter.from)
	.bind(filter.to)
	.bind(filter.search_pattern)
	.bind(action_group)
	.bind(AUTH_ACTIONS)
	.bind(result_filter)
	.bind(filter.after.map(|after| after.at))
	.bind(filter.after.is_some_and(|after| after.source == EventSource::AuditLog))
	.bind(filter.after.map(|after| after.id.as_str()))
	.bind(filter.reader_id)
	.bind(filter.limit)
	.fetch_all(pool)
	.await
	.map_err(|error| database_error(error, "Failed to load audit events"))
}

async fn load_share_access_events(
    pool: &PgPool,
    filter: &AuditEventFilter<'_>,
    result_filter: &str,
) -> Result<Vec<ShareAccessEventRow>, AppError> {
    query_as::<_, ShareAccessEventRow>(
		"SELECT sal.id, sal.share_link_id, sl.created_by_id, sal.accessed_by_email, sal.ip_address, sal.user_agent, sal.success, sal.failure_reason, sal.tries, sal.accessed_at
		 FROM share_access_log sal
		 INNER JOIN share_link sl ON sal.share_link_id = sl.id
		 INNER JOIN item i ON i.id = sl.item_id
		 INNER JOIN vault v ON v.id = i.vault_id AND v.team_id = (SELECT team_id FROM \"user\" WHERE id = $10)
		 WHERE sl.created_by_id = ANY($1)
		   AND sl.created_at >= (SELECT u.team_joined_at FROM \"user\" u WHERE u.id = sl.created_by_id)
		   AND ($2::text IS NULL OR sl.created_by_id = $2)
		   AND ($3::timestamptz IS NULL OR sal.accessed_at >= $3)
		   AND ($4::timestamptz IS NULL OR sal.accessed_at <= $4)
		   AND (
		     $5::text IS NULL
		     OR sal.share_link_id ILIKE $5
		     OR COALESCE(sal.accessed_by_email, '') ILIKE $5
		     OR COALESCE(sal.failure_reason, '') ILIKE $5
		   )
		   AND (
		     $6::text = 'all'
		     OR ($6::text = 'success' AND sal.success = true)
		     OR ($6::text = 'failure' AND sal.success = false)
		   )
		   AND ($7::timestamptz IS NULL OR sal.accessed_at < $7 OR (sal.accessed_at = $7 AND ($8 OR sal.id COLLATE \"C\" < $9)))
		   AND stays_with($10, i.vault_id)
		 ORDER BY sal.accessed_at DESC, sal.id COLLATE \"C\" DESC
		 LIMIT $11",
	)
	.bind(filter.member_ids)
	.bind(filter.actor_user_id)
	.bind(filter.from)
	.bind(filter.to)
	.bind(filter.search_pattern)
	.bind(result_filter)
	.bind(filter.after.map(|after| after.at))
	.bind(filter.after.is_some_and(|after| after.source == EventSource::AuditLog))
	.bind(filter.after.map(|after| after.id.as_str()))
	.bind(filter.reader_id)
	.bind(filter.limit)
	.fetch_all(pool)
	.await
	.map_err(|error| database_error(error, "Failed to load share access events"))
}

pub(crate) const DEFAULT_LIMIT: u32 = 50;
pub(crate) const MAX_LIMIT: u32 = 100;

const AUTH_ACTIONS: &[&str] = &[
    "sign_in",
    "sign_in_failed",
    "recovery_code_accepted",
    "recovery_code_failed",
    "recovery_verification_locked",
    "password_reset_via_recovery",
    "logout_all",
    "email_changed",
    "password_changed",
    "secret_key_regenerated",
    "device_revoked",
    "account_deleted",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamEventsInput {
    pub cursor: Option<String>,
    pub limit: Option<u32>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub action_group: Option<AuditActionGroupFilter>,
    pub actor_user_id: Option<String>,
    pub result: Option<AuditResultFilter>,
    pub search: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AuditActionGroupFilter {
    Auth,
    Team,
    Vault,
    Item,
    Share,
    Other,
    All,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AuditResultFilter {
    Success,
    Failure,
    All,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EventSource {
    AuditLog,
    ShareAccessLog,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AuditActionGroup {
    Auth,
    Team,
    Vault,
    Item,
    Share,
    Other,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum TeamEventResult {
    Success,
    Failure,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamEventActor {
    pub user_id: Option<String>,
    pub name: Option<String>,
    pub email: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamEventEntity {
    pub r#type: Option<String>,
    pub id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamEventNetwork {
    pub masked_ip: Option<String>,
    pub masked_user_agent: Option<String>,
    pub full_ip: Option<String>,
    pub full_user_agent: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamEvent {
    pub id: String,
    pub timestamp: String,
    pub source: EventSource,
    pub action: String,
    pub action_group: AuditActionGroup,
    pub actor: TeamEventActor,
    pub entity: TeamEventEntity,
    pub result: TeamEventResult,
    pub network: TeamEventNetwork,
    pub metadata: Option<Value>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamEventsResponse {
    pub events: Vec<TeamEvent>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct CursorPayload {
    timestamp: String,
    source: EventSource,
    id: String,
}

pub(crate) async fn get_team_events(
    pool: &sqlx::PgPool,
    user_id: &str,
    input: TeamEventsInput,
) -> Result<TeamEventsResponse, AppError> {
    let team_id = authorize_team_admin(pool, user_id).await?.team_id;

    let members = load_team_members(pool, &team_id).await?;
    let member_map = HashMap::<String, TeamMemberRow>::from_iter(
        members
            .iter()
            .cloned()
            .map(|member| (member.id.clone(), member)),
    );
    let member_ids: Vec<String> = members.iter().map(|member| member.id.clone()).collect();
    if member_ids.is_empty() {
        return Ok(TeamEventsResponse {
            events: Vec::new(),
            next_cursor: None,
        });
    }

    if let Some(actor_user_id) = input.actor_user_id.as_ref() {
        if !member_map.contains_key(actor_user_id) {
            return Ok(TeamEventsResponse {
                events: Vec::new(),
                next_cursor: None,
            });
        }
    }

    let normalized = normalize_input(&input)?;
    let filter = AuditEventFilter {
        member_ids: &member_ids,
        actor_user_id: normalized.actor_user_id.as_deref(),
        from: normalized.from,
        to: normalized.to,
        search_pattern: normalized.search_pattern.as_deref(),
        reader_id: user_id,
        after: normalized.after.as_ref(),
        limit: i64::from(normalized.limit) + 1,
    };
    let include_share = matches!(
        normalized.action_group,
        AuditActionGroupFilter::All | AuditActionGroupFilter::Share
    );

    let audit_rows = load_audit_events(
        pool,
        &filter,
        normalized.action_group.as_str(),
        normalized.result.as_str(),
    )
    .await?;

    let share_rows = if include_share {
        load_share_access_events(pool, &filter, normalized.result.as_str()).await?
    } else {
        Vec::new()
    };

    let mut events: Vec<(Place, TeamEvent)> = Vec::new();
    for row in audit_rows {
        let place = Place {
            at: row.created_at,
            source: EventSource::AuditLog,
            id: row.id.clone(),
        };
        events.push((place, to_audit_event(row, &member_map)));
    }
    for row in share_rows {
        let place = Place {
            at: row.accessed_at,
            source: EventSource::ShareAccessLog,
            id: row.id.clone(),
        };
        events.push((place, to_share_access_event(row, &member_map)));
    }
    events.sort_by(|(one, _), (other, _)| newest_first(one, other));

    let limit = normalized.limit as usize;
    let has_more = events.len() > limit;
    events.truncate(limit);
    let last = events.last().filter(|_| has_more);
    Ok(TeamEventsResponse {
        next_cursor: last.map(|(place, _)| encode_cursor(place)),
        events: events.into_iter().map(|(_, event)| event).collect(),
    })
}

fn normalize_input(input: &TeamEventsInput) -> Result<NormalizedInput, AppError> {
    let limit = input.limit.unwrap_or(DEFAULT_LIMIT).min(MAX_LIMIT);
    let action_group = input.action_group.unwrap_or(AuditActionGroupFilter::All);
    let result = input.result.unwrap_or(AuditResultFilter::All);
    let from = input.from.as_deref().map(parse_timestamp).transpose()?;
    let to = input.to.as_deref().map(parse_timestamp).transpose()?;
    if let (Some(from), Some(to)) = (from, to) {
        if from > to {
            return Err(AppError::bad_request(
                "The from date must be before the to date",
            ));
        }
    }

    let after = input.cursor.as_deref().map(decode_cursor).transpose()?;
    let search_pattern = input.search.as_deref().and_then(|value| {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(format!("%{trimmed}%"))
        }
    });

    Ok(NormalizedInput {
        limit,
        from,
        to,
        action_group,
        actor_user_id: input.actor_user_id.clone(),
        result,
        search_pattern,
        after,
    })
}

fn parse_timestamp(value: &str) -> Result<OffsetDateTime, AppError> {
    OffsetDateTime::parse(value, &Rfc3339)
        .map_err(|_| AppError::bad_request("Invalid RFC3339 timestamp"))
}

fn decode_cursor(raw: &str) -> Result<Place, AppError> {
    let decoded = URL_SAFE_NO_PAD
        .decode(raw)
        .map_err(|_| AppError::bad_request("Invalid pagination cursor"))?;
    let cursor = serde_json::from_slice::<CursorPayload>(&decoded)
        .map_err(|_| AppError::bad_request("Invalid pagination cursor"))?;
    Ok(Place {
        at: parse_timestamp(&cursor.timestamp)?,
        source: cursor.source,
        id: cursor.id,
    })
}

fn encode_cursor(place: &Place) -> String {
    let payload = CursorPayload {
        timestamp: place.at.format(&Rfc3339).expect("timestamp should format"),
        source: place.source,
        id: place.id.clone(),
    };
    URL_SAFE_NO_PAD
        .encode(serde_json::to_vec(&payload).expect("cursor serialization should succeed"))
}

fn to_audit_event(row: AuditEventRow, member_map: &HashMap<String, TeamMemberRow>) -> TeamEvent {
    let actor = member_map.get(&row.user_id);
    TeamEvent {
        id: row.id,
        timestamp: row
            .created_at
            .format(&Rfc3339)
            .expect("timestamp should format"),
        source: EventSource::AuditLog,
        action_group: action_group_for_action(&row.action),
        action: row.action,
        actor: TeamEventActor {
            user_id: Some(row.user_id),
            name: actor.and_then(|entry| entry.name.clone()),
            email: actor.and_then(|entry| entry.email.clone()),
        },
        entity: TeamEventEntity {
            r#type: row.entity_type,
            id: row.entity_id,
        },
        result: if row.failed {
            TeamEventResult::Failure
        } else {
            TeamEventResult::Success
        },
        network: TeamEventNetwork {
            masked_ip: mask_ip(row.ip_address.as_deref()),
            masked_user_agent: mask_user_agent(row.user_agent.as_deref()),
            full_ip: row.ip_address,
            full_user_agent: row.user_agent,
        },
        metadata: parse_metadata(row.metadata.as_deref()),
    }
}

fn to_share_access_event(
    row: ShareAccessEventRow,
    member_map: &HashMap<String, TeamMemberRow>,
) -> TeamEvent {
    let created_by = member_map.get(&row.created_by_id);
    TeamEvent {
        id: row.id,
        timestamp: row
            .accessed_at
            .format(&Rfc3339)
            .expect("timestamp should format"),
        source: EventSource::ShareAccessLog,
        action: if row.success {
            "share_access_success".to_string()
        } else {
            "share_access_failed".to_string()
        },
        action_group: AuditActionGroup::Share,
        actor: TeamEventActor {
            user_id: None,
            name: row.accessed_by_email.clone(),
            email: row.accessed_by_email.clone(),
        },
        entity: TeamEventEntity {
            r#type: Some("share_link".to_string()),
            id: Some(row.share_link_id.clone()),
        },
        result: if row.success {
            TeamEventResult::Success
        } else {
            TeamEventResult::Failure
        },
        network: TeamEventNetwork {
            masked_ip: mask_ip(row.ip_address.as_deref()),
            masked_user_agent: mask_user_agent(row.user_agent.as_deref()),
            full_ip: row.ip_address,
            full_user_agent: row.user_agent,
        },
        metadata: Some(json!({
            "failureReason": row.failure_reason,
            "tries": row.tries,
            "createdByUserId": row.created_by_id,
            "createdByName": created_by.and_then(|entry| entry.name.clone()),
            "createdByEmail": created_by.and_then(|entry| entry.email.clone()),
        })),
    }
}

fn parse_metadata(metadata: Option<&str>) -> Option<Value> {
    metadata
        .and_then(|value| serde_json::from_str::<Value>(value).ok())
        .filter(|value| value.is_object())
}

fn action_group_for_action(action: &str) -> AuditActionGroup {
    if action.starts_with("team_") {
        AuditActionGroup::Team
    } else if action.starts_with("vault_") {
        AuditActionGroup::Vault
    } else if action.starts_with("item_") {
        AuditActionGroup::Item
    } else if action.starts_with("share_") {
        AuditActionGroup::Share
    } else if AUTH_ACTIONS.contains(&action) {
        AuditActionGroup::Auth
    } else {
        AuditActionGroup::Other
    }
}

fn newest_first(one: &Place, other: &Place) -> std::cmp::Ordering {
    let by_time = other.at.cmp(&one.at);
    by_time
        .then_with(|| source_rank(other.source).cmp(&source_rank(one.source)))
        .then_with(|| other.id.cmp(&one.id))
}

fn source_rank(source: EventSource) -> u8 {
    match source {
        EventSource::AuditLog => 1,
        EventSource::ShareAccessLog => 0,
    }
}

pub(crate) fn mask_ip(ip_address: Option<&str>) -> Option<String> {
    let ip_address = ip_address?;
    if ip_address.contains('.') {
        let segments = ip_address.split('.').collect::<Vec<_>>();
        if segments.len() == 4 {
            return Some(format!("{}.{}.x.x", segments[0], segments[1]));
        }
    }
    if ip_address.contains(':') {
        let segments = ip_address
            .split(':')
            .filter(|segment| !segment.is_empty())
            .collect::<Vec<_>>();
        if segments.len() >= 2 {
            return Some(format!("{}:xxxx:xxxx::*", segments[..2].join(":")));
        }
    }
    Some("masked".to_string())
}

fn mask_user_agent(user_agent: Option<&str>) -> Option<String> {
    let user_agent = user_agent?;
    if user_agent.contains("Chrome") {
        Some("Chrome".to_string())
    } else if user_agent.contains("Firefox") {
        Some("Firefox".to_string())
    } else if user_agent.contains("Safari") && !user_agent.contains("Chrome") {
        Some("Safari".to_string())
    } else if user_agent.contains("Edge") {
        Some("Edge".to_string())
    } else {
        Some(
            user_agent
                .split(' ')
                .next()
                .unwrap_or("Unknown")
                .to_string(),
        )
    }
}

#[derive(Debug, Clone)]
struct NormalizedInput {
    limit: u32,
    from: Option<OffsetDateTime>,
    to: Option<OffsetDateTime>,
    action_group: AuditActionGroupFilter,
    actor_user_id: Option<String>,
    result: AuditResultFilter,
    search_pattern: Option<String>,
    after: Option<Place>,
}

impl AuditActionGroupFilter {
    fn as_str(self) -> &'static str {
        match self {
            Self::Auth => "auth",
            Self::Team => "team",
            Self::Vault => "vault",
            Self::Item => "item",
            Self::Share => "share",
            Self::Other => "other",
            Self::All => "all",
        }
    }
}

impl AuditResultFilter {
    fn as_str(self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::Failure => "failure",
            Self::All => "all",
        }
    }
}

#[cfg(test)]
#[path = "audit_tests.rs"]
mod tests;
