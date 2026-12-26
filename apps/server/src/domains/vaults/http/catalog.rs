use super::*;

#[utoipa::path(get, path = "/vaults", operation_id = "listVaults", tag = "vaults", params(PageRequest), responses((status = 200, description = "Success", body = CursorPage<VaultListEntryResponse>), VaultErrorResponses))]
pub(super) async fn list_vaults(
    State(state): State<AppState>,
    auth: AuthenticatedRequest,
    ApiPageQuery(page): ApiPageQuery,
) -> Result<Json<CursorPage<VaultListEntryResponse>>, ApiError> {
    let pool = &state.db_pool;
    let cursor = decode_page_key(
        &page,
        CursorContext::new(
            &auth.session.user_id,
            "vaults",
            "",
            &state.config.auth.jwt_secret,
        ),
    )?;
    let values = vault::list_vaults_page(
        pool,
        state.object_storage.as_ref(),
        &auth.session.user_id,
        cursor.as_deref(),
        query_limit(&page)?,
    )
    .await?;
    let source_has_more = values.has_more;
    let values: Vec<VaultListEntryResponse> = values.values.into_iter().map(Into::into).collect();
    Ok(Json(page_prefetched_with_more(
        values,
        source_has_more,
        &page,
        CursorContext::new(
            &auth.session.user_id,
            "vaults",
            "",
            &state.config.auth.jwt_secret,
        ),
        |vault| vault.id.clone(),
    )?))
}

#[utoipa::path(get, path = "/vaults/{vaultId}", operation_id = "getVault", tag = "vaults", params(("vaultId" = String, Path)), responses((status = 200, description = "Success", body = VaultDetailsResponseDto), VaultErrorResponses))]
pub(super) async fn get_vault(
    State(state): State<AppState>,
    auth: AuthenticatedRequest,
    Path(vault_id): Path<String>,
) -> Result<Json<VaultDetailsResponseDto>, ApiError> {
    let pool = &state.db_pool;
    Ok(Json(
        vault::get_vault(
            pool,
            state.object_storage.as_ref(),
            &auth.session.user_id,
            vault::VaultIdInput { vault_id },
        )
        .await?
        .into(),
    ))
}

#[utoipa::path(put, path = "/vaults/{vaultId}", operation_id = "createVault", tag = "vaults", params(("vaultId" = String, Path), ("Idempotency-Key" = String, Header, description = "Required stable Operation ID")), request_body = CreateVaultBody, responses((status = 200, description = "Retained semantic outcome", body = crate::domains::operations::OperationOutcome), VaultErrorResponses))]
pub(super) async fn create_vault(
    State(state): State<AppState>,
    auth: AuthenticatedRequest,
    headers: HeaderMap,
    Path(vault_id): Path<String>,
    ApiJsonBytes { value: body, bytes }: ApiJsonBytes<
        CreateVaultBody,
        ORDINARY_API_BODY_LIMIT_BYTES,
    >,
) -> Result<Json<crate::domains::operations::OperationOutcome>, ApiError> {
    let pool = &state.db_pool;
    let operation_id = crate::domains::operations::http::required_operation_id(&headers)?;
    let result = vault::execute_create_vault_operation(
        pool,
        &auth.session,
        vault::CreateVaultOperationInput {
            operation_id,
            raw_body: bytes,
            vault: vault::CreateVaultInput {
                vault_id: Some(vault_id),
                name: body.name,
                vault_type: body.vault_type,
                encrypted_vault_key: body.encrypted_vault_key,
                icon: Some(body.icon),
                short_form: body.short_form,
                color: body.color,
                client_id: auth.effective_client_id(),
            },
        },
    )
    .await?;
    crate::domains::operations::http::answer(&state, result)
}

