use crate::shared::error_code::ErrorCode;
use std::str::FromStr;

use axum::{
    extract::{DefaultBodyLimit, Path, Query, State},
    http::StatusCode,
    Json,
};
use serde::Deserialize;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{
    app::NotifySyncExt,
    db::enums::VaultKeyRotationManifestKind,
    domains::{
        auth::enforce_window_limit,
        vaults::rotation::{self, PreparationPage, RotationPlan, RotationResult, StagedOutput},
    },
    http::{
        error::ApiError,
        extractors::{ApiJson, AuthenticatedRequest},
        limits::ITEM_CIPHERTEXT_BYTES,
    },
    shared::rate_limit::{key_rotation_limit, SCOPE_KEY_ROTATION_USER},
    AppState,
};

/// Several Items of the largest size fit into one request.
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
        .map_err(|_| ApiError::new(ErrorCode::InvalidRequest, "Unknown record kind"))
}

#[utoipa::path(post, path="/vaults/{vaultId}/key-rotation-plans", operation_id="createVaultKeyRotationPlan", tag="vault-key-rotation", params(("vaultId"=String,Path)), responses((status=200, body=RotationPlan)))]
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

#[utoipa::path(get, path="/vault-key-rotation-plans/{planId}/preparation/{kind}", operation_id="getVaultKeyRotationPreparationPage", tag="vault-key-rotation", params(("planId"=String, Path),("kind"=String, Path),("cursor"=Option<String>, Query),("limit"=Option<usize>, Query)), responses((status=200, body=PreparationPage)))]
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

#[utoipa::path(put, path="/vault-key-rotation-plans/{planId}/staged/{kind}", operation_id="stageVaultKeyRotationOutputs", tag="vault-key-rotation", params(("planId"=String,Path),("kind"=String,Path)), request_body=StageRequest, responses((status=204)))]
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

#[utoipa::path(post, path="/vault-key-rotation-plans/{planId}/finalize", operation_id="finalizeVaultKeyRotationPlan", tag="vault-key-rotation", params(("planId"=String,Path)), responses((status=200, description="The key is replaced. Repeating the request returns the same result", body=RotationResult)))]
async fn finalize(
    State(state): State<AppState>,
    auth: AuthenticatedRequest,
    Path(plan_id): Path<String>,
) -> Result<Json<RotationResult>, ApiError> {
    let result = rotation::finalize_plan(&state.db_pool, &auth.session.user_id, &plan_id)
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
