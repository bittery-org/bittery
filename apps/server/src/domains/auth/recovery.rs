use super::{
    credentials::validated_email,
    email::deliver_recovered_notice,
    encode_hs256_token, enforce_window_limit, hash_normalized_email, recovery_key_proof_hash,
    request_ip_key,
    sign_in_log::{record, record_failure},
    validate_hex_string, validate_own_keys, RecoveryDataResponse, RecoveryVaultKeyResponse,
    ResetPasswordInput, ValidatedKdfProfile, VerifyRecoveryCodeInput, VerifyRecoveryResponse,
    JWT_ISSUER,
};
use bittery_crypto_core::normalize_email;
use jsonwebtoken::{decode, Algorithm, DecodingKey, Validation};
use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar, FromRow, PgPool};
use subtle::ConstantTimeEq;
use time::{Duration, OffsetDateTime};
use tracing::info;

const RECOVERY_VERIFICATION_TTL_MINUTES: i64 = 15;

use crate::{
    config::Config,
    db::events::begin_sync_event_transaction,
    db::models::DbVerificationCodeRow,
    domains::{
        auth::verification_code::{
            LockoutVerificationCodeOutcome, VerificationCodeService, VerificationPurpose,
        },
        sessions::{control::end_sessions, service::RequestMetadata},
    },
    error::AppError,
    shared::{
        rate_limit::{self, generic_ip_limit, rate_limited_error, recovery_request_limit},
        transaction::database_error,
    },
    AppState,
};

/// Answers whether the recovery needs a code from an email.
pub(crate) async fn request_recovery_verification(
    app_state: &AppState,
    request: &RequestMetadata,
    email: &str,
) -> Result<bool, AppError> {
    if !app_state.config.sends_mail() {
        return Ok(false);
    }
    let pool = &app_state.db_pool;
    let normalized_email = validated_email(email)?;

    // Two independent counters rather than one composite `email:ip` key: a composite
    // key mints a fresh budget for every new pair, so rotating IPs for one email (or
    // emails from one IP) would bypass the limit entirely. The email dimension caps
    // the per-account email-send budget; the IP dimension caps a single source. It comes first, so that an
    // address that is refused uses up nothing of the people it names.
    enforce_window_limit(
        app_state.rate_limiter.as_ref(),
        rate_limit::SCOPE_RECOVERY_REQUEST_IP,
        &request_ip_key(request),
        recovery_request_limit(&app_state.config.rate_limit),
    )
    .await?;
    enforce_window_limit(
        app_state.rate_limiter.as_ref(),
        rate_limit::SCOPE_RECOVERY_REQUEST_EMAIL,
        &hash_normalized_email(&normalized_email),
        recovery_request_limit(&app_state.config.rate_limit),
    )
    .await?;

    let existing_user = query_as::<_, DbRecoveryUserDataRow>(
		"SELECT id, encrypted_master_key, encrypted_private_key, secret_key_hint, recovery_key_hint FROM \"user\" u WHERE LOWER(email) = $1 AND NOT EXISTS (SELECT 1 FROM account_lock WHERE user_id = u.id) LIMIT 1",
	)
	.bind(&normalized_email)
	.fetch_optional(pool)
	.await
	.map_err(|error| database_error(error, "Failed to load recovery account"))?;

    let codes = VerificationCodeService::new(pool, &app_state.config);
    let purpose = VerificationPurpose::Recovery;
    // Nobody learns here whether an Account exists or is locked, so both ways do the same work.
    if existing_user.is_some_and(|row| row.encrypted_master_key.is_some()) {
        codes
            .issue_and_deliver(purpose, &normalized_email, request.language)
            .await?;
    } else {
        codes.issue_for_nobody(purpose, &normalized_email).await?;
    }

    Ok(true)
}

