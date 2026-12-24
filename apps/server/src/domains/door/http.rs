use axum::{
    extract::{DefaultBodyLimit, State},
    http::{header::SET_COOKIE, StatusCode},
    response::IntoResponse,
    Json,
};
use serde::Serialize;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{
    domains::door,
    http::{
        dto::{request_dto, ProblemDetails, SuccessResponse},
        error::ApiError,
        extractors::{ApiJson, AuthenticatedRequest},
        openapi::ORDINARY_API_BODY_LIMIT_BYTES,
    },
    AppState,
};

request_dto!(ShareLinksOpenRequest { open: bool });

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
struct ServerAddressResponse {
    /// With its secret part.
    address: String,
    /// Whether share links open without the secret part.
    share_links_open: bool,
}

#[utoipa::path(post, path = "/door", operation_id = "openDoor", tag = "door", description = "Gives a browser the cookie that opens this Server. The request has the secret part of the address in `Bittery-Door`, or it is refused like every other one.", responses((status = 204, description = "The cookie is set"), (status = 403, body = ProblemDetails, content_type = "application/problem+json")))]
async fn open_door(State(state): State<AppState>) -> impl IntoResponse {
    let cookie = state.config.server.door.cookie();
    (StatusCode::NO_CONTENT, [(SET_COOKIE, cookie)])
}

#[utoipa::path(get, path = "/door", operation_id = "getServerAddress", tag = "door", description = "Tells whoever came in with the secret what it is, because a browser hides its cookie from the page. A kit is written before its Account is there, so this needs no Session.", responses((status = 200, body = ServerAddressResponse), (status = 403, body = ProblemDetails, content_type = "application/problem+json"), (status = 500, body = ProblemDetails, content_type = "application/problem+json")))]
async fn server_address(
    State(state): State<AppState>,
) -> Result<Json<ServerAddressResponse>, ApiError> {
    Ok(Json(ServerAddressResponse {
        address: door::whole_address(&state),
        share_links_open: door::are_share_links_open(&state.db_pool).await?,
    }))
}

#[utoipa::path(put, path = "/door/share-links", operation_id = "setShareLinksOpen", tag = "door", description = "Only for the administrators of this Server.", request_body = ShareLinksOpenRequest, responses((status = 200, body = SuccessResponse), (status = 401, body = ProblemDetails, content_type = "application/problem+json"), (status = 403, body = ProblemDetails, content_type = "application/problem+json"), (status = 422, body = ProblemDetails, content_type = "application/problem+json"), (status = 500, body = ProblemDetails, content_type = "application/problem+json")))]
async fn set_share_links_open(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    ApiJson(body): ApiJson<ShareLinksOpenRequest>,
) -> Result<Json<SuccessResponse>, ApiError> {
    door::set_share_links_open(&state.db_pool, &request.session.user_id, body.open).await?;
    Ok(Json(SuccessResponse { success: true }))
}

pub(crate) fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(open_door, server_address))
        .routes(routes!(set_share_links_open))
        .layer(DefaultBodyLimit::max(ORDINARY_API_BODY_LIMIT_BYTES))
}
