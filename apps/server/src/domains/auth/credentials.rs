use super::{
    bad_request_handler_error,
    email::deliver_email_changed_notice,
    enforce_window_limit, hash_normalized_email, validate_hex_string, validate_resource_id,
    validated_name,
    verification_code::{
        LockoutVerificationCodeOutcome, VerificationCodeService, VerificationPurpose,
    },
    ChangePasswordInput, EncryptedVaultKeyInput, LogoutResponse, RegenerateSecretKeyInput,
    StoreRecoveryKeyInput, UpdateEmailInput, ValidatedKdfProfile,
};
use bittery_crypto_core::normalize_email;
use serde_json::json;
use sqlx::{query, query_as, query_scalar, PgPool, Postgres, Transaction};
use time::{Duration, OffsetDateTime};

use crate::{
    db::events::{begin_sync_event_transaction, generate_resource_id, insert_audit_event},
    domains::{
        sessions::{
            control::{end_sessions, record_session_revocations, require_session},
            service::VerifiedSession,
        },
        vaults::{
            announce_changed_member,
            key::{require_current_vault_key, validate_encrypted_vault_key},
            rotation::abandon_open_plans,
        },
    },
    error::AppError,
    shared::{
        language::Language,
        rate_limit::{
            account_mutation_limit, rate_limited_error, recovery_request_limit,
            SCOPE_CHANGE_NAME_USER, SCOPE_CHANGE_PASSWORD_USER, SCOPE_EMAIL_CHANGE_CODE_EMAIL,
            SCOPE_EMAIL_CHANGE_CODE_USER, SCOPE_REGENERATE_SECRET_KEY_USER,
            SCOPE_UPDATE_EMAIL_USER,
        },
        transaction::database_error,
    },
    AppState,
};

/// How old the last sign-in of a Session may be for a credential change.
const RECENT_SIGN_IN: Duration = Duration::minutes(10);

/// Renewing a Session is no sign-in.
pub(super) fn require_recent_sign_in(
    password_proved_at: Option<OffsetDateTime>,
) -> Result<(), AppError> {
    match password_proved_at {
        Some(at) if OffsetDateTime::now_utc() - at <= RECENT_SIGN_IN => Ok(()),
        _ => Err(AppError::recent_sign_in_required()),
    }
}

/// Sends a code to the new address and answers whether the change needs one.
///
/// Whether another Account uses the address stays unknown: that Account's address gets no code, but the
/// answers here and to a guessed code are the same.
pub(crate) async fn request_email_change_code(
    app_state: &AppState,
    session: &VerifiedSession,
    new_email: &str,
    language: Language,
) -> Result<bool, AppError> {
    require_recent_sign_in(session.password_proved_at)?;
    if !app_state.config.sends_mail() {
        return Ok(false);
    }
    let new_email = validated_email(new_email)?;
    let limit = recovery_request_limit(&app_state.config.rate_limit);
    for (scope, key) in [
        (SCOPE_EMAIL_CHANGE_CODE_USER, session.user_id.clone()),
        (
            SCOPE_EMAIL_CHANGE_CODE_EMAIL,
            hash_normalized_email(&new_email),
        ),
    ] {
        enforce_window_limit(app_state.rate_limiter.as_ref(), scope, &key, limit).await?;
    }
    let is_taken: bool =
        query_scalar("SELECT EXISTS(SELECT 1 FROM \"user\" WHERE LOWER(email) = $1 AND id <> $2)")
            .bind(&new_email)
            .bind(&session.user_id)
            .fetch_one(&app_state.db_pool)
            .await
            .map_err(|error| database_error(error, "Failed to check email"))?;
    let codes = verification_codes(app_state);
    let purpose = VerificationPurpose::EmailChange {
        user_id: &session.user_id,
    };
    if is_taken {
        codes.issue_for_nobody(purpose, &new_email).await?;
    } else {
        codes
            .issue_and_deliver(purpose, &new_email, language)
            .await?;
    }
    Ok(true)
}