pub(crate) async fn verify_recovery_code(
    app_state: &AppState,
    request: &RequestMetadata,
    input: VerifyRecoveryCodeInput,
) -> Result<VerifyRecoveryResponse, AppError> {
    let pool = &app_state.db_pool;
    let normalized_email = normalize_email(&input.email);
    let limiter = app_state.rate_limiter.as_ref();

    // Generic per-IP throttle guards against high-volume guessing that spreads
    // across many email addresses (which would otherwise dodge the per-email lock).
    enforce_window_limit(
        limiter,
        rate_limit::SCOPE_GENERIC_IP,
        &request_ip_key(request),
        generic_ip_limit(&app_state.config.rate_limit),
    )
    .await?;

    let sends_mail = app_state.config.sends_mail();
    if sends_mail && recovery_key_proof_hash(&input.code).is_ok() {
        // This Server sent no mail when the recovery began. The key may be right, so nobody hears that it is wrong.
        return Err(AppError::bad_request(
            "This server asks for a code from an email",
        ));
    }

    let codes = VerificationCodeService::new(pool, &app_state.config);
    // Asked in every case, so that nobody learns from the time whether there is an Account.
    let user = load_user_by_email(pool, &normalized_email).await?;
    let (user_id, proof_hash) = user.unzip();
    let outcome = if sends_mail {
        codes
            .verify_with_lockout(
                VerificationPurpose::Recovery,
                &normalized_email,
                &input.code,
                limiter,
            )
            .await?
    } else {
        let proof_hash = proof_hash.flatten();
        codes
            .verify_recovery_key(
                &normalized_email,
                &input.code,
                proof_hash.as_deref(),
                limiter,
            )
            .await?
    };
    let verification_id = match outcome {
        LockoutVerificationCodeOutcome::Valid { verification_id } => {
            use_recovery_code(&codes, pool, request, &verification_id, user_id.as_deref())
                .await?
                .then_some(verification_id)
        }
        LockoutVerificationCodeOutcome::Invalid => None,
        LockoutVerificationCodeOutcome::Locked { again_in } => {
            return Err(rate_limited_error(again_in));
        }
        LockoutVerificationCodeOutcome::LockoutTriggered { again_in } => {
            record_failure(app_state, request, user_id, "recovery_verification_locked");
            return Err(rate_limited_error(again_in));
        }
    };
    let Some(verification_id) = verification_id else {
        record_failure(app_state, request, user_id, "recovery_code_failed");
        return Ok(VerifyRecoveryResponse {
            success: false,
            recovery_token: None,
        });
    };
    let config = &app_state.config;
    let recovery_token = user_id
        .map(|user_id| create_recovery_token(config, &verification_id, &user_id, &normalized_email))
        .transpose()?;
    Ok(VerifyRecoveryResponse {
        success: recovery_token.is_some(),
        recovery_token,
    })
}

/// Who has this address, and the hash of the proof of their Recovery Key. Nobody whose Account is locked.
async fn load_user_by_email(
    pool: &PgPool,
    normalized_email: &str,
) -> Result<Option<(String, Option<String>)>, AppError> {
    query_as("SELECT id, recovery_key_proof_hash FROM \"user\" u WHERE LOWER(email) = $1 AND NOT EXISTS (SELECT 1 FROM account_lock WHERE user_id = u.id) LIMIT 1")
        .bind(normalized_email)
        .fetch_optional(pool)
        .await
        .map_err(|error| database_error(error, "Failed to load the User of a recovery"))
}

pub(crate) async fn get_recovery_data(
    app_state: &AppState,
    request: &RequestMetadata,
    recovery_token: &str,
) -> Result<RecoveryDataResponse, AppError> {
    let pool = &app_state.db_pool;
    enforce_window_limit(
        app_state.rate_limiter.as_ref(),
        rate_limit::SCOPE_GENERIC_IP,
        &request_ip_key(request),
        generic_ip_limit(&app_state.config.rate_limit),
    )
    .await?;
    let recovery_claims = verify_recovery_token(&app_state.config, recovery_token)
        .await
        .ok_or_else(|| AppError::unauthorized("Invalid recovery session"))?;
    let recovery_data = load_recovery_data(
        pool,
        app_state.config.sends_mail(),
        &recovery_claims.verification_id,
        &recovery_claims.user_id,
    )
    .await?
    .ok_or_else(|| AppError::unauthorized("Invalid recovery session"))?;
    let vault_keys = load_recovery_vault_keys(pool, &recovery_data.id).await?;

    Ok(RecoveryDataResponse {
        user_id: recovery_data.id,
        encrypted_master_key: recovery_data.encrypted_master_key.unwrap_or_default(),
        encrypted_private_key: recovery_data.encrypted_private_key,
        secret_key_hint: recovery_data.secret_key_hint,
        recovery_key_hint: recovery_data.recovery_key_hint,
        vault_keys,
    })
}

