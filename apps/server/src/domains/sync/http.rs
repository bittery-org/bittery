use axum::{
    extract::{FromRequestParts, Path, State},
    http::request::Parts,
    response::Response,
    Extension, Json,
};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{
    domains::sync,
    domains::sync::sse as sync_sse,
    domains::vaults::http::VaultMemberResponse,
    shapes::{
        attachment_shape, bootstrap_vault_summary_shape, item_shape, sync_changes_shape,
        sync_cursor_shape, sync_event_shape,
    },
    AppState,
};

use crate::http::{
    dto::{DecimalString, ProblemDetails, DEFAULT_PAGE_SIZE, MAX_PAGE_SIZE},
    error::ApiError,
    error_code::ErrorCode,
    extractors::{ApiQuery, AuthenticatedRequest},
    pagination::{truncate_serialized, RESPONSE_PAGE_ITEMS_BYTES},
};

#[derive(Debug, Deserialize, IntoParams, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[into_params(parameter_in = Query, rename_all = "camelCase")]
struct BootstrapQuery {
    #[param(inline)]
    phase: BootstrapPhase,
    cursor: Option<String>,
    /// The place in the event log that the first page named. All pages of one bootstrap belong to it.
    sync_cursor: Option<String>,
    #[serde(default = "default_bootstrap_limit")]
    #[schema(minimum = 1, maximum = 500, default = 500)]
    limit: u16,
}

#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
enum BootstrapPhase {
    Vaults,
    Items,
}

fn default_bootstrap_limit() -> u16 {
    MAX_PAGE_SIZE
}

impl From<BootstrapQuery> for sync::BootstrapItemsInput {
    fn from(value: BootstrapQuery) -> Self {
        Self {
            phase: match value.phase {
                BootstrapPhase::Vaults => sync::BootstrapPhase::Vaults,
                BootstrapPhase::Items => sync::BootstrapPhase::Items,
            },
            cursor: value.cursor,
            sync_cursor: value.sync_cursor,
            limit: Some(i32::from(value.limit)),
        }
    }
}

#[derive(Debug)]
struct BootstrapApiQuery(BootstrapQuery);

impl<S> FromRequestParts<S> for BootstrapApiQuery
where
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let ApiQuery(query) = ApiQuery::<BootstrapQuery>::from_request_parts(parts, state).await?;
        validate_page_limit(query.limit)?;
        Ok(Self(query))
    }
}

#[derive(Debug, Deserialize, IntoParams, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[into_params(parameter_in = Query, rename_all = "camelCase")]
struct ChangesQuery {
    since_id: Option<String>,
    /// Repeat `vaultIds` for each filter value.
    #[param(style = Form, explode)]
    #[schema(max_items = 200)]
    vault_ids: Option<Vec<String>>,
    #[serde(default = "default_changes_limit")]
    #[schema(minimum = 1, maximum = 500, default = 100)]
    limit: u16,
}

#[derive(Debug)]
struct ChangesApiQuery(ChangesQuery);

impl<S> FromRequestParts<S> for ChangesApiQuery
where
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let mut since_id = None;
        let mut vault_ids = Vec::new();
        let mut limit = None;

        for (name, value) in
            url::form_urlencoded::parse(parts.uri.query().unwrap_or_default().as_bytes())
        {
            match name.as_ref() {
                "sinceId" if since_id.is_none() => since_id = Some(value.into_owned()),
                "vaultIds" => vault_ids.push(value.into_owned()),
                "limit" if limit.is_none() => {
                    limit = Some(value.parse::<u16>().map_err(|_| {
                        ApiError::bad_request(ErrorCode::InvalidQuery, "limit must be an integer")
                    })?);
                }
                "sinceId" | "limit" => {
                    return Err(ApiError::bad_request(
                        ErrorCode::InvalidQuery,
                        format!("{name} must not be repeated"),
                    ));
                }
                _ => {
                    return Err(ApiError::bad_request(
                        ErrorCode::InvalidQuery,
                        format!("unknown query field: {name}"),
                    ));
                }
            }
        }

        if vault_ids.len() > 200 {
            return Err(ApiError::bad_request(
                ErrorCode::InvalidQuery,
                "vaultIds must contain at most 200 values",
            ));
        }

        let limit = limit.unwrap_or_else(default_changes_limit);
        validate_page_limit(limit)?;

        Ok(Self(ChangesQuery {
            since_id,
            vault_ids: (!vault_ids.is_empty()).then_some(vault_ids),
            limit,
        }))
    }
}