pub(crate) async fn update_email(
    app_state: &AppState,
    session: &VerifiedSession,
    input: UpdateEmailInput,
    language: Language,
) -> Result<LogoutResponse, AppError> {
    require_recent_sign_in(session.password_proved_at)?;
    enforce_account_mutation_limit(app_state, session, SCOPE_UPDATE_EMAIL_USER).await?;
    validate_hex_string(&input.srp_salt, "Invalid SRP salt")?;
    validate_hex_string(&input.srp_verifier, "Invalid SRP verifier")?;
    let kdf_profile = ValidatedKdfProfile::try_from(&input.kdf_params)?;
    validate_encrypted_vault_keys(&input.encrypted_vault_keys)?;
    let pool = &app_state.db_pool;
    let new_email = validated_email(&input.new_email)?;
    // A wrong code is counted here, where no later failure takes that back.
    let verification_id = if app_state.config.sends_mail() {
        Some(check_email_change_code(app_state, session, &new_email, input.code.as_deref()).await?)
    } else {
        None
    };

    let (old_email, revoked_session_ids) = update_user_email_data(
        app_state,
        session,
        &new_email,
        verification_id.as_deref(),
        &input,
        kdf_profile,
    )
    .await?;
    deliver_email_changed_notice(&app_state.config, &old_email, language);
    record_session_revocations(
        pool,
        &session.user_id,
        &revoked_session_ids,
        "email_changed",
    )
    .await
    .map_err(|error| database_error(error, "Failed to record session revocations"))?;
    app_state.notify_sessions_ended(&session.user_id);
    insert_audit_event(
        pool,
        &generate_resource_id("audit"),
        &session.user_id,
        "email_changed",
        "user",
        &session.user_id,
        Some(
            json!({ "newEmail": new_email, "vaultKeysUpdated": input.encrypted_vault_keys.len() }),
        ),
    )
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "Failed to record email change audit event");
        AppError::internal("Failed to record email change audit event")
    })?;

    Ok(LogoutResponse { success: true })
}

pub(super) fn validated_email(value: &str) -> Result<String, AppError> {
    let email = normalize_email(value);
    let is_address = email.len() <= 254
        && !email.chars().any(char::is_whitespace)
        && email
            .split_once('@')
            .is_some_and(|(name, domain)| !name.is_empty() && !domain.is_empty());
    if is_address {
        Ok(email)
    } else {
        Err(bad_request_handler_error("Invalid email address"))
    }
}

fn verification_codes(app_state: &AppState) -> VerificationCodeService<'_> {
    VerificationCodeService::new(&app_state.db_pool, &app_state.config)
}

fn wrong_email_change_code() -> AppError {
    bad_request_handler_error("Invalid or expired verification code")
}

/// Finds the code of this User for this address. The change uses it up.
async fn check_email_change_code(
    app_state: &AppState,
    session: &VerifiedSession,
    new_email: &str,
    code: Option<&str>,
) -> Result<String, AppError> {
    let outcome = verification_codes(app_state)
        .verify_with_lockout(
            VerificationPurpose::EmailChange {
                user_id: &session.user_id,
            },
            new_email,
            code.unwrap_or_default(),
            app_state.rate_limiter.as_ref(),
        )
        .await?;
    match outcome {
        LockoutVerificationCodeOutcome::Valid { verification_id } => Ok(verification_id),
        LockoutVerificationCodeOutcome::Invalid | LockoutVerificationCodeOutcome::Exhausted => {
            Err(wrong_email_change_code())
        }
        LockoutVerificationCodeOutcome::Locked { again_in }
        | LockoutVerificationCodeOutcome::LockoutTriggered { again_in } => {
            Err(rate_limited_error(again_in))
        }
    }
}

