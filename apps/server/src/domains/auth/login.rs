use super::{
    credentials::validated_email, enforce_window_limit, hash_normalized_email, request_ip_key,
    require_own_name, sign_in_log::record_failure, validate_hex_string, AuthVaultKeyResponse,
    FinishLoginInput, FinishLoginResponse, LoginAttemptResponse, LoginUserResponse,
    StartLoginInput,
};
use crate::shared::{format_timestamp, keyed_digest};
use bittery_crypto_core::{current_kdf_profile, srp6a::SrpServer};
use regex::Regex;
use sqlx::{query, query_as, FromRow, PgPool};
use std::sync::LazyLock;
use time::{Duration, OffsetDateTime};

const LOGIN_ATTEMPT_TTL_SECONDS: i64 = 60;
/// For an address without an Account. It is as long as every number of the group, and smaller than its prime.
pub(super) static FAKE_SRP_VERIFIER: LazyLock<String> =
    LazyLock::new(|| "1234567890abcdef".repeat(64));

use crate::{
    db::enums::{VaultRole, VaultType},
    db::pages::{page_ids, Page, PageWeight, PAGE_QUERY_BYTES},
    domains::sessions::service::{RequestMetadata, VerifiedSession},
    error::AppError,
    integrations::storage,
    shared::{
        rate_limit::{
            self, login_email_limit, login_ip_limit, login_start_limit, WindowLimit,
            LOGIN_EMAIL_EVERYWHERE_LIMIT,
        },
        transaction::database_error,
    },
    AppState,
};

fn build_login_attempt_id(normalized_email_hash: &str) -> String {
    format!(
        "{normalized_email_hash}:{}",
        crate::db::events::generate_resource_id("attempt")
    )
}

fn build_fake_login_salt(jwt_secret: &str, normalized_email_hash: &str) -> String {
    let parts = [normalized_email_hash];
    hex::encode(keyed_digest(jwt_secret, "bittery-made-up-salt-v1", &parts))
}

/// The secret number `b` of a sign-in. With it and a verifier somebody signs in as that User, so it is calculated
/// whenever it is needed and stands in no table.
fn ephemeral_secret(jwt_secret: &str, attempt_id: &str) -> [u8; 32] {
    keyed_digest(jwt_secret, "bittery-sign-in-ephemeral-v1", &[attempt_id])
}

pub(super) fn validate_login_attempt_id(value: &str) -> Result<(), AppError> {
    static RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^[a-f0-9]{64}:[A-Za-z0-9_-]{10,64}$")
            .expect("login attempt id regex should be valid")
    });
    if RE.is_match(value) {
        Ok(())
    } else {
        Err(AppError::bad_request("Invalid login attempt ID"))
    }
}
pub(crate) async fn start_login(
    app_state: &AppState,
    request: &RequestMetadata,
    input: StartLoginInput,
) -> Result<LoginAttemptResponse, AppError> {
    validate_hex_string(&input.client_public_key, "Invalid client public key")?;
    require_own_name(app_state, &input.server_name)?;
    let pool = &app_state.db_pool;
    let normalized_email = validated_email(&input.email)?;
    let normalized_email_hash = hash_normalized_email(&normalized_email);

    let limiter = app_state.rate_limiter.as_ref();
    let session = signed_in_device(app_state, request).await?;
    let counted_for = match &session {
        Some(session) => session_key(session),
        None => request_ip_key(request),
    };
    enforce_window_limit(
        limiter,
        rate_limit::SCOPE_LOGIN_START_IP,
        &counted_for,
        login_start_limit(&app_state.config.rate_limit),
    )
    .await?;

    let server = SrpServer::default();
    let now = OffsetDateTime::now_utc();

    query("DELETE FROM login_attempt WHERE expires_at <= $1")
        .bind(now)
        .execute(pool)
        .await
        .map_err(|error| database_error(error, "Failed to prune login attempts"))?;

    let user = query_as::<_, DbLoginUserRow>(
		"SELECT id, email, name, secret_key_hint, srp_salt, srp_verifier, public_key, encrypted_private_key FROM \"user\" WHERE email = $1",
	)
	.bind(&normalized_email)
	.fetch_optional(pool)
	.await
	.map_err(|error| database_error(error, "Failed to load login account"))?;

    let salt = user
        .as_ref()
        .map(|existing| existing.srp_salt.clone())
        .unwrap_or_else(|| {
            build_fake_login_salt(&app_state.config.auth.jwt_secret, &normalized_email_hash)
        });
    let verifier = user
        .as_ref()
        .map(|existing| existing.srp_verifier.clone())
        .unwrap_or_else(|| FAKE_SRP_VERIFIER.to_string());
    let attempt_id = build_login_attempt_id(&normalized_email_hash);
    let secret = ephemeral_secret(&app_state.config.auth.jwt_secret, &attempt_id);
    let ephemeral = server.ephemeral_from(&secret, &verifier).map_err(|error| {
        tracing::error!(error = %error, "Failed to create login challenge");
        AppError::internal("Failed to create login challenge")
    })?;

    query(
		"INSERT INTO login_attempt (id, user_id, normalized_email_hash, client_public_key, server_name, expires_at) VALUES ($1, $2, $3, $4, $5, $6)",
	)
	.bind(&attempt_id)
	.bind(user.as_ref().map(|existing| existing.id.as_str()))
	.bind(&normalized_email_hash)
	.bind(&input.client_public_key)
	.bind(&input.server_name)
	.bind(now + Duration::seconds(LOGIN_ATTEMPT_TTL_SECONDS))
	.execute(pool)
	.await
	.map_err(|error| database_error(error, "Failed to create login attempt"))?;

    Ok(LoginAttemptResponse {
        attempt_id,
        salt,
        server_public_key: ephemeral.public.clone(),
        kdf_params: current_kdf_profile().into(),
    })
}