fn default_changes_limit() -> u16 {
    DEFAULT_PAGE_SIZE
}

fn validate_page_limit(limit: u16) -> Result<(), ApiError> {
    if limit == 0 {
        return Err(ApiError::bad_request(
            ErrorCode::BadRequest,
            "Invalid params",
        ));
    }
    if limit <= MAX_PAGE_SIZE {
        return Ok(());
    }

    Err(ApiError::bad_request(
        ErrorCode::InvalidPageLimit,
        format!("limit must be between 1 and {MAX_PAGE_SIZE}"),
    ))
}

impl From<ChangesQuery> for sync::GetEventsSinceInput {
    fn from(value: ChangesQuery) -> Self {
        Self {
            since_id: value.since_id,
            vault_ids: value.vault_ids,
            limit: Some(i32::from(value.limit)),
        }
    }
}

bootstrap_vault_summary_shape!(wire_struct {
    #[derive(Debug, Serialize, ToSchema)]
    #[serde(rename_all = "camelCase")]
    struct BootstrapVaultSummary
}, member = VaultMemberResponse);
bootstrap_vault_summary_shape!(shape_from {
    sync::BootstrapVaultSummary => BootstrapVaultSummary
}, member = VaultMemberResponse);

attachment_shape! {
    #[derive(Debug, Serialize, ToSchema)]
    #[serde(rename_all = "camelCase")]
    struct BootstrapAttachmentResponse {}
}

impl From<sync::BootstrapAttachmentResponse> for BootstrapAttachmentResponse {
    fn from(value: sync::BootstrapAttachmentResponse) -> Self {
        Self::compose(value.decompose().0)
    }
}

item_shape! {
    #[derive(Debug, Serialize, ToSchema)]
    #[serde(rename_all = "camelCase")]
    struct BootstrapItemResponse {
        attachments: Vec<BootstrapAttachmentResponse>,
        /// When the Item was made in its Vault or moved into it.
        in_vault_since: String,
    }
}

impl From<sync::BootstrapItemResponse> for BootstrapItemResponse {
    fn from(value: sync::BootstrapItemResponse) -> Self {
        let (item, (attachments, in_vault_since)) = value.decompose();
        Self::compose(
            item,
            attachments.into_iter().map(Into::into).collect(),
            in_vault_since,
        )
    }
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(tag = "phase", rename_all = "snake_case")]
enum BootstrapItemsResponse {
    Vaults {
        vaults: Vec<BootstrapVaultSummary>,
        #[serde(rename = "nextCursor")]
        next_cursor: Option<String>,
        /// Another one than before means that this Server was restored from a backup.
        #[serde(rename = "historyId")]
        history_id: String,
        #[serde(rename = "syncCursor")]
        sync_cursor: SyncCursorResponse,
        #[serde(rename = "hasMore")]
        has_more: bool,
    },
    Items {
        items: Vec<BootstrapItemResponse>,
        #[serde(rename = "nextCursor")]
        next_cursor: Option<String>,
        /// Another one than before means that this Server was restored from a backup.
        #[serde(rename = "historyId")]
        history_id: String,
        #[serde(rename = "syncCursor")]
        sync_cursor: SyncCursorResponse,
        #[serde(rename = "hasMore")]
        has_more: bool,
    },
}

