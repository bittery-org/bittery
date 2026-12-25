//! The Team audit log as one closed, online-only read with Core-owned, bounded pagination.
//!
//! The host asks for the newest `limit` events matching typed filters. Core validates every
//! filter, builds the Server query itself and walks the Server's opaque cursors, refusing a
//! repeated, oversized or endless cursor. Cursors never cross the Runtime boundary.
use super::foreground_server::ForegroundServerFlow;
use super::team_admin::{invalid_answer, require_identifier};
use super::*;
use crate::{
    auth_http::{AuditEventsFilter, TeamPageHttpRoute},
    protocol::{
        AuditActionGroup, AuditActionGroupFilter, AuditEventActor, AuditEventEntity,
        AuditEventNetwork, AuditEventResult, AuditEventSource, AuditLogData, AuditLogEvent,
        AuditLogQuery, AuditResultFilter, MAX_AUDIT_LOG_EVENTS,
    },
    server_contract,
};
use std::collections::HashSet;
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

/// The Server's own page bound for `GET /api/v1/audit-events`.
const MAX_AUDIT_PAGE_EVENTS: u32 = 100;
/// Enough pages for the largest read even when the Server answers short pages, and no more.
const MAX_AUDIT_PAGES: usize = 32;
const MAX_AUDIT_CURSOR_BYTES: usize = 1_024;
/// The Server's search bound, in bytes.
const MAX_AUDIT_SEARCH_BYTES: usize = 200;

/// A validated audit query, owned so it outlives the request that carried it.
pub(super) struct AuditLogRequest {
    action_group: &'static str,
    result: &'static str,
    actor_user_id: Option<String>,
    search: Option<String>,
    from: Option<String>,
    to: Option<String>,
    limit: u32,
}

impl AuditLogRequest {
    fn filter(&self) -> AuditEventsFilter<'_> {
        AuditEventsFilter {
            action_group: self.action_group,
            result: self.result,
            actor_user_id: self.actor_user_id.as_deref(),
            search: self.search.as_deref(),
            from: self.from.as_deref(),
            to: self.to.as_deref(),
        }
    }
}

pub(super) fn audit_log_request(query: &AuditLogQuery) -> Result<AuditLogRequest, RuntimeError> {
    if query.limit == 0 || query.limit > MAX_AUDIT_LOG_EVENTS {
        return Err(RuntimeError::invariant("Audit log limit is out of range"));
    }
    if let Some(actor) = &query.actor_user_id {
        require_identifier(actor)?;
    }
    // Blank search is no filter; anything else is sent trimmed.
    let search = query
        .search
        .as_deref()
        .map(str::trim)
        .filter(|search| !search.is_empty());
    if search.is_some_and(|search| {
        search.len() > MAX_AUDIT_SEARCH_BYTES || search.chars().any(char::is_control)
    }) {
        return Err(RuntimeError::invariant("Audit log search is invalid"));
    }
    let from = query.from.as_deref().map(instant).transpose()?;
    let to = query.to.as_deref().map(instant).transpose()?;
    if let (Some(from), Some(to)) = (from, to) {
        if from > to {
            return Err(RuntimeError::invariant(
                "Audit log range ends before it starts",
            ));
        }
    }
    Ok(AuditLogRequest {
        action_group: match query.action_group {
            AuditActionGroupFilter::All => "all",
            AuditActionGroupFilter::Auth => "auth",
            AuditActionGroupFilter::Team => "team",
            AuditActionGroupFilter::Vault => "vault",
            AuditActionGroupFilter::Item => "item",
            AuditActionGroupFilter::Share => "share",
            AuditActionGroupFilter::Other => "other",
        },
        result: match query.result {
            AuditResultFilter::All => "all",
            AuditResultFilter::Success => "success",
            AuditResultFilter::Failure => "failure",
        },
        actor_user_id: query.actor_user_id.clone(),
        search: search.map(str::to_owned),
        from: from.map(utc).transpose()?,
        to: to.map(utc).transpose()?,
        limit: query.limit,
    })
}

