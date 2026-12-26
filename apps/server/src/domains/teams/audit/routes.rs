use crate::shared::error_code::ErrorCode;
use axum::{extract::State, Json};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{
    domains::teams::audit::{
        self, AuditActionGroupFilter, AuditEventsResponse, AuditResultFilter, TeamEventsInput,
    },
    AppState,
};

use crate::http::{
    error::ApiError,
    extractors::{ApiQuery, AuthenticatedRequest},
    limits::{MAX_AUDIT_EVENTS, MAX_AUDIT_SEARCH_BYTES as MAX_SEARCH_BYTES},
};

#[derive(Debug, Deserialize, IntoParams, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[into_params(parameter_in = Query, rename_all = "camelCase")]
struct AuditEventsQuery {
    cursor: Option<String>,
    #[param(minimum = 1, maximum = 100, default = 50)]
    #[schema(minimum = 1, maximum = 100, default = 50)]
    limit: Option<u16>,
    from: Option<String>,
    to: Option<String>,
    #[param(inline)]
    action_group: Option<AuditActionGroupFilter>,
    actor_user_id: Option<String>,
    #[param(inline)]
    result: Option<AuditResultFilter>,
    #[param(max_length = 200)]
    #[schema(max_length = 200)]
    search: Option<String>,
}

fn validate_query(query: &AuditEventsQuery) -> Result<(), ApiError> {
    if query
        .limit
        .is_some_and(|limit| limit == 0 || limit > MAX_AUDIT_EVENTS)
    {
        return Err(ApiError::new(
            ErrorCode::InvalidLimit,
            format!("The audit event limit must be between 1 and {MAX_AUDIT_EVENTS}."),
        ));
    }
    if query
        .search
        .as_ref()
        .is_some_and(|search| search.len() > MAX_SEARCH_BYTES)
    {
        return Err(ApiError::new(
            ErrorCode::SearchTooLong,
            format!("Audit search text may contain at most {MAX_SEARCH_BYTES} bytes."),
        ));
    }
    Ok(())
}

#[utoipa::path(get, path = "/audit-events", operation_id = "listAuditEvents", tag = "audit", params(AuditEventsQuery), responses((status = 200, body = AuditEventsResponse)))]
async fn list_audit_events(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    ApiQuery(query): ApiQuery<AuditEventsQuery>,
) -> Result<Json<AuditEventsResponse>, ApiError> {
    validate_query(&query)?;
    Ok(Json(
        audit::get_team_events(
            &state.db_pool,
            &request.session.user_id,
            TeamEventsInput {
                cursor: query.cursor,
                limit: query.limit.map(u32::from),
                from: query.from,
                to: query.to,
                action_group: query.action_group,
                actor_user_id: query.actor_user_id,
                result: query.result,
                search: query.search,
            },
        )
        .await?,
    ))
}

pub(crate) fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(list_audit_events))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{validate_query, AuditEventsQuery, MAX_AUDIT_EVENTS};

    #[test]
    fn audit_query_enforces_bounds_and_rejects_unknown_fields() {
        let invalid_limit: AuditEventsQuery = serde_json::from_value(json!({
            "limit": MAX_AUDIT_EVENTS + 1
        }))
        .unwrap();
        assert!(validate_query(&invalid_limit).is_err());
        assert!(serde_json::from_value::<AuditEventsQuery>(json!({ "unknown": true })).is_err());
    }
}