impl From<sync::BootstrapItemsResponse> for BootstrapItemsResponse {
    fn from(value: sync::BootstrapItemsResponse) -> Self {
        match value {
            sync::BootstrapItemsResponse::Vaults {
                vaults,
                next_cursor,
                history_id,
                sync_cursor,
                has_more,
            } => Self::Vaults {
                vaults: vaults.into_iter().map(Into::into).collect(),
                next_cursor,
                history_id,
                sync_cursor: sync_cursor.into(),
                has_more,
            },
            sync::BootstrapItemsResponse::Items {
                items,
                next_cursor,
                history_id,
                sync_cursor,
                has_more,
            } => Self::Items {
                items: items.into_iter().map(Into::into).collect(),
                next_cursor,
                history_id,
                sync_cursor: sync_cursor.into(),
                has_more,
            },
        }
    }
}

sync_event_shape!(wire_struct {
    #[derive(Debug, Serialize, ToSchema)]
    #[serde(rename_all = "camelCase")]
    struct SyncEventResponse
}, timestamp = DecimalString);
sync_event_shape!(shape_from {
    sync::SyncEventDto => SyncEventResponse
}, timestamp = DecimalString);

sync_cursor_shape!(wire_struct {
    #[derive(Debug, Serialize, ToSchema)]
    #[serde(rename_all = "camelCase")]
    struct SyncCursorResponse
});
sync_cursor_shape!(shape_from {
    sync::SyncCursorResponse => SyncCursorResponse
});

sync_changes_shape!(wire_struct {
    #[derive(Debug, Serialize, ToSchema)]
    #[serde(rename_all = "camelCase")]
    struct SyncChangesResponse
}, event = SyncEventResponse);
sync_changes_shape!(shape_from {
    sync::GetEventsSinceResponse => SyncChangesResponse
}, event = SyncEventResponse);

#[utoipa::path(
    get,
    path = "/sync/bootstrap",
    operation_id = "bootstrapSync",
    tag = "sync",
    params(BootstrapQuery),
    responses(
        (status = 200, description = "A bounded bootstrap page", body = BootstrapItemsResponse),
        (status = 400, description = "Invalid cursor or limit", body = ProblemDetails, content_type = "application/problem+json"),
        (status = 401, description = "Authentication required", body = ProblemDetails, content_type = "application/problem+json"),
        (status = 500, description = "Internal error", body = ProblemDetails, content_type = "application/problem+json")
    )
)]
async fn bootstrap(
    State(state): State<AppState>,
    auth: AuthenticatedRequest,
    BootstrapApiQuery(query): BootstrapApiQuery,
) -> Result<Json<BootstrapItemsResponse>, ApiError> {
    let pool = &state.db_pool;
    let mut response: BootstrapItemsResponse = sync::bootstrap_items(
        pool,
        state.object_storage.as_ref(),
        &auth.session.user_id,
        query.into(),
    )
    .await?
    .into();
    match &mut response {
        BootstrapItemsResponse::Vaults {
            vaults,
            next_cursor,
            has_more,
            ..
        } => {
            if truncate_serialized(vaults, RESPONSE_PAGE_ITEMS_BYTES)? {
                *has_more = true;
                *next_cursor = vaults.last().map(|vault| vault.id.clone());
            }
        }
        BootstrapItemsResponse::Items {
            items,
            next_cursor,
            has_more,
            ..
        } => {
            if truncate_serialized(items, RESPONSE_PAGE_ITEMS_BYTES)? {
                *has_more = true;
                *next_cursor = items.last().map(|item| item.id.clone());
            }
        }
    }
    Ok(Json(response))
}

#[utoipa::path(
    get,
    path = "/sync/changes",
    operation_id = "getSyncChanges",
    tag = "sync",
    params(ChangesQuery),
    responses(
        (status = 200, description = "A bounded sync event page", body = SyncChangesResponse),
        (status = 400, description = "Invalid cursor, vault filter or limit", body = ProblemDetails, content_type = "application/problem+json"),
        (status = 401, description = "Authentication required", body = ProblemDetails, content_type = "application/problem+json"),
        (status = 500, description = "Internal error", body = ProblemDetails, content_type = "application/problem+json")
    )
)]
async fn changes(
    State(state): State<AppState>,
    auth: AuthenticatedRequest,
    ChangesApiQuery(query): ChangesApiQuery,
) -> Result<Json<SyncChangesResponse>, ApiError> {
    let pool = &state.db_pool;
    // The query keeps the page within its size, with more for each event than it takes here.
    let changes = sync::get_events_since(pool, &auth.session.user_id, query.into()).await?;
    Ok(Json(changes.into()))
}

