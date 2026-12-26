use super::{
    bad_request_handler_error, enforce_window_limit, hash_normalized_email,
    recovery_key_proof_hash, request_ip_key, validate_hex_string, validate_own_keys,
    validate_resource_id, validated_name, CheckEmailInput, CheckEmailResponse,
    RegistrationStatusResponse, SignupInput, ValidatedKdfProfile,
};
use bittery_crypto_core::normalize_email;
use sha2::{Digest, Sha256};
use sqlx::{query, query_as, query_scalar, PgConnection, PgPool, Postgres, Transaction};
use time::OffsetDateTime;

use crate::{
    db::events::{begin_sync_event_transaction, generate_resource_id},
    db::models::DbTeamInvitationAcceptRow,
    domains::{
        sessions::service::RequestMetadata,
        teams::{join_team, load_pending_invitation_by_token},
        vaults::{key::validate_encrypted_vault_key, VAULT_NAME_MAX_CHARS},
    },
    error::AppError,
    shared::{
        rate_limit::{self, generic_ip_limit, signup_email_limit, signup_ip_limit},
        transaction::database_error,
    },
    AppState,
};

/// How the Secret Key of an Account begins that does not exist. It looks like a real one and is the same
/// for the same address each time.
pub(super) fn deterministic_fake_hint(jwt_secret: &str, email: &str) -> String {
    const LETTERS: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let digest = Sha256::digest(format!("{jwt_secret}:{}", normalize_email(email)).as_bytes());
    let letters = digest.iter().take(6);
    let letters = letters.map(|byte| char::from(LETTERS[usize::from(byte % 32)]));
    format!("A3-{}", letters.collect::<String>())
}

pub(super) fn validate_token(token: &str) -> Result<(), AppError> {
    if token.len() != 32
        || !token.chars().all(|character| {
            character.is_ascii_alphanumeric() || character == '_' || character == '-'
        })
    {
        return Err(bad_request_handler_error("Invalid token"));
    }
    Ok(())
}

/// The first person on a Server becomes its administrator. Everybody else needs an Invitation.
pub(crate) async fn signup(
    app_state: &AppState,
    request: &RequestMetadata,
    mut input: SignupInput,
) -> Result<(), AppError> {
    let kdf_profile = validate_signup_input(&input)?;
    input.name = validated_name(&input.name)?.to_owned();
    input.email = normalize_email(&input.email);
    let pool = &app_state.db_pool;
    let limits = &app_state.config.rate_limit;
    let ip = request_ip_key(request);
    let email = hash_normalized_email(&input.email);
    // Nobody gets to occupy the Server-wide write order below without passing these.
    if let Some(token) = &input.invitation_token {
        let limiter = app_state.rate_limiter.as_ref();
        enforce_window_limit(
            limiter,
            rate_limit::SCOPE_GENERIC_IP,
            &ip,
            generic_ip_limit(limits),
        )
        .await?;
        let mut connection = pool
            .acquire()
            .await
            .map_err(|error| database_error(error, "Failed to load invitation"))?;
        get_pending_signup_invitation(&mut connection, token, &input.email).await?;
    } else {
        let limiter = app_state.rate_limiter.as_ref();
        enforce_window_limit(
            limiter,
            rate_limit::SCOPE_SIGNUP_IP,
            &ip,
            signup_ip_limit(limits),
        )
        .await?;
        enforce_window_limit(
            limiter,
            rate_limit::SCOPE_SIGNUP_EMAIL,
            &email,
            signup_email_limit(limits),
        )
        .await?;
        assert_no_user_registered(pool).await?;
    }
    ensure_user_does_not_exist(pool, &input.email, &input.user_id).await?;

    let mut transaction = begin_sync_event_transaction(pool)
        .await
        .map_err(|error| database_error(error, "Failed to start signup transaction"))?;
    if let Some(token) = &input.invitation_token {
        let invitation =
            get_pending_signup_invitation(&mut transaction, token, &input.email).await?;
        insert_user_account(&mut transaction, &input, kdf_profile).await?;
        join_team(&mut transaction, &input.user_id, &invitation).await?;
        query("UPDATE \"user\" SET made_by_team_id = $1 WHERE id = $2")
            .bind(&invitation.team_id)
            .bind(&input.user_id)
            .execute(transaction.as_mut())
            .await
            .map_err(|error| database_error(error, "Failed to remember who invited the User"))?;
    } else {
        // Two people may sign up on a new Server at the same time. Only one becomes its administrator.
        assert_no_user_registered(&mut *transaction).await?;
        insert_user_account(&mut transaction, &input, kdf_profile).await?;
        found_team(&mut transaction, &input.user_id).await?;
    }
    insert_personal_vault(&mut transaction, &input).await?;
    transaction
        .commit()
        .await
        .map_err(|error| database_error(error, "Failed to commit signup"))
}

