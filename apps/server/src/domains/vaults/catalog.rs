mod mutations;
pub(crate) use mutations::{
    execute_delete_vault_operation, execute_update_vault_operation, remove_vault_image,
    set_vault_image, ConfirmedContent, DeleteVaultOperationInput, UpdateVaultOperationInput,
};
use serde_json::json;
use sqlx::{query, query_as, query_scalar, PgPool, Postgres, Transaction};
use time::OffsetDateTime;

use super::{access::load_vault_access, travel_mode::take_along};
use super::{
    ConvertVaultTypeInput, CreateVaultInput, SuccessResponse, UpdateVaultInput,
    VAULT_ICON_MAX_CHARS, VAULT_NAME_MAX_CHARS, VAULT_NAME_MIN_CHARS, VAULT_SHORT_FORM_MAX_CHARS,
    VAULT_SHORT_FORM_MIN_CHARS,
};
use crate::{
    db::enums::{
        OperationKind, OperationRejectionCode, SyncEntityType, SyncEventType, VaultColor,
        VaultRole, VaultType,
    },
    db::events::{
        begin_sync_event_transaction, generate_resource_id, insert_sync_event,
        insert_vault_audit_event,
    },
    domains::{
        operations::{
            begin_operation, finish_operation, operation_fingerprint, Decision, Operation,
            OperationResolution,
        },
        sessions::{control::require_session, service::VerifiedSession},
        vaults::key::validate_encrypted_vault_key,
    },
    error::AppError,
    integrations::storage,
    shared::{transaction::database_error, validate_resource_id},
};

pub(crate) struct CreateVaultOperationInput {
    pub(crate) operation_id: String,
    pub(crate) raw_body: Vec<u8>,
    pub(crate) vault: CreateVaultInput,
}

#[derive(Debug, sqlx::FromRow)]
pub(super) struct DbVaultOwnerAccessRow {
    pub(super) vault_type: VaultType,
    pub(super) team_id: Option<String>,
    pub(super) role: VaultRole,
}
#[derive(Debug, sqlx::FromRow)]
struct DbVaultMemberAccessRow {
    user_id: String,
}
pub(crate) async fn execute_create_vault_operation(
    pool: &PgPool,
    session: &VerifiedSession,
    input: CreateVaultOperationInput,
) -> Result<OperationResolution, AppError> {
    let vault_id = input
        .vault
        .vault_id
        .as_deref()
        .ok_or_else(|| AppError::bad_request("Vault ID is required"))?;
    validate_create_vault_intent(vault_id, &input.vault)?;
    let user_id = session.user_id.as_str();
    let mut transaction = begin_sync_event_transaction(pool)
        .await
        .map_err(|error| database_error(error, "Failed to start create-Vault Operation"))?;
    // The new key is wrapped with the master unlock key. A credential change replaces that and ends the
    // Session.
    require_session(&mut transaction, &session.session_id).await?;
    let operation = Operation {
        id: &input.operation_id,
        user_id,
        kind: OperationKind::CreateVault,
        fingerprint: operation_fingerprint(
            OperationKind::CreateVault,
            "PUT /api/v1/vaults/{vaultId}",
            &[vault_id],
            &input.raw_body,
            None,
        ),
        client_id: input.vault.client_id.as_deref(),
    };
    let mut transaction = match begin_operation(transaction, &operation).await? {
        Ok(transaction) => transaction,
        Err(decided) => return Ok(decided),
    };
    let decision =
        match authorize_create_vault(&mut transaction, user_id, vault_id, input.vault.vault_type)
            .await?
        {
            Ok(team_id) => {
                insert_vault(
                    &mut transaction,
                    vault_id,
                    user_id,
                    team_id.as_deref(),
                    &input.vault,
                )
                .await?;
                insert_vault_key(
                    &mut transaction,
                    vault_id,
                    user_id,
                    &input.vault.encrypted_vault_key,
                )
                .await?;
                let client_id = input.vault.client_id.as_deref();
                take_along(&mut transaction, user_id, client_id, vault_id).await?;
                insert_vault_created_sync_event(&mut transaction, vault_id, user_id, client_id)
                    .await?;
                insert_vault_created_audit_log(&mut *transaction, vault_id, user_id).await?;
                Decision::Applied(json!({ "vaultId": vault_id }))
            }
            Err(code) => Decision::rejected(code),
        };
    finish_operation(transaction, &operation, decision).await
}