pub(crate) async fn reset_password(
    app_state: &AppState,
    request: &RequestMetadata,
    input: ResetPasswordInput,
) -> Result<(), AppError> {
    validate_hex_string(&input.srp_salt, "Invalid SRP salt")?;
    validate_hex_string(&input.srp_verifier, "Invalid SRP verifier")?;
    let kdf_profile = ValidatedKdfProfile::try_from(&input.kdf_params)?;
    super::credentials::validate_encrypted_vault_keys(&input.encrypted_vault_keys)?;
    validate_own_keys(
        &[&input.encrypted_private_key, &input.encrypted_master_key],
        &[&input.secret_key_hint, &input.recovery_key_hint],
    )?;
    let new_proof_hash = recovery_key_proof_hash(&input.recovery_key_proof)?;
    let current_proof_hash = recovery_key_proof_hash(&input.current_recovery_key_proof)?;
    enforce_window_limit(
        app_state.rate_limiter.as_ref(),
        rate_limit::SCOPE_GENERIC_IP,
        &request_ip_key(request),
        generic_ip_limit(&app_state.config.rate_limit),
    )
    .await?;
    let recovery_claims = verify_recovery_token(&app_state.config, &input.recovery_token)
        .await
        .ok_or_else(|| AppError::unauthorized("Invalid recovery session"))?;
    require_recovery_key(app_state, &recovery_claims, &current_proof_hash).await?;
    let user_id = reset_user_password_with_recovery(
        app_state,
        request,
        &recovery_claims,
        &input,
        &current_proof_hash,
        &new_proof_hash,
        kdf_profile,
    )
    .await?;
    deliver_recovered_notice(&app_state.config, &recovery_claims.email, request.language);
    app_state.notify_sessions_ended(&user_id);
    Ok(())
}

/// Whether nobody was faster. The code is only used up together with its entry in the log.
async fn use_recovery_code(
    codes: &VerificationCodeService<'_>,
    pool: &PgPool,
    request: &RequestMetadata,
    verification_id: &str,
    user_id: Option<&str>,
) -> Result<bool, AppError> {
    let failed = |error| database_error(error, "Failed to use up a verification code");
    let mut transaction = pool.begin().await.map_err(failed)?;
    if !codes.consume(&mut *transaction, verification_id).await? {
        return Ok(false);
    }
    if let Some(user_id) = user_id {
        let action = "recovery_code_accepted";
        record(&mut *transaction, request, user_id, action, None).await?;
    }
    transaction.commit().await.map_err(failed)?;
    Ok(true)
}

/// The code from the mail alone changes nothing. A wrong Recovery Key counts like a wrong code.
async fn require_recovery_key(
    app_state: &AppState,
    claims: &RecoveryTokenClaims,
    proof_hash: &str,
) -> Result<(), AppError> {
    let pool = &app_state.db_pool;
    let stored: Option<String> =
        query_scalar("SELECT recovery_key_proof_hash FROM \"user\" WHERE id = $1")
            .bind(&claims.user_id)
            .fetch_optional(pool)
            .await
            .map_err(|error| database_error(error, "Failed to load recovery account"))?
            .flatten();
    if stored.is_some_and(|stored| bool::from(stored.as_bytes().ct_eq(proof_hash.as_bytes()))) {
        return Ok(());
    }
    VerificationCodeService::new(pool, &app_state.config)
        .count_wrong_recovery_key(&claims.verification_id)
        .await?;
    Err(AppError::unauthorized("Invalid Recovery Key"))
}

