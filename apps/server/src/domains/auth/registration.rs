use super::{
    bad_request_handler_error, enforce_window_limit, hash_normalized_email,
    login::load_auth_vault_keys_page, recovery_key_proof_hash, request_ip_key, validate_hex_string,
    validate_own_keys, validate_resource_id, validated_name, AuthSessionUserResponse,
    CheckEmailInput, CheckEmailResponse, RegistrationStatusResponse, SignupInput, SignupResponse,
    SignupWithInvitationInput, ValidatedKdfProfile,
};
use bittery_crypto_core::normalize_email;
use sha2::{Digest, Sha256};
use sqlx::{query, query_as, query_scalar, PgConnection, PgPool, Postgres};
use time::OffsetDateTime;

use crate::{
    db::enums::{TeamRole, TeamType},
    db::events::{begin_sync_event_transaction, generate_resource_id},
    db::models::DbTeamInvitationAcceptRow,
    domains::{
        sessions::service::{format_rfc3339, RequestMetadata},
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
pub(crate) async fn signup(
    app_state: &AppState,
    request: &RequestMetadata,
    mut input: SignupInput,
) -> Result<SignupResponse, AppError> {
    let kdf_profile = validate_signup_input(&input)?;
    input.name = validated_name(&input.name)?.to_owned();
    let pool = &app_state.db_pool;
    let normalized_email = normalize_email(&input.email);

    let limiter = app_state.rate_limiter.as_ref();
    enforce_window_limit(
        limiter,
        rate_limit::SCOPE_SIGNUP_IP,
        &request_ip_key(request),
        signup_ip_limit(&app_state.config.rate_limit),
    )
    .await?;
    enforce_window_limit(
        limiter,
        rate_limit::SCOPE_SIGNUP_EMAIL,
        &hash_normalized_email(&normalized_email),
        signup_email_limit(&app_state.config.rate_limit),
    )
    .await?;

    // Without this check anybody could occupy the Server-wide write order below.
    assert_no_user_registered(pool).await?;
    ensure_user_does_not_exist(pool, &normalized_email, input.user_id.as_deref()).await?;

    let team_name = "Bittery Instance";
    let user_id = input
        .user_id
        .clone()
        .unwrap_or_else(|| generate_resource_id("user"));
    let team_id = generate_resource_id("team");
    let vault_id = input
        .vault_id
        .clone()
        .unwrap_or_else(|| generate_resource_id("vault"));

    let mut transaction = begin_sync_event_transaction(pool)
        .await
        .map_err(|error| database_error(error, "Failed to start signup transaction"))?;
    // Two people may sign up on a new Server at the same time. Only one becomes its administrator.
    assert_no_user_registered(&mut *transaction).await?;

    insert_user_account(
        &mut transaction,
        CreateUserParams {
            user_id: &user_id,
            email: &normalized_email,
            name: &input.name,
            email_verified: true,
            secret_key_hint: &input.secret_key_hint,
            srp_salt: &input.srp_salt,
            srp_verifier: &input.srp_verifier,
            public_key: &input.public_key,
            encrypted_private_key: &input.encrypted_private_key,
            encrypted_master_key: Some(&input.encrypted_master_key),
            recovery_key_hint: Some(&input.recovery_key_hint),
            recovery_key_proof_hash: &recovery_key_proof_hash(&input.recovery_key_proof)?,
            kdf_profile,
        },
    )
    .await?;
    insert_team(&mut transaction, &team_id, team_name, &user_id).await?;
    query("UPDATE \"user\" SET team_id = $1, role = 'owner' WHERE id = $2")
        .bind(&team_id)
        .bind(&user_id)
        .execute(transaction.as_mut())
        .await
        .map_err(|error| database_error(error, "Failed to link user to team"))?;
    insert_personal_vault(
        &mut transaction,
        &vault_id,
        input.vault_name.as_deref(),
        &user_id,
        &input.encrypted_vault_key,
    )
    .await?;

    transaction
        .commit()
        .await
        .map_err(|error| database_error(error, "Failed to commit signup"))?;

    let session = app_state
        .sessions
        .create_session(&user_id, &input.srp_verifier, request, None)
        .await?;
    let vault_keys =
        load_auth_vault_keys_page(pool, app_state.object_storage.as_ref(), &user_id, None, 101)
            .await?;

    Ok(SignupResponse {
        success: true,
        user_id: user_id.clone(),
        token: session.token,
        session_id: session.session_id,
        expires_at: format_rfc3339(session.expires_at),
        user: AuthSessionUserResponse {
            id: user_id,
            email: normalized_email,
            name: input.name,
            secret_key_hint: input.secret_key_hint,
            public_key: input.public_key,
            encrypted_private_key: input.encrypted_private_key,
            team_id: Some(team_id),
            team_name: Some(team_name.to_string()),
            team_type: Some(TeamType::Organization),
            team_avatar_url: None,
            role: TeamRole::Owner,
        },
        vault_keys,
    })
}

pub(crate) async fn signup_with_invitation(
    app_state: &AppState,
    request: &RequestMetadata,
    mut input: SignupWithInvitationInput,
) -> Result<SignupResponse, AppError> {
    let kdf_profile = validate_signup_with_invitation_input(&input)?;
    input.name = validated_name(&input.name)?.to_owned();
    let pool = &app_state.db_pool;
    // Unauthenticated endpoint: apply the generic per-IP throttle so it cannot be
    // hammered to probe invitation tokens / emails.
    enforce_window_limit(
        app_state.rate_limiter.as_ref(),
        rate_limit::SCOPE_GENERIC_IP,
        &request_ip_key(request),
        generic_ip_limit(&app_state.config.rate_limit),
    )
    .await?;
    let normalized_email = normalize_email(&input.email);
    // Without a valid Invitation nobody gets to occupy the Server-wide write order below.
    let mut connection = pool
        .acquire()
        .await
        .map_err(|error| database_error(error, "Failed to load invitation"))?;
    get_pending_signup_invitation(&mut connection, &input.token, &normalized_email).await?;
    drop(connection);

    ensure_user_does_not_exist(pool, &normalized_email, input.user_id.as_deref()).await?;

    let user_id = input
        .user_id
        .clone()
        .unwrap_or_else(|| generate_resource_id("user"));
    let personal_vault_id = input
        .vault_id
        .clone()
        .unwrap_or_else(|| generate_resource_id("vault"));

    let mut transaction = begin_sync_event_transaction(pool)
        .await
        .map_err(|error| database_error(error, "Failed to start invited signup transaction"))?;
    let invitation =
        get_pending_signup_invitation(&mut transaction, &input.token, &normalized_email).await?;
    insert_user_account(
        &mut transaction,
        CreateUserParams {
            user_id: &user_id,
            email: &normalized_email,
            name: &input.name,
            email_verified: true,
            secret_key_hint: &input.secret_key_hint,
            srp_salt: &input.srp_salt,
            srp_verifier: &input.srp_verifier,
            public_key: &input.public_key,
            encrypted_private_key: &input.encrypted_private_key,
            encrypted_master_key: Some(&input.encrypted_master_key),
            recovery_key_hint: Some(&input.recovery_key_hint),
            recovery_key_proof_hash: &recovery_key_proof_hash(&input.recovery_key_proof)?,
            kdf_profile,
        },
    )
    .await?;
    join_team(&mut transaction, &user_id, &invitation).await?;
    query("UPDATE \"user\" SET made_by_team_id = $1 WHERE id = $2")
        .bind(&invitation.team_id)
        .bind(&user_id)
        .execute(transaction.as_mut())
        .await
        .map_err(|error| database_error(error, "Failed to remember who invited the User"))?;
    insert_personal_vault(
        &mut transaction,
        &personal_vault_id,
        input.vault_name.as_deref(),
        &user_id,
        &input.encrypted_vault_key,
    )
    .await?;

    transaction
        .commit()
        .await
        .map_err(|error| database_error(error, "Failed to commit invited signup"))?;

    let session = app_state
        .sessions
        .create_session(&user_id, &input.srp_verifier, request, None)
        .await?;
    let vault_keys =
        load_auth_vault_keys_page(pool, app_state.object_storage.as_ref(), &user_id, None, 101)
            .await?;

    Ok(SignupResponse {
        success: true,
        user_id: user_id.clone(),
        token: session.token,
        session_id: session.session_id,
        expires_at: format_rfc3339(session.expires_at),
        user: AuthSessionUserResponse {
            id: user_id,
            email: normalized_email,
            name: input.name,
            secret_key_hint: input.secret_key_hint,
            public_key: input.public_key,
            encrypted_private_key: input.encrypted_private_key,
            team_id: Some(invitation.team_id),
            team_name: Some(invitation.team_name),
            team_type: Some(invitation.team_type),
            team_avatar_url: invitation
                .team_image_key
                .as_deref()
                .and_then(|key| app_state.object_storage.public_url(key)),
            role: invitation.role,
        },
        vault_keys,
    })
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
    user_id: Option<&str>,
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

#[derive(Clone, Copy)]
struct CreateUserParams<'a> {
    user_id: &'a str,
    email: &'a str,
    name: &'a str,
    email_verified: bool,
    secret_key_hint: &'a str,
    srp_salt: &'a str,
    srp_verifier: &'a str,
    public_key: &'a str,
    encrypted_private_key: &'a str,
    encrypted_master_key: Option<&'a str>,
    recovery_key_hint: Option<&'a str>,
    recovery_key_proof_hash: &'a str,
    kdf_profile: ValidatedKdfProfile,
}

async fn insert_user_account(
    transaction: &mut sqlx::Transaction<'_, Postgres>,
    params: CreateUserParams<'_>,
) -> Result<(), AppError> {
    query(
        "INSERT INTO \"user\" (id, email, name, email_verified, secret_key_hint, srp_salt, srp_verifier, public_key, encrypted_private_key, encrypted_master_key, recovery_key_hint, kdf_algorithm, kdf_iterations, kdf_schema_version, recovery_key_proof_hash, recovery_key_created_at) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, CASE WHEN $10::text IS NOT NULL THEN now() END)",
    )
    .bind(params.user_id)
    .bind(params.email)
    .bind(params.name)
    .bind(params.email_verified)
    .bind(params.secret_key_hint)
    .bind(params.srp_salt)
    .bind(params.srp_verifier)
    .bind(params.public_key)
    .bind(params.encrypted_private_key)
    .bind(params.encrypted_master_key)
    .bind(params.recovery_key_hint)
    .bind(params.kdf_profile.algorithm)
    .bind(params.kdf_profile.iterations)
    .bind(params.kdf_profile.schema_version)
    .bind(params.recovery_key_proof_hash)
    .execute(transaction.as_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to create user account");
        AppError::bad_request("Unable to create account")
    })?;

    Ok(())
}

async fn insert_team(
    transaction: &mut sqlx::Transaction<'_, Postgres>,
    team_id: &str,
    team_name: &str,
    owner_id: &str,
) -> Result<(), AppError> {
    query("INSERT INTO team (id, name, owner_id, type) VALUES ($1, $2, $3, 'organization')")
        .bind(team_id)
        .bind(team_name)
        .bind(owner_id)
        .execute(transaction.as_mut())
        .await
        .map_err(|error| database_error(error, "Failed to create team"))?;

    Ok(())
}

async fn insert_personal_vault(
    transaction: &mut sqlx::Transaction<'_, Postgres>,
    vault_id: &str,
    name: Option<&str>,
    user_id: &str,
    encrypted_vault_key: &str,
) -> Result<(), AppError> {
    validate_encrypted_vault_key(encrypted_vault_key)?;
    query(
        "INSERT INTO vault (id, name, type, icon, created_by_id) VALUES ($1, $3, 'personal'::vault_type, 'person', $2)",
    )
    .bind(vault_id)
    .bind(user_id)
    .bind(name.unwrap_or("Personal"))
    .execute(transaction.as_mut())
    .await
    .map_err(|error| database_error(error, "Failed to create personal vault"))?;
    query(
        "INSERT INTO vault_key (id, vault_id, user_id, encrypted_vault_key, role) VALUES ($1, $2, $3, $4, 'owner')",
    )
    .bind(generate_resource_id("vault_key"))
    .bind(vault_id)
    .bind(user_id)
    .bind(encrypted_vault_key)
    .execute(transaction.as_mut())
    .await
    .map_err(|error| database_error(error, "Failed to create personal vault key"))?;

    Ok(())
}

fn validate_first_vault_name(name: Option<&str>) -> Result<(), AppError> {
    let fits = |name: &str| !name.trim().is_empty() && name.chars().count() <= VAULT_NAME_MAX_CHARS;
    if name.is_none_or(fits) {
        return Ok(());
    }
    Err(AppError::bad_request("Invalid vault name"))
}

fn validate_signup_input(input: &SignupInput) -> Result<ValidatedKdfProfile, AppError> {
    if let Some(user_id) = input.user_id.as_deref() {
        validate_resource_id(user_id)?;
    }
    if let Some(vault_id) = input.vault_id.as_deref() {
        validate_resource_id(vault_id)?;
    }
    validate_hex_string(&input.srp_salt, "Invalid SRP salt")?;
    validate_hex_string(&input.srp_verifier, "Invalid SRP verifier")?;
    validate_encrypted_vault_key(&input.encrypted_vault_key)?;
    validate_first_vault_name(input.vault_name.as_deref())?;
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

fn validate_signup_with_invitation_input(
    input: &SignupWithInvitationInput,
) -> Result<ValidatedKdfProfile, AppError> {
    validate_token(&input.token)?;
    if let Some(user_id) = input.user_id.as_deref() {
        validate_resource_id(user_id)?;
    }
    if let Some(vault_id) = input.vault_id.as_deref() {
        validate_resource_id(vault_id)?;
    }
    validate_hex_string(&input.srp_salt, "Invalid SRP salt")?;
    validate_hex_string(&input.srp_verifier, "Invalid SRP verifier")?;
    validate_encrypted_vault_key(&input.encrypted_vault_key)?;
    validate_first_vault_name(input.vault_name.as_deref())?;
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
