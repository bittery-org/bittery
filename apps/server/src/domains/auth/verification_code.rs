use rand::RngExt;
use sha2::{Digest, Sha256};
use sqlx::{query, query_as, query_scalar, PgPool, Postgres, Transaction};
use subtle::ConstantTimeEq;
use time::{Duration, OffsetDateTime};

use crate::{
    config::{Config, RateLimitConfig},
    db::events::generate_resource_id,
    db::models::DbVerificationCodeRow,
    domains::auth::{email::deliver_code, recovery_key_proof_hash},
    error::AppError,
    shared::rate_limit::{
        self, recovery_verify_lock_duration, recovery_verify_max_attempts, RateLimiter,
    },
    shared::{
        keyed_digest,
        language::Language,
        transaction::{acquire_advisory_lock, database_error},
    },
};

const VERIFICATION_CODE_TTL: Duration = Duration::minutes(15);
/// How many codes one share link gets in its life, and how long somebody waits for the next.
const CODES_PER_SHARE_LINK: i64 = 5;
const BETWEEN_SHARE_LINK_CODES: Duration = Duration::minutes(1);

/// What a code proves. It is worth nothing for another purpose, link, User or address.
#[derive(Clone, Copy)]
pub(crate) enum VerificationPurpose<'a> {
    Recovery,
    ShareEmail { share_link_id: &'a str },
    EmailChange { user_id: &'a str },
}

impl<'a> VerificationPurpose<'a> {
    pub(crate) fn slug(self) -> &'static str {
        match self {
            Self::Recovery => "recovery",
            Self::ShareEmail { .. } => "share_email",
            Self::EmailChange { .. } => "email_change",
        }
    }

    fn share_link_id(self) -> Option<&'a str> {
        match self {
            Self::ShareEmail { share_link_id } => Some(share_link_id),
            Self::Recovery | Self::EmailChange { .. } => None,
        }
    }

    fn user_id(self) -> Option<&'a str> {
        match self {
            Self::EmailChange { user_id } => Some(user_id),
            Self::Recovery | Self::ShareEmail { .. } => None,
        }
    }
}

pub(crate) struct VerificationCodeService<'a> {
    pool: &'a PgPool,
    config: &'a Config,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum VerificationCodeOutcome {
    Valid { verification_id: String },
    Invalid,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LockoutVerificationCodeOutcome {
    Valid { verification_id: String },
    Invalid,
    Locked { again_in: std::time::Duration },
    LockoutTriggered { again_in: std::time::Duration },
}

impl<'a> VerificationCodeService<'a> {
    pub(crate) fn new(pool: &'a PgPool, config: &'a Config) -> Self {
        Self { pool, config }
    }

    pub(crate) fn is_valid_code(code: &str) -> bool {
        code.len() == 6 && code.bytes().all(|byte| byte.is_ascii_digit())
    }

    /// What is stored of a code. There are so few codes that anybody finds one from a plain digest, so this one needs the
    /// secret of the Server. It belongs to one purpose, link or User, and address.
    pub(crate) fn digest(
        &self,
        purpose: VerificationPurpose<'_>,
        email: &str,
        code: &str,
    ) -> String {
        let of = purpose.share_link_id().or(purpose.user_id());
        let parts = [purpose.slug(), of.unwrap_or_default(), email, code];
        let secret = &self.config.auth.jwt_secret;
        hex::encode(keyed_digest(secret, "bittery-verification-code-v1", &parts))
    }

    /// Issuing and delivering are one step so that a caller cannot mint a code and
    /// leave the recipient without it.
    pub(crate) async fn issue_and_deliver(
        &self,
        purpose: VerificationPurpose<'_>,
        email: &str,
        language: Language,
    ) -> Result<(), AppError> {
        let mut transaction = self.begin(purpose, email).await?;
        let issued = self.issue(&mut transaction, purpose, email).await?;
        commit(transaction).await?;
        self.deliver(purpose, email, &issued, language);
        Ok(())
    }