/// Decides whether the User may create this Vault, and for which Team.
async fn authorize_create_vault(
    transaction: &mut Transaction<'_, Postgres>,
    user_id: &str,
    vault_id: &str,
    vault_type: VaultType,
) -> Result<Result<Option<String>, OperationRejectionCode>, AppError> {
    let taken = query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM vault WHERE id = $1)")
        .bind(vault_id)
        .fetch_one(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to check Vault identity"))?;
    if taken {
        return Ok(Err(OperationRejectionCode::VaultIdConflict));
    }
    if vault_type != VaultType::Team {
        return Ok(Ok(None));
    }
    Ok(load_team_id(transaction, user_id)
        .await?
        .map(Some)
        .ok_or(OperationRejectionCode::TeamMembershipRequired))
}

fn is_icon(value: &str) -> bool {
    value == value.trim() && (1..=VAULT_ICON_MAX_CHARS).contains(&value.chars().count())
}

/// Two to five visible characters, for example the initials of a customer.
fn is_short_form(value: &str) -> bool {
    (VAULT_SHORT_FORM_MIN_CHARS..=VAULT_SHORT_FORM_MAX_CHARS).contains(&value.chars().count())
        && !value
            .chars()
            .any(|character| character.is_whitespace() || character.is_control())
}

async fn load_team_id(
    transaction: &mut Transaction<'_, Postgres>,
    user_id: &str,
) -> Result<Option<String>, AppError> {
    query_scalar("SELECT team_id FROM \"user\" WHERE id = $1")
        .bind(user_id)
        .fetch_one(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to load team membership"))
}

fn validate_create_vault_intent(vault_id: &str, input: &CreateVaultInput) -> Result<(), AppError> {
    if validate_resource_id(vault_id).is_err() {
        return Err(AppError::bad_request("Invalid params"));
    }
    let name_chars = input.name.chars().count();
    let valid_name = input.name == input.name.trim()
        && (VAULT_NAME_MIN_CHARS..=VAULT_NAME_MAX_CHARS).contains(&name_chars);
    let valid_icon = input.icon.as_deref().is_some_and(is_icon);
    if !valid_name
        || !valid_icon
        || !input.short_form.as_deref().is_none_or(is_short_form)
        || validate_encrypted_vault_key(&input.encrypted_vault_key).is_err()
    {
        return Err(AppError::bad_request("Invalid params"));
    }
    Ok(())
}

pub(crate) async fn convert_vault_type(
    pool: &PgPool,
    user_id: &str,
    request_client_id: Option<&str>,
    input: ConvertVaultTypeInput,
) -> Result<SuccessResponse, AppError> {
    let mut transaction = begin_sync_event_transaction(pool)
        .await
        .map_err(|error| database_error(error, "Failed to start vault conversion transaction"))?;
    let previous_type = query_as::<_, DbVaultOwnerAccessRow>(
		"SELECT v.type::text AS vault_type, v.team_id, vk.role::text AS role FROM vault_key vk INNER JOIN vault v ON vk.vault_id = v.id WHERE vk.vault_id = $1 AND vk.user_id = $2 LIMIT 1",
	)
	.bind(&input.vault_id)
	.bind(user_id)
	.fetch_optional(&mut *transaction)
	.await
	.map_err(|error| database_error(error, "Failed to load vault ownership"))?
    .filter(|vault| vault.role == VaultRole::Owner)
	.ok_or_else(|| AppError::forbidden("Only the vault owner can convert vault type"))?
    .vault_type;
    if previous_type == input.target_type {
        return Err(AppError::bad_request("Vault is already the requested type"));
    }

    if input.target_type == VaultType::Team {
        let team_id = load_team_id(&mut transaction, user_id)
            .await?
            .ok_or_else(|| {
                AppError::bad_request("You must belong to a team to convert to a shared vault")
            })?;
        query("UPDATE vault SET type = 'team'::vault_type, team_id = $1, updated_at = $2 WHERE id = $3")
			.bind(&team_id)
			.bind(OffsetDateTime::now_utc())
			.bind(&input.vault_id)
			.execute(&mut *transaction)
			.await
			.map_err(|error| database_error(error, "Failed to convert vault to team"))?;
        insert_vault_updated_audit_log(&mut *transaction, &input.vault_id, user_id).await?;
    } else {
        let member_count: i64 =
            query_scalar("SELECT COUNT(*)::bigint FROM vault_key WHERE vault_id = $1")
                .bind(&input.vault_id)
                .fetch_one(&mut *transaction)
                .await
                .map_err(|error| database_error(error, "Failed to count vault members"))?;
        if member_count != 1 {
            return Err(AppError::bad_request(
                "Team vault can only be converted to personal when the owner is the only member",
            ));
        }
        // The last thing that the Team reads about it.
        insert_vault_updated_audit_log(&mut *transaction, &input.vault_id, user_id).await?;
        query("UPDATE vault SET type = 'personal'::vault_type, team_id = NULL, updated_at = $1 WHERE id = $2")
			.bind(OffsetDateTime::now_utc())
			.bind(&input.vault_id)
			.execute(&mut *transaction)
			.await
			.map_err(|error| database_error(error, "Failed to convert vault to personal"))?;
    }
    insert_vault_updated_sync_event(
        &mut transaction,
        &input.vault_id,
        user_id,
        input.client_id.as_deref().or(request_client_id),
    )
    .await?;
    transaction
        .commit()
        .await
        .map_err(|error| database_error(error, "Failed to commit vault conversion"))?;

    Ok(SuccessResponse { success: true })
}

async fn insert_vault(
    transaction: &mut Transaction<'_, Postgres>,
    vault_id: &str,
    user_id: &str,
    team_id: Option<&str>,
    input: &CreateVaultInput,
) -> Result<(), AppError> {
    query(
		"INSERT INTO vault (id, name, type, icon, created_by_id, team_id, created_at, updated_at, short_form, color) VALUES ($1, $2, $3::vault_type, $4, $5, $6, $7, $7, $8, $9::vault_color)",
	)
	.bind(vault_id)
	.bind(input.name.trim())
	.bind(input.vault_type)
	.bind(input.icon.as_deref())
	.bind(user_id)
	.bind(team_id)
	.bind(OffsetDateTime::now_utc())
	.bind(input.short_form.as_deref())
	.bind(input.color)
	.execute(&mut **transaction)
	.await
	.map_err(|error| database_error(error, "Failed to create vault"))?;
    Ok(())
}

async fn insert_vault_key(
    transaction: &mut Transaction<'_, Postgres>,
    vault_id: &str,
    user_id: &str,
    encrypted_vault_key: &str,
) -> Result<(), AppError> {
    validate_encrypted_vault_key(encrypted_vault_key)?;
    query("INSERT INTO vault_key (id,vault_id,user_id,encrypted_vault_key,role,created_at) VALUES ($1,$2,$3,$4,'owner',$5)")
        .bind(generate_resource_id("vault_key")).bind(vault_id).bind(user_id).bind(encrypted_vault_key).bind(OffsetDateTime::now_utc())
        .execute(&mut **transaction).await.map_err(|error| database_error(error, "Failed to create vault key"))?;
    Ok(())
}

async fn insert_vault_created_sync_event(
    transaction: &mut Transaction<'_, Postgres>,
    vault_id: &str,
    user_id: &str,
    client_id: Option<&str>,
) -> Result<(), AppError> {
    insert_sync_event(
        transaction,
        SyncEventType::VaultCreated,
        vault_id,
        SyncEntityType::Vault,
        vault_id,
        user_id,
        1,
        client_id,
        None,
    )
    .await
}

async fn insert_vault_created_audit_log<'e>(
    executor: impl sqlx::Executor<'e, Database = Postgres>,
    vault_id: &str,
    user_id: &str,
) -> Result<(), AppError> {
    insert_vault_audit_event(
        executor,
        vault_id,
        user_id,
        "vault_created",
        "vault",
        vault_id,
        None,
    )
    .await
}

