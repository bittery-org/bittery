use bittery_crypto_core::normalize_email;
use sha2::{Digest, Sha256};
use sqlx::{query, query_as, query_scalar, FromRow, Postgres, Transaction};
use subtle::ConstantTimeEq;
use uuid::Uuid;

use crate::{
    db::{
        enums::TeamType,
        events::{generate_resource_id, hash_token, insert_audit_event},
    },
    http::{error::ApiError, error_code::ErrorCode},
    shared::{
        rate_limit::{account_mutation_limit, SCOPE_DELETE_ACCOUNT_USER},
        transaction::{acquire_team_authority_lock, database_error},
    },
    AppState,
};

use super::enforce_window_limit;

const PROOF_DOMAIN: &[u8] = b"bittery/account-deletion-proof/v1";
const REQUEST_DOMAIN: &[u8] = b"bittery/account-deletion-request/v1";
const ADVISORY_DOMAIN: &[u8] = b"bittery/account-deletion-advisory/v1";
const DELETE_METHOD: &[u8] = b"DELETE";
const DELETE_PATH: &[u8] = b"/api/v1/users/me";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AccountDeletionOutcome {
    Deleted,
    ConfirmationEmailMismatch,
    Blocked,
}

#[derive(Debug)]
pub(crate) struct AccountDeletionAnswer {
    pub(crate) request_id: String,
    pub(crate) outcome: AccountDeletionOutcome,
    pub(crate) replayed: bool,
}

#[derive(FromRow)]
struct RetainedOutcomeRow {
    credential_proof: Vec<u8>,
    request_fingerprint: Vec<u8>,
    outcome: String,
}

#[derive(FromRow)]
struct LiveDeletionAuthority {
    user_id: String,
    email: String,
    team_id: Option<String>,
}

pub(crate) async fn delete_server_account(
    state: &AppState,
    bearer: Option<&str>,
    request_id: &str,
    confirm_email: &str,
) -> Result<AccountDeletionAnswer, ApiError> {
    let bearer = bearer.ok_or_else(unauthorized)?;
    let request_uuid = canonical_request_id(request_id)?;
    let normalized_email = canonical_email(confirm_email)?;
    let canonical_body = serde_json::to_vec(&serde_json::json!({
        "confirmEmail": normalized_email,
    }))
    .map_err(|_| ApiError::internal())?;
    let proof = credential_proof(bearer);
    let fingerprint = request_fingerprint(&request_uuid.to_string(), &canonical_body);

    let mut transaction = state.db_pool.begin().await.map_err(|error| {
        ApiError::from(database_error(error, "Failed to begin Account deletion"))
    })?;
    lock_request_id(&mut transaction, &request_uuid).await?;

    if let Some(answer) =
        retained_answer(&mut transaction, request_uuid, &proof, &fingerprint).await?
    {
        transaction.commit().await.map_err(|error| {
            ApiError::from(database_error(error, "Failed to replay Account deletion"))
        })?;
        tracing::info!(request_id, outcome = ?answer.outcome, "Account deletion outcome replayed");
        return Ok(answer);
    }

    let authority = live_authority(&mut transaction, bearer)
        .await?
        .ok_or_else(unauthorized)?;
    enforce_window_limit(
        state.rate_limiter.as_ref(),
        SCOPE_DELETE_ACCOUNT_USER,
        &authority.user_id,
        account_mutation_limit(&state.config.rate_limit),
    )
    .await
    .map_err(ApiError::from)?;
    if let Some(team_id) = authority.team_id.as_deref() {
        acquire_team_authority_lock(
            &mut *transaction,
            team_id,
            "Failed to lock Team authority for Account deletion",
        )
        .await
        .map_err(ApiError::from)?;
    }

    let outcome = decide_outcome(&mut transaction, &authority, &normalized_email).await?;
    #[cfg(test)]
    crate::test_support::pause_account_deletion_after_decision(&request_uuid.to_string()).await;
    insert_retained(
        &mut transaction,
        request_uuid,
        &proof,
        &fingerprint,
        outcome,
    )
    .await?;

    if outcome == AccountDeletionOutcome::Deleted {
        insert_audit_event(
            &mut *transaction,
            &generate_resource_id("audit"),
            &authority.user_id,
            "account_deleted",
            "user",
            &authority.user_id,
            None,
        )
        .await
        .map_err(ApiError::from)?;
        // Finish the existing owned-Vault cascade while the Item authors still exist.
        // Deleting the User first can check those author references before the cascade.
        query("DELETE FROM vault WHERE created_by_id = $1")
            .bind(&authority.user_id)
            .execute(&mut *transaction)
            .await
            .map_err(|error| database_error(error, "Failed to delete owned Account Vaults"))?;
        query("DELETE FROM \"user\" WHERE id = $1")
            .bind(&authority.user_id)
            .execute(&mut *transaction)
            .await
            .map_err(|error| database_error(error, "Failed to delete account"))?;
    }

    #[cfg(test)]
    crate::test_support::pause_account_deletion_before_commit(&request_uuid.to_string()).await;

    transaction
        .commit()
        .await
        .map_err(|error| database_error(error, "Failed to commit Account deletion"))?;
    tracing::info!(request_id, ?outcome, "Account deletion decided");
    Ok(AccountDeletionAnswer {
        request_id: request_uuid.to_string(),
        outcome,
        replayed: false,
    })
}