    /// The same for a share link, which has only so many codes, one after the other.
    pub(crate) async fn issue_for_share_link(
        &self,
        share_link_id: &str,
        email: &str,
        language: Language,
    ) -> Result<(), AppError> {
        let purpose = VerificationPurpose::ShareEmail { share_link_id };
        let mut transaction = self.begin(purpose, email).await?;
        if count_codes(&mut *transaction, purpose, email).await? >= CODES_PER_SHARE_LINK {
            return Err(AppError::too_many_requests(
                "Too many verification attempts for this email. Contact the link creator.",
                None,
            ));
        }
        let now = OffsetDateTime::now_utc();
        let newest = newest_active_code(&mut *transaction, purpose, email, None).await?;
        let next_at = newest.map(|code| code.created_at + BETWEEN_SHARE_LINK_CODES);
        if let Some(next_at) = next_at.filter(|next_at| *next_at > now) {
            return Err(AppError::too_many_requests(
                "Please wait before requesting another code",
                (next_at - now).try_into().ok(),
            ));
        }
        let issued = self.issue(&mut transaction, purpose, email).await?;
        commit(transaction).await?;
        self.deliver(purpose, email, &issued, language);
        Ok(())
    }

    /// A code that nobody gets. Guessing at it looks like guessing at one that was sent.
    pub(crate) async fn issue_for_nobody(
        &self,
        purpose: VerificationPurpose<'_>,
        email: &str,
    ) -> Result<(), AppError> {
        let mut transaction = self.begin(purpose, email).await?;
        self.issue(&mut transaction, purpose, email).await?;
        commit(transaction).await
    }