struct VerifiedLoginProof {
    user: DbLoginUserRow,
    server_proof: String,
}

enum LoginProof {
    Verified(Box<VerifiedLoginProof>),
    /// `None` when the email address belongs to no Account.
    Wrong {
        user_id: Option<String>,
    },
}

type Counted = (&'static str, String, WindowLimit);

/// Counts a proof as refused before anybody looks at it, so that many at once do not get past a limit.
/// Answers what to take back once it was right.
async fn count_as_refused(
    app_state: &AppState,
    request: &RequestMetadata,
    attempt: &DbLoginAttemptRow,
) -> Result<Vec<Counted>, AppError> {
    let config = &app_state.config.rate_limit;
    let email_hash = &attempt.normalized_email_hash;
    let address = request_ip_key(request);
    let session = signed_in_device(app_state, request).await?;
    let session = session.filter(|session| Some(&session.user_id) == attempt.user_id.as_ref());
    // Strangers and neighbours can use up the others, and must not keep a device from unlocking that is signed in.
    let counts = match session {
        Some(session) => vec![(
            rate_limit::SCOPE_LOGIN_EMAIL_IP,
            session_key(&session),
            login_email_limit(config),
        )],
        None => vec![
            (
                rate_limit::SCOPE_LOGIN_IP,
                address.clone(),
                login_ip_limit(config),
            ),
            (
                rate_limit::SCOPE_LOGIN_EMAIL_IP,
                format!("{email_hash}:{address}"),
                login_email_limit(config),
            ),
            (
                rate_limit::SCOPE_LOGIN_EMAIL,
                email_hash.clone(),
                LOGIN_EMAIL_EVERYWHERE_LIMIT,
            ),
        ],
    };
    let limiter = app_state.rate_limiter.as_ref();
    for (index, (scope, key, limit)) in counts.iter().enumerate() {
        let allowed = enforce_window_limit(limiter, scope, key, *limit).await;
        if allowed.is_err() {
            // Nobody looks at this proof, so it is not refused either.
            take_back(app_state, &counts[..index]).await?;
            allowed?;
        }
    }
    Ok(counts)
}

/// The live Session that a sign-in came with, if any.
async fn signed_in_device(
    app_state: &AppState,
    request: &RequestMetadata,
) -> Result<Option<VerifiedSession>, AppError> {
    match &request.auth_token {
        Some(token) => app_state.sessions.verify_token(token).await,
        None => Ok(None),
    }
}

/// Such a device has counters of its own.
fn session_key(session: &VerifiedSession) -> String {
    format!("session:{}", session.session_id)
}

async fn take_back(app_state: &AppState, counts: &[Counted]) -> Result<(), AppError> {
    for (scope, key, _) in counts {
        app_state.rate_limiter.take_back(scope, key).await?;
    }
    Ok(())
}

/// Without an Account it does the same work, so that nobody learns from the time whether there is one.
async fn check_login_proof(
    app_state: &AppState,
    request: &RequestMetadata,
    input: &FinishLoginInput,
) -> Result<LoginProof, AppError> {
    let pool = &app_state.db_pool;
    validate_login_attempt_id(&input.attempt_id)?;
    validate_hex_string(&input.client_public_key, "Invalid client public key")?;
    validate_hex_string(&input.client_proof, "Invalid client proof")?;
    let attempt = query_as::<_, DbLoginAttemptRow>(
		"DELETE FROM login_attempt WHERE id = $1 RETURNING id, user_id, normalized_email_hash, client_public_key, server_name, expires_at",
	)
	.bind(&input.attempt_id)
	.fetch_optional(pool)
	.await
	.map_err(|error| database_error(error, "Failed to consume login attempt"))?
	.ok_or_else(|| AppError::unauthorized("Invalid credentials"))?;

    let counted = count_as_refused(app_state, request, &attempt).await?;
    if attempt.expires_at <= OffsetDateTime::now_utc()
        || attempt.client_public_key != input.client_public_key
    {
        return Err(AppError::unauthorized("Invalid credentials"));
    }

    let user = query_as::<_, DbLoginUserRow>(
		"SELECT u.id, u.email, u.name, u.secret_key_hint, u.srp_salt, u.srp_verifier, u.public_key, u.encrypted_private_key, t.name AS team_name, t.image_key AS team_image_key FROM \"user\" u LEFT JOIN team t ON u.team_id = t.id WHERE u.id = $1 LIMIT 1",
	)
	.bind(&attempt.user_id)
	.fetch_optional(pool)
	.await
	.map_err(|error| database_error(error, "Failed to load login account"))?;
    let (salt, verifier) = match &user {
        Some(user) => (user.srp_salt.clone(), user.srp_verifier.as_str()),
        None => (
            build_fake_login_salt(
                &app_state.config.auth.jwt_secret,
                &attempt.normalized_email_hash,
            ),
            FAKE_SRP_VERIFIER.as_str(),
        ),
    };
    let secret = ephemeral_secret(&app_state.config.auth.jwt_secret, &attempt.id);
    let session = SrpServer::default().derive_session(
        &hex::encode(secret),
        &input.client_public_key,
        &salt,
        &attempt.server_name,
        verifier,
        &input.client_proof,
    );
    if user.is_some() && session.is_ok() {
        take_back(app_state, &counted).await?;
    }
    Ok(match (user, session) {
        (Some(user), Ok(session)) => LoginProof::Verified(Box::new(VerifiedLoginProof {
            user,
            server_proof: session.proof.clone(),
        })),
        (user, _) => LoginProof::Wrong {
            user_id: user.map(|user| user.id),
        },
    })
}

/// Answers the verifier that the proof fits, for `require_current_verifier` where it takes effect.
pub(crate) async fn verify_login_proof_for_user(
    app_state: &AppState,
    request: &RequestMetadata,
    expected_user_id: &str,
    input: &FinishLoginInput,
) -> Result<String, AppError> {
    match check_login_proof(app_state, request, input).await? {
        LoginProof::Verified(verified) if verified.user.id == expected_user_id => {
            Ok(verified.user.srp_verifier)
        }
        _ => Err(AppError::unauthorized("Invalid credentials")),
    }
}

pub(crate) async fn finish_login(
    app_state: &AppState,
    request: &RequestMetadata,
    input: FinishLoginInput,
) -> Result<FinishLoginResponse, AppError> {
    let pool = &app_state.db_pool;
    let verified = match check_login_proof(app_state, request, &input).await? {
        LoginProof::Verified(verified) => *verified,
        LoginProof::Wrong { user_id } => {
            record_failure(app_state, request, user_id, "sign_in_failed");
            return Err(AppError::unauthorized("Invalid credentials"));
        }
    };
    let session = app_state
        .sessions
        .create_session(
            &verified.user.id,
            &verified.user.srp_verifier,
            request,
            Some("sign_in"),
        )
        .await?;
    // It replaced the one that this tab or device had before.
    app_state.notify_sessions_ended(&verified.user.id);
    let vault_keys = load_auth_vault_keys_page(
        pool,
        app_state.object_storage.as_ref(),
        &verified.user.id,
        None,
        101,
    )
    .await?;

    Ok(FinishLoginResponse {
        token: session.token,
        session_id: session.session_id,
        expires_at: format_timestamp(session.expires_at),
        server_proof: verified.server_proof,
        user: LoginUserResponse {
            id: verified.user.id,
            email: verified.user.email,
            name: verified.user.name,
            secret_key_hint: verified.user.secret_key_hint.unwrap_or_default(),
            public_key: verified.user.public_key,
            encrypted_private_key: verified.user.encrypted_private_key,
            team_name: verified.user.team_name,
            team_avatar_url: verified
                .user
                .team_image_key
                .as_deref()
                .and_then(|key| app_state.object_storage.public_url(key)),
        },
        vault_keys,
    })
}
pub(crate) async fn load_auth_vault_keys_page(
    pool: &PgPool,
    object_storage: &dyn storage::ObjectStorage,
    user_id: &str,
    cursor: Option<(OffsetDateTime, String)>,
    limit: i64,
) -> Result<Page<AuthVaultKeyResponse>, AppError> {
    let cursor_timestamp = cursor.as_ref().map(|(timestamp, _)| *timestamp);
    let cursor_id = cursor.as_ref().map(|(_, id)| id.as_str());
    let weights = query_as::<_, PageWeight>(
        r#"WITH candidates AS (
            SELECT vk.vault_id AS id,
                   ROW_NUMBER() OVER (ORDER BY v.created_at, vk.vault_id)::bigint AS position,
                   (8192 + octet_length(vk.vault_id) + octet_length(v.name)
                    + octet_length(v.type::text) + coalesce(octet_length(v.icon), 0)
                    + coalesce(octet_length(v.image_key), 0) + octet_length(vk.encrypted_vault_key)
                    + octet_length(vk.role::text))::bigint AS estimated_bytes
            FROM vault_key vk JOIN vault v ON v.id = vk.vault_id
            WHERE vk.user_id = $1 AND stays_with(vk.user_id, vk.vault_id)
              AND ($2::timestamptz IS NULL OR (v.created_at, vk.vault_id) > ($2, $3))
            ORDER BY v.created_at, vk.vault_id LIMIT $4
        ), weighted AS (
            SELECT id, position, count(*) OVER ()::bigint AS candidate_count,
                   sum(estimated_bytes) OVER (ORDER BY position)::bigint AS cumulative_bytes
            FROM candidates
        )
        SELECT id, position, candidate_count, cumulative_bytes FROM weighted
        WHERE cumulative_bytes <= $5 OR position = 1 ORDER BY position"#,
    )
    .bind(user_id)
    .bind(cursor_timestamp)
    .bind(cursor_id)
    .bind(limit)
    .bind(PAGE_QUERY_BYTES)
    .fetch_all(pool)
    .await
    .map_err(|error| database_error(error, "Failed to size vault key page"))?;
    let Page {
        rows: vault_ids,
        has_more,
    } = page_ids(weights)?;
    let rows = query_as::<_, DbAuthVaultKeyRow>(
        "SELECT vk.vault_id, v.name AS vault_name, v.type::text AS vault_type, v.icon AS vault_icon, v.image_key AS vault_image_key, vk.encrypted_vault_key, v.key_version, vk.role::text AS role, v.created_at FROM vault_key vk INNER JOIN vault v ON v.id = vk.vault_id WHERE vk.user_id = $1 AND vk.vault_id = ANY($2) ORDER BY array_position($2::text[], vk.vault_id)",
    )
    .bind(user_id)
    .bind(&vault_ids)
    .fetch_all(pool)
    .await
    .map_err(|error| database_error(error, "Failed to load vault keys"))?;

    let rows = rows
        .into_iter()
        .map(|row| AuthVaultKeyResponse {
            vault_id: row.vault_id,
            vault_name: row.vault_name,
            vault_type: row.vault_type,
            vault_icon: row.vault_icon,
            vault_image_url: row
                .vault_image_key
                .as_deref()
                .and_then(|key| object_storage.public_url(key)),
            encrypted_vault_key: row.encrypted_vault_key,
            key_version: row.key_version,
            role: row.role,
            created_at: row.created_at,
        })
        .collect();
    Ok(Page { rows, has_more })
}
#[derive(Clone, Debug, FromRow)]
struct DbAuthVaultKeyRow {
    vault_id: String,
    vault_name: String,
    vault_type: VaultType,
    vault_icon: Option<String>,
    vault_image_key: Option<String>,
    encrypted_vault_key: String,
    key_version: i32,
    role: VaultRole,
    created_at: OffsetDateTime,
}

#[allow(dead_code)]
#[derive(Clone, Debug, FromRow)]
struct DbLoginAttemptRow {
    id: String,
    user_id: Option<String>,
    normalized_email_hash: String,
    client_public_key: String,
    server_name: String,
    expires_at: OffsetDateTime,
}

#[derive(Clone, Debug, FromRow)]
struct DbLoginUserRow {
    id: String,
    email: String,
    name: String,
    secret_key_hint: Option<String>,
    srp_salt: String,
    srp_verifier: String,
    public_key: String,
    encrypted_private_key: String,
    // The team badge the client stores in account metadata. Only the post-proof load joins
    // `team` for it: `start_login` answers an unauthenticated challenge and must keep the
    // decoy path's SELECT exactly as narrow as it already is.
    #[sqlx(default)]
    team_name: Option<String>,
    #[sqlx(default)]
    team_image_key: Option<String>,
}