pub(super) async fn insert_vault_updated_sync_event(
    transaction: &mut Transaction<'_, Postgres>,
    vault_id: &str,
    user_id: &str,
    client_id: Option<&str>,
) -> Result<(), AppError> {
    insert_sync_event(
        transaction,
        SyncEventType::VaultUpdated,
        vault_id,
        SyncEntityType::Vault,
        vault_id,
        user_id,
        1,
        client_id,
        None,
    )
    .await
}

async fn insert_vault_updated_audit_log<'e>(
    executor: impl sqlx::Executor<'e, Database = Postgres>,
    vault_id: &str,
    user_id: &str,
) -> Result<(), AppError> {
    insert_vault_audit_event(
        executor,
        vault_id,
        user_id,
        "vault_updated",
        "vault",
        vault_id,
        None,
    )
    .await
}

pub(crate) async fn insert_vault_audit_log_with_metadata<'e>(
    executor: impl sqlx::Executor<'e, Database = Postgres>,
    action: &str,
    vault_id: &str,
    user_id: &str,
    metadata: serde_json::Value,
) -> Result<(), AppError> {
    insert_vault_audit_event(
        executor,
        vault_id,
        user_id,
        action,
        "vault",
        vault_id,
        Some(metadata),
    )
    .await
}

pub(super) async fn insert_vault_member_sync_event(
    transaction: &mut Transaction<'_, Postgres>,
    event_type: SyncEventType,
    entity_id: &str,
    vault_id: &str,
    user_id: &str,
    client_id: Option<&str>,
    metadata: serde_json::Value,
) -> Result<(), AppError> {
    insert_sync_event(
        transaction,
        event_type,
        entity_id,
        SyncEntityType::VaultMember,
        vault_id,
        user_id,
        1,
        client_id,
        Some(&metadata.to_string()),
    )
    .await
}