    /// Two requests for a code of the same address follow each other.
    async fn begin(
        &self,
        purpose: VerificationPurpose<'_>,
        email: &str,
    ) -> Result<Transaction<'static, Postgres>, AppError> {
        const FAILED: &str = "Failed to create a verification code";
        let mut transaction = self
            .pool
            .begin()
            .await
            .map_err(|error| database_error(error, FAILED))?;
        let of = purpose.share_link_id().or(purpose.user_id());
        let key = format!("code:{}:{}:{email}", purpose.slug(), of.unwrap_or_default());
        acquire_advisory_lock(&mut *transaction, &key, FAILED).await?;
        Ok(transaction)
    }

    fn deliver(
        &self,
        purpose: VerificationPurpose<'_>,
        email: &str,
        (verification_id, code): &(String, String),
        language: Language,
    ) {
        deliver_code(
            self.config,
            &purpose,
            email,
            code,
            verification_id,
            language,
        );
    }

    async fn issue(
        &self,
        transaction: &mut Transaction<'_, Postgres>,
        purpose: VerificationPurpose<'_>,
        email: &str,
    ) -> Result<(String, String), AppError> {
        if !self.config.sends_mail() {
            return Err(AppError::bad_request("This server does not send mail"));
        }
        // Somebody who opens a share link may still use an earlier code.
        if !matches!(purpose, VerificationPurpose::ShareEmail { .. }) {
            invalidate_pending_codes(&mut **transaction, purpose, email).await?;
        }
        let code = generate_code();
        let digest = self.digest(purpose, email, &code);
        let verification_id = store_code(&mut **transaction, purpose, email, &digest).await?;
        Ok((verification_id, code))
    }

    /// On a Server without mail the proof of the Recovery Key takes the place of the code, and the same
    /// tries count for it. Nothing waits for it before it is right, so there is nothing to find once the
    /// Server sends mail.
    pub(crate) async fn verify_recovery_key(
        &self,
        email: &str,
        proof: &str,
        expected_hash: Option<&str>,
        limiter: &dyn RateLimiter,
    ) -> Result<LockoutVerificationCodeOutcome, AppError> {
        let purpose = VerificationPurpose::Recovery;
        let (scope, max_attempts, lock_duration) =
            lockout_settings(&self.config.rate_limit, purpose);
        let lockout_key = lockout_key(purpose, email);
        if let Some(again_in) = limiter.is_locked(scope, &lockout_key).await?.again_in() {
            return Ok(LockoutVerificationCodeOutcome::Locked { again_in });
        }
        let Ok(hash) = recovery_key_proof_hash(proof) else {
            return Ok(LockoutVerificationCodeOutcome::Invalid);
        };
        let is_right = |expected: &str| bool::from(expected.as_bytes().ct_eq(hash.as_bytes()));
        if !expected_hash.is_some_and(is_right) {
            let failure = limiter.record_failure(scope, &lockout_key, max_attempts, lock_duration);
            return Ok(match failure.await?.again_in() {
                Some(again_in) => LockoutVerificationCodeOutcome::LockoutTriggered { again_in },
                None => LockoutVerificationCodeOutcome::Invalid,
            });
        }
        limiter.clear(scope, &lockout_key).await?;
        let verification_id = store_code(self.pool, purpose, email, &hash).await?;
        Ok(LockoutVerificationCodeOutcome::Valid { verification_id })
    }

    /// Checks a code. It stays unused until [`Self::consume`].
    ///
    /// The try is counted before the code is compared, and taken back if it was right. So many tries at
    /// the same moment are no more than one after the other.
    pub(crate) async fn verify(
        &self,
        purpose: VerificationPurpose<'_>,
        email: &str,
        code: &str,
    ) -> Result<VerificationCodeOutcome, AppError> {
        if !Self::is_valid_code(code) {
            return Ok(VerificationCodeOutcome::Invalid);
        }
        let failed = |error| database_error(error, "Failed to count a try of a code");
        let tried: Option<String> = query_scalar("UPDATE verification_code SET attempts = attempts + 1 WHERE id = (SELECT id FROM verification_code WHERE purpose = $1 AND share_link_id IS NOT DISTINCT FROM $2 AND user_id IS NOT DISTINCT FROM $3 AND email = $4 AND expires_at > $5 AND used_at IS NULL AND attempts < max_attempts ORDER BY created_at DESC LIMIT 1) AND used_at IS NULL AND attempts < max_attempts RETURNING id")
            .bind(purpose.slug())
            .bind(purpose.share_link_id())
            .bind(purpose.user_id())
            .bind(email)
            .bind(OffsetDateTime::now_utc())
            .fetch_optional(self.pool)
            .await
            .map_err(failed)?;
        let Some(tried) = tried else {
            return Ok(VerificationCodeOutcome::Invalid);
        };
        let hash = self.digest(purpose, email, code);
        let matching = newest_active_code(self.pool, purpose, email, Some(&hash));
        let Some(matching) = matching.await? else {
            query("UPDATE verification_code SET used_at = $1 WHERE id = $2 AND attempts >= max_attempts AND used_at IS NULL")
                .bind(OffsetDateTime::now_utc())
                .bind(tried)
                .execute(self.pool)
                .await
                .map_err(failed)?;
            return Ok(VerificationCodeOutcome::Invalid);
        };
        query(
            "UPDATE verification_code SET attempts = attempts - 1 WHERE id = $1 AND attempts > 0",
        )
        .bind(tried)
        .execute(self.pool)
        .await
        .map_err(failed)?;
        Ok(VerificationCodeOutcome::Valid {
            verification_id: matching.id,
        })
    }

    pub(crate) async fn verify_with_lockout(
        &self,
        purpose: VerificationPurpose<'_>,
        email: &str,
        code: &str,
        limiter: &dyn RateLimiter,
    ) -> Result<LockoutVerificationCodeOutcome, AppError> {
        let (scope, max_attempts, lock_duration) =
            lockout_settings(&self.config.rate_limit, purpose);
        let lockout_key = lockout_key(purpose, email);

        if let Some(again_in) = limiter.is_locked(scope, &lockout_key).await?.again_in() {
            return Ok(LockoutVerificationCodeOutcome::Locked { again_in });
        }

        if !Self::is_valid_code(code) {
            return Ok(LockoutVerificationCodeOutcome::Invalid);
        }

        let newest = newest_active_code(self.pool, purpose, email, None);
        let had_active_code = newest.await?.is_some();
        let verified = self.verify(purpose, email, code).await?;
        if let VerificationCodeOutcome::Valid { verification_id } = verified {
            limiter.clear(scope, &lockout_key).await?;
            return Ok(LockoutVerificationCodeOutcome::Valid { verification_id });
        }
        if had_active_code {
            let failure = limiter.record_failure(scope, &lockout_key, max_attempts, lock_duration);
            if let Some(again_in) = failure.await?.again_in() {
                invalidate_pending_codes(self.pool, purpose, email).await?;
                return Ok(LockoutVerificationCodeOutcome::LockoutTriggered { again_in });
            }
        }
        Ok(LockoutVerificationCodeOutcome::Invalid)
    }

    /// Uses up a code that [`Self::verify`] found, if it still counts. With the transaction of the
    /// change it allows, one code allows one change.
    pub(crate) async fn consume<'e>(
        &self,
        executor: impl sqlx::Executor<'e, Database = Postgres>,
        verification_id: &str,
    ) -> Result<bool, AppError> {
        let now = OffsetDateTime::now_utc();
        let used = query("UPDATE verification_code SET used_at = $1 WHERE id = $2 AND expires_at > $1 AND used_at IS NULL")
            .bind(now)
            .bind(verification_id)
            .execute(executor)
            .await
            .map_err(|error| database_error(error, "Failed to use up a verification code"))?;
        Ok(used.rows_affected() == 1)
    }

    /// After as many of them as wrong codes the recovery is over, and the person needs a new code.
    pub(crate) async fn count_wrong_recovery_key(
        &self,
        verification_id: &str,
    ) -> Result<(), AppError> {
        query("UPDATE verification_code SET attempts = attempts + 1 WHERE id = $1 AND purpose = 'recovery' AND attempts < max_attempts")
            .bind(verification_id)
            .execute(self.pool)
            .await
            .map_err(|error| database_error(error, "Failed to count a wrong Recovery Key"))?;
        Ok(())
    }

    pub(crate) async fn consume_recovery_session(
        &self,
        transaction: &mut Transaction<'_, Postgres>,
        verification_id: &str,
    ) -> Result<bool, AppError> {
        let rows_affected = query(
            "UPDATE verification_code SET attempts = max_attempts WHERE id = $1 AND purpose = 'recovery' AND used_at IS NOT NULL AND attempts < max_attempts",
        )
        .bind(verification_id)
        .execute(transaction.as_mut())
        .await
        .map_err(|error| database_error(error, "Failed to consume recovery session"))?
        .rows_affected();

        Ok(rows_affected == 1)
    }
}