#[utoipa::path(
    get,
    // Utoipa requires a literal path; the full application path is `SSE_EVENTS_PATH`.
    path = "/sync/events",
    operation_id = "streamSyncEvents",
    tag = "sync",
    responses(
        (status = 200, description = "Authenticated sync hint stream", content_type = "text/event-stream"),
        (status = 401, description = "Authentication required", body = ProblemDetails, content_type = "application/problem+json"),
        (status = 503, description = "Sync unavailable", body = ProblemDetails, content_type = "application/problem+json", headers(("Retry-After" = String, description = "Seconds before retrying")))
    )
)]
async fn events(State(state): State<AppState>, auth: AuthenticatedRequest) -> Response {
    sync_sse::sync_events(State(state), Some(Extension(auth.session))).await
}

#[utoipa::path(
    get,
    path = "/items/{itemId}/authority",
    operation_id = "getItemAuthority",
    tag = "sync",
    params(("itemId" = String, Path)),
    responses(
        (status = 200, description = "Complete Item authority using Bootstrap visibility, within the Bootstrap Item byte budget", body = BootstrapItemResponse),
        (status = 400, description = "Invalid Item identity", body = ProblemDetails, content_type = "application/problem+json"),
        (status = 401, description = "Authentication required", body = ProblemDetails, content_type = "application/problem+json"),
        (status = 404, description = "No such Item in any Vault of the User. A client removes its copy", body = ProblemDetails, content_type = "application/problem+json"),
        (status = 413, description = "Complete Item exceeds the response byte budget", body = ProblemDetails, content_type = "application/problem+json"),
        (status = 500, description = "Internal error", body = ProblemDetails, content_type = "application/problem+json")
    )
)]
async fn item_authority(
    State(state): State<AppState>,
    auth: AuthenticatedRequest,
    Path(item_id): Path<String>,
) -> Result<Json<BootstrapItemResponse>, ApiError> {
    let response: BootstrapItemResponse =
        sync::item_authority(&state.db_pool, &auth.session.user_id, &item_id)
            .await?
            .into();
    // One complete authority record cannot be truncated. The query bounds materialization;
    // this exact wire check also accounts for JSON escaping before any response is published.
    if serde_json::to_vec(&response)
        .map_err(|_| ApiError::internal())?
        .len()
        > RESPONSE_PAGE_ITEMS_BYTES
    {
        return Err(ApiError::payload_too_large(
            "The complete Item exceeds the response byte budget.",
        ));
    }
    Ok(Json(response))
}

pub(crate) fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(bootstrap))
        .routes(routes!(changes))
        .routes(routes!(events))
        .routes(routes!(item_authority))
}

#[cfg(test)]
mod tests {
    use axum::{extract::FromRequestParts, http::Request};
    use serde_json::json;

    use crate::db::enums::{ItemCategory, SyncEntityType, SyncEventType, VaultRole, VaultType};

    use super::{
        router, BootstrapApiQuery, BootstrapItemsResponse, BootstrapQuery, ChangesApiQuery,
        ChangesQuery, ErrorCode, SyncChangesResponse,
    };
    use crate::domains::sync::{
        BootstrapAttachmentResponse as ServiceBootstrapAttachmentResponse,
        BootstrapItemResponse as ServiceBootstrapItemResponse,
        BootstrapItemsResponse as ServiceBootstrapItemsResponse,
        BootstrapVaultSummary as ServiceBootstrapVaultSummary, GetEventsSinceResponse,
        SyncCursorResponse as ServiceSyncCursorResponse, SyncEventDto,
    };
    use crate::http::dto::MAX_PAGE_SIZE;