pub(crate) async fn registration_status(
    app_state: &AppState,
) -> Result<RegistrationStatusResponse, AppError> {
    Ok(RegistrationStatusResponse {
        allow_public_signup: !has_any_registered_user(&app_state.db_pool).await?,
    })
}

pub(crate) async fn check_email(
    app_state: &AppState,
    request: &RequestMetadata,
    input: CheckEmailInput,
) -> Result<CheckEmailResponse, AppError> {
    enforce_window_limit(
        app_state.rate_limiter.as_ref(),
        rate_limit::SCOPE_EMAIL_CHECK_IP,
        &request_ip_key(request),
        generic_ip_limit(&app_state.config.rate_limit),
    )
    .await?;
    let normalized_email = normalize_email(&input.email);
    let secret_key_hint = query_as::<_, DbCheckEmailRow>(
        "SELECT secret_key_hint FROM \"user\" WHERE LOWER(email) = $1 LIMIT 1",
    )
    .bind(&normalized_email)
    .fetch_optional(&app_state.db_pool)
    .await
    .map_err(|error| database_error(error, "Failed to load account"))?
    .and_then(|row| row.secret_key_hint)
    .unwrap_or_else(|| {
        deterministic_fake_hint(&app_state.config.auth.jwt_secret, &normalized_email)
    });

    Ok(CheckEmailResponse {
        exists: true,
        secret_key_hint,
    })
}

/// The ID of a deleted User stays taken: it still names the author of what the User left behind.
async fn ensure_user_does_not_exist(
    pool: &PgPool,
    email: &str,
    user_id: &str,
) -> Result<(), AppError> {
    let taken = query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM \"user\" WHERE LOWER(email) = $1) OR EXISTS(SELECT 1 FROM audit_log WHERE user_id = $2 AND action = 'account_deleted')",
    )
    .bind(email)
    .bind(user_id)
    .fetch_one(pool)
    .await
    .map_err(|error| database_error(error, "Failed to check account"))?;
    if taken {
        return Err(AppError::bad_request("Unable to create account"));
    }
    Ok(())
}

async fn get_pending_signup_invitation(
    connection: &mut PgConnection,
    invitation_token: &str,
    normalized_email: &str,
) -> Result<DbTeamInvitationAcceptRow, AppError> {
    let invitation = load_pending_invitation_by_token(connection, invitation_token).await?;
    if invitation.expires_at < OffsetDateTime::now_utc() {
        return Err(AppError::bad_request("Invitation has expired"));
    }
    if !emails_match(&invitation.email, normalized_email) {
        return Err(AppError::bad_request("Email does not match invitation"));
    }

    Ok(invitation)
}

async fn insert_user_account(
    transaction: &mut Transaction<'_, Postgres>,
    input: &SignupInput,
    kdf_profile: ValidatedKdfProfile,
) -> Result<(), AppError> {
    query("INSERT INTO \"user\" (id, email, name, email_verified, secret_key_hint, srp_salt, srp_verifier, public_key, encrypted_private_key, encrypted_master_key, recovery_key_hint, kdf_algorithm, kdf_iterations, kdf_schema_version, recovery_key_proof_hash, recovery_key_created_at) VALUES ($1, $2, $3, true, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, now())")
        .bind(&input.user_id)
        .bind(&input.email)
        .bind(&input.name)
        .bind(&input.secret_key_hint)
        .bind(&input.srp_salt)
        .bind(&input.srp_verifier)
        .bind(&input.public_key)
        .bind(&input.encrypted_private_key)
        .bind(&input.encrypted_master_key)
        .bind(&input.recovery_key_hint)
        .bind(kdf_profile.algorithm)
        .bind(kdf_profile.iterations)
        .bind(kdf_profile.schema_version)
        .bind(recovery_key_proof_hash(&input.recovery_key_proof)?)
        .execute(transaction.as_mut())
        .await
        .map_err(|error| {
            tracing::error!(%error, "Failed to create user account");
            AppError::bad_request("Unable to create account")
        })?;
    Ok(())
}

