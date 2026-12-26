use axum::{
    extract::{DefaultBodyLimit, Path, State},
    http::HeaderMap,
    Json,
};
use serde::{Deserialize, Serialize};
use utoipa::{IntoResponses, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{
    db::enums::ShareLinkAccessMode,
    domains::{shares as share, vaults::http::ITEM_BODY_LIMIT_BYTES},
    shapes::{
        email_verification_shape, public_share_access_shape, public_share_info_shape,
        share_access_log_shape, share_link_list_entry_shape, share_link_list_shape,
    },
    AppState,
};

use crate::http::{
    dto::{CursorPage, PageRequest, ProblemDetails, SuccessResponse},
    error::ApiError,
    error_code::ErrorCode,
    extractors::{ApiJson, ApiJsonBytes, AuthenticatedRequest, PublicRequest},
    openapi::ORDINARY_API_BODY_LIMIT_BYTES,
    pagination::{
        decode_page_key, page_prefetched, query_limit, timestamp_cursor_key, ApiPageQuery,
        CursorContext,
    },
};

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreateShareLinkRequest {
    #[schema(pattern = r"^[0-9a-f]{64}$")]
    token_hash: String,
    access_mode: ShareLinkAccessMode,
    #[serde(default)]
    is_one_time_use: bool,
    /// Whether everybody with the link may read the name of the Account that made it.
    #[serde(default)]
    show_sender_name: bool,
    expires_in: ShareExpiration,
    /// Whom an email-restricted link is for. Everybody else gets a link of their own.
    allowed_email: Option<EmailAddress>,
    encrypted_item_data: String,
    encryption_iv: String,
}

#[derive(Debug, Deserialize, ToSchema)]
enum ShareExpiration {
    #[serde(rename = "1hour")]
    OneHour,
    #[serde(rename = "1day")]
    OneDay,
    #[serde(rename = "7days")]
    SevenDays,
    #[serde(rename = "14days")]
    FourteenDays,
    #[serde(rename = "30days")]
    ThirtyDays,
}

impl ShareExpiration {
    fn as_wire_value(&self) -> &'static str {
        match self {
            Self::OneHour => "1hour",
            Self::OneDay => "1day",
            Self::SevenDays => "7days",
            Self::FourteenDays => "14days",
            Self::ThirtyDays => "30days",
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct EmailVerificationRequest {
    email: EmailAddress,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct EmailAccessRequest {
    email: EmailAddress,
    code: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(transparent)]
#[schema(value_type = String, pattern = r"^.{1,320}$")]
struct EmailAddress(String);

#[derive(Debug, Deserialize, ToSchema)]
#[serde(transparent)]
#[schema(value_type = String, pattern = r"^[A-Za-z0-9_-]{32}$")]
pub(crate) struct ShareToken(String);

share_link_list_entry_shape!(wire_struct {
    #[derive(Debug, Serialize, ToSchema)]
    #[serde(rename_all = "camelCase")]
    struct ShareLinkListEntryResponse
});
share_link_list_entry_shape!(shape_from {
    share::ShareLinkListEntry => ShareLinkListEntryResponse
});

share_link_list_shape!(wire_struct {
    #[derive(Debug, Serialize, ToSchema)]
    #[serde(rename_all = "camelCase")]
    struct ShareLinkListResponse
}, link = ShareLinkListEntryResponse);
share_link_list_shape!(shape_from {
    share::ShareLinkListResponse => ShareLinkListResponse
}, link = ShareLinkListEntryResponse);

share_access_log_shape!(wire_struct {
    #[derive(Debug, Serialize, ToSchema)]
    #[serde(rename_all = "camelCase")]
    struct ShareAccessLogResponse
});
share_access_log_shape!(shape_from {
    share::ShareAccessLogResponse => ShareAccessLogResponse
});

public_share_info_shape!(wire_struct {
    #[derive(Debug, Serialize, ToSchema)]
    #[serde(rename_all = "camelCase")]
    struct PublicShareInfoResponse
});
public_share_info_shape!(shape_from {
    share::PublicShareInfoResponse => PublicShareInfoResponse
});

public_share_access_shape!(wire_struct {
    #[derive(Debug, Serialize, ToSchema)]
    #[serde(rename_all = "camelCase")]
    struct PublicShareAccessResponse
});
public_share_access_shape!(shape_from {
    share::PublicShareAccessResponse => PublicShareAccessResponse
});

email_verification_shape!(wire_struct {
    #[derive(Debug, Serialize, ToSchema)]
    #[serde(rename_all = "camelCase")]
    struct EmailVerificationResponse
});
email_verification_shape!(shape_from {
    share::RequestEmailVerificationResponse => EmailVerificationResponse
});

#[derive(IntoResponses)]
#[allow(dead_code)]
enum ShareErrorResponses {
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
        status = 415,
        description = "Unsupported media type",
        content_type = "application/problem+json"
    )]
    UnsupportedMediaType(ProblemDetails),
    #[response(
        status = 429,
        description = "Rate limited",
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

fn validate_email_length(email: &str) -> Result<(), ApiError> {
    if email.len() > 320 {
        Err(ApiError::bad_request(
            ErrorCode::InvalidEmail,
            "Email addresses cannot exceed 320 bytes.",
        ))
    } else {
        Ok(())
    }
}

#[utoipa::path(post, path = "/items/{itemId}/share-links", operation_id = "createShareLink", tag = "share-links", params(("itemId" = String, Path), ("Idempotency-Key" = String, Header, description = "Stable Client Runtime Operation identity")), request_body = CreateShareLinkRequest, responses((status = 200, body = crate::domains::operations::OperationOutcome), (status = 422, description = "Operation identity was reused for different immutable bytes", body = ProblemDetails, content_type = "application/problem+json"), ShareErrorResponses))]
async fn create_share_link(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    headers: HeaderMap,
    Path(item_id): Path<String>,
    ApiJsonBytes { value: body, bytes }: ApiJsonBytes<
        CreateShareLinkRequest,
        ITEM_BODY_LIMIT_BYTES,
    >,
) -> Result<Json<crate::domains::operations::OperationOutcome>, ApiError> {
    let operation_id = crate::domains::operations::http::required_operation_id(&headers)?;
    if body.token_hash.len() != 64 || !body.token_hash.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return Err(ApiError::bad_request(
            ErrorCode::InvalidRequest,
            "tokenHash must be a 64-character hexadecimal SHA-256 digest.",
        ));
    }
    if let Some(email) = &body.allowed_email {
        validate_email_length(&email.0)?;
    }
    let allowed_email = body.allowed_email.map(|email| email.0.to_ascii_lowercase());
    let validation = share::CreateShareLinkInput {
        access_mode: body.access_mode,
        expires_in: body.expires_in.as_wire_value().to_string(),
        allowed_email: allowed_email.clone(),
        encrypted_item_data: body.encrypted_item_data.clone(),
        encryption_iv: body.encryption_iv.clone(),
    };
    share::validate_create_share_input(&validation)?;
    // Nobody could open such a link, because the code never arrives.
    if body.access_mode == ShareLinkAccessMode::EmailRestricted && !state.config.sends_mail() {
        return Err(crate::error::AppError::bad_request("This server does not send mail").into());
    }
    let expires_at = share::calculate_expiration(&validation.expires_in)?;
    let already_decided = crate::domains::operations::get_operation_outcome(
        &state.db_pool,
        &request.session.user_id,
        &operation_id,
    )
    .await?
    .is_some();
    if !already_decided {
        let limit = crate::shared::rate_limit::share_create_daily_limit(&state.config.rate_limit);
        let outcome = state.rate_limiter.check_and_increment(
            crate::shared::rate_limit::SCOPE_SHARE_CREATE_DAILY,
            &request.session.user_id,
            limit.max,
            limit.window,
        );
        if let Some(again_in) = outcome.await?.again_in() {
            let message = "Daily share link limit reached";
            return Err(crate::error::AppError::too_many_requests(message, Some(again_in)).into());
        }
    }
    let client_id = request.effective_client_id();
    let user_id = request.session.user_id.clone();
    let resolution = crate::domains::operations::execute_create_share_operation(
        &state.db_pool,
        crate::domains::operations::CreateShareOperationInput {
            operation_id,
            user_id: request.session.user_id,
            item_id,
            raw_body: bytes,
            token_hash: body.token_hash.to_ascii_lowercase(),
            access_mode: body.access_mode,
            is_one_time_use: body.is_one_time_use,
            shows_sender: body.show_sender_name,
            expires_at,
            allowed_email,
            encrypted_item_data: body.encrypted_item_data,
            encryption_iv: body.encryption_iv,
            client_id,
            base_share_url: share::base_share_url(&state.config.server),
        },
    )
    .await;
    // One Operation counts once, however often it is sent, and one without a decision not at all.
    let is_new = matches!(
        resolution,
        Ok(crate::domains::operations::OperationResolution::Outcome {
            newly_committed: true,
            ..
        })
    );
    if !already_decided && !is_new {
        let scope = crate::shared::rate_limit::SCOPE_SHARE_CREATE_DAILY;
        state.rate_limiter.take_back(scope, &user_id).await?;
    }
    let resolution = resolution?;
    crate::domains::operations::http::answer(&state, resolution)
}

#[utoipa::path(get, path = "/items/{itemId}/share-links", operation_id = "listItemShareLinks", tag = "share-links", params(("itemId" = String, Path)), responses((status = 200, body = ShareLinkListResponse), ShareErrorResponses))]
async fn list_share_links(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    Path(item_id): Path<String>,
) -> Result<Json<ShareLinkListResponse>, ApiError> {
    Ok(Json(
        share::list_share_links_by_item(
            &state.db_pool,
            &state.config.server,
            &request.session.user_id,
            share::ItemIdInput { item_id },
        )
        .await?
        .into(),
    ))
}

#[utoipa::path(get, path = "/share-links", operation_id = "listOwnShareLinks", tag = "share-links", params(PageRequest), responses((status = 200, description = "The open links that the User made, over all Vaults, newest first", body = CursorPage<ShareLinkListEntryResponse>), ShareErrorResponses))]
async fn list_own_share_links(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    ApiPageQuery(page): ApiPageQuery,
) -> Result<Json<CursorPage<ShareLinkListEntryResponse>>, ApiError> {
    let user_id = &request.session.user_id;
    let context = CursorContext::new(
        user_id,
        "own-share-links",
        "",
        &state.config.auth.jwt_secret,
    );
    let cursor = decode_page_key(&page, context)?
        .map(|key| timestamp_cursor_key(&key))
        .transpose()?;
    let links =
        share::list_own_share_links(&state.db_pool, user_id, cursor, query_limit(&page)?).await?;
    let links: Vec<ShareLinkListEntryResponse> = links.into_iter().map(Into::into).collect();
    Ok(Json(page_prefetched(links, &page, context, |link| {
        format!("{}\0{}", link.created_at, link.id)
    })?))
}

#[utoipa::path(delete, path = "/share-links/{linkId}", operation_id = "revokeShareLink", tag = "share-links", params(("linkId" = String, Path)), responses((status = 200, body = SuccessResponse), ShareErrorResponses))]
async fn revoke_share_link(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    Path(link_id): Path<String>,
) -> Result<Json<SuccessResponse>, ApiError> {
    let response = share::revoke_share_link(
        &state.db_pool,
        &request.session.user_id,
        share::LinkIdInput { link_id },
    )
    .await?;
    Ok(Json(SuccessResponse {
        success: response.success,
    }))
}

#[utoipa::path(get, path = "/share-links/{linkId}/access-logs", operation_id = "listShareAccessLogs", tag = "share-links", params(("linkId" = String, Path), PageRequest), responses((status = 200, body = CursorPage<ShareAccessLogResponse>), ShareErrorResponses))]
async fn access_logs(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    Path(link_id): Path<String>,
    ApiPageQuery(page): ApiPageQuery,
) -> Result<Json<CursorPage<ShareAccessLogResponse>>, ApiError> {
    let cursor = decode_page_key(
        &page,
        CursorContext::new(
            &request.session.user_id,
            "share-access-logs",
            &link_id,
            &state.config.auth.jwt_secret,
        ),
    )?
    .map(|key| timestamp_cursor_key(&key))
    .transpose()?;
    let values = share::get_share_access_logs(
        &state.db_pool,
        &request.session.user_id,
        share::LinkIdInput {
            link_id: link_id.clone(),
        },
        cursor,
        query_limit(&page)?,
    )
    .await?;
    let values: Vec<ShareAccessLogResponse> = values.into_iter().map(Into::into).collect();
    Ok(Json(page_prefetched(
        values,
        &page,
        CursorContext::new(
            &request.session.user_id,
            "share-access-logs",
            &link_id,
            &state.config.auth.jwt_secret,
        ),
        |entry| format!("{}\0{}", entry.accessed_at, entry.id),
    )?))
}

#[utoipa::path(get, path = "/public/share-links/{token}", operation_id = "getPublicShareInfo", tag = "public-share-links", params(("token" = ShareToken, Path)), responses((status = 200, body = PublicShareInfoResponse), ShareErrorResponses))]
async fn public_info(
    State(state): State<AppState>,
    request: PublicRequest,
    Path(token): Path<ShareToken>,
) -> Result<Json<PublicShareInfoResponse>, ApiError> {
    share::enforce_visitor_limit(&state, &request.metadata).await?;
    Ok(Json(
        share::get_public_info(&state.db_pool, share::PublicTokenInput { token: token.0 })
            .await?
            .into(),
    ))
}

#[utoipa::path(post, path = "/public/share-links/{token}/accesses", operation_id = "accessPublicShare", tag = "public-share-links", params(("token" = ShareToken, Path)), responses((status = 200, body = PublicShareAccessResponse), ShareErrorResponses, (status = 500, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json")))]
async fn access_public(
    State(state): State<AppState>,
    request: PublicRequest,
    Path(token): Path<ShareToken>,
) -> Result<Json<PublicShareAccessResponse>, ApiError> {
    share::enforce_visitor_limit(&state, &request.metadata).await?;
    Ok(Json(
        share::access_public(&state.db_pool, share::PublicTokenInput { token: token.0 })
            .await?
            .into(),
    ))
}

#[utoipa::path(post, path = "/public/share-links/{token}/email-verifications", operation_id = "requestShareEmailVerification", tag = "public-share-links", params(("token" = ShareToken, Path)), request_body = EmailVerificationRequest, responses((status = 202, body = EmailVerificationResponse), ShareErrorResponses))]
async fn request_email_verification(
    State(state): State<AppState>,
    request: PublicRequest,
    Path(token): Path<ShareToken>,
    ApiJson(body): ApiJson<EmailVerificationRequest>,
) -> Result<(axum::http::StatusCode, Json<EmailVerificationResponse>), ApiError> {
    share::enforce_visitor_limit(&state, &request.metadata).await?;
    validate_email_length(&body.email.0)?;
    let response = share::request_email_verification(
        &state,
        share::RequestEmailVerificationInput {
            token: token.0,
            email: body.email.0,
        },
        request.metadata.language,
    )
    .await?;
    Ok((axum::http::StatusCode::ACCEPTED, Json(response.into())))
}

#[utoipa::path(post, path = "/public/share-links/{token}/email-accesses", operation_id = "verifyShareEmailAndAccess", tag = "public-share-links", params(("token" = ShareToken, Path)), request_body = EmailAccessRequest, responses((status = 200, body = PublicShareAccessResponse), ShareErrorResponses, (status = 500, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json")))]
async fn verify_email_and_access(
    State(state): State<AppState>,
    request: PublicRequest,
    Path(token): Path<ShareToken>,
    ApiJson(body): ApiJson<EmailAccessRequest>,
) -> Result<Json<PublicShareAccessResponse>, ApiError> {
    share::enforce_visitor_limit(&state, &request.metadata).await?;
    validate_email_length(&body.email.0)?;
    Ok(Json(
        share::verify_email_and_access(
            &state,
            share::VerifyEmailAndAccessInput {
                token: token.0,
                email: body.email.0,
                code: body.code,
            },
        )
        .await?
        .into(),
    ))
}

pub(crate) fn router() -> OpenApiRouter<AppState> {
    // A Share carries a copy of the Item, so it may be as large as one.
    let create = OpenApiRouter::new()
        .routes(routes!(create_share_link))
        .route_layer(DefaultBodyLimit::max(ITEM_BODY_LIMIT_BYTES));
    // They send an email address and a code at most, and nobody has checked who they are.
    let for_visitors = OpenApiRouter::new()
        .routes(routes!(public_info))
        .routes(routes!(access_public))
        .routes(routes!(request_email_verification))
        .routes(routes!(verify_email_and_access))
        .route_layer(DefaultBodyLimit::max(4 * 1024));
    OpenApiRouter::new()
        .routes(routes!(list_share_links))
        .routes(routes!(list_own_share_links))
        .routes(routes!(revoke_share_link))
        .routes(routes!(access_logs))
        .route_layer(DefaultBodyLimit::max(ORDINARY_API_BODY_LIMIT_BYTES))
        .merge(create)
        .merge(for_visitors)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{router, CreateShareLinkRequest};

    #[test]
    fn all_used_share_operations_are_registered_without_get_or_update() {
        let document = serde_json::to_value(router().split_for_parts().1).unwrap();
        let paths = document["paths"].as_object().unwrap();
        let operation_count = paths
            .values()
            .map(|path| path.as_object().unwrap().len())
            .sum::<usize>();
        assert_eq!(operation_count, 9);
        assert!(paths
            .get("/share-links/{linkId}")
            .unwrap()
            .get("get")
            .is_none());
        assert!(paths
            .get("/share-links/{linkId}")
            .unwrap()
            .get("patch")
            .is_none());
        assert_eq!(
            paths["/items/{itemId}/share-links"]["post"]["responses"]["415"]["content"]
                ["application/problem+json"]["schema"]["$ref"],
            "#/components/schemas/ProblemDetails"
        );
    }

    #[test]
    fn create_request_rejects_unknown_fields() {
        assert!(serde_json::from_value::<CreateShareLinkRequest>(json!({
            "accessMode": "anyone",
            "expiresIn": "1day",
            "encryptedItemData": "ciphertext",
            "encryptionIv": "iv",
            "unexpected": true,
        }))
        .is_err());
    }

    #[test]
    fn non_creation_schemas_cannot_expose_the_raw_token() {
        let document = serde_json::to_value(router().split_for_parts().1).unwrap();
        let schemas = document["components"]["schemas"].as_object().unwrap();
        for (name, schema) in schemas {
            if name != "CreateShareLinkResponse" {
                assert!(
                    schema["properties"].get("token").is_none(),
                    "{name} exposes token"
                );
            }
        }
    }
}