    #[test]
    fn bootstrap_wire_mapping_preserves_camel_case_and_nullable_fields() {
        let response: BootstrapItemsResponse = ServiceBootstrapItemsResponse::Items {
            items: vec![ServiceBootstrapItemResponse {
                id: "item_test".to_string(),
                vault_id: "vault_test".to_string(),
                category: ItemCategory::Login,
                favorite: true,
                encrypted_data: "ciphertext".to_string(),
                encryption_iv: "item-iv".to_string(),
                encryption_algorithm: "aes-256-gcm".to_string(),
                version: 3,
                encryption_version: 3,
                encrypted_by_user_id: "user_test".to_string(),
                last_modified_by: "user_test".to_string(),
                created_at: "2026-08-10T10:00:00Z".to_string(),
                updated_at: "2026-08-10T11:00:00Z".to_string(),
                deleted_at: None,
                in_vault_since: "2026-08-10T10:00:00Z".to_string(),
                attachments: vec![ServiceBootstrapAttachmentResponse {
                    id: "attachment_test".to_string(),
                    item_id: "item_test".to_string(),
                    vault_id: "vault_test".to_string(),
                    blob_vault_id: "vault_test".to_string(),
                    storage_key: "attachments/test".to_string(),
                    encrypted_attachment_key: "attachment-key".to_string(),
                    attachment_key_iv: "attachment-key-iv".to_string(),
                    attachment_key_algorithm: "aes-256-gcm".to_string(),
                    envelope_version: 1,
                    encrypted_name: "encrypted-name".to_string(),
                    encrypted_content_type: "encrypted-type".to_string(),
                    encryption_iv: "attachment-iv".to_string(),
                    encrypted_content_type_iv: "content-type-iv".to_string(),
                    encryption_algorithm: "aes-256-gcm".to_string(),
                    file_size: 42,
                    uploaded_by: "user_test".to_string(),
                    created_at: "2026-08-10T10:30:00Z".to_string(),
                }],
            }],
            next_cursor: Some("item_test".to_string()),
            history_id: "history_test".to_string(),
            sync_cursor: ServiceSyncCursorResponse {
                id: "history_test_7".to_string(),
            },
            has_more: true,
        }
        .into();

        let json = serde_json::to_value(response).expect("bootstrap response should serialize");
        assert_eq!(json["phase"], json!("items"));
        assert_eq!(json["nextCursor"], json!("item_test"));
        assert_eq!(json["syncCursor"]["id"], json!("history_test_7"));
        assert_eq!(json["historyId"], json!("history_test"));
        assert_eq!(json["items"][0]["lastModifiedBy"], json!("user_test"));
        assert_eq!(json["items"][0]["attachments"][0]["fileSize"], json!(42));
        assert_eq!(
            json["items"][0]["attachments"][0]["encryptedContentTypeIv"],
            json!("content-type-iv")
        );
        assert!(json["items"][0].get("vault").is_none());

        let vault_response: BootstrapItemsResponse = ServiceBootstrapItemsResponse::Vaults {
            vaults: vec![ServiceBootstrapVaultSummary {
                id: "vault_test".to_string(),
                name: "encrypted-vault-name".to_string(),
                vault_type: VaultType::Personal,
                icon: None,
                image_url: None,
                short_form: Some("AB".to_string()),
                color: None,
                encrypted_vault_key: "wrapped-key".to_string(),
                role: VaultRole::Owner,
                key_version: 1,
                key_rotation_due: true,
                members: vec![crate::domains::vaults::VaultMemberResponse {
                    user_id: "user_test".to_string(),
                    name: "Karla".to_string(),
                    email: "karla@example.com".to_string(),
                    role: VaultRole::Owner,
                }],
                former_members: Vec::new(),
            }],
            next_cursor: None,
            history_id: "history_test".to_string(),
            sync_cursor: ServiceSyncCursorResponse {
                id: "history_test_7".to_string(),
            },
            has_more: false,
        }
        .into();
        let vault_bytes = serde_json::to_string(&vault_response)
            .expect("ordinary bootstrap vault response should serialize");
        assert_eq!(
            vault_bytes,
            r#"{"phase":"vaults","vaults":[{"id":"vault_test","name":"encrypted-vault-name","vaultType":"personal","icon":null,"imageUrl":null,"shortForm":"AB","color":null,"encryptedVaultKey":"wrapped-key","role":"owner","keyVersion":1,"keyRotationDue":true,"members":[{"userId":"user_test","name":"Karla","email":"karla@example.com","role":"owner"}],"formerMembers":[]}],"nextCursor":null,"historyId":"history_test","syncCursor":{"id":"history_test_7"},"hasMore":false}"#
        );
        let vault_json =
            serde_json::to_value(vault_response).expect("vault response should serialize");
        assert_eq!(vault_json["phase"], json!("vaults"));
        assert_eq!(vault_json["vaults"][0]["vaultType"], json!("personal"));
        assert!(vault_json.get("items").is_none());
    }

