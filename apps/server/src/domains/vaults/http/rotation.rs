use std::str::FromStr;

use axum::{
    extract::{DefaultBodyLimit, Path, Query, State},
    http::StatusCode,
    Json,
};
use serde::Deserialize;
use utoipa::{IntoResponses, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{
    app::NotifySyncExt,
    db::enums::VaultKeyRotationManifestKind,
    domains::{
        auth::enforce_window_limit,
        vaults::rotation::{self, PreparationPage, RotationPlan, RotationResult, StagedOutput},
    },
    http::{
        dto::ProblemDetails,
        error::ApiError,
        error_code::ErrorCode,
        extractors::{ApiJson, AuthenticatedRequest},
        limits::ITEM_CIPHERTEXT_BYTES,
    },
    shared::rate_limit::{key_rotation_limit, SCOPE_KEY_ROTATION_USER},
    AppState,
};

#[derive(IntoResponses)]
#[allow(dead_code)]
enum RotationErrorResponses {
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
        description = "The plan is stale or completed, or an output conflicts with an earlier upload",
        content_type = "application/problem+json"
    )]
    Conflict(ProblemDetails),
    #[response(
        status = 413,
        description = "Payload too large",
        content_type = "application/problem+json"
    )]
    PayloadTooLarge(ProblemDetails),
    #[response(
        status = 415,
        description = "Unsupported media type",
        content_type = "application/problem+json"
    )]
    UnsupportedMediaType(ProblemDetails),
    #[response(
        status = 422,
        description = "JSON body does not match the request schema",
        content_type = "application/problem+json"
    )]
    Unprocessable(ProblemDetails),
    #[response(
        status = 429,
        description = "Too many new plans",
        content_type = "application/problem+json",
        headers(("Retry-After" = String, description = "Seconds before retrying"))
    )]
    RateLimited(ProblemDetails),
    #[response(
        status = 500,
        description = "Internal error",
        content_type = "application/problem+json"
    )]
    Internal(ProblemDetails),
}

/// A client sends an Item that nobody can open back as it is. The Server never checked that text, and
/// quoting it twice can make it seven times as long.
const STAGE_BODY_LIMIT_BYTES: usize = 8 * ITEM_CIPHERTEXT_BYTES as usize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PageQuery {
    cursor: Option<String>,
    limit: Option<usize>,
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StageRequest {
    #[schema(max_items = 100)]
    outputs: Vec<StagedOutput>,
}

fn kind(value: &str) -> Result<VaultKeyRotationManifestKind, ApiError> {
    VaultKeyRotationManifestKind::from_str(value)
        .map_err(|_| ApiError::bad_request(ErrorCode::InvalidRequest, "Unknown record kind"))
}

#[utoipa::path(post, path="/vaults/{vaultId}/key-rotation-plans", operation_id="createVaultKeyRotationPlan", tag="vault-key-rotation", params(("vaultId"=String,Path)), responses((status=200, body=RotationPlan), RotationErrorResponses))]
async fn create(
    State(state): State<AppState>,
    auth: AuthenticatedRequest,
    Path(vault_id): Path<String>,
) -> Result<Json<RotationPlan>, ApiError> {
    enforce_window_limit(
        state.rate_limiter.as_ref(),
        SCOPE_KEY_ROTATION_USER,
        &auth.session.user_id,
        key_rotation_limit(&state.config.rate_limit),
    )
    .await?;
    Ok(Json(
        rotation::create_plan(&state.db_pool, &auth.session.user_id, &vault_id).await?,
    ))
}

#[utoipa::path(get, path="/vault-key-rotation-plans/{planId}/preparation/{kind}", operation_id="getVaultKeyRotationPreparationPage", tag="vault-key-rotation", params(("planId"=String, Path),("kind"=String, Path),("cursor"=Option<String>, Query),("limit"=Option<usize>, Query)), responses((status=200, body=PreparationPage), RotationErrorResponses))]
async fn page(
    State(state): State<AppState>,
    auth: AuthenticatedRequest,
    Path((plan_id, raw_kind)): Path<(String, String)>,
    Query(query): Query<PageQuery>,
) -> Result<Json<PreparationPage>, ApiError> {
    Ok(Json(
        rotation::read_preparation_page(
            &state.db_pool,
            &auth.session.user_id,
            &plan_id,
            kind(&raw_kind)?,
            query.cursor.as_deref(),
            query.limit.unwrap_or(100),
        )
        .await?,
    ))
}

#[utoipa::path(put, path="/vault-key-rotation-plans/{planId}/staged/{kind}", operation_id="stageVaultKeyRotationOutputs", tag="vault-key-rotation", params(("planId"=String,Path),("kind"=String,Path)), request_body=StageRequest, responses((status=204), RotationErrorResponses))]
async fn stage(
    State(state): State<AppState>,
    auth: AuthenticatedRequest,
    Path((plan_id, raw_kind)): Path<(String, String)>,
    ApiJson(body): ApiJson<StageRequest>,
) -> Result<StatusCode, ApiError> {
    rotation::stage_outputs(
        &state.db_pool,
        &auth.session.user_id,
        &plan_id,
        kind(&raw_kind)?,
        &body.outputs,
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(post, path="/vault-key-rotation-plans/{planId}/finalize", operation_id="finalizeVaultKeyRotationPlan", tag="vault-key-rotation", params(("planId"=String,Path)), responses((status=200, description="The key is replaced. Repeating the request returns the same result", body=RotationResult), RotationErrorResponses))]
async fn finalize(
    State(state): State<AppState>,
    auth: AuthenticatedRequest,
    Path(plan_id): Path<String>,
) -> Result<Json<RotationResult>, ApiError> {
    let result = rotation::finalize_plan(
        &state.db_pool,
        &auth.session.user_id,
        &plan_id,
        auth.effective_client_id().as_deref(),
    )
    .await
    .notify_sync(&state)?;
    Ok(Json(result))
}

pub(crate) fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(create))
        .routes(routes!(page))
        .routes(routes!(stage))
        .routes(routes!(finalize))
        .route_layer(DefaultBodyLimit::max(STAGE_BODY_LIMIT_BYTES))
}

#[cfg(test)]
#[path = "rotation_tests.rs"]
mod tests;
