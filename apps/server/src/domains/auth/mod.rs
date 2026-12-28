#[cfg(test)]
use bittery_crypto_core::normalize_email;
use bittery_crypto_core::{is_current_kdf_profile, KdfProfile};
use jsonwebtoken::{encode, Algorithm, EncodingKey, Header};
use serde::Serialize;
use sha2::{Digest, Sha256};
use time::OffsetDateTime;
use utoipa::ToSchema;

use crate::{
    db::enums::{TeamRole, TeamType, VaultRole, VaultType},
    db::pages::Page,
    domains::sessions::service::RequestMetadata,
    error::AppError,
    shared::{
        rate_limit::{self, rate_limited_error, RateLimiter, WindowLimit},
        validate_resource_id,
    },
    AppState,
};

const JWT_ISSUER: &str = "bittery";

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RegistrationStatusResponse {
    /// True until the first person has signed up.
    pub allow_public_signup: bool,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EmailCheckResponse {
    pub exists: bool,
    pub secret_key_hint: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MeResponse {
    pub id: String,
    pub email: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub team_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub team_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub team_type: Option<TeamType>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub team_avatar_url: Option<String>,
    pub role: TeamRole,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secret_key_hint: Option<String>,
    pub public_key: String,
    pub encrypted_private_key: String,
    pub has_recovery_key: bool,
    pub password_changed_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recovery_key_created_at: Option<String>,
    /// When the person last showed that they have their Emergency Kit, unless a key on it
    /// changed since.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kit_checked_at: Option<String>,
    pub created_at: String,
}

/// The verifier has to come from the one profile that `startLogin` names. With a second one, the answer for an
/// address without an Account would need one of the two as well.
fn require_current_kdf(profile: &KdfProfile) -> Result<(), AppError> {
    let is_current = is_current_kdf_profile(profile);
    is_current
        .then_some(())
        .ok_or_else(|| AppError::bad_request("Invalid KDF parameters"))
}

/// A client says which Server it means, and its sign-in proof holds for that one alone. So a Server that somebody
/// was lured to cannot sign in here with what it gets.
fn require_own_name(app_state: &AppState, name: &str) -> Result<(), AppError> {
    let is_own = app_state.config.server.is_called(name);
    is_own.then_some(()).ok_or_else(AppError::another_server)
}

#[derive(Debug, Clone)]
pub struct SignupInput {
    pub server_name: String,
    pub invitation_token: Option<String>,
    pub user_id: String,
    pub vault_id: String,
    pub email: String,
    pub name: String,
    pub vault_name: String,
    pub secret_key_hint: String,
    pub srp_salt: String,
    pub srp_verifier: String,
    pub public_key: String,
    pub encrypted_private_key: String,
    pub encrypted_master_key: String,
    pub recovery_key_hint: String,
    pub recovery_key_proof: String,
    pub encrypted_vault_key: String,
    pub kdf_params: KdfProfile,
}

#[derive(Debug, Clone)]
pub struct AuthVaultKeyResponse {
    pub vault_id: String,
    pub vault_name: String,
    pub vault_type: VaultType,
    pub vault_icon: Option<String>,
    pub vault_image_url: Option<String>,
    pub encrypted_vault_key: String,
    pub key_version: i32,
    pub role: VaultRole,
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Clone)]
pub struct StartLoginInput {
    pub email: String,
    pub server_name: String,
    pub client_public_key: String,
}

#[derive(Debug, Clone)]
pub struct FinishLoginInput {
    pub attempt_id: String,
    pub client_public_key: String,
    pub client_proof: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct KdfParamsResponse {
    pub schema_version: u32,
    pub algorithm: String,
    pub memory_kib: u32,
    pub iterations: u32,
    pub parallelism: u32,
}

impl From<KdfProfile> for KdfParamsResponse {
    fn from(profile: KdfProfile) -> Self {
        Self {
            schema_version: profile.schema_version,
            algorithm: profile.algorithm,
            memory_kib: profile.memory_kib,
            iterations: profile.iterations,
            parallelism: profile.parallelism,
        }
    }
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LoginAttemptResponse {
    pub attempt_id: String,
    pub salt: String,
    pub server_public_key: String,
    pub kdf_params: KdfParamsResponse,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LoginUserResponse {
    pub id: String,
    pub email: String,
    pub name: String,
    pub secret_key_hint: String,
    pub public_key: String,
    pub encrypted_private_key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub team_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub team_avatar_url: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct FinishLoginResponse {
    pub token: String,
    pub session_id: String,
    pub expires_at: String,
    pub server_proof: String,
    pub user: LoginUserResponse,
    pub vault_keys: Page<AuthVaultKeyResponse>,
}

#[derive(Debug, Clone)]
pub struct VerifyRecoveryCodeInput {
    pub email: String,
    pub code: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct VerifyRecoveryResponse {
    pub success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recovery_token: Option<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RecoveryVaultKeyResponse {
    pub vault_id: String,
    #[schema(max_length = 2048)]
    pub encrypted_vault_key: String,
    pub created_by_id: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RecoveryDataResponse {
    pub user_id: String,
    pub encrypted_master_key: String,
    pub encrypted_private_key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secret_key_hint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recovery_key_hint: Option<String>,
    #[schema(max_items = 500)]
    pub vault_keys: Vec<RecoveryVaultKeyResponse>,
}

#[derive(Debug, Clone)]
pub struct EncryptedVaultKeyInput {
    pub vault_id: String,
    pub encrypted_vault_key: String,
    pub vault_key_version: i32,
}

#[derive(Debug, Clone)]
pub struct ResetPasswordInput {
    pub recovery_token: String,
    pub srp_salt: String,
    pub srp_verifier: String,
    pub encrypted_private_key: String,
    pub encrypted_master_key: String,
    pub recovery_key_hint: String,
    pub recovery_key_proof: String,
    pub current_recovery_key_proof: String,
    pub secret_key_hint: String,
    pub encrypted_vault_keys: Vec<EncryptedVaultKeyInput>,
    pub kdf_params: KdfProfile,
}

#[derive(Debug, Clone)]
pub struct UpdateEmailInput {
    pub new_email: String,
    pub code: Option<String>,
    pub credentials: CredentialsInput,
}

/// Everything that the master password, the Secret Key and the email address of a User seal together.
#[derive(Debug, Clone)]
pub struct CredentialsInput {
    pub srp_salt: String,
    pub srp_verifier: String,
    pub encrypted_private_key: String,
    pub encrypted_vault_keys: Vec<EncryptedVaultKeyInput>,
    pub kdf_params: KdfProfile,
}

#[derive(Debug, Clone)]
pub struct StoreRecoveryKeyInput {
    pub encrypted_master_key: String,
    pub recovery_key_hint: String,
    pub recovery_key_proof: String,
}

use crate::db::events::hash_token;

mod account_deletion;
mod credentials;
mod devices;
pub(crate) mod email;
pub(crate) mod http;
mod login;
mod recovery;
mod registration;
mod request_context;
pub(crate) mod sign_in_log;
pub(crate) mod verification_code;

pub(crate) use account_deletion::{delete_server_account, AccountDeletionOutcome};
#[cfg(test)]
use credentials::validate_encrypted_vault_keys;
pub(crate) use credentials::{
    change_name, change_password, record_kit_check, regenerate_secret_key,
    request_email_change_code, store_recovery_key, update_email,
};
pub(crate) use devices::{
    do_refresh_session, end_session, get_me, list_devices, rename_device, revoke_device,
};
#[cfg(test)]
use login::validate_login_attempt_id;
pub(crate) use login::{
    finish_login, load_auth_vault_keys_page, start_login, verify_login_proof_for_user,
};
pub(crate) use recovery::{
    get_recovery_data, request_recovery_verification, reset_password, verify_recovery_code,
};
#[cfg(test)]
use registration::deterministic_fake_hint;
pub(crate) use registration::{check_email, registration_status, signup};
pub(crate) use request_context::client_ip_address;
#[cfg(test)]
use request_context::{header_value, parse_bearer_token};
pub use request_context::{request_context_middleware, RequestTurns};

fn request_ip_key(request: &RequestMetadata) -> String {
    rate_limit::address_key(request.ip_address.as_deref())
}

pub(crate) async fn enforce_window_limit(
    limiter: &dyn RateLimiter,
    scope: &str,
    key: &str,
    limit: WindowLimit,
) -> Result<(), AppError> {
    let outcome = limiter.check_and_increment(scope, key, limit.max, limit.window);
    match outcome.await?.again_in() {
        Some(again_in) => Err(rate_limited_error(again_in)),
        None => Ok(()),
    }
}

fn hash_normalized_email(normalized_email: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(normalized_email.as_bytes());
    hex::encode(hasher.finalize())
}

fn encode_hs256_token(
    claims: &impl Serialize,
    jwt_secret: &str,
    error_message: &'static str,
) -> Result<String, AppError> {
    EncodingKey::from_secret(jwt_secret.as_bytes())
        .and_then(|key| encode(&Header::new(Algorithm::HS256), claims, &key))
        .map_err(|error| {
            tracing::error!(error = %error, "{error_message}");
            AppError::internal(error_message)
        })
}

/// The largest number that a sign-in or a verifier can have, in the group of 4096 bits.
const HEX_MAX_CHARS: usize = 1024;

fn validate_hex_string(value: &str, message: &str) -> Result<(), AppError> {
    if value.is_empty()
        || value.len() > HEX_MAX_CHARS
        || !value.len().is_multiple_of(2)
        || !value.chars().all(|character| character.is_ascii_hexdigit())
    {
        return Err(AppError::bad_request(message));
    }
    Ok(())
}

/// The keys of a person are a few kilobytes long, and a hint is the start of one. Others load some of them.
fn validate_own_keys(keys: &[&str], hints: &[&str]) -> Result<(), AppError> {
    if keys.iter().any(|key| key.len() > 1024) || hints.iter().any(|hint| hint.len() > 64) {
        return Err(AppError::bad_request("A key or a hint is too long"));
    }
    Ok(())
}

/// What the Server keeps of the value that a Recovery Key gives.
fn recovery_key_proof_hash(proof: &str) -> Result<String, AppError> {
    if proof.len() != 64 {
        return Err(AppError::bad_request("Invalid Recovery Key proof"));
    }
    validate_hex_string(proof, "Invalid Recovery Key proof")?;
    Ok(hash_token(proof))
}

/// The name of a person, without the space around it. Others read it, also on the page of a share link.
fn validated_name(value: &str) -> Result<&str, AppError> {
    let name = value.trim();
    if (1..=100).contains(&name.chars().count()) && !name.chars().any(char::is_control) {
        Ok(name)
    } else {
        Err(AppError::bad_request(
            "A name has 1 to 100 characters and no control characters",
        ))
    }
}

#[cfg(test)]
mod account_page_tests;
#[cfg(test)]
mod email_change_tests;
#[cfg(test)]
mod locked_account_tests;
#[cfg(test)]
mod mail_tests;
#[cfg(test)]
#[path = "tests.rs"]
mod tests;

#[cfg(test)]
#[path = "post_auth_rate_limit_tests.rs"]
mod post_auth_rate_limit_tests;
