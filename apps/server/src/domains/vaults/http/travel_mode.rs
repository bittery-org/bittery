use axum::{
    extract::{DefaultBodyLimit, State},
    Json,
};
use serde::{Deserialize, Serialize};
use utoipa::{IntoResponses, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{
    app::NotifySyncExt,
    domains::{
        auth::{self, FinishLoginInput},
        vaults::travel_mode::{self, StayingVaults},
    },
    http::{
        dto::ProblemDetails,
        error::ApiError,
        extractors::{ApiJson, AuthenticatedRequest},
        openapi::ORDINARY_API_BODY_LIMIT_BYTES,
    },
    AppState,
};

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct EnableTravelModeRequest {
    /// Everything else goes from every device, also what somebody shares later.
    staying_vault_ids: Vec<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DisableTravelModeRequest {
    attempt_id: String,
    client_public_key: String,
    client_proof: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
struct TravelModeResponse {
    enabled: bool,
    /// Empty while it is off. Nothing says which others there are.
    staying_vault_ids: Vec<String>,
}

impl From<StayingVaults> for TravelModeResponse {
    fn from(staying: StayingVaults) -> Self {
        Self {
            enabled: staying.is_some(),
            staying_vault_ids: staying.unwrap_or_default(),
        }
    }
}

#[derive(IntoResponses)]
#[allow(dead_code)]
enum TravelModeErrorResponses {
    #[response(
        status = 400,
        description = "Bad request",
        content_type = "application/problem+json"
    )]
    BadRequest(ProblemDetails),
    #[response(
        status = 401,
        description = "Authentication required",
        content_type = "application/problem+json"
    )]
    Unauthorized(ProblemDetails),
    #[response(
        status = 403,
        description = "Forbidden",
        content_type = "application/problem+json"
    )]
    Forbidden(ProblemDetails),
    #[response(
        status = 404,
        description = "Not found",
        content_type = "application/problem+json"
    )]
    NotFound(ProblemDetails),
    #[response(
        status = 409,
        description = "Travel mode is on already",
        content_type = "application/problem+json"
    )]
    Conflict(ProblemDetails),
    #[response(
        status = 500,
        description = "Internal error",
        content_type = "application/problem+json"
    )]
    Internal(ProblemDetails),
}

#[utoipa::path(get, path = "/travel-mode", operation_id = "getTravelMode", tag = "travel-mode", responses((status = 200, body = TravelModeResponse), TravelModeErrorResponses))]
async fn get_travel_mode(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
) -> Result<Json<TravelModeResponse>, ApiError> {
    Ok(Json(
        travel_mode::get_travel_mode(&state.db_pool, &request.session.user_id)
            .await?
            .into(),
    ))
}

#[utoipa::path(post, path = "/travel-mode/enable", operation_id = "enableTravelMode", tag = "travel-mode", request_body = EnableTravelModeRequest, responses((status = 200, body = TravelModeResponse), TravelModeErrorResponses))]
async fn enable_travel_mode(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    ApiJson(body): ApiJson<EnableTravelModeRequest>,
) -> Result<Json<TravelModeResponse>, ApiError> {
    let response = travel_mode::enable_travel_mode(
        &state.db_pool,
        &request.session.user_id,
        request.effective_client_id().as_deref(),
        body.staying_vault_ids,
    )
    .await
    .notify_sync(&state)?;
    Ok(Json(response.into()))
}

#[utoipa::path(post, path = "/travel-mode/disable", operation_id = "disableTravelMode", tag = "travel-mode", request_body = DisableTravelModeRequest, responses((status = 200, body = TravelModeResponse), TravelModeErrorResponses))]
async fn disable_travel_mode(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    ApiJson(body): ApiJson<DisableTravelModeRequest>,
) -> Result<Json<TravelModeResponse>, ApiError> {
    let pool = &state.db_pool;
    let proved_verifier = auth::verify_login_proof_for_user(
        &state,
        &request.metadata,
        &request.session.user_id,
        &FinishLoginInput {
            attempt_id: body.attempt_id,
            client_public_key: body.client_public_key,
            client_proof: body.client_proof,
        },
    )
    .await?;
    let response = travel_mode::disable_travel_mode(
        pool,
        &request.session.user_id,
        &proved_verifier,
        request.effective_client_id().as_deref(),
    )
    .await
    .notify_sync(&state)?;
    Ok(Json(response.into()))
}

pub(crate) fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(get_travel_mode))
        .routes(routes!(enable_travel_mode))
        .routes(routes!(disable_travel_mode))
        .route_layer(DefaultBodyLimit::max(ORDINARY_API_BODY_LIMIT_BYTES))
}