fn canonical_request_id(value: &str) -> Result<Uuid, ApiError> {
    let parsed = Uuid::parse_str(value).map_err(|_| {
        ApiError::bad_request(
            ErrorCode::InvalidIdempotencyKey,
            "Idempotency-Key must be a canonical UUID v4.",
        )
    })?;
    if parsed.get_version_num() != 4 || parsed.to_string() != value {
        return Err(ApiError::bad_request(
            ErrorCode::InvalidIdempotencyKey,
            "Idempotency-Key must be a canonical UUID v4.",
        ));
    }
    Ok(parsed)
}

fn canonical_email(value: &str) -> Result<String, ApiError> {
    let normalized = normalize_email(value);
    if normalized.is_empty() || normalized.len() > 254 {
        return Err(ApiError::bad_request(
            ErrorCode::InvalidEmail,
            "Confirmation email must contain 1 to 254 UTF-8 bytes.",
        ));
    }
    Ok(normalized)
}

fn frame(hasher: &mut Sha256, value: &[u8]) {
    hasher.update((value.len() as u64).to_be_bytes());
    hasher.update(value);
}

fn credential_proof(bearer: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    frame(&mut hasher, PROOF_DOMAIN);
    frame(&mut hasher, bearer.as_bytes());
    hasher.finalize().into()
}

fn request_fingerprint(request_id: &str, body: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    for value in [
        REQUEST_DOMAIN,
        DELETE_METHOD,
        DELETE_PATH,
        request_id.as_bytes(),
        body,
    ] {
        frame(&mut hasher, value);
    }
    hasher.finalize().into()
}