async fn insert_vault_deleted_sync_event(
    transaction: &mut Transaction<'_, Postgres>,
    vault_id: &str,
    user_id: &str,
    client_id: Option<&str>,
) -> Result<(), AppError> {
    insert_sync_event(
        transaction,
        SyncEventType::VaultDeleted,
        vault_id,
        SyncEntityType::Vault,
        vault_id,
        user_id,
        1,
        client_id,
        None,
    )
    .await
}

async fn insert_vault_access_revoked_sync_event(
    transaction: &mut Transaction<'_, Postgres>,
    vault_id: &str,
    user_id: &str,
    client_id: Option<&str>,
) -> Result<(), AppError> {
    insert_sync_event(
        transaction,
        SyncEventType::VaultAccessRevoked,
        vault_id,
        SyncEntityType::Vault,
        vault_id,
        user_id,
        1,
        client_id,
        Some(&json!({ "reason": "vault_deleted", "vaultId": vault_id }).to_string()),
    )
    .await
}

async fn insert_vault_deleted_audit_log<'e>(
    executor: impl sqlx::Executor<'e, Database = Postgres>,
    vault_id: &str,
    user_id: &str,
) -> Result<(), AppError> {
    insert_vault_audit_event(
        executor,
        vault_id,
        user_id,
        "vault_deleted",
        "vault",
        vault_id,
        None,
    )
    .await
}
