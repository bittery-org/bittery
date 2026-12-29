use regex::Regex;
use serde::Serialize;
use sqlx::{query, query_scalar, PgPool, Postgres, Transaction};
use utoipa::ToSchema;

use crate::shared::{format_timestamp, validate_token};
use crate::{
    config::ServerConfig,
    db::events::{begin_sync_event_transaction, insert_vault_audit_event, load_scoped_item_access},
    db::{
        enums::{ShareLinkAccessMode, ShareLinkStatus},
        models::*,
    },
    domains::auth::{
        enforce_window_limit,
        verification_code::{
            LockoutVerificationCodeOutcome, VerificationCodeService, VerificationPurpose,
        },
    },
    domains::sessions::service::RequestMetadata,
    domains::shares::records::{
        load_own_open_share_links, load_public_share_link_by_token, load_share_access_logs,
        load_share_links_for_item, log_share_access, log_share_refusal, open_share_link,
    },
    error::AppError,
    shared::{language::Language, rate_limit, transaction::database_error},
    AppState,
};

#[derive(Debug, Clone)]
pub struct CreateShareLinkInput {
    pub access_mode: ShareLinkAccessMode,
    pub expires_in: String,
    pub allowed_email: Option<String>,
    pub encrypted_item_data: String,
    pub encryption_iv: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ShareLinkListEntryResponse {
    pub id: String,
    pub item_id: String,
    pub status: ShareLinkStatus,
    pub access_mode: ShareLinkAccessMode,
    pub is_one_time_use: bool,
    pub access_count: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_access_count: Option<i32>,
    /// Whom an email-restricted link is for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allowed_email: Option<String>,
    pub expires_at: String,
    pub created_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_accessed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ShareLinkListResponse {
    #[schema(max_items = 100)]
    pub links: Vec<ShareLinkListEntryResponse>,
    pub base_share_url: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ShareAccessLogResponse {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accessed_by_email: Option<String>,
    pub success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failure_reason: Option<String>,
    /// Refusals for the same reason with less than an hour between them are one entry.
    pub tries: i32,
    pub accessed_at: String,
}

#[derive(Debug, Clone)]
pub struct RequestEmailVerificationInput {
    pub token: String,
    pub email: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EmailVerificationResponse {
    pub success: bool,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct VerifyEmailAndAccessInput {
    pub token: String,
    pub email: String,
    pub code: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PublicShareInfoResponse {
    pub valid: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub access_mode: ShareLinkAccessMode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_one_time_use: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sender_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PublicShareAccessResponse {
    pub encrypted_item_data: String,
    pub encryption_iv: String,
}

pub(crate) async fn list_share_links_by_item(
    pool: &PgPool,
    server_config: &ServerConfig,
    user_id: &str,
    item_id: &str,
) -> Result<ShareLinkListResponse, AppError> {
    let scoped_item = load_scoped_item_access(pool, user_id, item_id).await?;
    let Some(scoped_item) = scoped_item else {
        return Err(AppError::not_found("Item not found"));
    };

    let only_own = (!scoped_item.role.can_manage()).then_some(user_id);
    let links = load_share_links_for_item(pool, &scoped_item.item_id, only_own).await?;
    Ok(ShareLinkListResponse {
        links: list_entries(links),
        // An empty base keeps creation unavailable while history and revocation still work.
        base_share_url: if crate::domains::door::are_share_links_open(pool).await? {
            base_share_url(server_config)
        } else {
            String::new()
        },
    })
}

/// The open links that somebody made, over all Vaults they can see.
pub(crate) async fn list_own_share_links(
    pool: &PgPool,
    user_id: &str,
    cursor: Option<(time::OffsetDateTime, String)>,
    limit: i64,
) -> Result<Vec<ShareLinkListEntryResponse>, AppError> {
    let links = load_own_open_share_links(pool, user_id, cursor, limit).await?;
    Ok(list_entries(links))
}

fn list_entries(links: Vec<DbShareLinkRow>) -> Vec<ShareLinkListEntryResponse> {
    let now = time::OffsetDateTime::now_utc();
    links
        .into_iter()
        .map(|link| ShareLinkListEntryResponse {
            status: effective_status(link.status, link.expires_at, now),
            allowed_email: link.allowed_email,
            id: link.id,
            item_id: link.item_id,
            access_mode: link.access_mode,
            is_one_time_use: link.is_one_time_use,
            access_count: link.access_count,
            max_access_count: link.max_access_count,
            expires_at: format_timestamp(link.expires_at),
            created_at: format_timestamp(link.created_at),
            last_accessed_at: link.last_accessed_at.map(format_timestamp),
        })
        .collect()
}

/// Whoever sees a link may end it: its creator, and every owner or admin of the Vault.
pub(crate) async fn revoke_share_link(
    pool: &PgPool,
    user_id: &str,
    link_id: &str,
) -> Result<(), AppError> {
    let mut transaction = begin_sync_event_transaction(pool)
        .await
        .map_err(|error| database_error(error, "Failed to start share link revocation"))?;
    let vault_id = require_visible_share_link(&mut *transaction, link_id, user_id).await?;
    // A link that ended before keeps its reason.
    let ended = query("UPDATE share_link SET status = 'revoked', ended_at = now(), encrypted_item_data = NULL, encryption_iv = NULL WHERE id = $1 AND status = 'active'")
        .bind(link_id)
        .execute(&mut *transaction)
        .await
        .map_err(|error| database_error(error, "Failed to revoke share link"))?
        .rows_affected();
    if ended > 0 {
        insert_vault_audit_event(
            &mut *transaction,
            &vault_id,
            user_id,
            "share_revoked",
            "share_link",
            link_id,
            None,
        )
        .await?;
    }
    transaction
        .commit()
        .await
        .map_err(|error| database_error(error, "Failed to commit share link revocation"))?;

    Ok(())
}

pub(crate) async fn get_share_access_logs(
    pool: &PgPool,
    user_id: &str,
    link_id: &str,
    cursor: Option<(time::OffsetDateTime, String)>,
    limit: i64,
) -> Result<Vec<ShareAccessLogResponse>, AppError> {
    require_visible_share_link(pool, link_id, user_id).await?;
    let logs = load_share_access_logs(pool, link_id, cursor, limit).await?;

    Ok(logs
        .into_iter()
        .map(|log| ShareAccessLogResponse {
            id: log.id,
            accessed_by_email: log.accessed_by_email,
            success: log.success,
            failure_reason: log.failure_reason,
            tries: log.tries,
            accessed_at: format_timestamp(log.accessed_at),
        })
        .collect())
}

/// Everything that somebody does with a link without an Account counts together, for their address.
pub(crate) async fn enforce_visitor_limit(
    app_state: &AppState,
    request: &RequestMetadata,
) -> Result<(), AppError> {
    enforce_window_limit(
        app_state.rate_limiter.as_ref(),
        rate_limit::SCOPE_SHARE_LINK_IP,
        &rate_limit::address_key(request.ip_address.as_deref()),
        rate_limit::SHARE_LINK_LIMIT,
    )
    .await
}

pub(crate) async fn get_public_info(
    pool: &PgPool,
    token: &str,
) -> Result<PublicShareInfoResponse, AppError> {
    validate_public_token(token)?;
    let link = load_public_share_link_by_token(pool, token).await?;
    let Some(link) = link else {
        return Err(AppError::not_found("Share link not found or invalid"));
    };

    let status = public_status(&link);
    let open = status == ShareLinkStatus::Active;
    Ok(PublicShareInfoResponse {
        valid: open,
        reason: (!open).then(|| status.as_str().to_string()),
        access_mode: link.access_mode,
        is_one_time_use: open.then_some(link.is_one_time_use),
        expires_at: open.then(|| format_timestamp(link.expires_at)),
        sender_name: link.sender_name.filter(|_| open),
    })
}

pub(crate) async fn access_public(
    pool: &PgPool,
    token: &str,
) -> Result<PublicShareAccessResponse, AppError> {
    validate_public_token(token)?;
    let link = load_public_share_link_by_token(pool, token)
        .await?
        .filter(|link| link.access_mode == ShareLinkAccessMode::Anyone)
        .ok_or_else(|| AppError::not_found("Share link not found"))?;

    let refusal = match public_status(&link) {
        ShareLinkStatus::Active => None,
        ShareLinkStatus::Revoked => {
            Some(("Link status: revoked", "This share link has been revoked"))
        }
        ShareLinkStatus::Expired => Some(("Link expired", "This share link has expired")),
        ShareLinkStatus::Exhausted => {
            Some(("Access limit reached", "This share link has been exhausted"))
        }
    };
    if let Some((logged, message)) = refusal {
        log_share_refusal(pool, &link.id, None, logged).await?;
        return Err(AppError::bad_request(message));
    }

    let mut transaction = begin_access(pool).await?;
    let now = time::OffsetDateTime::now_utc();
    let Some(content) = open_share_link(&mut *transaction, &link.id, now).await? else {
        drop(transaction);
        log_share_refusal(pool, &link.id, None, "Access limit reached").await?;
        return Err(AppError::bad_request(
            "This share link has reached its access limit",
        ));
    };

    log_share_access(&mut *transaction, &link.id, None, None).await?;
    commit_access(transaction).await?;

    Ok(content.into())
}

/// Opening may end the link and delete its content, so it only counts together with everything around it.
async fn begin_access(pool: &PgPool) -> Result<Transaction<'_, Postgres>, AppError> {
    let begun = pool.begin().await;
    begun.map_err(|error| database_error(error, "Failed to start share link access"))
}

async fn commit_access(transaction: Transaction<'_, Postgres>) -> Result<(), AppError> {
    let committed = transaction.commit().await;
    committed.map_err(|error| database_error(error, "Failed to commit share link access"))
}

impl From<DbShareLinkContentRow> for PublicShareAccessResponse {
    fn from(content: DbShareLinkContentRow) -> Self {
        Self {
            encrypted_item_data: content.encrypted_item_data,
            encryption_iv: content.encryption_iv,
        }
    }
}

const NOT_THIS_ADDRESS: &str = "Email not authorized for this link";

pub(crate) async fn request_email_verification(
    app_state: &AppState,
    input: RequestEmailVerificationInput,
    language: Language,
) -> Result<EmailVerificationResponse, AppError> {
    let pool = &app_state.db_pool;
    validate_public_token(&input.token)?;
    validate_email(&input.email)?;
    let link = load_public_share_link_by_token(pool, &input.token)
        .await?
        .filter(|link| link.allowed_email.is_some())
        .ok_or_else(|| AppError::not_found("Share link not found"))?;

    if public_status(&link) != ShareLinkStatus::Active {
        return Err(AppError::bad_request("This share link is no longer valid"));
    }

    let normalized_email = input.email.to_ascii_lowercase();
    if link.allowed_email.as_ref() != Some(&normalized_email) {
        log_share_refusal(pool, &link.id, Some(&input.email), NOT_THIS_ADDRESS).await?;
        return Err(AppError::forbidden(
            "This email is not authorized to access this link",
        ));
    }

    VerificationCodeService::new(pool, &app_state.config)
        .issue_for_share_link(&link.id, &normalized_email, language)
        .await?;

    Ok(EmailVerificationResponse {
        success: true,
        message: "Verification code sent to your email".to_string(),
    })
}

pub(crate) async fn verify_email_and_access(
    app_state: &AppState,
    input: VerifyEmailAndAccessInput,
) -> Result<PublicShareAccessResponse, AppError> {
    let pool = &app_state.db_pool;
    validate_public_token(&input.token)?;
    validate_email(&input.email)?;
    if !VerificationCodeService::is_valid_code(&input.code) {
        return Err(AppError::bad_request(
            "Invalid or expired verification code",
        ));
    }

    let link = load_public_share_link_by_token(pool, &input.token)
        .await?
        .ok_or_else(|| AppError::not_found("Share link not found"))?;

    if public_status(&link) != ShareLinkStatus::Active {
        log_share_refusal(pool, &link.id, Some(&input.email), "Link no longer valid").await?;
        return Err(AppError::bad_request("This share link is no longer valid"));
    }

    let now = time::OffsetDateTime::now_utc();
    let normalized_email = input.email.to_ascii_lowercase();
    if link.allowed_email.as_ref() != Some(&normalized_email) {
        log_share_refusal(pool, &link.id, Some(&input.email), NOT_THIS_ADDRESS).await?;
        return Err(AppError::forbidden(
            "This email is not authorized to access this link",
        ));
    }

    let verification_codes = VerificationCodeService::new(pool, &app_state.config);
    let verification_id = match verification_codes
        .verify_with_lockout(
            VerificationPurpose::ShareEmail {
                share_link_id: &link.id,
            },
            &normalized_email,
            &input.code,
            app_state.rate_limiter.as_ref(),
        )
        .await?
    {
        LockoutVerificationCodeOutcome::Valid { verification_id } => verification_id,
        LockoutVerificationCodeOutcome::Locked { again_in }
        | LockoutVerificationCodeOutcome::LockoutTriggered { again_in } => {
            log_share_refusal(pool, &link.id, Some(&input.email), "Verification lockout").await?;
            return Err(rate_limit::rate_limited_error(again_in));
        }
        LockoutVerificationCodeOutcome::Invalid => {
            log_share_refusal(
                pool,
                &link.id,
                Some(&input.email),
                "Invalid or expired verification code",
            )
            .await?;
            return Err(AppError::bad_request(
                "Invalid or expired verification code",
            ));
        }
    };

    let mut transaction = begin_access(pool).await?;
    let opened = match open_share_link(&mut *transaction, &link.id, now).await? {
        None => Err((
            "Access limit reached",
            "This share link has reached its access limit",
        )),
        Some(content) => verification_codes
            .consume(&mut *transaction, &verification_id)
            .await?
            .then_some(content)
            .ok_or((
                "Invalid or expired verification code",
                "Invalid or expired verification code",
            )),
    };
    let content = match opened {
        Ok(content) => content,
        Err((logged, message)) => {
            transaction
                .rollback()
                .await
                .map_err(|error| database_error(error, "Failed to refuse share link access"))?;
            log_share_refusal(pool, &link.id, Some(&input.email), logged).await?;
            return Err(AppError::bad_request(message));
        }
    };
    log_share_access(&mut *transaction, &link.id, Some(&input.email), None).await?;
    commit_access(transaction).await?;

    Ok(content.into())
}

/// Answers the Vault of the link's Item. Refuses unless the User is in it and made the link or manages it.
async fn require_visible_share_link<'e>(
    executor: impl sqlx::Executor<'e, Database = Postgres>,
    link_id: &str,
    user_id: &str,
) -> Result<String, AppError> {
    query_scalar(
        "SELECT i.vault_id FROM share_link sl INNER JOIN item i ON i.id = sl.item_id INNER JOIN vault_key vk ON vk.vault_id = i.vault_id AND vk.user_id = $2 WHERE sl.id = $1 AND stays_with($2, i.vault_id) AND (sl.created_by_id = $2 OR vk.role IN ('owner', 'admin'))",
    )
    .bind(link_id)
    .bind(user_id)
    .fetch_optional(executor)
    .await
    .map_err(|error| database_error(error, "Failed to load share link"))?
    .ok_or_else(|| AppError::not_found("Share link not found"))
}

fn public_status(link: &DbPublicShareLinkRow) -> ShareLinkStatus {
    effective_status(
        link.status,
        link.expires_at,
        time::OffsetDateTime::now_utc(),
    )
}

/// An expired link counts as ended at once, although its content goes with the next clean-up.
fn effective_status(
    status: ShareLinkStatus,
    expires_at: time::OffsetDateTime,
    now: time::OffsetDateTime,
) -> ShareLinkStatus {
    if status == ShareLinkStatus::Active && expires_at <= now {
        ShareLinkStatus::Expired
    } else {
        status
    }
}

pub(crate) fn validate_create_share_input(input: &CreateShareLinkInput) -> Result<(), AppError> {
    if input.encrypted_item_data.is_empty() || input.encryption_iv.is_empty() {
        return Err(AppError::bad_request("Missing encrypted share payload"));
    }
    match (input.access_mode, &input.allowed_email) {
        (ShareLinkAccessMode::Anyone, None) => {}
        (ShareLinkAccessMode::EmailRestricted, Some(email)) => validate_email(email)?,
        _ => {
            return Err(AppError::bad_request(
                "An email-restricted link needs an address, and no other link has one",
            ));
        }
    }

    Ok(())
}

pub(crate) fn calculate_expiration(expires_in: &str) -> Result<time::OffsetDateTime, AppError> {
    let duration = match expires_in {
        "1hour" => time::Duration::hours(1),
        "1day" => time::Duration::days(1),
        "7days" => time::Duration::days(7),
        "14days" => time::Duration::days(14),
        "30days" => time::Duration::days(30),
        _ => return Err(AppError::bad_request("Invalid expiration option")),
    };

    Ok(time::OffsetDateTime::now_utc() + duration)
}

fn validate_email(email: &str) -> Result<(), AppError> {
    if email_regex().is_match(email) {
        Ok(())
    } else {
        Err(AppError::bad_request(format!(
            "Invalid email format: {email}"
        )))
    }
}

fn base_share_url(server_config: &ServerConfig) -> String {
    use crate::config::share_links::ShareLinks;
    let origin = match &server_config.share_links {
        ShareLinks::Private => &server_config.web_app_url,
        ShareLinks::Proxy { origin, .. } => origin,
        ShareLinks::Desktop(current) => {
            return current
                .read()
                .unwrap()
                .as_ref()
                .map(|origin| format!("{origin}/share/"))
                .unwrap_or_default();
        }
    };
    format!("{}/share/", origin.trim_end_matches('/'))
}

fn email_regex() -> &'static Regex {
    static EMAIL_REGEX: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    EMAIL_REGEX.get_or_init(|| {
        Regex::new(r"^[^\s@]+@[^\s@]+\.[^\s@]+$").expect("email regex should compile")
    })
}

pub(crate) mod http;
pub(crate) mod records;
/// Whoever opens a link learns only that it leads nowhere.
fn validate_public_token(token: &str) -> Result<(), AppError> {
    validate_token(token).map_err(|_| AppError::not_found("Share link not found or invalid"))
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