/// Without mail the row holds the proof of the Recovery Key, and a new key ends what began with the one before.
async fn load_recovery_data(
    pool: &PgPool,
    sends_mail: bool,
    verification_id: &str,
    user_id: &str,
) -> Result<Option<DbRecoveryUserDataRow>, AppError> {
    let now = OffsetDateTime::now_utc();
    query_as::<_, DbRecoveryUserDataRow>(
        "SELECT u.id, u.encrypted_master_key, u.encrypted_private_key, u.secret_key_hint, u.recovery_key_hint FROM verification_code rv INNER JOIN \"user\" u ON LOWER(u.email) = LOWER(rv.email) WHERE rv.id = $1 AND rv.purpose = 'recovery' AND rv.expires_at > $2 AND rv.used_at IS NOT NULL AND rv.attempts < rv.max_attempts AND u.id = $3 AND ($4 OR rv.code_hash = u.recovery_key_proof_hash) AND u.encrypted_master_key IS NOT NULL AND NOT EXISTS (SELECT 1 FROM account_lock WHERE user_id = u.id) LIMIT 1",
    )
    .bind(verification_id)
    .bind(now)
    .bind(user_id)
    .bind(sends_mail)
    .fetch_optional(pool)
    .await
    .map_err(|error| database_error(error, "Failed to load recovery account"))
}

/// Only the keys that a new master password has to wrap again. One that somebody wrapped for the public key of
/// this User stays as it is, and there can be thousands of them.
async fn load_recovery_vault_keys(
    pool: &PgPool,
    user_id: &str,
) -> Result<Vec<RecoveryVaultKeyResponse>, AppError> {
    let rows = query_as::<_, DbRecoveryVaultKeyRow>(
        "SELECT vk.vault_id, vk.encrypted_vault_key, v.created_by_id FROM vault_key vk INNER JOIN vault v ON v.id = vk.vault_id WHERE vk.user_id = $1 AND vk.encrypted_vault_key LIKE '{%' ORDER BY vk.created_at DESC",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
    .map_err(|error| database_error(error, "Failed to load recovery vault keys"))?;

    Ok(rows
        .into_iter()
        .map(|row| RecoveryVaultKeyResponse {
            vault_id: row.vault_id,
            encrypted_vault_key: row.encrypted_vault_key,
            created_by_id: row.created_by_id,
        })
        .collect())
}

async fn reset_user_password_with_recovery(
    app_state: &AppState,
    request: &RequestMetadata,
    claims: &RecoveryTokenClaims,
    input: &ResetPasswordInput,
    current_proof_hash: &str,
    new_proof_hash: &str,
    kdf_profile: ValidatedKdfProfile,
) -> Result<String, AppError> {
    let pool = &app_state.db_pool;
    let now = OffsetDateTime::now_utc();
    let mut transaction = begin_sync_event_transaction(pool)
        .await
        .map_err(|error| database_error(error, "Failed to start recovery reset transaction"))?;

    let verification = query_as::<_, DbVerificationCodeRow>(
        "SELECT id, email, created_at FROM verification_code WHERE id = $1 AND purpose = 'recovery' AND expires_at > $2 AND used_at IS NOT NULL AND attempts < max_attempts FOR UPDATE",
    )
    .bind(&claims.verification_id)
    .bind(now)
    .fetch_optional(transaction.as_mut())
    .await
    .map_err(|error| database_error(error, "Failed to load recovery verification"))?
    .ok_or_else(|| AppError::unauthorized("Invalid recovery session"))?;

    let user_id = query_scalar::<_, String>(
        "SELECT id FROM \"user\" u WHERE id = $1 AND LOWER(email) = LOWER($2) AND recovery_key_proof_hash = $3 AND NOT EXISTS (SELECT 1 FROM account_lock WHERE user_id = u.id) FOR UPDATE",
    )
    .bind(&claims.user_id)
    .bind(&verification.email)
    .bind(current_proof_hash)
    .fetch_optional(transaction.as_mut())
    .await
    .map_err(|error| database_error(error, "Failed to load recovery account"))?
    .ok_or_else(|| AppError::unauthorized("Invalid recovery session"))?;
    query(
        "UPDATE \"user\" SET srp_salt = $1, srp_verifier = $2, encrypted_private_key = $3, encrypted_master_key = $4, recovery_key_hint = $5, password_changed_at = now(), recovery_key_created_at = now(), kit_checked_at = NULL, secret_key_hint = $6, kdf_algorithm = $7, kdf_iterations = $8, kdf_schema_version = $9, recovery_key_proof_hash = $10 WHERE id = $11",
    )
    .bind(&input.srp_salt)
    .bind(&input.srp_verifier)
    .bind(&input.encrypted_private_key)
    .bind(&input.encrypted_master_key)
    .bind(&input.recovery_key_hint)
    .bind(&input.secret_key_hint)
    .bind(kdf_profile.algorithm)
    .bind(kdf_profile.iterations)
    .bind(kdf_profile.schema_version)
    .bind(new_proof_hash)
    .bind(&user_id)
    .execute(transaction.as_mut())
    .await
    .map_err(|error| database_error(error, "Failed to update recovery credentials"))?;

    super::credentials::apply_encrypted_vault_key_updates(
        &mut transaction,
        &user_id,
        &input.encrypted_vault_keys,
    )
    .await?;

    end_sessions(&mut transaction, &user_id, None).await?;
    if !VerificationCodeService::new(pool, &app_state.config)
        .consume_recovery_session(&mut transaction, &verification.id)
        .await?
    {
        return Err(AppError::unauthorized("Invalid recovery session"));
    }
    let action = "password_reset_via_recovery";
    record(&mut *transaction, request, &user_id, action, None).await?;

    transaction
        .commit()
        .await
        .map_err(|error| database_error(error, "Failed to commit recovery reset"))?;

    Ok(user_id)
}

/// A recovery that began without a code ends when the Server starts to send mail.
fn recovery_audience(config: &Config) -> &'static str {
    if config.sends_mail() {
        "bittery-recovery"
    } else {
        "bittery-recovery-without-mail"
    }
}