async fn commit(transaction: Transaction<'_, Postgres>) -> Result<(), AppError> {
    let committed = transaction.commit().await;
    committed.map_err(|error| database_error(error, "Failed to create a verification code"))
}

/// Keeps the digest of a code, and answers how the row is called.
async fn store_code<'e>(
    executor: impl sqlx::Executor<'e, Database = Postgres>,
    purpose: VerificationPurpose<'_>,
    email: &str,
    code_hash: &str,
) -> Result<String, AppError> {
    let verification_id = generate_resource_id("verification");
    query("INSERT INTO verification_code (id, purpose, share_link_id, user_id, email, code_hash, expires_at) VALUES ($1, $2, $3, $4, $5, $6, $7)")
        .bind(&verification_id)
        .bind(purpose.slug())
        .bind(purpose.share_link_id())
        .bind(purpose.user_id())
        .bind(email)
        .bind(code_hash)
        .bind(OffsetDateTime::now_utc() + VERIFICATION_CODE_TTL)
        .execute(executor)
        .await
        .map_err(|error| database_error(error, "Failed to create a verification code"))?;
    Ok(verification_id)
}

/// The newest code that can still be used, or the newest one with this hash.
async fn newest_active_code<'e>(
    executor: impl sqlx::Executor<'e, Database = Postgres>,
    purpose: VerificationPurpose<'_>,
    email: &str,
    code_hash: Option<&str>,
) -> Result<Option<DbVerificationCodeRow>, AppError> {
    query_as("SELECT id, email, created_at FROM verification_code WHERE purpose = $1 AND share_link_id IS NOT DISTINCT FROM $2 AND user_id IS NOT DISTINCT FROM $3 AND email = $4 AND ($5::text IS NULL OR code_hash = $5) AND expires_at > $6 AND used_at IS NULL ORDER BY created_at DESC LIMIT 1")
        .bind(purpose.slug())
        .bind(purpose.share_link_id())
        .bind(purpose.user_id())
        .bind(email)
        .bind(code_hash)
        .bind(OffsetDateTime::now_utc())
        .fetch_optional(executor)
        .await
        .map_err(|error| database_error(error, "Failed to load a verification code"))
}

