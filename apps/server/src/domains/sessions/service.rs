use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};

use base64::Engine;
use parking_lot::RwLock;
use rand::rand_core::UnwrapErr;
use rand::rngs::SysRng;
use rand::{random, Rng};
use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar, FromRow, PgPool, Postgres, Transaction};
use time::{format_description::well_known::Rfc3339, Duration, OffsetDateTime};

use crate::{
    db,
    db::events::{generate_resource_id, hash_token, insert_audit_event},
    domains::auth::sign_in_log,
    error::AppError,
    shapes::{refresh_session_shape, session_shape},
    shared::{language::Language, transaction::database_error},
};

use super::control::{
    hold_user, require_current_verifier, require_session, require_unlocked_account,
    sign_out_devices, SignedOutBecause,
};
use super::user_agent::parse_user_agent;
#[cfg(test)]
use super::user_agent::{build_device_name, detect_platform};

/// Longer than any request takes.
const REPLACED_TOKEN_LIFETIME: Duration = Duration::minutes(1);

#[derive(Clone, Debug, Default)]
pub struct RequestMetadata {
    pub auth_token: Option<String>,
    pub client_id: Option<String>,
    /// Which tab of a browser this is. Only the Web client sends it.
    pub client_tab: Option<String>,
    pub app_platform: Option<String>,
    pub user_agent: Option<String>,
    pub ip_address: Option<String>,
    /// For the mails that the request causes.
    pub language: Language,
}

#[derive(Clone, Debug)]
pub struct VerifiedSession {
    pub token: String,
    pub session_id: String,
    pub user_id: String,
    pub expires_at: OffsetDateTime,
    pub platform: String,
    pub client_id: Option<String>,
    /// Set by a sign-in. Renewing the Session keeps it.
    pub password_proved_at: Option<OffsetDateTime>,
}

#[derive(Clone, Debug, FromRow)]
struct DbSessionRecord {
    id: String,
    expires_at: OffsetDateTime,
    created_at: OffsetDateTime,
    last_active_at: OffsetDateTime,
    user_id: String,
    ip_address: Option<String>,
    device_name: Option<String>,
    platform: Option<String>,
    client_id: Option<String>,
    browser_name: Option<String>,
    browser_version: Option<String>,
    os_name: Option<String>,
    os_version: Option<String>,
    /// Only the queries that verify or renew a Session read it.
    #[sqlx(default)]
    password_proved_at: Option<OffsetDateTime>,
}

#[derive(Clone, Debug)]
struct SessionRecord {
    token: String,
    session_id: String,
    user_id: String,
    expires_at: OffsetDateTime,
    created_at: OffsetDateTime,
    last_active_at: OffsetDateTime,
    platform: String,
    client_id: Option<String>,
    client_tab: Option<String>,
    device_name: Option<String>,
    ip_address: Option<String>,
    browser_name: Option<String>,
    browser_version: Option<String>,
    os_name: Option<String>,
    os_version: Option<String>,
    password_proved_at: Option<OffsetDateTime>,
}

#[derive(Clone)]
pub struct SessionService {
    backend: SessionBackend,
}

#[derive(Clone)]
enum SessionBackend {
    Memory(Arc<SessionServiceInner>),
    Postgres(PostgresSessionStore),
}

struct SessionServiceInner {
    sessions_by_token: RwLock<HashMap<String, SessionRecord>>,
    next_id: AtomicU64,
    seeded_session: SeededSession,
}

#[derive(Clone)]
struct PostgresSessionStore {
    pool: PgPool,
}

#[derive(Clone, Debug)]
pub struct SeededSession {
    pub token: String,
    pub session_id: String,
    pub user_id: String,
    pub expires_at: String,
}

refresh_session_shape!(service_struct {
    #[derive(Debug, Clone, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct RefreshSessionResponse
});