    #[test]
    fn sync_query_dtos_reject_unknown_fields() {
        assert!(serde_json::from_value::<BootstrapQuery>(json!({
            "limit": 100,
            "unknown": true
        }))
        .is_err());
        assert!(serde_json::from_value::<ChangesQuery>(json!({
            "limit": 100,
            "unknown": true
        }))
        .is_err());
    }

    #[test]
    fn sync_timestamps_are_decimal_strings() {
        let response: SyncChangesResponse = GetEventsSinceResponse {
            events: vec![SyncEventDto {
                id: "sync_event_test".to_string(),
                event_type: SyncEventType::ItemUpdated,
                entity_id: "item_test".to_string(),
                entity_type: SyncEntityType::Item,
                vault_id: Some("vault_test".to_string()),
                version: 2,
                client_id: None,
                user_id: "user_test".to_string(),
                metadata: None,
                timestamp: i64::MAX,
            }],
            cursor: ServiceSyncCursorResponse {
                id: "history_test_7".to_string(),
            },
            history_id: "history_test".to_string(),
            has_more: false,
            requires_full_refresh: false,
        }
        .into();

        let json = serde_json::to_value(response).expect("response should serialize");
        assert_eq!(json["events"][0]["timestamp"], json!(i64::MAX.to_string()));
    }

    #[tokio::test]
    async fn changes_query_accepts_openapi_exploded_vault_filters() {
        let (mut parts, _) = Request::builder()
            .uri("/sync/changes?vaultIds=vault_a&vaultIds=vault_b&limit=25")
            .body(())
            .unwrap()
            .into_parts();

        let ChangesApiQuery(query) = ChangesApiQuery::from_request_parts(&mut parts, &())
            .await
            .expect("OpenAPI form+explode arrays should deserialize");
        assert_eq!(
            query.vault_ids,
            Some(vec!["vault_a".into(), "vault_b".into()])
        );
        assert_eq!(query.limit, 25);
    }

    #[tokio::test]
    async fn changes_query_rejects_unknown_fields() {
        let (mut parts, _) = Request::builder()
            .uri("/sync/changes?unknown=true")
            .body(())
            .unwrap()
            .into_parts();

        let rejection = ChangesApiQuery::from_request_parts(&mut parts, &())
            .await
            .expect_err("unknown query fields should be rejected");
        assert_eq!(rejection.code(), ErrorCode::InvalidQuery);
    }

    #[tokio::test]
    async fn bootstrap_query_requires_a_closed_phase() {
        for uri in [
            "/sync/bootstrap?limit=1",
            "/sync/bootstrap?phase=attachments&limit=1",
        ] {
            let (mut parts, _) = Request::builder().uri(uri).body(()).unwrap().into_parts();
            BootstrapApiQuery::from_request_parts(&mut parts, &())
                .await
                .expect_err("bootstrap phase must be present and known");
        }
    }