pub(crate) async fn change_password(
    app_state: &AppState,
    session: &VerifiedSession,
    input: ChangePasswordInput,
) -> Result<LogoutResponse, AppError> {
    require_recent_sign_in(session.password_proved_at)?;
    enforce_account_mutation_limit(app_state, session, SCOPE_CHANGE_PASSWORD_USER).await?;
    validate_hex_string(&input.srp_salt, "Invalid SRP salt")?;
    validate_hex_string(&input.srp_verifier, "Invalid SRP verifier")?;
    let kdf_profile = ValidatedKdfProfile::try_from(&input.kdf_params)?;
    validate_encrypted_vault_keys(&input.encrypted_vault_keys)?;
    let pool = &app_state.db_pool;

    let revoked_session_ids = update_user_password_data(pool, session, &input, kdf_profile).await?;
    record_session_revocations(
        pool,
        &session.user_id,
        &revoked_session_ids,
        "password_changed",
    )
    .await
    .map_err(|error| database_error(error, "Failed to record session revocations"))?;
    app_state.notify_sessions_ended(&session.user_id);
    insert_audit_event(
        pool,
        &generate_resource_id("audit"),
        &session.user_id,
        "password_changed",
        "user",
        &session.user_id,
        Some(json!({ "vaultKeysUpdated": input.encrypted_vault_keys.len() })),
    )
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "Failed to record password change audit event");
        AppError::internal("Failed to record password change audit event")
    })?;

    Ok(LogoutResponse { success: true })
}

pub(crate) async fn regenerate_secret_key(
    app_state: &AppState,
    session: &VerifiedSession,
    input: RegenerateSecretKeyInput,
) -> Result<LogoutResponse, AppError> {
    require_recent_sign_in(session.password_proved_at)?;
    enforce_account_mutation_limit(app_state, session, SCOPE_REGENERATE_SECRET_KEY_USER).await?;
    validate_hex_string(&input.srp_salt, "Invalid SRP salt")?;
    validate_hex_string(&input.srp_verifier, "Invalid SRP verifier")?;
    let kdf_profile = ValidatedKdfProfile::try_from(&input.kdf_params)?;
    validate_encrypted_vault_keys(&input.encrypted_vault_keys)?;
    let pool = &app_state.db_pool;

    let revoked_session_ids =
        update_user_secret_key_data(pool, session, &input, kdf_profile).await?;
    record_session_revocations(
        pool,
        &session.user_id,
        &revoked_session_ids,
        "secret_key_regenerated",
    )
    .await
    .map_err(|error| database_error(error, "Failed to record session revocations"))?;
    app_state.notify_sessions_ended(&session.user_id);
    insert_audit_event(
        pool,
        &generate_resource_id("audit"),
        &session.user_id,
        "secret_key_regenerated",
        "user",
        &session.user_id,
        Some(json!({ "vaultKeysUpdated": input.encrypted_vault_keys.len() })),
    )
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "Failed to record secret key regeneration audit event");
        AppError::internal("Failed to record secret key regeneration audit event")
    })?;

    Ok(LogoutResponse { success: true })
}

pub(crate) async fn store_recovery_key(
    app_state: &AppState,
    session: &VerifiedSession,
    input: StoreRecoveryKeyInput,
) -> Result<LogoutResponse, AppError> {
    require_recent_sign_in(session.password_proved_at)?;
    let pool = &app_state.db_pool;
    let user = query_as::<_, DbAccountMutationUserRow>(
        "SELECT encrypted_master_key FROM \"user\" WHERE id = $1 LIMIT 1",
    )
    .bind(&session.user_id)
    .fetch_optional(pool)
    .await
    .map_err(|error| database_error(error, "Failed to load user"))?
    .ok_or_else(|| AppError::not_found("User not found"))?;
    let had_recovery_key = user.encrypted_master_key.is_some();

    store_recovery_key_data(pool, session, &input).await?;
    insert_audit_event(
        pool,
        &generate_resource_id("audit"),
        &session.user_id,
        if had_recovery_key {
            "recovery_key_regenerated"
        } else {
            "recovery_key_setup"
        },
        "user",
        &session.user_id,
        None,
    )
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "Failed to record recovery key audit event");
        AppError::internal("Failed to record recovery key audit event")
    })?;

    Ok(LogoutResponse { success: true })
}