session_shape!(service_struct {
    #[derive(Debug, Clone, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct DeviceSessionResponse
});

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionIdInput {
    pub session_id: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenameDeviceInput {
    pub session_id: String,
    pub device_name: String,
}

#[derive(Clone, Debug)]
pub(crate) struct SessionSnapshot {
    pub(crate) id: String,
    pub(crate) created_at: OffsetDateTime,
    pub(crate) last_active_at: OffsetDateTime,
    pub(crate) platform: String,
    pub(crate) client_id: Option<String>,
    pub(crate) device_name: Option<String>,
    pub(crate) ip_address: Option<String>,
    pub(crate) browser_name: Option<String>,
    pub(crate) browser_version: Option<String>,
    pub(crate) os_name: Option<String>,
    pub(crate) os_version: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct CreatedSession {
    pub(crate) token: String,
    pub(crate) session_id: String,
    pub(crate) expires_at: OffsetDateTime,
}

impl SessionService {
    pub async fn from_database_url(database_url: &str) -> Result<Self, sqlx::Error> {
        let pool = db::connect(database_url).await?;
        Ok(Self::from_pool(pool))
    }

    pub fn from_pool(pool: PgPool) -> Self {
        Self {
            backend: SessionBackend::Postgres(PostgresSessionStore { pool }),
        }
    }

    pub fn with_dev_seed() -> Self {
        let initial_expiry = now_utc() + session_duration_for_platform("desktop");
        let issued_at = now_utc();
        let seeded_record = SessionRecord {
            token: "dev-session-token".to_string(),
            session_id: "dev-session-1".to_string(),
            user_id: "dev-user".to_string(),
            expires_at: initial_expiry,
            created_at: issued_at,
            last_active_at: issued_at,
            platform: "desktop".to_string(),
            client_id: None,
            client_tab: None,
            device_name: Some("Development Device".to_string()),
            ip_address: None,
            browser_name: None,
            browser_version: None,
            os_name: None,
            os_version: None,
            password_proved_at: Some(issued_at),
        };
        let seeded_session = SeededSession {
            token: seeded_record.token.clone(),
            session_id: seeded_record.session_id.clone(),
            user_id: seeded_record.user_id.clone(),
            expires_at: format_rfc3339(seeded_record.expires_at),
        };

        let mut sessions_by_token = HashMap::new();
        sessions_by_token.insert(seeded_record.token.clone(), seeded_record);

        Self {
            backend: SessionBackend::Memory(Arc::new(SessionServiceInner {
                sessions_by_token: RwLock::new(sessions_by_token),
                next_id: AtomicU64::new(2),
                seeded_session,
            })),
        }
    }

    pub fn seeded_session(&self) -> Option<SeededSession> {
        match &self.backend {
            SessionBackend::Memory(inner) => Some(inner.seeded_session.clone()),
            SessionBackend::Postgres(_) => None,
        }
    }

    pub async fn verify_token(&self, token: &str) -> Result<Option<VerifiedSession>, AppError> {
        match &self.backend {
            SessionBackend::Memory(inner) => Ok(verify_memory_token(inner, token)),
            SessionBackend::Postgres(store) => store.verify_token(token).await,
        }
    }

    /// Why the Session of this token is over, if its device has to give up what it has.
    pub(crate) async fn signed_out_because(
        &self,
        token: &str,
    ) -> Result<Option<SignedOutBecause>, AppError> {
        match &self.backend {
            SessionBackend::Memory(_) => Ok(None),
            SessionBackend::Postgres(store) => query_scalar(
                "SELECT reason FROM ended_session WHERE token_id = $1 AND expires_at > now()",
            )
            .bind(hash_token(token))
            .fetch_optional(&store.pool)
            .await
            .map_err(|error| database_error(error, "Session store is unavailable")),
        }
    }

    pub async fn refresh_session(
        &self,
        current_session: &VerifiedSession,
    ) -> Result<RefreshSessionResponse, AppError> {
        match &self.backend {
            SessionBackend::Memory(inner) => refresh_memory_session(inner, current_session),
            SessionBackend::Postgres(store) => store.refresh_session(current_session).await,
        }
    }

    pub async fn delete_session(&self, session_id: &str) -> Result<Vec<String>, AppError> {
        match &self.backend {
            SessionBackend::Memory(inner) => Ok(delete_memory_session(inner, session_id)),
            SessionBackend::Postgres(store) => store.delete_session(session_id).await,
        }
    }

    pub async fn delete_all_user_sessions(&self, user_id: &str) -> Result<Vec<String>, AppError> {
        match &self.backend {
            SessionBackend::Memory(inner) => Ok(delete_all_memory_sessions(inner, user_id)),
            SessionBackend::Postgres(store) => store.delete_all_user_sessions(user_id).await,
        }
    }

    pub async fn delete_other_user_sessions(
        &self,
        user_id: &str,
        current_session_id: &str,
    ) -> Result<Vec<String>, AppError> {
        match &self.backend {
            SessionBackend::Memory(inner) => Ok(delete_other_memory_sessions(
                inner,
                user_id,
                current_session_id,
            )),
            SessionBackend::Postgres(store) => {
                store
                    .delete_other_user_sessions(user_id, current_session_id)
                    .await
            }
        }
    }

    pub async fn list_devices(
        &self,
        user_id: &str,
        current_session_id: &str,
    ) -> Result<Vec<DeviceSessionResponse>, AppError> {
        match &self.backend {
            SessionBackend::Memory(inner) => {
                Ok(list_memory_devices(inner, user_id, current_session_id))
            }
            SessionBackend::Postgres(store) => {
                store.list_devices(user_id, current_session_id).await
            }
        }
    }

    pub(crate) async fn get_owned_session(
        &self,
        session_id: &str,
        user_id: &str,
    ) -> Result<Option<SessionSnapshot>, AppError> {
        match &self.backend {
            SessionBackend::Memory(inner) => {
                Ok(get_owned_memory_session(inner, session_id, user_id))
            }
            SessionBackend::Postgres(store) => store.get_owned_session(session_id, user_id).await,
        }
    }

    pub async fn revoke_device(
        &self,
        session_id: &str,
        user_id: &str,
    ) -> Result<Vec<String>, AppError> {
        match &self.backend {
            SessionBackend::Memory(inner) => Ok(revoke_memory_device(inner, session_id, user_id)),
            SessionBackend::Postgres(store) => store.revoke_device(session_id, user_id).await,
        }
    }

    pub async fn rename_device(
        &self,
        session_id: &str,
        user_id: &str,
        device_name: &str,
    ) -> Result<(), AppError> {
        match &self.backend {
            SessionBackend::Memory(inner) => {
                rename_memory_device(inner, session_id, user_id, device_name);
                Ok(())
            }
            SessionBackend::Postgres(store) => {
                store.rename_device(session_id, user_id, device_name).await
            }
        }
    }

    pub async fn heartbeat(&self, session_id: &str) -> Result<(), AppError> {
        match &self.backend {
            SessionBackend::Memory(inner) => {
                touch_memory_session(inner, session_id);
                Ok(())
            }
            SessionBackend::Postgres(store) => store.heartbeat(session_id).await,
        }
    }

    /// `proved_verifier` is what the caller verified the credentials with, or has just stored. With
    /// `logged_as` the sign-in is in the log of the Team, unless it only unlocks the device.
    pub(crate) async fn create_session(
        &self,
        user_id: &str,
        proved_verifier: &str,
        request: &RequestMetadata,
        logged_as: Option<&str>,
    ) -> Result<CreatedSession, AppError> {
        match &self.backend {
            SessionBackend::Memory(inner) => Ok(issue_memory_session(
                inner,
                user_id,
                request,
                Some(now_utc()),
            )),
            SessionBackend::Postgres(store) => {
                store
                    .create_session(user_id, proved_verifier, request, logged_as)
                    .await
            }
        }
    }

    /// A Session of the browser extension that the Session `by` of the app asks for. Nobody proves a
    /// password here, so the new one does not count as a recent sign-in.
    pub(crate) async fn create_extension_session(
        &self,
        by: &VerifiedSession,
        request: &RequestMetadata,
    ) -> Result<CreatedSession, AppError> {
        match &self.backend {
            SessionBackend::Memory(inner) => {
                Ok(issue_memory_session(inner, &by.user_id, request, None))
            }
            SessionBackend::Postgres(store) => store.create_extension_session(by, request).await,
        }
    }

    #[cfg(test)]
    pub(crate) async fn issue_session_for_tests(
        &self,
        user_id: &str,
        platform: &str,
        client_id: Option<&str>,
    ) -> VerifiedSession {
        match &self.backend {
            SessionBackend::Memory(inner) => {
                issue_memory_session_for_tests(inner, user_id, platform, client_id)
            }
            SessionBackend::Postgres(store) => {
                let request = RequestMetadata {
                    auth_token: None,
                    client_id: client_id.map(ToOwned::to_owned),
                    client_tab: None,
                    app_platform: Some(platform.to_string()),
                    user_agent: Some("integration-test".to_string()),
                    ip_address: Some("127.0.0.1".to_string()),
                    language: Language::default(),
                };
                let verifier: String =
                    query_scalar("SELECT srp_verifier FROM \"user\" WHERE id = $1")
                        .bind(user_id)
                        .fetch_one(&store.pool)
                        .await
                        .expect("the test user should exist");
                let created = store
                    .create_session(user_id, &verifier, &request, None)
                    .await
                    .expect("test session issuance should succeed");
                store
                    .verify_token(&created.token)
                    .await
                    .expect("created test session lookup should succeed")
                    .expect("created test session should verify")
            }
        }
    }
}

impl Default for SessionService {
    fn default() -> Self {
        Self::with_dev_seed()
    }
}

/// Replaces the Session that this device had, and commits what the caller has checked.
async fn store_session(
    mut transaction: Transaction<'_, Postgres>,
    user_id: &str,
    request: &RequestMetadata,
    password_proved_at: Option<OffsetDateTime>,
    logged_as: Option<&str>,
) -> Result<CreatedSession, AppError> {
    let platform = normalize_session_platform(request.app_platform.as_deref());
    let client_id =
        normalized_session_client_id(request.app_platform.as_deref(), request.client_id.clone());
    let client_tab = request.client_tab.clone();
    let issued_at = now_utc();
    let expires_at = issued_at + session_duration_for_platform(&platform);
    let token = generate_opaque_session_token();
    let session_id = hash_token(&token);

    // Another tab of the same browser keeps its Session. The name belongs to the browser.
    let mut before = None;
    if client_id.is_some() {
        before = query_as::<_, (Option<String>, bool)>(
                "SELECT device_name, expires_at > now() FROM session WHERE user_id = $1 AND platform = $2 AND client_id = $3 ORDER BY last_active_at DESC, id DESC LIMIT 1",
            )
            .bind(user_id)
            .bind(&platform)
            .bind(client_id.as_deref())
            .fetch_optional(transaction.as_mut())
            .await
            .map_err(|error| database_error(error, "Session store is unavailable"))?;
        query("DELETE FROM session WHERE user_id = $1 AND platform = $2 AND client_id = $3 AND client_tab IS NOT DISTINCT FROM $4")
                .bind(user_id)
                .bind(&platform)
                .bind(client_id.as_deref())
                .bind(client_tab.as_deref())
                .execute(transaction.as_mut())
                .await
                .map_err(|error| database_error(error, "Session store is unavailable"))?;
    }

    // A device that was signed in already is only unlocked.
    let (device_name, is_unlock) = before.unwrap_or_default();
    let device_info = request
        .user_agent
        .as_deref()
        .map(|ua| parse_user_agent(ua, request.app_platform.as_deref()));

    query(
        r#"
			INSERT INTO session (
				id,
				expires_at,
				created_at,
				updated_at,
				ip_address,
				user_agent,
				device_name,
				platform,
				client_id,
				device_info,
				browser_name,
				browser_version,
				os_name,
				os_version,
				last_active_at,
				user_id,
				client_tab,
				password_proved_at
			) VALUES (
				$1, $2, $3, $3, $4, $5, $6, $7, $8, NULL, $9, $10, $11, $12, $3, $13, $14, $15
			)
			"#,
    )
    .bind(&session_id)
    .bind(expires_at)
    .bind(issued_at)
    .bind(request.ip_address.as_deref())
    .bind(request.user_agent.as_deref())
    .bind(
        device_name
            .as_deref()
            .or(device_info.as_ref().map(|d| d.device_name.as_str())),
    )
    .bind(&platform)
    .bind(client_id.as_deref())
    .bind(device_info.as_ref().and_then(|d| d.browser_name.as_deref()))
    .bind(
        device_info
            .as_ref()
            .and_then(|d| d.browser_version.as_deref()),
    )
    .bind(device_info.as_ref().and_then(|d| d.os_name.as_deref()))
    .bind(device_info.as_ref().and_then(|d| d.os_version.as_deref()))
    .bind(user_id)
    .bind(client_tab.as_deref())
    .bind(password_proved_at)
    .execute(transaction.as_mut())
    .await
    .map_err(|error| database_error(error, "Session store is unavailable"))?;
    if let (Some(action), false) = (logged_as, is_unlock) {
        sign_in_log::record(&mut *transaction, request, user_id, action, None).await?;
    }

    transaction
        .commit()
        .await
        .map_err(|error| database_error(error, "Session store is unavailable"))?;

    Ok(CreatedSession {
        token,
        session_id,
        expires_at,
    })
}

impl PostgresSessionStore {
    async fn create_session(
        &self,
        user_id: &str,
        proved_verifier: &str,
        request: &RequestMetadata,
        logged_as: Option<&str>,
    ) -> Result<CreatedSession, AppError> {
        let mut transaction = self.begin().await?;
        require_current_verifier(&mut transaction, user_id, proved_verifier).await?;
        // After the password, so that nobody else learns it. Locking waits for the row that is held here.
        require_unlocked_account(&mut transaction, user_id).await?;
        store_session(transaction, user_id, request, Some(now_utc()), logged_as).await
    }

    async fn create_extension_session(
        &self,
        by: &VerifiedSession,
        request: &RequestMetadata,
    ) -> Result<CreatedSession, AppError> {
        let mut transaction = self.begin().await?;
        // Whatever ends all Sessions of the User holds this row. So it either ends the new one as well,
        // or `by` is over here.
        hold_user(&mut transaction, &by.user_id).await?;
        require_session(&mut transaction, &by.session_id).await?;
        require_unlocked_account(&mut transaction, &by.user_id).await?;
        store_session(transaction, &by.user_id, request, None, Some("sign_in")).await
    }

    async fn begin(&self) -> Result<Transaction<'_, Postgres>, AppError> {
        self.pool
            .begin()
            .await
            .map_err(|error| database_error(error, "Session store is unavailable"))
    }

    async fn verify_token(&self, token: &str) -> Result<Option<VerifiedSession>, AppError> {
        let hashed_id = hash_token(token);
        let session = sqlx::query_as::<_, DbSessionRecord>(
            r#"
			SELECT
				id,
				expires_at,
				created_at,
				last_active_at,
				user_id,
				ip_address,
				device_name,
				platform,
				client_id,
				browser_name,
				browser_version,
				os_name,
				os_version,
				password_proved_at
			FROM session
			WHERE expires_at > NOW()
				AND (id = $1 OR (replaced_id = $1 AND replaced_id_expires_at > NOW()))
			LIMIT 1
			"#,
        )
        .bind(hashed_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|error| database_error(error, "Session store is unavailable"))?;

        Ok(session.map(|row| VerifiedSession {
            token: token.to_string(),
            session_id: row.id,
            user_id: row.user_id,
            expires_at: row.expires_at,
            platform: normalize_session_platform(row.platform.as_deref()),
            client_id: normalized_session_client_id(row.platform.as_deref(), row.client_id),
            password_proved_at: row.password_proved_at,
        }))
    }

    /// Replaces the token of this one Session. Other tabs of the browser keep theirs. The presented
    /// token stays valid for a minute, so whoever did not get the reply asks again. Asking again does
    /// not start another minute.
    async fn refresh_session(
        &self,
        current_session: &VerifiedSession,
    ) -> Result<RefreshSessionResponse, AppError> {
        let token = generate_opaque_session_token();
        let session_id = hash_token(&token);
        let issued_at = now_utc();
        let expires_at = issued_at + session_duration_for_platform(&current_session.platform);
        let renewed = query(
            "UPDATE session SET id = $1, expires_at = $2, created_at = $3, updated_at = $3, last_active_at = $3, replaced_id = $4, replaced_id_expires_at = CASE WHEN replaced_id = $4 THEN replaced_id_expires_at ELSE $5 END WHERE id = $6 AND expires_at > NOW()",
        )
        .bind(&session_id)
        .bind(expires_at)
        .bind(issued_at)
        .bind(hash_token(&current_session.token))
        .bind(issued_at + REPLACED_TOKEN_LIFETIME)
        .bind(&current_session.session_id)
        .execute(&self.pool)
        .await
        .map_err(|error| database_error(error, "Session store is unavailable"))?;
        if renewed.rows_affected() == 0 {
            return Err(handler_unauthorized_error("Session expired"));
        }

        Ok(RefreshSessionResponse {
            token,
            session_id,
            expires_at: format_rfc3339(expires_at),
        })
    }

    /// Also finds the Session when it was renewed since the caller looked.
    async fn delete_session(&self, session_id: &str) -> Result<Vec<String>, AppError> {
        query_scalar::<_, String>(
            "DELETE FROM session WHERE id = $1 OR replaced_id = $1 RETURNING id",
        )
        .bind(session_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|error| database_error(error, "Session store is unavailable"))
    }

    async fn delete_all_user_sessions(&self, user_id: &str) -> Result<Vec<String>, AppError> {
        query_scalar::<_, String>("DELETE FROM session WHERE user_id = $1 RETURNING id")
            .bind(user_id)
            .fetch_all(&self.pool)
            .await
            .map_err(|error| database_error(error, "Session store is unavailable"))
    }

    async fn delete_other_user_sessions(
        &self,
        user_id: &str,
        current_session_id: &str,
    ) -> Result<Vec<String>, AppError> {
        query_scalar::<_, String>(
            "DELETE FROM session WHERE user_id = $1 AND id != $2 RETURNING id",
        )
        .bind(user_id)
        .bind(current_session_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|error| database_error(error, "Session store is unavailable"))
    }

    async fn list_devices(
        &self,
        user_id: &str,
        current_session_id: &str,
    ) -> Result<Vec<DeviceSessionResponse>, AppError> {
        let rows = query_as::<_, DbSessionRecord>(
            r#"
			SELECT
				id,
				expires_at,
				created_at,
				last_active_at,
				user_id,
				ip_address,
				device_name,
				platform,
				client_id,
				browser_name,
				browser_version,
				os_name,
				os_version
			FROM session
			WHERE user_id = $1 AND expires_at > NOW()
			ORDER BY last_active_at ASC
			"#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|error| database_error(error, "Session store is unavailable"))?;

        let sessions = rows
            .into_iter()
            .map(snapshot_from_db_session)
            .collect::<Vec<_>>();
        Ok(build_device_session_responses(sessions, current_session_id))
    }

    async fn get_owned_session(
        &self,
        session_id: &str,
        user_id: &str,
    ) -> Result<Option<SessionSnapshot>, AppError> {
        let row = query_as::<_, DbSessionRecord>(
            r#"
			SELECT
				id,
				expires_at,
				created_at,
				last_active_at,
				user_id,
				ip_address,
				device_name,
				platform,
				client_id,
				browser_name,
				browser_version,
				os_name,
				os_version
			FROM session
			WHERE (id = $1 OR replaced_id = $1) AND user_id = $2
			LIMIT 1
			"#,
        )
        .bind(session_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|error| database_error(error, "Session store is unavailable"))?;

        Ok(row.map(snapshot_from_db_session))
    }

    async fn revoke_device(
        &self,
        session_id: &str,
        user_id: &str,
    ) -> Result<Vec<String>, AppError> {
        let Some(device) = self.get_owned_session(session_id, user_id).await? else {
            return Ok(Vec::new());
        };
        let mut transaction = self.begin().await?;
        let reason = SignedOutBecause::SignedOut;
        let ended = sign_out_devices(&mut *transaction, user_id, Some(&device), reason).await?;
        if !ended.is_empty() {
            insert_audit_event(
                &mut *transaction,
                &generate_resource_id("audit"),
                user_id,
                "device_revoked",
                "session",
                session_id,
                None,
            )
            .await?;
        }
        transaction
            .commit()
            .await
            .map_err(|error| database_error(error, "Session store is unavailable"))?;
        Ok(ended)
    }

    async fn rename_device(
        &self,
        session_id: &str,
        user_id: &str,
        device_name: &str,
    ) -> Result<(), AppError> {
        let Some(existing_session) = self.get_owned_session(session_id, user_id).await? else {
            return Ok(());
        };

        if is_grouped_client_session(&existing_session) {
            query(
				"UPDATE session SET device_name = $1 WHERE user_id = $2 AND platform = $3 AND client_id = $4 AND expires_at > NOW()",
			)
			.bind(device_name)
			.bind(user_id)
			.bind(&existing_session.platform)
			.bind(existing_session.client_id.as_deref())
			.execute(&self.pool)
			.await
			.map_err(|error| database_error(error, "Session store is unavailable"))?;
            return Ok(());
        }

        query("UPDATE session SET device_name = $1 WHERE id = $2 AND user_id = $3")
            .bind(device_name)
            .bind(session_id)
            .bind(user_id)
            .execute(&self.pool)
            .await
            .map_err(|error| database_error(error, "Session store is unavailable"))?;
        Ok(())
    }

    async fn heartbeat(&self, session_id: &str) -> Result<(), AppError> {
        query("UPDATE session SET last_active_at = $1 WHERE id = $2")
            .bind(now_utc())
            .bind(session_id)
            .execute(&self.pool)
            .await
            .map_err(|error| database_error(error, "Session store is unavailable"))?;
        Ok(())
    }
}

fn verify_memory_token(inner: &Arc<SessionServiceInner>, token: &str) -> Option<VerifiedSession> {
    let sessions = inner.sessions_by_token.read();
    let session = sessions.get(token)?;

    if session.expires_at <= now_utc() {
        return None;
    }

    Some(VerifiedSession {
        token: session.token.clone(),
        session_id: session.session_id.clone(),
        user_id: session.user_id.clone(),
        expires_at: session.expires_at,
        platform: session.platform.clone(),
        client_id: session.client_id.clone(),
        password_proved_at: session.password_proved_at,
    })
}

fn refresh_memory_session(
    inner: &Arc<SessionServiceInner>,
    current_session: &VerifiedSession,
) -> Result<RefreshSessionResponse, AppError> {
    if current_session.expires_at <= now_utc() {
        return Err(handler_unauthorized_error("Session expired"));
    }

    let next_id = inner.next_id.fetch_add(1, Ordering::Relaxed);
    let next_expiry = now_utc() + session_duration_for_platform(&current_session.platform);
    let issued_at = now_utc();
    let mut sessions = inner.sessions_by_token.write();
    let Some(existing) = sessions
        .remove(&current_session.token)
        .filter(|existing| existing.expires_at > issued_at)
    else {
        return Err(handler_unauthorized_error("Session expired"));
    };
    let next_record = SessionRecord {
        token: format!("dev-session-token-{next_id}"),
        session_id: format!("dev-session-{next_id}"),
        expires_at: next_expiry,
        created_at: issued_at,
        last_active_at: issued_at,
        ..existing
    };
    sessions.insert(next_record.token.clone(), next_record.clone());

    Ok(RefreshSessionResponse {
        token: next_record.token,
        session_id: next_record.session_id,
        expires_at: format_rfc3339(next_record.expires_at),
    })
}

fn list_memory_devices(
    inner: &Arc<SessionServiceInner>,
    user_id: &str,
    current_session_id: &str,
) -> Vec<DeviceSessionResponse> {
    let sessions = inner
        .sessions_by_token
        .read()
        .values()
        .filter(|record| record.user_id == user_id && record.expires_at > now_utc())
        .cloned()
        .map(snapshot_from_memory_session)
        .collect::<Vec<_>>();

    build_device_session_responses(sessions, current_session_id)
}

fn get_owned_memory_session(
    inner: &Arc<SessionServiceInner>,
    session_id: &str,
    user_id: &str,
) -> Option<SessionSnapshot> {
    inner
        .sessions_by_token
        .read()
        .values()
        .find(|record| record.session_id == session_id && record.user_id == user_id)
        .cloned()
        .map(snapshot_from_memory_session)
}

fn revoke_memory_device(
    inner: &Arc<SessionServiceInner>,
    session_id: &str,
    user_id: &str,
) -> Vec<String> {
    let Some(existing_session) = get_owned_memory_session(inner, session_id, user_id) else {
        return Vec::new();
    };

    let mut sessions = inner.sessions_by_token.write();

    if is_grouped_client_session(&existing_session) {
        let revoked_ids = sessions
            .values()
            .filter(|record| {
                record.user_id == user_id
                    && record.platform == existing_session.platform
                    && record.client_id == existing_session.client_id
            })
            .map(|record| record.session_id.clone())
            .collect::<Vec<_>>();

        sessions.retain(|_, record| {
            !(record.user_id == user_id
                && record.platform == existing_session.platform
                && record.client_id == existing_session.client_id)
        });

        return revoked_ids;
    }

    sessions.retain(|_, record| !(record.user_id == user_id && record.session_id == session_id));
    vec![existing_session.id]
}

fn rename_memory_device(
    inner: &Arc<SessionServiceInner>,
    session_id: &str,
    user_id: &str,
    device_name: &str,
) {
    let Some(existing_session) = get_owned_memory_session(inner, session_id, user_id) else {
        return;
    };

    let mut sessions = inner.sessions_by_token.write();

    for record in sessions.values_mut() {
        if is_grouped_client_session(&existing_session) {
            if record.user_id == user_id
                && record.platform == existing_session.platform
                && record.client_id == existing_session.client_id
                && record.expires_at > now_utc()
            {
                record.device_name = Some(device_name.to_string());
            }
        } else if record.user_id == user_id && record.session_id == session_id {
            record.device_name = Some(device_name.to_string());
        }
    }
}

fn touch_memory_session(inner: &Arc<SessionServiceInner>, session_id: &str) {
    let mut sessions = inner.sessions_by_token.write();
    if let Some(record) = sessions
        .values_mut()
        .find(|record| record.session_id == session_id)
    {
        record.last_active_at = now_utc();
    }
}

fn delete_memory_session(inner: &Arc<SessionServiceInner>, session_id: &str) -> Vec<String> {
    let mut sessions = inner.sessions_by_token.write();
    let mut revoked_ids = Vec::new();
    sessions.retain(|_, record| {
        let keep = record.session_id != session_id;
        if !keep {
            revoked_ids.push(record.session_id.clone());
        }
        keep
    });
    revoked_ids
}

fn delete_all_memory_sessions(inner: &Arc<SessionServiceInner>, user_id: &str) -> Vec<String> {
    let mut sessions = inner.sessions_by_token.write();
    let mut revoked_ids = Vec::new();
    sessions.retain(|_, record| {
        let keep = record.user_id != user_id;
        if !keep {
            revoked_ids.push(record.session_id.clone());
        }
        keep
    });
    revoked_ids
}

fn delete_other_memory_sessions(
    inner: &Arc<SessionServiceInner>,
    user_id: &str,
    current_session_id: &str,
) -> Vec<String> {
    let mut sessions = inner.sessions_by_token.write();
    let mut revoked_ids = Vec::new();
    sessions.retain(|_, record| {
        let keep = record.user_id != user_id || record.session_id == current_session_id;
        if !keep {
            revoked_ids.push(record.session_id.clone());
        }
        keep
    });
    revoked_ids
}

fn issue_memory_session(
    inner: &Arc<SessionServiceInner>,
    user_id: &str,
    request: &RequestMetadata,
    password_proved_at: Option<OffsetDateTime>,
) -> CreatedSession {
    let next_id = inner.next_id.fetch_add(1, Ordering::Relaxed);
    let issued_at = now_utc();
    let platform = normalize_session_platform(request.app_platform.as_deref());
    let client_id =
        normalized_session_client_id(request.app_platform.as_deref(), request.client_id.clone());
    let token = format!("session-token-{next_id}-{:#x}", random::<u64>());
    let session_id = hash_token(&token);
    let mut sessions = inner.sessions_by_token.write();
    let before = sessions
        .values()
        .filter(|existing| {
            client_id.is_some()
                && existing.user_id == user_id
                && existing.platform == platform
                && existing.client_id == client_id
        })
        .max_by_key(|existing| existing.last_active_at)
        .cloned();
    let device_name = before.and_then(|existing| existing.device_name);
    let record = SessionRecord {
        token: token.clone(),
        session_id: session_id.clone(),
        user_id: user_id.to_string(),
        expires_at: issued_at + session_duration_for_platform(&platform),
        created_at: issued_at,
        last_active_at: issued_at,
        platform: platform.clone(),
        client_id: client_id.clone(),
        client_tab: request.client_tab.clone(),
        device_name,
        ip_address: None,
        browser_name: None,
        browser_version: None,
        os_name: None,
        os_version: None,
        password_proved_at,
    };

    if client_id.is_some() {
        sessions.retain(|_, existing| {
            !(existing.user_id == user_id
                && existing.platform == platform
                && existing.client_id == client_id
                && existing.client_tab == request.client_tab)
        });
    }
    sessions.insert(token.clone(), record.clone());

    CreatedSession {
        token,
        session_id,
        expires_at: record.expires_at,
    }
}

#[cfg(test)]
fn issue_memory_session_for_tests(
    inner: &Arc<SessionServiceInner>,
    user_id: &str,
    platform: &str,
    client_id: Option<&str>,
) -> VerifiedSession {
    let next_id = inner.next_id.fetch_add(1, Ordering::Relaxed);
    let issued_at = now_utc();
    let record = SessionRecord {
        token: format!("test-token-{next_id}"),
        session_id: format!("test-session-{next_id}"),
        user_id: user_id.to_string(),
        expires_at: now_utc() + session_duration_for_platform(platform),
        created_at: issued_at,
        last_active_at: issued_at,
        platform: platform.to_string(),
        client_id: client_id.map(ToOwned::to_owned),
        client_tab: None,
        device_name: None,
        ip_address: None,
        browser_name: None,
        browser_version: None,
        os_name: None,
        os_version: None,
        password_proved_at: Some(issued_at),
    };

    inner
        .sessions_by_token
        .write()
        .insert(record.token.clone(), record.clone());

    VerifiedSession {
        token: record.token,
        session_id: record.session_id,
        user_id: record.user_id,
        expires_at: record.expires_at,
        platform: record.platform,
        client_id: record.client_id,
        password_proved_at: record.password_proved_at,
    }
}

fn session_duration_for_platform(platform: &str) -> Duration {
    match platform {
        "web" => Duration::hours(24),
        "extension" => Duration::days(7),
        "ios" | "android" | "mobile" | "desktop" => Duration::days(30),
        _ => Duration::days(30),
    }
}

fn normalize_session_platform(platform: Option<&str>) -> String {
    match platform.map(|value| value.trim().to_lowercase()) {
        None => "desktop".to_string(),
        Some(normalized) if normalized == "ios" || normalized == "android" => "mobile".to_string(),
        Some(normalized)
            if normalized == "web"
                || normalized == "desktop"
                || normalized == "mobile"
                || normalized == "extension" =>
        {
            normalized
        }
        Some(_) => "desktop".to_string(),
    }
}

fn normalized_session_client_id(
    _platform: Option<&str>,
    client_id: Option<String>,
) -> Option<String> {
    client_id.and_then(|value| {
        let trimmed = value.trim().to_string();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    })
}

pub(crate) fn generate_opaque_session_token() -> String {
    let mut bytes = [0_u8; 32];
    // `rand` 0.10 renamed `OsRng` -> `SysRng` and made it fallible; `UnwrapErr`
    // restores the previous panic-on-entropy-failure behaviour so a failing
    // system RNG can never yield a predictable session token.
    UnwrapErr(SysRng).fill_bytes(&mut bytes);
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

pub(crate) fn format_rfc3339(value: OffsetDateTime) -> String {
    value
        .format(&Rfc3339)
        .expect("rfc3339 formatting should succeed")
}

fn snapshot_from_db_session(row: DbSessionRecord) -> SessionSnapshot {
    SessionSnapshot {
        id: row.id,
        created_at: row.created_at,
        last_active_at: row.last_active_at,
        platform: normalize_session_platform(row.platform.as_deref()),
        client_id: normalized_session_client_id(row.platform.as_deref(), row.client_id),
        device_name: row.device_name,
        ip_address: row.ip_address,
        browser_name: row.browser_name,
        browser_version: row.browser_version,
        os_name: row.os_name,
        os_version: row.os_version,
    }
}

fn snapshot_from_memory_session(record: SessionRecord) -> SessionSnapshot {
    SessionSnapshot {
        id: record.session_id,
        created_at: record.created_at,
        last_active_at: record.last_active_at,
        platform: record.platform,
        client_id: record.client_id,
        device_name: record.device_name,
        ip_address: record.ip_address,
        browser_name: record.browser_name,
        browser_version: record.browser_version,
        os_name: record.os_name,
        os_version: record.os_version,
    }
}

fn build_device_session_responses(
    sessions: Vec<SessionSnapshot>,
    current_session_id: &str,
) -> Vec<DeviceSessionResponse> {
    let mut logical_sessions = Vec::new();
    let mut grouped_sessions = HashMap::<(String, String), Vec<SessionSnapshot>>::new();

    for session in sessions {
        if is_grouped_client_session(&session) {
            let client_id = session
                .client_id
                .clone()
                .expect("grouped session has client id");
            grouped_sessions
                .entry((session.platform.clone(), client_id))
                .or_default()
                .push(session);
        } else {
            logical_sessions.push(session);
        }
    }

    for group in grouped_sessions.values() {
        let representative = group
            .iter()
            .find(|candidate| candidate.id == current_session_id)
            .cloned()
            .or_else(|| {
                let mut sorted = group.clone();
                sorted.sort_by(compare_session_recency);
                sorted.into_iter().next()
            });

        if let Some(representative) = representative {
            logical_sessions.push(representative);
        }
    }

    logical_sessions.sort_by(compare_session_recency);
    logical_sessions
        .into_iter()
        .map(|session| DeviceSessionResponse {
            id: session.id.clone(),
            device_name: session.device_name,
            platform: session.platform,
            browser_name: session.browser_name,
            browser_version: session.browser_version,
            os_name: session.os_name,
            os_version: session.os_version,
            ip_address: session.ip_address,
            last_active_at: format_rfc3339(session.last_active_at),
            created_at: format_rfc3339(session.created_at),
            is_current_session: session.id == current_session_id,
        })
        .collect()
}

pub(crate) fn is_grouped_client_session(value: &SessionSnapshot) -> bool {
    value.client_id.is_some()
}

fn compare_session_recency(left: &SessionSnapshot, right: &SessionSnapshot) -> std::cmp::Ordering {
    right
        .last_active_at
        .cmp(&left.last_active_at)
        .then_with(|| right.created_at.cmp(&left.created_at))
        .then_with(|| right.id.cmp(&left.id))
}

pub(crate) fn now_utc() -> OffsetDateTime {
    OffsetDateTime::now_utc()
}

fn handler_unauthorized_error(message: &str) -> AppError {
    AppError::unauthorized(message)
}

#[cfg(test)]
#[path = "service_tests.rs"]
mod tests;