    #[tokio::test]
    async fn sync_query_limits_match_the_published_page_bound() {
        for (limit, expected_code) in [
            (0, ErrorCode::BadRequest),
            (MAX_PAGE_SIZE + 1, ErrorCode::InvalidPageLimit),
        ] {
            let (mut bootstrap_parts, _) = Request::builder()
                .uri(format!("/sync/bootstrap?phase=vaults&limit={limit}"))
                .body(())
                .unwrap()
                .into_parts();
            let rejection = BootstrapApiQuery::from_request_parts(&mut bootstrap_parts, &())
                .await
                .expect_err("bootstrap limit outside the published bound must be rejected");
            assert_eq!(rejection.code(), expected_code);

            let (mut changes_parts, _) = Request::builder()
                .uri(format!("/sync/changes?limit={limit}"))
                .body(())
                .unwrap()
                .into_parts();
            let rejection = ChangesApiQuery::from_request_parts(&mut changes_parts, &())
                .await
                .expect_err("changes limit outside the published bound must be rejected");
            assert_eq!(rejection.code(), expected_code);
        }

        for limit in [1, MAX_PAGE_SIZE] {
            let (mut bootstrap_parts, _) = Request::builder()
                .uri(format!("/sync/bootstrap?phase=vaults&limit={limit}"))
                .body(())
                .unwrap()
                .into_parts();
            let BootstrapApiQuery(bootstrap_query) =
                BootstrapApiQuery::from_request_parts(&mut bootstrap_parts, &())
                    .await
                    .expect("bootstrap limit at the published bound must be accepted");
            assert_eq!(bootstrap_query.limit, limit);

            let (mut changes_parts, _) = Request::builder()
                .uri(format!("/sync/changes?limit={limit}"))
                .body(())
                .unwrap()
                .into_parts();
            let ChangesApiQuery(changes_query) =
                ChangesApiQuery::from_request_parts(&mut changes_parts, &())
                    .await
                    .expect("changes limit at the published bound must be accepted");
            assert_eq!(changes_query.limit, limit);
        }
    }

    #[test]
    fn sync_openapi_uses_transport_owned_bootstrap_schemas() {
        let openapi = serde_json::to_value(router().split_for_parts().1).unwrap();
        assert_eq!(
            openapi["paths"]["/sync/bootstrap"]["get"]["responses"]["200"]["content"]
                ["application/json"]["schema"]["$ref"],
            "#/components/schemas/BootstrapItemsResponse"
        );
        assert_eq!(
            openapi["components"]["schemas"]["BootstrapAttachmentResponse"]["properties"]
                ["fileSize"]["format"],
            "int32"
        );
        assert!(
            openapi["components"]["schemas"]["BootstrapItemResponse"]["required"]
                .as_array()
                .unwrap()
                .contains(&json!("lastModifiedBy"))
        );
        assert!(
            openapi["components"]["schemas"]["BootstrapItemResponse"]["properties"]
                .get("vault")
                .is_none()
        );
        let bootstrap_branches = openapi["components"]["schemas"]["BootstrapItemsResponse"]
            ["oneOf"]
            .as_array()
            .expect("bootstrap response should be a phase-tagged union");
        assert_eq!(bootstrap_branches.len(), 2);
        assert_eq!(
            bootstrap_branches[0]["properties"]["phase"]["enum"][0],
            json!("vaults")
        );
        assert_eq!(
            bootstrap_branches[1]["properties"]["phase"]["enum"][0],
            json!("items")
        );
    }

    #[test]
    fn router_registers_bootstrap_changes_sse_and_complete_item_authority() {
        let openapi = serde_json::to_value(router().split_for_parts().1).unwrap();
        let rendered = openapi.to_string();
        assert_eq!(rendered.matches("operationId").count(), 4);
        assert_eq!(
            openapi["paths"]["/items/{itemId}/authority"]["get"]["operationId"],
            "getItemAuthority"
        );
        for unused in [
            "checkConflict",
            "acknowledgeEvents",
            "getLastAcknowledged",
            "getSyncState",
        ] {
            assert!(!rendered.contains(unused));
        }
    }
}