/// Everybody who is in a Vault with this User reads the new name with their next Sync.
pub(crate) async fn change_name(
    app_state: &AppState,
    session: &VerifiedSession,
    name: &str,
    client_id: Option<&str>,
) -> Result<(), AppError> {
    let name = validated_name(name)?;
    enforce_account_mutation_limit(app_state, session, SCOPE_CHANGE_NAME_USER).await?;
    let mut transaction = begin_credential_change(&app_state.db_pool, session).await?;
    let renamed = query("UPDATE \"user\" SET name = $1 WHERE id = $2 AND name <> $1")
        .bind(name)
        .bind(&session.user_id)
        .execute(transaction.as_mut())
        .await
        .map_err(|error| database_error(error, "Failed to change the name"))?
        .rows_affected();
    if renamed > 0 {
        announce_changed_member(&mut transaction, &session.user_id, client_id).await?;
    }
    transaction
        .commit()
        .await
        .map_err(|error| database_error(error, "Failed to commit the name"))
}

/// The client has compared what the person typed from their kit. The Server learns only that.
pub(crate) async fn record_kit_check(
    app_state: &AppState,
    session: &VerifiedSession,
) -> Result<(), AppError> {
    let mut transaction = begin_credential_change(&app_state.db_pool, session).await?;
    query("UPDATE \"user\" SET kit_checked_at = now() WHERE id = $1")
        .bind(&session.user_id)
        .execute(transaction.as_mut())
        .await
        .map_err(|error| database_error(error, "Failed to record the kit check"))?;
    transaction
        .commit()
        .await
        .map_err(|error| database_error(error, "Failed to commit the kit check"))
}

async fn enforce_account_mutation_limit(
    app_state: &AppState,
    session: &VerifiedSession,
    scope: &str,
) -> Result<(), AppError> {
    enforce_window_limit(
        app_state.rate_limiter.as_ref(),
        scope,
        &session.user_id,
        account_mutation_limit(&app_state.config.rate_limit),
    )
    .await
}

pub(super) fn validate_encrypted_vault_keys(
    encrypted_vault_keys: &[EncryptedVaultKeyInput],
) -> Result<(), AppError> {
    for entry in encrypted_vault_keys {
        validate_resource_id(&entry.vault_id)?;
        validate_encrypted_vault_key(&entry.encrypted_vault_key)?;
    }
    Ok(())
}

/// Credential changes follow each other. One that ended this Session leaves nothing to change with it.
async fn begin_credential_change<'pool>(
    pool: &'pool PgPool,
    session: &VerifiedSession,
) -> Result<Transaction<'pool, Postgres>, AppError> {
    let mut transaction = begin_sync_event_transaction(pool)
        .await
        .map_err(|error| database_error(error, "Failed to start credential change"))?;
    require_session(&mut transaction, &session.session_id).await?;
    Ok(transaction)
}