#[utoipa::path(patch, path = "/vaults/{vaultId}", operation_id = "updateVault", tag = "vaults", params(("vaultId" = String, Path)), request_body(content = UpdateVaultBody, content_type = "application/merge-patch+json"), responses((status = 200, description = "Success", body = UpdateVaultResponse), VaultErrorResponses))]
pub(super) async fn update_vault(
    State(state): State<AppState>,
    auth: AuthenticatedRequest,
    Path(vault_id): Path<String>,
    ApiMergePatch(body): ApiMergePatch<UpdateVaultBody>,
) -> Result<Json<UpdateVaultResponse>, ApiError> {
    let name = optional_patch_value(body.name, "/name")?;
    let icon = nullable_patch_value(body.icon);
    let short_form = nullable_patch_value(body.short_form);
    let color = nullable_patch_value(body.color);
    let pool = &state.db_pool;
    let result = vault::update_vault(
        pool,
        state.object_storage.as_ref(),
        &auth.session.user_id,
        auth.effective_client_id().as_deref(),
        vault::UpdateVaultInput {
            vault_id,
            name,
            icon,
            short_form,
            color,
            client_id: auth.effective_client_id(),
        },
    )
    .await
    .notify_sync(&state)?;
    Ok(Json(result.into()))
}

#[utoipa::path(post, path = "/vaults/{vaultId}/metadata-updates", operation_id = "updateVaultMetadata", tag = "vaults", params(("vaultId" = String, Path), ("Idempotency-Key" = String, Header, description = "Required stable Operation ID")), request_body = VaultMetadataUpdateBody, responses((status = 200, description = "Retained semantic outcome", body = crate::domains::operations::OperationOutcome), (status = 409, description = "Current authority changed; retry the same Operation", body = ProblemDetails, content_type = "application/problem+json"), ItemOperationErrorResponses))]
pub(super) async fn update_vault_metadata(
    State(state): State<AppState>,
    auth: AuthenticatedRequest,
    headers: HeaderMap,
    Path(vault_id): Path<String>,
    ApiJsonBytes { value: body, bytes }: ApiJsonBytes<
        VaultMetadataUpdateBody,
        ORDINARY_API_BODY_LIMIT_BYTES,
    >,
) -> Result<Json<crate::domains::operations::OperationOutcome>, ApiError> {
    let operation_id = crate::domains::operations::http::required_operation_id(&headers)?;
    let result = vault::execute_update_vault_operation(
        &state.db_pool,
        &auth.session.user_id,
        vault::UpdateVaultOperationInput {
            operation_id,
            raw_body: bytes,
            update: vault::UpdateVaultInput {
                vault_id,
                name: optional_patch_value(body.name, "/name")?,
                icon: nullable_patch_value(body.icon),
                short_form: nullable_patch_value(body.short_form),
                color: nullable_patch_value(body.color),
                client_id: auth.effective_client_id(),
            },
        },
    )
    .await?;
    crate::domains::operations::http::answer(&state, result)
}

#[utoipa::path(post, path = "/vaults/{vaultId}/deletions", operation_id = "deleteVaultOperation", tag = "vaults", params(("vaultId" = String, Path), ("Idempotency-Key" = String, Header, description = "Required stable Operation ID")), request_body = VaultDeletionBody, responses((status = 200, description = "Retained semantic outcome", body = crate::domains::operations::OperationOutcome), (status = 409, description = "Current authority changed; retry the same Operation", body = ProblemDetails, content_type = "application/problem+json"), ItemOperationErrorResponses))]
pub(super) async fn delete_vault_operation(
    State(state): State<AppState>,
    auth: AuthenticatedRequest,
    headers: HeaderMap,
    Path(vault_id): Path<String>,
    ApiJsonBytes { value: body, bytes }: ApiJsonBytes<
        VaultDeletionBody,
        ORDINARY_API_BODY_LIMIT_BYTES,
    >,
) -> Result<Json<crate::domains::operations::OperationOutcome>, ApiError> {
    let operation_id = crate::domains::operations::http::required_operation_id(&headers)?;
    let result = vault::execute_delete_vault_operation(
        &state.db_pool,
        &auth.session.user_id,
        vault::DeleteVaultOperationInput {
            operation_id,
            raw_body: bytes,
            vault_id,
            confirmed: vault::ConfirmedContent {
                items: body.items,
                trashed: body.trashed,
            },
            client_id: auth.effective_client_id(),
        },
    )
    .await?;
    crate::domains::operations::http::answer(&state, result)
}

