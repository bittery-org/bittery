//! Legacy and retained routes share the same locked Vault metadata effect.
use super::*;
use crate::domains::{
    operations::reject_operation,
    stored_objects::{self, Picture},
};

pub(crate) struct UpdateVaultOperationInput {
    pub(crate) operation_id: String,
    pub(crate) raw_body: Vec<u8>,
    pub(crate) update: UpdateVaultInput,
}
#[derive(sqlx::FromRow)]
struct LockedVault {
    name: String,
    icon: Option<String>,
    image_key: Option<String>,
    short_form: Option<String>,
    color: Option<VaultColor>,
    role: VaultRole,
}

fn validate_update(input: &UpdateVaultInput) -> Result<(), AppError> {
    if let Some(name) = input.name.as_deref() {
        if name.trim().is_empty() || name.chars().count() > VAULT_NAME_MAX_CHARS {
            return Err(AppError::bad_request("Invalid params"));
        }
    }
    if let Some(Some(icon)) = &input.icon {
        if !is_icon(icon) {
            return Err(AppError::bad_request("Invalid params"));
        }
    }
    if let Some(Some(short_form)) = &input.short_form {
        if !is_short_form(short_form) {
            return Err(AppError::bad_request("Invalid params"));
        }
    }
    Ok(())
}

/// Reads the Vault and the actor's role behind the Sync order; an earlier catalog read never
/// authorizes a mutation or supplies omitted-field values.
async fn lock_vault(
    transaction: &mut Transaction<'_, Postgres>,
    user_id: &str,
    vault_id: &str,
) -> Result<Option<LockedVault>, AppError> {
    query_as::<_, LockedVault>(
        "SELECT v.name,v.icon,v.image_key,v.short_form,v.color,vk.role FROM vault v JOIN vault_key vk ON vk.vault_id=v.id WHERE v.id=$1 AND vk.user_id=$2 FOR UPDATE OF v,vk",
    )
    .bind(vault_id)
    .bind(user_id)
    .fetch_optional(&mut **transaction)
    .await
    .map_err(|error| database_error(error, "Failed to lock current Vault mutation authority"))
}

async fn apply_update(
    transaction: &mut Transaction<'_, Postgres>,
    user_id: &str,
    request_client_id: Option<&str>,
    input: &UpdateVaultInput,
) -> Result<Option<LockedVault>, AppError> {
    let Some(mut vault) = lock_vault(transaction, user_id, &input.vault_id).await? else {
        return Ok(None);
    };
    if !vault.role.can_manage() {
        return Ok(None);
    }
    if input.name.is_none()
        && input.icon.is_none()
        && input.short_form.is_none()
        && input.color.is_none()
    {
        return Ok(Some(vault));
    }
    if let Some(name) = &input.name {
        vault.name = name.trim().to_owned();
    }
    if let Some(icon) = &input.icon {
        vault.icon = icon.clone();
    }
    if let Some(short_form) = &input.short_form {
        vault.short_form = short_form.clone();
    }
    if let Some(color) = input.color {
        vault.color = color;
    }
    query("UPDATE vault SET name=$1,icon=$2,updated_at=$3,short_form=$5,color=$6::vault_color WHERE id=$4")
        .bind(&vault.name)
        .bind(&vault.icon)
        .bind(OffsetDateTime::now_utc())
        .bind(&input.vault_id)
        .bind(&vault.short_form)
        .bind(vault.color)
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
    Ok(Some(vault))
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
    validate_update(&input)?;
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
        short_form: updated.short_form,
        color: updated.color,
    })
}

/// The caller holds the Sync order, so nothing comes in until the Vault is gone.
/// It compares numbers only: one Item less and another one more look like nothing changed.
async fn has_more_than(
    transaction: &mut Transaction<'_, Postgres>,
    vault_id: &str,
    confirmed: &ConfirmedContent,
) -> Result<bool, AppError> {
    query_scalar("SELECT count(*) FILTER (WHERE deleted_at IS NULL) > $2 OR count(deleted_at) > $3 FROM item WHERE vault_id = $1")
        .bind(vault_id)
        .bind(i64::from(confirmed.items))
        .bind(i64::from(confirmed.trashed))
        .fetch_one(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to count what goes with the Vault"))
}

/// Deletes a Vault for its owner, or says why not. Only the direct route confirms nothing.
async fn apply_delete(
    transaction: &mut Transaction<'_, Postgres>,
    user_id: &str,
    request_client_id: Option<&str>,
    input: &VaultIdInput,
    confirmed: Option<&ConfirmedContent>,
) -> Result<Option<OperationRejectionCode>, AppError> {
    let vault = lock_vault(transaction, user_id, &input.vault_id).await?;
    if vault.is_none_or(|vault| vault.role != VaultRole::Owner) {
        return Ok(Some(OperationRejectionCode::VaultAccessDenied));
    }
    if let Some(confirmed) = confirmed {
        if has_more_than(transaction, &input.vault_id, confirmed).await? {
            return Ok(Some(OperationRejectionCode::VaultHasChanged));
        }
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
    insert_vault_deleted_audit_log(&mut **transaction, &input.vault_id, user_id).await?;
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
    Ok(None)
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
    let refused = apply_delete(&mut transaction, user_id, request_client_id, &input, None).await?;
    if refused.is_some() {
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
    pub(crate) confirmed: ConfirmedContent,
    pub(crate) client_id: Option<String>,
}

/// What the person was told goes with the Vault.
pub(crate) struct ConfirmedContent {
    pub(crate) items: u32,
    pub(crate) trashed: u32,
}

enum VaultMutation {
    Update(UpdateVaultInput),
    Delete {
        vault: VaultIdInput,
        confirmed: ConfirmedContent,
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
    validate_update(&input.update)?;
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
            confirmed: input.confirmed,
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
    let refused = match &mutation {
        VaultMutation::Update(input) => apply_update(&mut transaction, user_id, None, input)
            .await?
            .is_none()
            .then_some(OperationRejectionCode::VaultAccessDenied),
        VaultMutation::Delete {
            vault,
            confirmed,
            client_id,
        } => {
            let client_id = client_id.as_deref();
            apply_delete(&mut transaction, user_id, client_id, vault, Some(confirmed)).await?
        }
    };
    let decision = match refused {
        None => Decision::Applied(json!({ "vaultId": mutation.vault_id() })),
        Some(code) => {
            reject_operation(
                &mut transaction,
                user_id,
                &operation_id,
                mutation.vault_id(),
                mutation.rejected_audit_action(),
                code,
            )
            .await?
        }
    };
    finish_operation(transaction, &operation, decision).await
}