/// Answers the old address and the Sessions that ended.
async fn update_user_email_data(
    app_state: &AppState,
    session: &VerifiedSession,
    new_email: &str,
    verification_id: Option<&str>,
    input: &UpdateEmailInput,
    kdf_profile: ValidatedKdfProfile,
) -> Result<(String, Vec<String>), AppError> {
    let mut transaction = begin_credential_change(&app_state.db_pool, session).await?;
    if let Some(verification_id) = verification_id {
        let is_used_now = verification_codes(app_state)
            .consume(&mut *transaction, verification_id)
            .await?;
        if !is_used_now {
            return Err(wrong_email_change_code());
        }
    }
    let (old_email, is_taken): (String, bool) = query_as(
        "SELECT email, EXISTS(SELECT 1 FROM \"user\" other WHERE LOWER(other.email) = $1 AND other.id <> $2) FROM \"user\" WHERE id = $2",
    )
    .bind(new_email)
    .bind(&session.user_id)
    .fetch_one(&mut *transaction)
    .await
    .map_err(|error| database_error(error, "Failed to check email"))?;
    if is_taken {
        return Err(match verification_id {
            Some(_) => wrong_email_change_code(),
            None => bad_request_handler_error("The email address was not changed"),
        });
    }
    query(
        "UPDATE \"user\" SET email = $1, srp_salt = $2, srp_verifier = $3, encrypted_private_key = $4, encrypted_master_key = NULL, recovery_key_hint = NULL, recovery_key_created_at = NULL, kit_checked_at = NULL, kdf_algorithm = $5, kdf_iterations = $6, kdf_schema_version = $7, email_verified = $8 WHERE id = $9",
    )
    .bind(new_email)
    .bind(&input.srp_salt)
    .bind(&input.srp_verifier)
    .bind(&input.encrypted_private_key)
    .bind(kdf_profile.algorithm)
    .bind(kdf_profile.iterations)
    .bind(kdf_profile.schema_version)
    .bind(verification_id.is_some())
    .bind(&session.user_id)
    .execute(transaction.as_mut())
    .await
    .map_err(|error| database_error(error, "Failed to update email"))?;
    announce_changed_member(&mut transaction, &session.user_id, None).await?;
    let ended_sessions = end_sessions(&mut transaction, &session.user_id, None).await?;
    apply_encrypted_vault_key_updates(
        &mut transaction,
        &session.user_id,
        &input.encrypted_vault_keys,
    )
    .await?;
    transaction
        .commit()
        .await
        .map_err(|error| database_error(error, "Failed to commit email update"))?;
    Ok((old_email, ended_sessions))
}

async fn update_user_password_data(
    pool: &PgPool,
    session: &VerifiedSession,
    input: &ChangePasswordInput,
    kdf_profile: ValidatedKdfProfile,
) -> Result<Vec<String>, AppError> {
    let mut transaction = begin_credential_change(pool, session).await?;
    query(
        "UPDATE \"user\" SET srp_salt = $1, srp_verifier = $2, encrypted_private_key = $3, encrypted_master_key = NULL, recovery_key_hint = NULL, password_changed_at = now(), recovery_key_created_at = NULL, kit_checked_at = NULL, kdf_algorithm = $4, kdf_iterations = $5, kdf_schema_version = $6 WHERE id = $7",
    )
    .bind(&input.srp_salt)
    .bind(&input.srp_verifier)
    .bind(&input.encrypted_private_key)
    .bind(kdf_profile.algorithm)
    .bind(kdf_profile.iterations)
    .bind(kdf_profile.schema_version)
    .bind(&session.user_id)
    .execute(transaction.as_mut())
    .await
    .map_err(|error| database_error(error, "Failed to update password"))?;
    let ended_sessions = end_sessions(&mut transaction, &session.user_id, None).await?;
    apply_encrypted_vault_key_updates(
        &mut transaction,
        &session.user_id,
        &input.encrypted_vault_keys,
    )
    .await?;
    transaction
        .commit()
        .await
        .map_err(|error| database_error(error, "Failed to commit password update"))?;
    Ok(ended_sessions)
}