/// The instant as sent: RFC 3339 in UTC, whatever offset the host used.
fn utc(instant: OffsetDateTime) -> Result<String, RuntimeError> {
    instant
        .to_offset(time::UtcOffset::UTC)
        .format(&Rfc3339)
        .map_err(|_| RuntimeError::invariant("Audit log instant is invalid"))
}

/// An RFC 3339 instant, as the Server parses it.
fn instant(value: &str) -> Result<OffsetDateTime, RuntimeError> {
    if value.len() > 64 {
        return Err(RuntimeError::invariant("Audit log instant is invalid"));
    }
    OffsetDateTime::parse(value, &Rfc3339)
        .map_err(|_| RuntimeError::invariant("Audit log instant is invalid"))
}

pub(super) async fn read_audit_log(
    flow: &mut ForegroundServerFlow<'_>,
    request: &AuditLogRequest,
) -> Result<AuditLogData, RuntimeError> {
    let mut events: Vec<AuditLogEvent> = Vec::new();
    let mut cursor: Option<String> = None;
    let mut seen = HashSet::new();
    for _ in 0..MAX_AUDIT_PAGES {
        let remaining = request.limit - events.len() as u32;
        let page_limit = remaining.min(MAX_AUDIT_PAGE_EVENTS);
        let page: server_contract::AuditEventsResponse = flow
            .read(TeamPageHttpRoute::AuditEvents(
                request.filter(),
                cursor.as_deref(),
                page_limit,
            ))
            .await?
            .ok_or_else(|| invalid_answer("Audit log page is missing"))?;
        if page.events.len() > page_limit as usize {
            return Err(invalid_answer("Audit log page exceeded its bound"));
        }
        for event in page.events {
            events.push(audit_event(event));
        }
        // No cursor, or an empty one, ends the log.
        let Some(next) = page.next_cursor.filter(|next| !next.is_empty()) else {
            return Ok(AuditLogData {
                events,
                has_more: false,
            });
        };
        if next.len() > MAX_AUDIT_CURSOR_BYTES {
            return Err(invalid_answer("Audit log cursor is invalid"));
        }
        if events.len() as u32 >= request.limit {
            return Ok(AuditLogData {
                events,
                has_more: true,
            });
        }
        if !seen.insert(next.clone()) {
            return Err(invalid_answer("Audit log cursor repeated"));
        }
        cursor = Some(next);
    }
    Err(invalid_answer("Audit log pagination exceeded its bound"))
}

fn audit_event(event: server_contract::TeamEvent) -> AuditLogEvent {
    AuditLogEvent {
        id: event.id,
        timestamp: event.timestamp,
        source: match event.source {
            server_contract::EventSource::AuditLog => AuditEventSource::AuditLog,
            server_contract::EventSource::ShareAccessLog => AuditEventSource::ShareAccessLog,
        },
        action: event.action,
        action_group: match event.action_group {
            server_contract::AuditActionGroup::Auth => AuditActionGroup::Auth,
            server_contract::AuditActionGroup::Team => AuditActionGroup::Team,
            server_contract::AuditActionGroup::Vault => AuditActionGroup::Vault,
            server_contract::AuditActionGroup::Item => AuditActionGroup::Item,
            server_contract::AuditActionGroup::Share => AuditActionGroup::Share,
            server_contract::AuditActionGroup::Other => AuditActionGroup::Other,
        },
        actor: AuditEventActor {
            user_id: event.actor.user_id,
            name: event.actor.name,
            email: event.actor.email,
        },
        entity: AuditEventEntity {
            entity_type: event.entity.r#type,
            id: event.entity.id,
        },
        result: match event.result {
            server_contract::TeamEventResult::Success => AuditEventResult::Success,
            server_contract::TeamEventResult::Failure => AuditEventResult::Failure,
        },
        network: AuditEventNetwork {
            masked_ip: event.network.masked_ip,
            masked_user_agent: event.network.masked_user_agent,
            full_ip: event.network.full_ip,
            full_user_agent: event.network.full_user_agent,
        },
        // Displayed as text, so no free-form JSON crosses the Runtime protocol.
        metadata_json: event
            .metadata
            .filter(|metadata| !metadata.is_null())
            .and_then(|metadata| serde_json::to_string_pretty(&metadata).ok()),
    }
}