fn create_recovery_token(
    config: &Config,
    verification_id: &str,
    user_id: &str,
    email: &str,
) -> Result<String, AppError> {
    let issued_at = OffsetDateTime::now_utc().unix_timestamp() as usize;
    let expires_at = (OffsetDateTime::now_utc()
        + Duration::minutes(RECOVERY_VERIFICATION_TTL_MINUTES))
    .unix_timestamp() as usize;
    let claims = RecoveryTokenClaims {
        verification_id: verification_id.to_string(),
        user_id: user_id.to_string(),
        email: email.to_string(),
        token_type: "recovery".to_string(),
        iss: JWT_ISSUER.to_string(),
        aud: recovery_audience(config).to_string(),
        exp: expires_at,
        iat: issued_at,
    };

    let token = encode_hs256_token(
        &claims,
        &config.auth.jwt_secret,
        "Failed to create recovery token",
    )?;
    if config.auth.dev_stubs_enabled {
        info!(
            email = %email,
            token = %token,
            "[auth] Recovery token issued"
        );
    }
    Ok(token)
}

async fn verify_recovery_token(config: &Config, token: &str) -> Option<RecoveryTokenClaims> {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.set_audience(&[recovery_audience(config)]);
    validation.set_issuer(&[JWT_ISSUER]);

    let key = DecodingKey::from_secret(config.auth.jwt_secret.as_bytes()).ok()?;
    decode::<RecoveryTokenClaims>(token, &key, &validation)
        .ok()
        .and_then(|data| (data.claims.token_type == "recovery").then_some(data.claims))
}
#[derive(Clone, Debug, FromRow)]
struct DbRecoveryUserDataRow {
    id: String,
    encrypted_master_key: Option<String>,
    encrypted_private_key: String,
    secret_key_hint: Option<String>,
    recovery_key_hint: Option<String>,
}

#[derive(Clone, Debug, FromRow)]
struct DbRecoveryVaultKeyRow {
    vault_id: String,
    encrypted_vault_key: String,
    created_by_id: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
struct RecoveryTokenClaims {
    verification_id: String,
    user_id: String,
    email: String,
    #[serde(rename = "type")]
    token_type: String,
    iss: String,
    aud: String,
    exp: usize,
    iat: usize,
}
