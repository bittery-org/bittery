//! Legacy and retained routes share the same locked Vault metadata effect.
use super::*;
use crate::domains::stored_objects::{self, Picture};

pub(crate) struct UpdateVaultOperationInput {
    pub(crate) operation_id: String,
    pub(crate) raw_body: Vec<u8>,
    pub(crate) update: UpdateVaultInput,
}
struct UpdatedVault {
    name: String,
    icon: Option<String>,
    image_key: Option<String>,
}
#[derive(sqlx::FromRow)]
struct LockedVault {
    name: String,
    icon: Option<String>,
    image_key: Option<String>,
    team_id: Option<String>,
    role: VaultRole,
}

fn validate_update(input: &UpdateVaultInput, retained: bool) -> Result<(), AppError> {
    if let Some(name) = input.name.as_deref() {
        if name.trim().chars().count() < if retained { VAULT_NAME_MIN_CHARS } else { 1 }
            || name.chars().count() > VAULT_NAME_MAX_CHARS
        {
            return Err(AppError::bad_request("Invalid params"));
        }
    }
    Ok(())
}

/// Authority is re-read after User, Team and Vault locks; an earlier catalog read never authorizes
/// a mutation or supplies omitted-field values. Concurrent legacy and retained edits share this.
async fn lock_vault(
    transaction: &mut Transaction<'_, Postgres>,
    user_id: &str,
    vault_id: &str,
) -> Result<Option<LockedVault>, AppError> {
    acquire_user_authority_lock(transaction, user_id, "Failed to lock Vault mutation actor")
        .await?;
    let Some(team_id) = query_scalar::<_, Option<String>>("SELECT team_id FROM vault WHERE id=$1")
        .bind(vault_id)
        .fetch_optional(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to locate Vault mutation authority"))?
    else {
        return Ok(None);
    };
    if let Some(team_id) = &team_id {
        acquire_team_authority_lock(
            &mut **transaction,
            team_id,
            "Failed to lock Vault mutation Team",
        )
        .await?;
    }
    let current = query_as::<_, LockedVault>(
        "SELECT v.name,v.icon,v.image_key,v.team_id,vk.role FROM vault v JOIN vault_key vk ON vk.vault_id=v.id WHERE v.id=$1 AND vk.user_id=$2 FOR UPDATE OF v,vk",
    ).bind(vault_id).bind(user_id).fetch_optional(&mut **transaction).await
        .map_err(|error| database_error(error, "Failed to lock current Vault mutation authority"))?;
    if current
        .as_ref()
        .is_some_and(|current| current.team_id != team_id)
    {
        return Err(AppError::retryable_conflict(
            "Vault authority changed while acquiring its locks. Retry the request.",
        ));
    }
    Ok(current)
}

async fn apply_update(
    transaction: &mut Transaction<'_, Postgres>,
    user_id: &str,
    request_client_id: Option<&str>,
    input: &UpdateVaultInput,
) -> Result<Option<UpdatedVault>, AppError> {
    let Some(current) = lock_vault(transaction, user_id, &input.vault_id).await? else {
        return Ok(None);
    };
    if !current.role.can_manage() {
        return Ok(None);
    }
    if input.name.is_none() && input.icon.is_none() {
        return Ok(Some(UpdatedVault {
            name: current.name,
            icon: current.icon,
            image_key: current.image_key,
        }));
    }
    let name = input
        .name
        .as_deref()
        .map(str::trim)
        .unwrap_or(&current.name)
        .to_owned();
    let icon = input.icon.clone().unwrap_or(current.icon);
    query("UPDATE vault SET name=$1,icon=$2,updated_at=$3 WHERE id=$4")
        .bind(&name)
        .bind(&icon)
        .bind(OffsetDateTime::now_utc())
        .bind(&input.vault_id)
        .execute(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to update Vault metadata"))?;
    insert_vault_updated_sync_event(
        transaction,
        &input.vault_id,
        user_id,
        input.client_id.as_deref().or(request_client_id),
    )
    .await?;
    insert_vault_updated_audit_log(&mut **transaction, &input.vault_id, user_id).await?;
    Ok(Some(UpdatedVault {
        name,
        icon,
        image_key: current.image_key,
    }))
}

/// The storage service gets the picture before anything is locked, because it may be slow.
pub(crate) async fn set_vault_image(
    pool: &PgPool,
    object_storage: &dyn storage::ObjectStorage,
    user_id: &str,
    client_id: Option<&str>,
    vault_id: &str,
    picture: Picture,
) -> Result<SuccessResponse, AppError> {
    let access = load_vault_access(pool, vault_id, user_id).await?;
    if !access.role.can_manage() {
        return Err(AppError::forbidden("Access denied"));
    }
    let folder = format!("vaults/{vault_id}");
    let key = stored_objects::upload(pool, object_storage, &folder, picture).await?;
    change_vault_image(pool, user_id, client_id, vault_id, Some(&key)).await
}

pub(crate) async fn remove_vault_image(
    pool: &PgPool,
    user_id: &str,
    client_id: Option<&str>,
    vault_id: &str,
) -> Result<SuccessResponse, AppError> {
    change_vault_image(pool, user_id, client_id, vault_id, None).await
}

async fn change_vault_image(
    pool: &PgPool,
    user_id: &str,
    client_id: Option<&str>,
    vault_id: &str,
    image_key: Option<&str>,
) -> Result<SuccessResponse, AppError> {
    let mut transaction = begin_sync_event_transaction(pool)
        .await
        .map_err(|error| database_error(error, "Failed to start Vault image change"))?;
    lock_vault(&mut transaction, user_id, vault_id)
        .await?
        .filter(|vault| vault.role.can_manage())
        .ok_or_else(|| AppError::forbidden("Access denied"))?;
    if let Some(key) = image_key {
        stored_objects::keep(&mut transaction, key).await?;
    }
    query("UPDATE vault SET image_key=$1,updated_at=$2 WHERE id=$3")
        .bind(image_key)
        .bind(OffsetDateTime::now_utc())
        .bind(vault_id)
        .execute(&mut *transaction)
        .await
        .map_err(|error| database_error(error, "Failed to change Vault image"))?;
    insert_vault_updated_sync_event(&mut transaction, vault_id, user_id, client_id).await?;
    insert_vault_updated_audit_log(&mut *transaction, vault_id, user_id).await?;
    transaction
        .commit()
        .await
        .map_err(|error| database_error(error, "Failed to commit Vault image change"))?;
    Ok(SuccessResponse { success: true })
}

pub(crate) async fn update_vault(
    pool: &PgPool,
    object_storage: &dyn storage::ObjectStorage,
    user_id: &str,
    request_client_id: Option<&str>,
    input: UpdateVaultInput,
) -> Result<UpdateVaultResponse, AppError> {
    validate_update(&input, false)?;
    let mut transaction = begin_sync_event_transaction(pool)
        .await
        .map_err(|error| database_error(error, "Failed to start Vault update"))?;
    let updated = apply_update(&mut transaction, user_id, request_client_id, &input)
        .await?
        .ok_or_else(|| AppError::forbidden("Access denied"))?;
    transaction
        .commit()
        .await
        .map_err(|error| database_error(error, "Failed to commit Vault update"))?;
    Ok(UpdateVaultResponse {
        id: input.vault_id,
        name: updated.name,
        icon: updated.icon,
        image_url: updated
            .image_key
            .as_deref()
            .and_then(|key| object_storage.public_url(key)),
    })
}

/// Deletes a Vault for its owner. Anybody else gets `false`.
async fn apply_delete(
    transaction: &mut Transaction<'_, Postgres>,
    user_id: &str,
    request_client_id: Option<&str>,
    input: &VaultIdInput,
) -> Result<bool, AppError> {
    let vault = lock_vault(transaction, user_id, &input.vault_id).await?;
    if vault.is_none_or(|vault| vault.role != VaultRole::Owner) {
        return Ok(false);
    }
    let member_rows = query_as::<_, DbVaultMemberAccessRow>(
        "SELECT user_id FROM vault_key WHERE vault_id=$1 ORDER BY created_at ASC FOR UPDATE",
    )
    .bind(&input.vault_id)
    .fetch_all(&mut **transaction)
    .await
    .map_err(|error| database_error(error, "Failed to lock Vault deletion members"))?;
    insert_vault_deleted_sync_event(transaction, &input.vault_id, user_id, request_client_id)
        .await?;
    for member in member_rows {
        if member.user_id == user_id {
            continue;
        }
        insert_vault_access_revoked_sync_event(
            transaction,
            &input.vault_id,
            &member.user_id,
            request_client_id,
        )
        .await?;
    }
    query("DELETE FROM item_attachment WHERE vault_id = $1")
        .bind(&input.vault_id)
        .execute(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to delete vault attachments"))?;
    query("DELETE FROM item WHERE vault_id = $1")
        .bind(&input.vault_id)
        .execute(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to delete vault items"))?;
    query("DELETE FROM vault_key WHERE vault_id = $1")
        .bind(&input.vault_id)
        .execute(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to delete vault memberships"))?;
    query("DELETE FROM vault WHERE id = $1")
        .bind(&input.vault_id)
        .execute(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to delete vault"))?;
    insert_vault_deleted_audit_log(&mut **transaction, &input.vault_id, user_id).await?;
    Ok(true)
}

pub(crate) async fn delete_vault(
    pool: &PgPool,
    user_id: &str,
    request_client_id: Option<&str>,
    input: VaultIdInput,
) -> Result<SuccessResponse, AppError> {
    let mut transaction = begin_sync_event_transaction(pool)
        .await
        .map_err(|error| database_error(error, "Failed to start Vault deletion"))?;
    if !apply_delete(&mut transaction, user_id, request_client_id, &input).await? {
        return Err(AppError::forbidden(
            "Only the vault owner can delete the vault",
        ));
    }
    transaction
        .commit()
        .await
        .map_err(|error| database_error(error, "Failed to commit Vault deletion"))?;
    Ok(SuccessResponse { success: true })
}

pub(crate) struct DeleteVaultOperationInput {
    pub(crate) operation_id: String,
    pub(crate) raw_body: Vec<u8>,
    pub(crate) vault_id: String,
    pub(crate) client_id: Option<String>,
}

enum VaultMutation {
    Update(UpdateVaultInput),
    Delete {
        vault: VaultIdInput,
        client_id: Option<String>,
    },
}
impl VaultMutation {
    fn kind(&self) -> OperationKind {
        match self {
            Self::Update(_) => OperationKind::UpdateVault,
            Self::Delete { .. } => OperationKind::DeleteVault,
        }
    }
    fn route(&self) -> &'static str {
        match self {
            Self::Update(_) => "POST /api/v1/vaults/{vaultId}/metadata-updates",
            Self::Delete { .. } => "POST /api/v1/vaults/{vaultId}/deletions",
        }
    }
    fn rejected_audit_action(&self) -> &'static str {
        match self {
            Self::Update(_) => "vault_update_rejected",
            Self::Delete { .. } => "vault_delete_rejected",
        }
    }
    fn vault_id(&self) -> &str {
        match self {
            Self::Update(input) => &input.vault_id,
            Self::Delete { vault, .. } => &vault.vault_id,
        }
    }
    fn client_id(&self) -> Option<&str> {
        match self {
            Self::Update(input) => input.client_id.as_deref(),
            Self::Delete { client_id, .. } => client_id.as_deref(),
        }
    }
}

pub(crate) async fn execute_update_vault_operation(
    pool: &PgPool,
    user_id: &str,
    input: UpdateVaultOperationInput,
) -> Result<OperationResolution, AppError> {
    validate_update(&input.update, true)?;
    execute_vault_mutation(
        pool,
        user_id,
        input.operation_id,
        input.raw_body,
        VaultMutation::Update(input.update),
    )
    .await
}

pub(crate) async fn execute_delete_vault_operation(
    pool: &PgPool,
    user_id: &str,
    input: DeleteVaultOperationInput,
) -> Result<OperationResolution, AppError> {
    execute_vault_mutation(
        pool,
        user_id,
        input.operation_id,
        input.raw_body,
        VaultMutation::Delete {
            vault: VaultIdInput {
                vault_id: input.vault_id,
            },
            client_id: input.client_id,
        },
    )
    .await
}

async fn execute_vault_mutation(
    pool: &PgPool,
    user_id: &str,
    operation_id: String,
    raw_body: Vec<u8>,
    mutation: VaultMutation,
) -> Result<OperationResolution, AppError> {
    validate_resource_id(mutation.vault_id())?;
    let transaction = begin_sync_event_transaction(pool)
        .await
        .map_err(|error| database_error(error, "Failed to start retained Vault mutation"))?;
    let operation = Operation {
        id: &operation_id,
        user_id,
        kind: mutation.kind(),
        fingerprint: operation_fingerprint(
            mutation.kind(),
            mutation.route(),
            &[mutation.vault_id()],
            &raw_body,
            None,
        ),
        client_id: mutation.client_id(),
    };
    let mut transaction = match begin_operation(transaction, &operation).await? {
        Ok(transaction) => transaction,
        Err(decided) => return Ok(decided),
    };
    let applied = match &mutation {
        VaultMutation::Update(input) => apply_update(&mut transaction, user_id, None, input)
            .await?
            .is_some(),
        VaultMutation::Delete { vault, client_id } => {
            apply_delete(&mut transaction, user_id, client_id.as_deref(), vault).await?
        }
    };
    let decision = if applied {
        Decision::Applied(json!({ "vaultId": mutation.vault_id() }))
    } else {
        reject_operation(
            &mut transaction,
            user_id,
            &operation_id,
            mutation.rejected_audit_action(),
            OperationRejectionCode::VaultAccessDenied,
        )
        .await?
    };
    finish_operation(transaction, &operation, decision).await
}