async fn update_user_secret_key_data(
    pool: &PgPool,
    session: &VerifiedSession,
    input: &RegenerateSecretKeyInput,
    kdf_profile: ValidatedKdfProfile,
) -> Result<Vec<String>, AppError> {
    let mut transaction = begin_credential_change(pool, session).await?;
    query(
        "UPDATE \"user\" SET secret_key_hint = $1, srp_salt = $2, srp_verifier = $3, encrypted_private_key = $4, encrypted_master_key = NULL, recovery_key_hint = NULL, recovery_key_created_at = NULL, kit_checked_at = NULL, kdf_algorithm = $5, kdf_iterations = $6, kdf_schema_version = $7 WHERE id = $8",
    )
    .bind(&input.secret_key_hint)
    .bind(&input.srp_salt)
    .bind(&input.srp_verifier)
    .bind(&input.encrypted_private_key)
    .bind(kdf_profile.algorithm)
    .bind(kdf_profile.iterations)
    .bind(kdf_profile.schema_version)
    .bind(&session.user_id)
    .execute(transaction.as_mut())
    .await
    .map_err(|error| database_error(error, "Failed to regenerate secret key"))?;
    let ended_sessions = end_sessions(
        &mut transaction,
        &session.user_id,
        Some(&session.session_id),
    )
    .await?;
    apply_encrypted_vault_key_updates(
        &mut transaction,
        &session.user_id,
        &input.encrypted_vault_keys,
    )
    .await?;
    transaction
        .commit()
        .await
        .map_err(|error| database_error(error, "Failed to commit secret key update"))?;
    Ok(ended_sessions)
}

async fn store_recovery_key_data(
    pool: &PgPool,
    session: &VerifiedSession,
    input: &StoreRecoveryKeyInput,
) -> Result<(), AppError> {
    let mut transaction = begin_credential_change(pool, session).await?;
    query("UPDATE \"user\" SET encrypted_master_key = $1, recovery_key_hint = $2, recovery_key_created_at = now(), kit_checked_at = NULL WHERE id = $3")
        .bind(&input.encrypted_master_key)
        .bind(&input.recovery_key_hint)
        .bind(&session.user_id)
        .execute(transaction.as_mut())
        .await
        .map_err(|error| database_error(error, "Failed to store recovery key"))?;
    transaction
        .commit()
        .await
        .map_err(|error| database_error(error, "Failed to commit recovery key"))
}

/// Stores the User's Vault keys as the new master unlock key wraps them, and refuses the change if one
/// of theirs is missing or replaced. The caller holds the Sync order, as every writer of wrapped Vault
/// keys does.
pub(super) async fn apply_encrypted_vault_key_updates(
    transaction: &mut Transaction<'_, Postgres>,
    user_id: &str,
    encrypted_vault_keys: &[EncryptedVaultKeyInput],
) -> Result<(), AppError> {
    abandon_open_plans(transaction, user_id).await?;
    for vault_key in encrypted_vault_keys {
        validate_encrypted_vault_key(&vault_key.encrypted_vault_key)?;
        let stored = query(
            "UPDATE vault_key SET encrypted_vault_key = $1 WHERE vault_id = $2 AND user_id = $3",
        )
        .bind(&vault_key.encrypted_vault_key)
        .bind(&vault_key.vault_id)
        .bind(user_id)
        .execute(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to update vault keys"))?;
        // Somebody who has lost access to a Vault since then can still change their password.
        if stored.rows_affected() == 0 {
            continue;
        }
        // A replaced key opens nothing any more. Keeping it would lock the User out of the Vault, so
        // the whole change is undone.
        require_current_vault_key(
            transaction,
            &vault_key.vault_id,
            vault_key.vault_key_version,
        )
        .await?;
    }
    let covered: Vec<&str> = encrypted_vault_keys
        .iter()
        .map(|vault_key| vault_key.vault_id.as_str())
        .collect();
    // The master unlock key wraps a key as a JSON envelope. A key that somebody shared is wrapped for
    // the User's public key, which no change replaces.
    let left_behind: bool = query_scalar(
        r"SELECT EXISTS(SELECT 1 FROM vault_key WHERE user_id = $1 AND encrypted_vault_key ~ '^\s*\{' AND vault_id != ALL($2))",
    )
    .bind(user_id)
    .bind(&covered)
    .fetch_one(&mut **transaction)
    .await
    .map_err(|error| database_error(error, "Failed to check the vault keys"))?;
    if left_behind {
        return Err(AppError::vault_key_superseded());
    }
    Ok(())
}

#[derive(Debug, sqlx::FromRow)]
struct DbAccountMutationUserRow {
    encrypted_master_key: Option<String>,
}
