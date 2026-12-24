use regex::Regex;
use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar, PgPool, Postgres};

use crate::{
    config::{format_timestamp, ServerConfig},
    db::events::{
        begin_sync_event_transaction, generate_resource_id, insert_audit_event,
        load_scoped_item_access,
    },
    db::{
        enums::{ShareLinkAccessMode, ShareLinkStatus},
        models::*,
    },
    domains::auth::verification_code::{
        LockoutVerificationCodeOutcome, VerificationCodeService, VerificationPurpose,
    },
    domains::shares::records::{
        load_allowed_emails_for_links, load_own_open_share_links, load_public_share_link_by_token,
        load_share_access_logs, load_share_links_for_item, log_share_access, open_share_link,
    },
    error::AppError,
    shapes::{
        allowed_email_shape, email_verification_shape, public_share_access_shape,
        public_share_info_shape, share_access_log_shape, share_link_list_entry_shape,
        share_link_list_shape,
    },
    shared::{language::Language, rate_limit, transaction::database_error},
    AppState,
};

const MAX_VERIFICATION_CODES_PER_EMAIL: i64 = 5;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct ItemIdInput {
    pub item_id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct LinkIdInput {
    pub link_id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct CreateShareLinkInput {
    pub access_mode: ShareLinkAccessMode,
    pub expires_in: String,
    pub allowed_emails: Option<Vec<String>>,
    pub encrypted_item_data: String,
    pub encryption_iv: String,
    pub encrypted_share_key: String,
    pub share_key_iv: String,
}

allowed_email_shape!(service_struct {
    #[derive(Debug, Clone, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct ShareAllowedEmailSummary
});

share_link_list_entry_shape!(service_struct {
    #[derive(Debug, Clone, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct ShareLinkListEntry
}, email = ShareAllowedEmailSummary);

share_link_list_shape!(service_struct {
    #[derive(Debug, Clone, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct ShareLinkListResponse
}, link = ShareLinkListEntry);

share_access_log_shape!(service_struct {
    #[derive(Debug, Clone, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct ShareAccessLogResponse
});

#[derive(Debug, Clone, Serialize)]
pub struct SuccessResponse {
    pub success: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct PublicTokenInput {
    pub token: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct RequestEmailVerificationInput {
    pub token: String,
    pub email: String,
}

email_verification_shape!(service_struct {
    #[derive(Debug, Clone, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct RequestEmailVerificationResponse
});

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct VerifyEmailAndAccessInput {
    pub token: String,
    pub email: String,
    pub code: String,
}

public_share_info_shape!(service_struct {
    #[derive(Debug, Clone, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct PublicShareInfoResponse
});

public_share_access_shape!(service_struct {
    #[derive(Debug, Clone, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct PublicShareAccessResponse
});

struct PublicShareLinkDetails {
    link: DbPublicShareLinkRow,
    allowed_emails: Vec<DbShareLinkAllowedEmailRow>,
}

pub(crate) async fn list_share_links_by_item(
    pool: &PgPool,
    server_config: &ServerConfig,
    user_id: &str,
    input: ItemIdInput,
) -> Result<ShareLinkListResponse, AppError> {
    let scoped_item = load_scoped_item_access(pool, user_id, &input.item_id).await?;
    let Some(scoped_item) = scoped_item else {
        return Err(AppError::not_found("Item not found"));
    };

    let links = load_share_links_for_item(pool, &scoped_item.item_id).await?;
    let visible_links = if scoped_item.role.can_manage() {
        links
    } else {
        links
            .into_iter()
            .filter(|link| link.created_by_id == user_id)
            .collect()
    };
    Ok(ShareLinkListResponse {
        links: list_entries(pool, visible_links).await?,
        base_share_url: base_share_url(server_config),
    })
}

/// The open links that somebody made, over all Vaults they can see.
pub(crate) async fn list_own_share_links(
    pool: &PgPool,
    user_id: &str,
    cursor: Option<(time::OffsetDateTime, String)>,
    limit: i64,
) -> Result<Vec<ShareLinkListEntry>, AppError> {
    let links = load_own_open_share_links(pool, user_id, cursor, limit).await?;
    list_entries(pool, links).await
}

async fn list_entries(
    pool: &PgPool,
    links: Vec<DbShareLinkRow>,
) -> Result<Vec<ShareLinkListEntry>, AppError> {
    let link_ids: Vec<String> = links.iter().map(|link| link.id.clone()).collect();
    let mut allowed_emails_by_link = load_allowed_emails_for_links(pool, &link_ids).await?;
    let now = time::OffsetDateTime::now_utc();
    Ok(links
        .into_iter()
        .map(|link| ShareLinkListEntry {
            status: effective_status(link.status, link.expires_at, now),
            allowed_emails: allowed_emails_by_link
                .remove(&link.id)
                .unwrap_or_default()
                .into_iter()
                .map(|email| ShareAllowedEmailSummary {
                    email: email.email,
                    verified: email.verified,
                })
                .collect(),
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
        .collect())
}

/// Whoever sees a link may end it: its creator, and every owner or admin of the Vault.
pub(crate) async fn revoke_share_link(
    pool: &PgPool,
    user_id: &str,
    input: LinkIdInput,
) -> Result<SuccessResponse, AppError> {
    let mut transaction = begin_sync_event_transaction(pool)
        .await
        .map_err(|error| database_error(error, "Failed to start share link revocation"))?;
    require_visible_share_link(&mut *transaction, &input.link_id, user_id).await?;
    // A link that ended before keeps its reason.
    let ended = query("UPDATE share_link SET status = 'revoked', ended_at = now(), encrypted_item_data = NULL, encryption_iv = NULL, encrypted_share_key = NULL, share_key_iv = NULL WHERE id = $1 AND status = 'active'")
        .bind(&input.link_id)
        .execute(&mut *transaction)
        .await
        .map_err(|error| database_error(error, "Failed to revoke share link"))?
        .rows_affected();
    if ended > 0 {
        insert_audit_event(
            &mut *transaction,
            &generate_resource_id("audit"),
            user_id,
            "share_revoked",
            "share_link",
            &input.link_id,
            None,
        )
        .await?;
    }
    transaction
        .commit()
        .await
        .map_err(|error| database_error(error, "Failed to commit share link revocation"))?;

    Ok(SuccessResponse { success: true })
}

pub(crate) async fn get_share_access_logs(
    pool: &PgPool,
    user_id: &str,
    input: LinkIdInput,
    cursor: Option<(time::OffsetDateTime, String)>,
    limit: i64,
) -> Result<Vec<ShareAccessLogResponse>, AppError> {
    require_visible_share_link(pool, &input.link_id, user_id).await?;
    let logs = load_share_access_logs(pool, &input.link_id, cursor, limit).await?;

    Ok(logs
        .into_iter()
        .map(|log| ShareAccessLogResponse {
            id: log.id,
            accessed_by_email: log.accessed_by_email,
            ip_address: log.ip_address,
            user_agent: log.user_agent,
            success: log.success,
            failure_reason: log.failure_reason,
            accessed_at: format_timestamp(log.accessed_at),
        })
        .collect())
}

pub(crate) async fn get_public_info(
    pool: &PgPool,
    input: PublicTokenInput,
) -> Result<PublicShareInfoResponse, AppError> {
    validate_public_token(&input.token)?;
    let link = load_public_share_link_by_token(pool, &input.token).await?;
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
    input: PublicTokenInput,
) -> Result<PublicShareAccessResponse, AppError> {
    validate_public_token(&input.token)?;
    let link = load_public_share_link_by_token(pool, &input.token)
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
        log_share_access(pool, &link.id, None, false, Some(logged)).await?;
        return Err(AppError::bad_request(message));
    }

    let Some(content) = open_share_link(pool, &link.id, time::OffsetDateTime::now_utc()).await?
    else {
        log_share_access(pool, &link.id, None, false, Some("Access limit reached")).await?;
        return Err(AppError::bad_request(
            "This share link has reached its access limit",
        ));
    };

    log_share_access(pool, &link.id, None, true, None).await?;

    Ok(content.into())
}

impl From<DbShareLinkContentRow> for PublicShareAccessResponse {
    fn from(content: DbShareLinkContentRow) -> Self {
        Self {
            encrypted_item_data: content.encrypted_item_data,
            encryption_iv: content.encryption_iv,
            encrypted_share_key: content.encrypted_share_key,
            share_key_iv: content.share_key_iv,
        }
    }
}

pub(crate) async fn request_email_verification(
    app_state: &AppState,
    input: RequestEmailVerificationInput,
    language: Language,
) -> Result<RequestEmailVerificationResponse, AppError> {
    let pool = &app_state.db_pool;
    validate_public_token(&input.token)?;
    validate_email(&input.email)?;
    let details = load_public_share_link_details_by_token(
        pool,
        &input.token,
        Some(ShareLinkAccessMode::EmailRestricted),
    )
    .await?;
    let Some(details) = details else {
        return Err(AppError::not_found("Share link not found"));
    };

    if public_status(&details.link) != ShareLinkStatus::Active {
        return Err(AppError::bad_request("This share link is no longer valid"));
    }

    let now = time::OffsetDateTime::now_utc();
    let normalized_email = input.email.to_ascii_lowercase();
    let is_allowed = details
        .allowed_emails
        .iter()
        .any(|entry| entry.email.to_ascii_lowercase() == normalized_email);
    if !is_allowed {
        return Err(AppError::forbidden(
            "This email is not authorized to access this link",
        ));
    }

    let codes = VerificationCodeService::new(pool, &app_state.config);
    let purpose = VerificationPurpose::ShareEmail {
        share_link_id: &details.link.id,
    };
    if codes.count_codes(purpose, &normalized_email).await? >= MAX_VERIFICATION_CODES_PER_EMAIL {
        return Err(AppError::too_many_requests(
            "Too many verification attempts for this email. Contact the link creator.",
        ));
    }
    if codes
        .newest_active_code(purpose, &normalized_email, None)
        .await?
        .is_some_and(|code| now - code.created_at < time::Duration::minutes(1))
    {
        return Err(AppError::too_many_requests(
            "Please wait before requesting another code",
        ));
    }
    codes
        .issue_and_deliver(purpose, &normalized_email, language)
        .await?;

    Ok(RequestEmailVerificationResponse {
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

    let details = load_public_share_link_details_by_token(pool, &input.token, None).await?;
    let Some(details) = details else {
        return Err(AppError::not_found("Share link not found"));
    };

    if public_status(&details.link) != ShareLinkStatus::Active {
        log_share_access(
            pool,
            &details.link.id,
            Some(&input.email),
            false,
            Some("Link no longer valid"),
        )
        .await?;
        return Err(AppError::bad_request("This share link is no longer valid"));
    }

    let now = time::OffsetDateTime::now_utc();
    let normalized_email = input.email.to_ascii_lowercase();
    let is_still_allowed = details
        .allowed_emails
        .iter()
        .any(|entry| entry.email.to_ascii_lowercase() == normalized_email);
    if !is_still_allowed {
        log_share_access(
            pool,
            &details.link.id,
            Some(&input.email),
            false,
            Some("Email no longer authorized for this link"),
        )
        .await?;
        return Err(AppError::forbidden(
            "This email is not authorized to access this link",
        ));
    }

    let verification_codes = VerificationCodeService::new(pool, &app_state.config);
    let verification_id = match verification_codes
        .verify_with_lockout(
            VerificationPurpose::ShareEmail {
                share_link_id: &details.link.id,
            },
            &normalized_email,
            &input.code,
            app_state.rate_limiter.as_ref(),
        )
        .await?
    {
        LockoutVerificationCodeOutcome::Valid { verification_id } => verification_id,
        LockoutVerificationCodeOutcome::Exhausted => {
            log_share_access(
                pool,
                &details.link.id,
                Some(&input.email),
                false,
                Some("Max verification attempts exceeded"),
            )
            .await?;
            return Err(AppError::too_many_requests(
                "Maximum verification attempts exceeded. Please request a new code.",
            ));
        }
        LockoutVerificationCodeOutcome::Locked
        | LockoutVerificationCodeOutcome::LockoutTriggered => {
            log_share_access(
                pool,
                &details.link.id,
                Some(&input.email),
                false,
                Some("Verification lockout"),
            )
            .await?;
            return Err(rate_limit::rate_limited_error());
        }
        LockoutVerificationCodeOutcome::Invalid => {
            log_share_access(
                pool,
                &details.link.id,
                Some(&input.email),
                false,
                Some("Invalid or expired verification code"),
            )
            .await?;
            return Err(AppError::bad_request(
                "Invalid or expired verification code",
            ));
        }
    };

    // Opening may end the link and delete its content, so it only counts together with the code.
    let mut transaction = pool
        .begin()
        .await
        .map_err(|error| database_error(error, "Failed to start share link access"))?;
    let opened = match open_share_link(&mut *transaction, &details.link.id, now).await? {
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
            log_share_access(
                pool,
                &details.link.id,
                Some(&input.email),
                false,
                Some(logged),
            )
            .await?;
            return Err(AppError::bad_request(message));
        }
    };
    query(
		"UPDATE share_link_allowed_email SET verified = true, verified_at = $1 WHERE share_link_id = $2 AND lower(email) = lower($3)",
	)
	.bind(now)
	.bind(&details.link.id)
	.bind(&normalized_email)
	.execute(&mut *transaction)
	.await
	.map_err(|error| database_error(error, "Failed to mark allowed email as verified"))?;
    transaction
        .commit()
        .await
        .map_err(|error| database_error(error, "Failed to commit share link access"))?;

    log_share_access(pool, &details.link.id, Some(&input.email), true, None).await?;

    Ok(content.into())
}

/// Refuses unless the User is in the Vault of the link's Item and made the link or manages the Vault.
async fn require_visible_share_link<'e>(
    executor: impl sqlx::Executor<'e, Database = Postgres>,
    link_id: &str,
    user_id: &str,
) -> Result<(), AppError> {
    let visible = query_scalar::<_, bool>(
        "SELECT EXISTS (SELECT 1 FROM share_link sl INNER JOIN item i ON i.id = sl.item_id INNER JOIN vault_key vk ON vk.vault_id = i.vault_id AND vk.user_id = $2 WHERE sl.id = $1 AND (sl.created_by_id = $2 OR vk.role IN ('owner', 'admin')))",
    )
    .bind(link_id)
    .bind(user_id)
    .fetch_one(executor)
    .await
    .map_err(|error| database_error(error, "Failed to load share link"))?;
    if visible {
        Ok(())
    } else {
        Err(AppError::not_found("Share link not found"))
    }
}

async fn load_public_share_link_details_by_token(
    pool: &PgPool,
    token: &str,
    required_access_mode: Option<ShareLinkAccessMode>,
) -> Result<Option<PublicShareLinkDetails>, AppError> {
    let link = load_public_share_link_by_token(pool, token)
        .await?
        .filter(|link| required_access_mode.is_none_or(|mode| link.access_mode == mode));
    let Some(link) = link else {
        return Ok(None);
    };
    let allowed_emails = query_as::<_, DbShareLinkAllowedEmailRow>(
		"SELECT id, share_link_id, email, verified, verified_at, created_at FROM share_link_allowed_email WHERE share_link_id = $1 ORDER BY created_at ASC",
	)
	.bind(&link.id)
	.fetch_all(pool)
	.await
	.map_err(|error| database_error(error, "Failed to load public share link allowed emails"))?;

    Ok(Some(PublicShareLinkDetails {
        link,
        allowed_emails,
    }))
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
    if input.encrypted_item_data.is_empty()
        || input.encryption_iv.is_empty()
        || input.encrypted_share_key.is_empty()
        || input.share_key_iv.is_empty()
    {
        return Err(AppError::bad_request("Missing encrypted share payload"));
    }
    if input.access_mode == ShareLinkAccessMode::EmailRestricted {
        let Some(allowed_emails) = input.allowed_emails.as_ref() else {
            return Err(AppError::bad_request(
                "At least one email address is required for email-restricted sharing",
            ));
        };
        if allowed_emails.is_empty() {
            return Err(AppError::bad_request(
                "At least one email address is required for email-restricted sharing",
            ));
        }
        if allowed_emails.len() > 100 {
            return Err(AppError::bad_request("Too many allowed emails"));
        }
        for email in allowed_emails {
            validate_email(email)?;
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

fn validate_public_token(token: &str) -> Result<(), AppError> {
    if token.len() != 32
        || !token
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
    {
        return Err(AppError::not_found("Share link not found or invalid"));
    }
    Ok(())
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
    format!("{}/share/", server_config.web_app_url.trim_end_matches('/'))
}

fn email_regex() -> &'static Regex {
    static EMAIL_REGEX: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    EMAIL_REGEX.get_or_init(|| {
        Regex::new(r"^[^\s@]+@[^\s@]+\.[^\s@]+$").expect("email regex should compile")
    })
}

pub(crate) mod http;
pub(crate) mod records;
pub(crate) mod shape;
#[cfg(test)]
#[path = "tests.rs"]
mod tests;