#[utoipa::path(post, path = "/vaults/{vaultId}/type-conversions", operation_id = "convertVaultType", tag = "vaults", params(("vaultId" = String, Path)), request_body = ConvertVaultBody, responses((status = 200, description = "Success", body = SuccessResponse), VaultErrorResponses))]
pub(super) async fn convert_vault(
    State(state): State<AppState>,
    auth: AuthenticatedRequest,
    Path(vault_id): Path<String>,
    ApiJson(body): ApiJson<ConvertVaultBody>,
) -> Result<Json<SuccessResponse>, ApiError> {
    let pool = &state.db_pool;
    let result = vault::convert_vault_type(
        pool,
        &auth.session.user_id,
        auth.effective_client_id().as_deref(),
        vault::ConvertVaultTypeInput {
            vault_id,
            target_type: body.target_type,
            client_id: auth.effective_client_id(),
        },
    )
    .await
    .notify_sync(&state)?;
    Ok(Json(result.into()))
}

#[utoipa::path(delete, path = "/vaults/{vaultId}", operation_id = "deleteVault", tag = "vaults", params(("vaultId" = String, Path)), responses((status = 200, description = "Success", body = SuccessResponse), VaultErrorResponses))]
pub(super) async fn delete_vault(
    State(state): State<AppState>,
    auth: AuthenticatedRequest,
    Path(vault_id): Path<String>,
) -> Result<Json<SuccessResponse>, ApiError> {
    let pool = &state.db_pool;
    let result = vault::delete_vault(
        pool,
        &auth.session.user_id,
        auth.effective_client_id().as_deref(),
        vault::VaultIdInput { vault_id },
    )
    .await
    .notify_sync(&state)?;
    Ok(Json(result.into()))
}

#[utoipa::path(put, path = "/vaults/{vaultId}/image", operation_id = "setVaultImage", tag = "vaults", params(("vaultId" = String, Path)), request_body(description = "A JPEG, PNG, WebP, GIF or AVIF picture of at most 2 MiB", content(("application/octet-stream"))), responses((status = 200, description = "Success", body = SuccessResponse), (status = 413, description = "Picture too large", body = ProblemDetails, content_type = "application/problem+json"), VaultErrorResponses))]
pub(super) async fn set_image(
    State(state): State<AppState>,
    auth: AuthenticatedRequest,
    Path(vault_id): Path<String>,
    ApiPicture(picture): ApiPicture,
) -> Result<Json<SuccessResponse>, ApiError> {
    let result = vault::set_vault_image(
        &state.db_pool,
        state.object_storage.as_ref(),
        &auth.session.user_id,
        auth.effective_client_id().as_deref(),
        &vault_id,
        picture,
    )
    .await
    .notify_sync(&state)?;
    Ok(Json(result.into()))
}

#[utoipa::path(delete, path = "/vaults/{vaultId}/image", operation_id = "removeVaultImage", tag = "vaults", params(("vaultId" = String, Path)), responses((status = 200, description = "Success", body = SuccessResponse), VaultErrorResponses))]
pub(super) async fn remove_image(
    State(state): State<AppState>,
    auth: AuthenticatedRequest,
    Path(vault_id): Path<String>,
) -> Result<Json<SuccessResponse>, ApiError> {
    let result = vault::remove_vault_image(
        &state.db_pool,
        &auth.session.user_id,
        auth.effective_client_id().as_deref(),
        &vault_id,
    )
    .await
    .notify_sync(&state)?;
    Ok(Json(result.into()))
}