async fn lock_request_id(
    transaction: &mut Transaction<'_, Postgres>,
    request_id: &Uuid,
) -> Result<(), ApiError> {
    let mut hasher = Sha256::new();
    frame(&mut hasher, ADVISORY_DOMAIN);
    frame(&mut hasher, request_id.to_string().as_bytes());
    let digest: [u8; 32] = hasher.finalize().into();
    let key = i64::from_be_bytes(digest[..8].try_into().expect("eight-byte advisory key"));
    query("SELECT pg_advisory_xact_lock($1)")
        .bind(key)
        .execute(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to lock Account deletion request"))?;
    Ok(())
}

async fn retained_answer(
    transaction: &mut Transaction<'_, Postgres>,
    request_id: Uuid,
    proof: &[u8; 32],
    fingerprint: &[u8; 32],
) -> Result<Option<AccountDeletionAnswer>, ApiError> {
    let row = query_as::<_, RetainedOutcomeRow>(
        "SELECT credential_proof, request_fingerprint, outcome FROM account_deletion_outcome WHERE request_id = $1::uuid",
    )
    .bind(request_id.to_string())
    .fetch_optional(&mut **transaction)
    .await
    .map_err(|error| database_error(error, "Failed to read Account deletion outcome"))?;
    let Some(row) = row else {
        return Ok(None);
    };
    let proof_matches = row.credential_proof.as_slice().ct_eq(proof).unwrap_u8() == 1;
    let fingerprint_matches = row.request_fingerprint.as_slice() == fingerprint;
    if !proof_matches || !fingerprint_matches {
        tracing::warn!(%request_id, proof_matches, "Account deletion request ID was reused");
        return Err(unauthorized());
    }
    Ok(Some(AccountDeletionAnswer {
        request_id: request_id.to_string(),
        outcome: decode_outcome(&row.outcome)?,
        replayed: true,
    }))
}

async fn live_authority(
    transaction: &mut Transaction<'_, Postgres>,
    bearer: &str,
) -> Result<Option<LiveDeletionAuthority>, ApiError> {
    query_as::<_, LiveDeletionAuthority>(
        r#"
        SELECT u.id AS user_id, u.email, u.team_id
        FROM session s
        JOIN "user" u ON u.id = s.user_id
        WHERE s.id = $1 AND s.expires_at > NOW()
        FOR UPDATE OF s, u
        "#,
    )
    .bind(hash_token(bearer))
    .fetch_optional(&mut **transaction)
    .await
    .map_err(|error| database_error(error, "Failed to authenticate Account deletion").into())
}

async fn decide_outcome(
    transaction: &mut Transaction<'_, Postgres>,
    authority: &LiveDeletionAuthority,
    normalized_email: &str,
) -> Result<AccountDeletionOutcome, ApiError> {
    if normalize_email(&authority.email) != normalized_email {
        return Ok(AccountDeletionOutcome::ConfirmationEmailMismatch);
    }
    if let Some(team_id) = authority.team_id.as_deref() {
        let team = query_as::<_, (String, TeamType)>(
            "SELECT owner_id, type::text FROM team WHERE id = $1",
        )
        .bind(team_id)
        .fetch_optional(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to load Team deletion authority"))?;
        if team.as_ref().is_some_and(|(owner_id, team_type)| {
            owner_id == &authority.user_id && *team_type != TeamType::Personal
        }) {
            let members =
                query_scalar::<_, i64>("SELECT COUNT(*)::bigint FROM \"user\" WHERE team_id = $1")
                    .bind(team_id)
                    .fetch_one(&mut **transaction)
                    .await
                    .map_err(|error| database_error(error, "Failed to load Team members"))?;
            let vaults =
                query_scalar::<_, i64>("SELECT COUNT(*)::bigint FROM vault WHERE team_id = $1")
                    .bind(team_id)
                    .fetch_one(&mut **transaction)
                    .await
                    .map_err(|error| database_error(error, "Failed to load Team Vaults"))?;
            if members > 1 || vaults > 0 {
                return Ok(AccountDeletionOutcome::Blocked);
            }
        }
    }
    Ok(AccountDeletionOutcome::Deleted)
}

async fn insert_retained(
    transaction: &mut Transaction<'_, Postgres>,
    request_id: Uuid,
    proof: &[u8; 32],
    fingerprint: &[u8; 32],
    outcome: AccountDeletionOutcome,
) -> Result<(), ApiError> {
    query(
        "INSERT INTO account_deletion_outcome (request_id, credential_proof, request_fingerprint, outcome) VALUES ($1::uuid, $2, $3, $4)",
    )
    .bind(request_id.to_string())
    .bind(proof.as_slice())
    .bind(fingerprint.as_slice())
    .bind(encode_outcome(outcome))
    .execute(&mut **transaction)
    .await
    .map_err(|error| database_error(error, "Failed to retain Account deletion outcome"))?;
    Ok(())
}

#[cfg(test)]
pub(crate) fn account_deletion_credential_proof_for_test(bearer: &str) -> [u8; 32] {
    credential_proof(bearer)
}

fn encode_outcome(outcome: AccountDeletionOutcome) -> &'static str {
    match outcome {
        AccountDeletionOutcome::Deleted => "deleted",
        AccountDeletionOutcome::ConfirmationEmailMismatch => "confirmationMismatch",
        AccountDeletionOutcome::Blocked => "accountDeletionBlocked",
    }
}

fn decode_outcome(value: &str) -> Result<AccountDeletionOutcome, ApiError> {
    match value {
        "deleted" => Ok(AccountDeletionOutcome::Deleted),
        "confirmationMismatch" => Ok(AccountDeletionOutcome::ConfirmationEmailMismatch),
        "accountDeletionBlocked" => Ok(AccountDeletionOutcome::Blocked),
        _ => Err(ApiError::internal()),
    }
}

fn unauthorized() -> ApiError {
    ApiError::unauthorized("A valid bearer session is required.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_deletion_hashes_pin_length_delimited_protocol_bytes() {
        assert_eq!(
            hex::encode(credential_proof("opaque-bearer")),
            "4e8c73074b955e66b81baf872bdb48838620bef7e3e0135d39b7019a5c731126"
        );
        assert_eq!(
            hex::encode(request_fingerprint(
                "018f05c4-7b6a-4a89-9237-2e612fa96c12",
                br#"{"confirmEmail":"mixed@example.com"}"#,
            )),
            "e2d685ed9134cccba54debfe572e2c64eba45de4491ea0c86c4cd94d2e1fea2f"
        );
    }

    #[test]
    fn account_deletion_accepts_only_canonical_scope_values() {
        assert_eq!(
            canonical_request_id("018f05c4-7b6a-4a89-9237-2e612fa96c12")
                .unwrap()
                .to_string(),
            "018f05c4-7b6a-4a89-9237-2e612fa96c12"
        );
        assert!(canonical_request_id("018F05C4-7B6A-4A89-9237-2E612FA96C12").is_err());
        assert!(canonical_request_id("018f05c4-7b6a-1a89-9237-2e612fa96c12").is_err());
        assert_eq!(
            canonical_email("  MIXED@ＥＸＡＭＰＬＥ.COM  ").unwrap(),
            "mixed@example.com"
        );
        assert!(canonical_email("  ").is_err());
        assert!(canonical_email(&format!("{}@x", "a".repeat(253))).is_err());
    }
}