/// How many codes were ever made for this purpose and address.
async fn count_codes<'e>(
    executor: impl sqlx::Executor<'e, Database = Postgres>,
    purpose: VerificationPurpose<'_>,
    email: &str,
) -> Result<i64, AppError> {
    query_scalar("SELECT COUNT(*) FROM verification_code WHERE purpose = $1 AND share_link_id IS NOT DISTINCT FROM $2 AND user_id IS NOT DISTINCT FROM $3 AND email = $4")
        .bind(purpose.slug())
        .bind(purpose.share_link_id())
        .bind(purpose.user_id())
        .bind(email)
        .fetch_one(executor)
        .await
        .map_err(|error| database_error(error, "Failed to count verification codes"))
}

async fn invalidate_pending_codes<'e>(
    executor: impl sqlx::Executor<'e, Database = Postgres>,
    purpose: VerificationPurpose<'_>,
    email: &str,
) -> Result<(), AppError> {
    query("UPDATE verification_code SET used_at = $1 WHERE purpose = $2 AND share_link_id IS NOT DISTINCT FROM $3 AND user_id IS NOT DISTINCT FROM $4 AND email = $5 AND used_at IS NULL")
        .bind(OffsetDateTime::now_utc())
        .bind(purpose.slug())
        .bind(purpose.share_link_id())
        .bind(purpose.user_id())
        .bind(email)
        .execute(executor)
        .await
        .map_err(|error| database_error(error, "Failed to invalidate verification codes"))?;
    Ok(())
}

fn generate_code() -> String {
    rand::rng().random_range(100000..=999999).to_string()
}

fn lockout_key(purpose: VerificationPurpose<'_>, email: &str) -> String {
    let scope = purpose.share_link_id().or(purpose.user_id());
    let key = scope.map_or_else(|| email.to_owned(), |scope| format!("{scope}:{email}"));
    hex::encode(Sha256::digest(key.as_bytes()))
}

fn lockout_settings(
    config: &RateLimitConfig,
    purpose: VerificationPurpose<'_>,
) -> (&'static str, i64, std::time::Duration) {
    match purpose {
        VerificationPurpose::Recovery => (
            rate_limit::SCOPE_RECOVERY_VERIFY,
            recovery_verify_max_attempts(config),
            recovery_verify_lock_duration(config),
        ),
        VerificationPurpose::ShareEmail { .. } => (
            rate_limit::SCOPE_SHARE_EMAIL_VERIFY,
            rate_limit::share_email_verify_max_attempts(config),
            rate_limit::share_email_verify_lock_duration(config),
        ),
        VerificationPurpose::EmailChange { .. } => (
            rate_limit::SCOPE_EMAIL_CHANGE_VERIFY,
            recovery_verify_max_attempts(config),
            recovery_verify_lock_duration(config),
        ),
    }
}

#[cfg(test)]
#[path = "verification_code_tests.rs"]
mod tests;