/// The Team of the administrator, which everybody joins who is invited.
async fn found_team(
    transaction: &mut Transaction<'_, Postgres>,
    owner_id: &str,
) -> Result<(), AppError> {
    let team_id = generate_resource_id("team");
    query("INSERT INTO team (id, name, owner_id, type) VALUES ($1, 'Bittery Instance', $2, 'organization')")
        .bind(&team_id)
        .bind(owner_id)
        .execute(transaction.as_mut())
        .await
        .map_err(|error| database_error(error, "Failed to create team"))?;
    query("UPDATE \"user\" SET team_id = $1, role = 'owner' WHERE id = $2")
        .bind(&team_id)
        .bind(owner_id)
        .execute(transaction.as_mut())
        .await
        .map_err(|error| database_error(error, "Failed to link user to team"))?;
    Ok(())
}

async fn insert_personal_vault(
    transaction: &mut Transaction<'_, Postgres>,
    input: &SignupInput,
) -> Result<(), AppError> {
    query("INSERT INTO vault (id, name, type, icon, created_by_id) VALUES ($1, $3, 'personal'::vault_type, 'person', $2)")
        .bind(&input.vault_id)
        .bind(&input.user_id)
        .bind(&input.vault_name)
        .execute(transaction.as_mut())
        .await
        .map_err(|error| database_error(error, "Failed to create personal vault"))?;
    query("INSERT INTO vault_key (id, vault_id, user_id, encrypted_vault_key, role) VALUES ($1, $2, $3, $4, 'owner')")
        .bind(generate_resource_id("vault_key"))
        .bind(&input.vault_id)
        .bind(&input.user_id)
        .bind(&input.encrypted_vault_key)
        .execute(transaction.as_mut())
        .await
        .map_err(|error| database_error(error, "Failed to create personal vault key"))?;
    Ok(())
}

fn validate_signup_input(input: &SignupInput) -> Result<ValidatedKdfProfile, AppError> {
    if let Some(token) = &input.invitation_token {
        validate_token(token)?;
    }
    validate_resource_id(&input.user_id)?;
    validate_resource_id(&input.vault_id)?;
    validate_hex_string(&input.srp_salt, "Invalid SRP salt")?;
    validate_hex_string(&input.srp_verifier, "Invalid SRP verifier")?;
    validate_encrypted_vault_key(&input.encrypted_vault_key)?;
    if input.vault_name.trim().is_empty() || input.vault_name.chars().count() > VAULT_NAME_MAX_CHARS
    {
        return Err(AppError::bad_request("Invalid vault name"));
    }
    validate_own_keys(
        &[
            &input.public_key,
            &input.encrypted_private_key,
            &input.encrypted_master_key,
        ],
        &[&input.secret_key_hint, &input.recovery_key_hint],
    )?;
    recovery_key_proof_hash(&input.recovery_key_proof)?;
    ValidatedKdfProfile::try_from(&input.kdf_params)
}

async fn has_any_registered_user<'e>(
    executor: impl sqlx::Executor<'e, Database = Postgres>,
) -> Result<bool, AppError> {
    query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM \"user\")")
        .fetch_one(executor)
        .await
        .map_err(|error| database_error(error, "Failed to load registration status"))
}

/// Only the first person signs up without an Invitation. They become the administrator.
async fn assert_no_user_registered<'e>(
    executor: impl sqlx::Executor<'e, Database = Postgres>,
) -> Result<(), AppError> {
    if has_any_registered_user(executor).await? {
        return Err(AppError::forbidden(
            "Public registration is disabled. Ask an admin for an invite link.",
        ));
    }
    Ok(())
}

fn emails_match(invitation_email: &str, normalized_email: &str) -> bool {
    invitation_email.trim().to_lowercase() == normalized_email
}

#[derive(Debug, sqlx::FromRow)]
struct DbCheckEmailRow {
    secret_key_hint: Option<String>,
}
