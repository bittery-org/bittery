use std::{
    future::Future,
    sync::atomic::{AtomicU64, Ordering},
    sync::OnceLock,
    time::{SystemTime, UNIX_EPOCH},
};

fn load_dotenv_once() {
    static LOADED: OnceLock<()> = OnceLock::new();
    LOADED.get_or_init(|| {
        dotenvy::dotenv().ok();
    });
}

use axum::{
    body::{to_bytes, Body},
    http::{
        header::{AUTHORIZATION, CONTENT_TYPE},
        HeaderMap, HeaderValue, Method, Request, StatusCode,
    },
    Router,
};
use futures_util::FutureExt;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::{query, query_scalar, AssertSqlSafe, Connection, PgConnection, PgPool};
use tower::util::ServiceExt;
use url::Url;

use crate::integrations::storage::{
    ObjectStorage, PresignedUploadResult, StorageError, StorageObjectHead,
};
use crate::{create_app, db, AppState, EdgeHttpConfig};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum VaultImageDatabaseBoundary {
    ReplayRenewal,
    GenerationAdvance,
    GenerationInsert,
    QuotaRead,
    QuotaAdmission,
    GrantCommit,
    StatusRenewal,
    StatusCommit,
    Confirmation,
    ConfirmationCommit,
    CleanupRequest,
    CleanupRequestCommit,
    ExpiryMark,
    CandidateSelection,
    RowSelection,
    FinalDelete,
    CleanupCommit,
}

static VAULT_IMAGE_DATABASE_FAILPOINTS: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashSet<(String, VaultImageDatabaseBoundary)>>,
> = std::sync::LazyLock::new(Default::default);

pub(crate) fn install_vault_image_database_failpoint(
    operation_id: &str,
    boundary: VaultImageDatabaseBoundary,
) {
    VAULT_IMAGE_DATABASE_FAILPOINTS
        .lock()
        .expect("Vault image database failpoints lock")
        .insert((operation_id.to_owned(), boundary));
}

pub(crate) fn fail_vault_image_database_boundary(
    operation_id: &str,
    boundary: VaultImageDatabaseBoundary,
) -> Result<(), sqlx::Error> {
    if VAULT_IMAGE_DATABASE_FAILPOINTS
        .lock()
        .expect("Vault image database failpoints lock")
        .remove(&(operation_id.to_owned(), boundary))
    {
        return Err(sqlx::Error::Protocol(format!(
            "injected Vault image database failure at {boundary:?}"
        )));
    }
    Ok(())
}

#[derive(Default)]
pub(crate) struct AttachmentMovePreflightControl {
    claimed: std::sync::atomic::AtomicBool,
    entered: tokio::sync::Notify,
    release: tokio::sync::Notify,
}

#[derive(Default)]
pub(crate) struct DurableAttachmentCleanupControl {
    entered: tokio::sync::Notify,
    release: tokio::sync::Notify,
}

impl DurableAttachmentCleanupControl {
    pub(crate) async fn wait_until_entered(&self) {
        self.entered.notified().await;
    }

    pub(crate) fn release(&self) {
        self.release.notify_one();
    }
}

static DURABLE_ATTACHMENT_CLEANUP_HOOKS: std::sync::LazyLock<
    std::sync::Mutex<
        std::collections::HashMap<String, std::sync::Arc<DurableAttachmentCleanupControl>>,
    >,
> = std::sync::LazyLock::new(Default::default);

pub(crate) fn install_durable_attachment_cleanup_after_fence_hook(
    attachment_id: &str,
) -> std::sync::Arc<DurableAttachmentCleanupControl> {
    let control = std::sync::Arc::new(DurableAttachmentCleanupControl::default());
    DURABLE_ATTACHMENT_CLEANUP_HOOKS
        .lock()
        .expect("cleanup hooks lock")
        .insert(attachment_id.to_owned(), control.clone());
    control
}

pub(crate) async fn pause_durable_attachment_cleanup_after_fence(attachment_id: &str) {
    let control = DURABLE_ATTACHMENT_CLEANUP_HOOKS
        .lock()
        .expect("cleanup hooks lock")
        .remove(attachment_id);
    if let Some(control) = control {
        control.entered.notify_one();
        control.release.notified().await;
    }
}

impl AttachmentMovePreflightControl {
    pub(crate) async fn wait_until_entered(&self) {
        self.entered.notified().await;
    }

    pub(crate) fn release(&self) {
        self.release.notify_one();
    }
}

static ATTACHMENT_MOVE_PREFLIGHT_HOOKS: std::sync::LazyLock<
    std::sync::Mutex<
        std::collections::HashMap<String, std::sync::Arc<AttachmentMovePreflightControl>>,
    >,
> = std::sync::LazyLock::new(Default::default);

pub(crate) fn install_attachment_move_preflight_hook(
    operation_id: &str,
) -> std::sync::Arc<AttachmentMovePreflightControl> {
    let control = std::sync::Arc::new(AttachmentMovePreflightControl::default());
    ATTACHMENT_MOVE_PREFLIGHT_HOOKS
        .lock()
        .expect("Attachment Move preflight hooks lock")
        .insert(operation_id.to_string(), control.clone());
    control
}

pub(crate) async fn pause_attachment_move_preflight(operation_id: &str) {
    let control = ATTACHMENT_MOVE_PREFLIGHT_HOOKS
        .lock()
        .expect("Attachment Move preflight hooks lock")
        .get(operation_id)
        .cloned();
    let Some(control) = control else { return };
    if !control
        .claimed
        .swap(true, std::sync::atomic::Ordering::SeqCst)
    {
        control.entered.notify_one();
        control.release.notified().await;
        ATTACHMENT_MOVE_PREFLIGHT_HOOKS
            .lock()
            .expect("Attachment Move preflight hooks lock")
            .remove(operation_id);
    }
}

#[derive(Default)]
pub(crate) struct AccountDeletionBeforeCommitControl {
    claimed: std::sync::atomic::AtomicBool,
    entered: tokio::sync::Notify,
    release: tokio::sync::Notify,
}

impl AccountDeletionBeforeCommitControl {
    pub(crate) async fn wait_until_entered(&self) {
        self.entered.notified().await;
    }

    pub(crate) fn release(&self) {
        self.release.notify_one();
    }
}

static ACCOUNT_DELETION_BEFORE_COMMIT_HOOKS: std::sync::LazyLock<
    std::sync::Mutex<
        std::collections::HashMap<String, std::sync::Arc<AccountDeletionBeforeCommitControl>>,
    >,
> = std::sync::LazyLock::new(Default::default);

pub(crate) fn install_account_deletion_before_commit_hook(
    request_id: &str,
) -> std::sync::Arc<AccountDeletionBeforeCommitControl> {
    let control = std::sync::Arc::new(AccountDeletionBeforeCommitControl::default());
    ACCOUNT_DELETION_BEFORE_COMMIT_HOOKS
        .lock()
        .expect("Account deletion before-commit hooks lock")
        .insert(request_id.to_string(), control.clone());
    control
}

pub(crate) async fn pause_account_deletion_before_commit(request_id: &str) {
    let control = ACCOUNT_DELETION_BEFORE_COMMIT_HOOKS
        .lock()
        .expect("Account deletion before-commit hooks lock")
        .get(request_id)
        .cloned();
    let Some(control) = control else { return };
    if !control
        .claimed
        .swap(true, std::sync::atomic::Ordering::SeqCst)
    {
        control.entered.notify_one();
        control.release.notified().await;
        ACCOUNT_DELETION_BEFORE_COMMIT_HOOKS
            .lock()
            .expect("Account deletion before-commit hooks lock")
            .remove(request_id);
    }
}

#[derive(Default)]
pub(crate) struct AccountDeletionAfterDecisionControl {
    claimed: std::sync::atomic::AtomicBool,
    entered: tokio::sync::Notify,
    release: tokio::sync::Notify,
}

impl AccountDeletionAfterDecisionControl {
    pub(crate) async fn wait_until_entered(&self) {
        self.entered.notified().await;
    }

    pub(crate) fn release(&self) {
        self.release.notify_one();
    }
}

static ACCOUNT_DELETION_AFTER_DECISION_HOOKS: std::sync::LazyLock<
    std::sync::Mutex<
        std::collections::HashMap<String, std::sync::Arc<AccountDeletionAfterDecisionControl>>,
    >,
> = std::sync::LazyLock::new(Default::default);

pub(crate) fn install_account_deletion_after_decision_hook(
    request_id: &str,
) -> std::sync::Arc<AccountDeletionAfterDecisionControl> {
    let control = std::sync::Arc::new(AccountDeletionAfterDecisionControl::default());
    ACCOUNT_DELETION_AFTER_DECISION_HOOKS
        .lock()
        .expect("Account deletion after-decision hooks lock")
        .insert(request_id.to_string(), control.clone());
    control
}

pub(crate) async fn pause_account_deletion_after_decision(request_id: &str) {
    let control = ACCOUNT_DELETION_AFTER_DECISION_HOOKS
        .lock()
        .expect("Account deletion after-decision hooks lock")
        .get(request_id)
        .cloned();
    let Some(control) = control else { return };
    if !control
        .claimed
        .swap(true, std::sync::atomic::Ordering::SeqCst)
    {
        control.entered.notify_one();
        control.release.notified().await;
        ACCOUNT_DELETION_AFTER_DECISION_HOOKS
            .lock()
            .expect("Account deletion after-decision hooks lock")
            .remove(request_id);
    }
}

#[derive(Default)]
pub(crate) struct AccountDeletionAfterCommitControl {
    claimed: std::sync::atomic::AtomicBool,
    entered: tokio::sync::Notify,
    release: tokio::sync::Notify,
}

impl AccountDeletionAfterCommitControl {
    pub(crate) async fn wait_until_entered(&self) {
        self.entered.notified().await;
    }

    pub(crate) fn release(&self) {
        self.release.notify_one();
    }
}

static ACCOUNT_DELETION_AFTER_COMMIT_HOOKS: std::sync::LazyLock<
    std::sync::Mutex<
        std::collections::HashMap<String, std::sync::Arc<AccountDeletionAfterCommitControl>>,
    >,
> = std::sync::LazyLock::new(Default::default);

pub(crate) fn install_account_deletion_after_commit_hook(
    request_id: &str,
) -> std::sync::Arc<AccountDeletionAfterCommitControl> {
    let control = std::sync::Arc::new(AccountDeletionAfterCommitControl::default());
    ACCOUNT_DELETION_AFTER_COMMIT_HOOKS
        .lock()
        .expect("Account deletion after-commit hooks lock")
        .insert(request_id.to_string(), control.clone());
    control
}

pub(crate) async fn pause_account_deletion_after_commit(request_id: &str) {
    let control = ACCOUNT_DELETION_AFTER_COMMIT_HOOKS
        .lock()
        .expect("Account deletion after-commit hooks lock")
        .get(request_id)
        .cloned();
    let Some(control) = control else { return };
    if !control
        .claimed
        .swap(true, std::sync::atomic::Ordering::SeqCst)
    {
        control.entered.notify_one();
        control.release.notified().await;
        ACCOUNT_DELETION_AFTER_COMMIT_HOOKS
            .lock()
            .expect("Account deletion after-commit hooks lock")
            .remove(request_id);
    }
}

pub(crate) fn with_test_config(state: AppState, overrides: &[(&str, &str)]) -> AppState {
    with_test_config_value(state, crate::config::Config::for_test_with(overrides))
}

pub(crate) fn with_test_config_value(
    mut state: AppState,
    config: crate::config::Config,
) -> AppState {
    let config = std::sync::Arc::new(config);
    let object_storage = crate::integrations::storage::object_storage_from_config(&config.storage)
        .expect("test storage configuration should be complete");
    state.config = config;
    state.object_storage = object_storage;
    state
}

#[derive(Default)]
pub(crate) struct RecordingObjectStorage {
    calls: std::sync::Mutex<Vec<String>>,
    upload_requests: std::sync::Mutex<Vec<RecordedUploadRequest>>,
    fail: bool,
    public_base: Option<String>,
    object_size: i64,
    object_content_type: Option<String>,
    object_sha256: Option<String>,
    upload_key_override: Option<String>,
    object_present: bool,
    object_presence: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    fail_delete: bool,
    delete_started: Option<std::sync::Arc<tokio::sync::Notify>>,
    delete_release: Option<std::sync::Arc<tokio::sync::Notify>>,
    head_started: Option<std::sync::Arc<tokio::sync::Notify>>,
    head_release: Option<std::sync::Arc<tokio::sync::Notify>>,
    late_delete: Option<RecordedLateDelete>,
}

struct RecordedLateDelete {
    presence: std::sync::Arc<std::sync::atomic::AtomicBool>,
    release: std::sync::Arc<tokio::sync::Notify>,
    completed: std::sync::Arc<tokio::sync::Notify>,
}

pub(crate) type RecordedUploadRequest = (String, String, Option<i64>, Option<String>);

impl RecordingObjectStorage {
    pub(crate) fn succeeding(public_base: Option<&str>) -> Self {
        Self {
            calls: std::sync::Mutex::new(Vec::new()),
            upload_requests: std::sync::Mutex::new(Vec::new()),
            fail: false,
            public_base: public_base.map(str::to_owned),
            object_size: 1,
            object_content_type: None,
            object_sha256: None,
            upload_key_override: None,
            object_present: true,
            object_presence: None,
            fail_delete: false,
            delete_started: None,
            delete_release: None,
            head_started: None,
            head_release: None,
            late_delete: None,
        }
    }
    pub(crate) fn succeeding_with_object_size(object_size: i64) -> Self {
        Self {
            object_size,
            ..Self::succeeding(None)
        }
    }
    pub(crate) fn succeeding_exact_object(
        object_size: i64,
        content_type: &str,
        sha256: &str,
    ) -> Self {
        Self {
            object_size,
            object_content_type: Some(content_type.to_owned()),
            object_sha256: Some(sha256.to_owned()),
            ..Self::succeeding(None)
        }
    }
    pub(crate) fn succeeding_with_wrong_upload_key(key: &str) -> Self {
        Self {
            upload_key_override: Some(key.to_owned()),
            ..Self::succeeding(None)
        }
    }
    pub(crate) fn succeeding_with_delayed_exact_head(
        object_size: i64,
        content_type: &str,
        sha256: &str,
        head_started: std::sync::Arc<tokio::sync::Notify>,
        head_release: std::sync::Arc<tokio::sync::Notify>,
    ) -> Self {
        Self {
            head_started: Some(head_started),
            head_release: Some(head_release),
            ..Self::succeeding_exact_object(object_size, content_type, sha256)
        }
    }
    pub(crate) fn succeeding_with_absent_object() -> Self {
        Self {
            object_present: false,
            ..Self::succeeding(None)
        }
    }
    pub(crate) fn succeeding_with_object_presence(
        presence: std::sync::Arc<std::sync::atomic::AtomicBool>,
    ) -> Self {
        Self {
            object_presence: Some(presence),
            ..Self::succeeding(None)
        }
    }
    pub(crate) fn failing_delete() -> Self {
        Self {
            fail_delete: true,
            ..Self::succeeding(None)
        }
    }
    pub(crate) fn failing_delete_with_delayed_effect(
        presence: std::sync::Arc<std::sync::atomic::AtomicBool>,
        release: std::sync::Arc<tokio::sync::Notify>,
        completed: std::sync::Arc<tokio::sync::Notify>,
    ) -> Self {
        Self {
            object_presence: Some(presence.clone()),
            fail_delete: true,
            late_delete: Some(RecordedLateDelete {
                presence,
                release,
                completed,
            }),
            ..Self::succeeding_exact_object(102, "application/octet-stream", &"a".repeat(64))
        }
    }
    pub(crate) fn succeeding_with_delayed_delete(
        object_size: i64,
        delete_started: std::sync::Arc<tokio::sync::Notify>,
        delete_release: std::sync::Arc<tokio::sync::Notify>,
    ) -> Self {
        Self {
            object_size,
            delete_started: Some(delete_started),
            delete_release: Some(delete_release),
            ..Self::succeeding(None)
        }
    }
    pub(crate) fn failing() -> Self {
        Self {
            fail: true,
            ..Self::default()
        }
    }
    pub(crate) fn calls(&self) -> Vec<String> {
        self.calls.lock().expect("storage calls lock").clone()
    }
    pub(crate) fn upload_requests(&self) -> Vec<RecordedUploadRequest> {
        self.upload_requests
            .lock()
            .expect("storage upload requests lock")
            .clone()
    }
    fn record(&self, call: String) -> Result<(), StorageError> {
        self.calls.lock().expect("storage calls lock").push(call);
        if self.fail {
            Err(StorageError::MissingConfig)
        } else {
            Ok(())
        }
    }
}

#[async_trait::async_trait]
impl ObjectStorage for RecordingObjectStorage {
    async fn presign_upload(
        &self,
        key: &str,
        content_type: &str,
        content_length: Option<i64>,
        payload_sha256: Option<&str>,
        _expires: Option<u64>,
    ) -> Result<PresignedUploadResult, StorageError> {
        self.upload_requests
            .lock()
            .expect("storage upload requests lock")
            .push((
                key.into(),
                content_type.into(),
                content_length,
                payload_sha256.map(str::to_owned),
            ));
        self.record(format!("presign_upload:{key}"))?;
        Ok(PresignedUploadResult {
            key: self
                .upload_key_override
                .clone()
                .unwrap_or_else(|| key.to_owned()),
            upload_url: format!("https://upload.invalid/{key}"),
            public_url: self.public_url(key),
            required_headers: Vec::new(),
        })
    }
    async fn presign_exact_upload(
        &self,
        key: &str,
        content_type: &str,
        content_length: i64,
        payload_sha256: &str,
        _expires: Option<u64>,
    ) -> Result<PresignedUploadResult, StorageError> {
        use base64::Engine as _;
        self.upload_requests
            .lock()
            .expect("storage upload requests lock")
            .push((
                key.into(),
                content_type.into(),
                Some(content_length),
                Some(payload_sha256.to_owned()),
            ));
        self.record(format!("presign_upload:{key}"))?;
        let checksum = hex::decode(payload_sha256)
            .map_err(|error| StorageError::InvalidConfig(error.to_string()))?;
        Ok(PresignedUploadResult {
            key: self
                .upload_key_override
                .clone()
                .unwrap_or_else(|| key.to_owned()),
            upload_url: format!("https://upload.invalid/{key}"),
            public_url: self.public_url(key),
            required_headers: vec![
                crate::integrations::storage::PresignedUploadHeader {
                    name: "Content-Length".to_owned(),
                    value: content_length.to_string(),
                },
                crate::integrations::storage::PresignedUploadHeader {
                    name: "Content-Type".to_owned(),
                    value: content_type.to_owned(),
                },
                crate::integrations::storage::PresignedUploadHeader {
                    name: "x-amz-content-sha256".to_owned(),
                    value: payload_sha256.to_owned(),
                },
                crate::integrations::storage::PresignedUploadHeader {
                    name: "x-amz-checksum-sha256".to_owned(),
                    value: base64::engine::general_purpose::STANDARD.encode(checksum),
                },
            ],
        })
    }
    async fn presign_download(
        &self,
        key: &str,
        _expires: Option<u64>,
    ) -> Result<String, StorageError> {
        self.record(format!("presign_download:{key}"))?;
        Ok(format!("https://download.invalid/{key}"))
    }
    async fn head(&self, key: &str) -> Result<Option<StorageObjectHead>, StorageError> {
        self.record(format!("head:{key}"))?;
        if let (Some(started), Some(release)) = (&self.head_started, &self.head_release) {
            started.notify_one();
            release.notified().await;
        }
        if !self.object_present
            || self
                .object_presence
                .as_ref()
                .is_some_and(|presence| !presence.load(std::sync::atomic::Ordering::SeqCst))
        {
            return Ok(None);
        }
        Ok(Some(StorageObjectHead {
            size: self.object_size,
            content_type: self.object_content_type.clone(),
            payload_sha256: self.object_sha256.clone(),
        }))
    }
    async fn delete(&self, key: &str) -> Result<(), StorageError> {
        self.record(format!("delete:{key}"))?;
        if self.fail_delete {
            if let Some(effect) = &self.late_delete {
                let presence = effect.presence.clone();
                let release = effect.release.clone();
                let completed = effect.completed.clone();
                // Model a provider accepting DELETE while its response is lost. The remote
                // effect survives the caller's returned error and finishes independently.
                tokio::spawn(async move {
                    release.notified().await;
                    presence.store(false, std::sync::atomic::Ordering::SeqCst);
                    completed.notify_one();
                });
            }
            return Err(StorageError::DeleteObject(
                "injected delete failure".to_owned(),
            ));
        }
        if let (Some(started), Some(release)) = (&self.delete_started, &self.delete_release) {
            started.notify_one();
            release.notified().await;
        }
        if let Some(presence) = &self.object_presence {
            presence.store(false, std::sync::atomic::Ordering::SeqCst);
        }
        Ok(())
    }
    fn public_url(&self, key: &str) -> Option<String> {
        self.public_base
            .as_ref()
            .map(|base| format!("{}/{key}", base.trim_end_matches('/')))
    }
}

const DATABASE_PREFIX: &str = "bittery_test_";
const MAX_POSTGRES_IDENTIFIER_LEN: usize = 63;

pub(crate) struct ApiTestResponse {
    pub status: StatusCode,
    #[allow(dead_code)]
    pub headers: HeaderMap,
    pub body: Value,
    pub body_bytes: usize,
}

impl ApiTestResponse {
    pub(crate) fn assert_contract_status(&self) {
        if self.status.is_success() {
            assert!(
                !self.body.get("status").is_some_and(Value::is_number),
                "success response unexpectedly used a problem body: {}",
                self.body
            );
            return;
        }

        assert_eq!(
            self.body["status"],
            json!(self.status.as_u16()),
            "problem status must match the HTTP status: {}",
            self.body
        );
        assert!(
            self.body["code"].is_string(),
            "problem response requires a stable code: {}",
            self.body
        );
    }
}

#[derive(Clone)]
pub(crate) struct ApiTestApp {
    pub pool: PgPool,
    pub state: AppState,
    router: Router,
}

pub(crate) fn create_test_router(state: AppState) -> Router {
    create_app(state, EdgeHttpConfig::default())
}

impl ApiTestApp {
    pub(crate) async fn api_bytes(
        &self,
        method: Method,
        uri: &str,
        body: Vec<u8>,
        headers: HeaderMap,
    ) -> ApiTestResponse {
        let mut builder = Request::builder().method(method.clone()).uri(uri);
        for (name, value) in &headers {
            builder = builder.header(name, value);
        }
        let response = self
            .router
            .clone()
            .oneshot(
                builder
                    .body(Body::from(body))
                    .expect("API test request should build"),
            )
            .await
            .expect("API test request should resolve");
        let status = response.status();
        let headers = response.headers().clone();
        let bytes = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("API response body should be readable");
        let body = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes)
                .unwrap_or_else(|_| json!({ "raw": String::from_utf8_lossy(&bytes) }))
        };
        let response = ApiTestResponse {
            status,
            headers,
            body,
            body_bytes: bytes.len(),
        };
        validate_openapi_response(&method, uri, &response);
        response
    }

    pub(crate) async fn api_json(
        &self,
        method: Method,
        uri: &str,
        payload: Option<Value>,
        mut headers: HeaderMap,
    ) -> ApiTestResponse {
        if method == Method::PATCH {
            headers.insert(
                CONTENT_TYPE,
                HeaderValue::from_static("application/merge-patch+json"),
            );
        }
        let mut builder = Request::builder().method(method.clone()).uri(uri);
        for (name, value) in &headers {
            builder = builder.header(name, value);
        }
        let body = payload
            .map(|value| Body::from(value.to_string()))
            .unwrap_or_else(Body::empty);
        let response = self
            .router
            .clone()
            .oneshot(builder.body(body).expect("API test request should build"))
            .await
            .expect("API test request should resolve");
        let status = response.status();
        let headers = response.headers().clone();
        let bytes = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("API response body should read");
        let body = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes)
                .unwrap_or_else(|_| json!({ "raw": String::from_utf8_lossy(&bytes) }))
        };

        let response = ApiTestResponse {
            status,
            headers,
            body,
            body_bytes: bytes.len(),
        };
        validate_openapi_response(&method, uri, &response);
        response
    }

    pub(crate) async fn issue_session(
        &self,
        user_id: &str,
    ) -> crate::domains::sessions::service::VerifiedSession {
        let client_id = format!("integration-test-{}", next_test_client_id());
        self.state
            .sessions
            .issue_session_for_tests(user_id, "desktop", Some(client_id.as_str()))
            .await
    }

    pub(crate) async fn post_public_json(
        &self,
        path: &str,
        payload: Value,
        headers: HeaderMap,
    ) -> ApiTestResponse {
        let mut builder = Request::builder().method("POST").uri(path);
        for (name, value) in &headers {
            builder = builder.header(name, value);
        }

        let response = self
            .router
            .clone()
            .oneshot(
                builder
                    .body(Body::from(payload.to_string()))
                    .expect("public test request should build"),
            )
            .await
            .expect("public test request should resolve");

        let status = response.status();
        let headers = response.headers().clone();
        let bytes = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("public response body should be readable");
        let body = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes)
                .unwrap_or_else(|_| json!({ "raw": String::from_utf8_lossy(&bytes) }))
        };

        ApiTestResponse {
            status,
            headers,
            body,
            body_bytes: bytes.len(),
        }
    }
}

fn validate_openapi_response(method: &Method, uri: &str, response: &ApiTestResponse) {
    static DOCUMENT: OnceLock<Value> = OnceLock::new();
    let document = DOCUMENT.get_or_init(|| {
        serde_json::from_str(crate::openapi_json().as_str())
            .expect("generated OpenAPI should be valid JSON")
    });
    let request_path = uri
        .split('?')
        .next()
        .expect("request URI should have a path");
    let Some((path_template, operation)) = matching_operation(document, method, request_path)
    else {
        return;
    };
    let status = response.status.as_u16().to_string();
    let responses = operation["responses"]
        .as_object()
        .expect("OpenAPI responses should be an object");
    let declared = responses
        .get(&status)
        .or_else(|| responses.get("default"))
        .unwrap_or_else(|| {
            panic!("{method} {path_template} does not declare response status {status}")
        });
    if matches!(
        response.status,
        StatusCode::TOO_MANY_REQUESTS | StatusCode::SERVICE_UNAVAILABLE
    ) {
        let retry_after = response
            .headers
            .get("retry-after")
            .unwrap_or_else(|| {
                panic!("{method} {path_template} status {status} requires Retry-After")
            })
            .to_str()
            .expect("Retry-After should contain visible ASCII")
            .parse::<u32>()
            .expect("Retry-After should use delta-seconds");
        assert!(
            (1..=crate::http::error::MAX_RETRY_AFTER_SECONDS).contains(&retry_after),
            "{method} {path_template} status {status} Retry-After must be bounded"
        );
    }
    let content = declared.get("content").and_then(Value::as_object);
    if response.body.is_null() && content.is_none_or(serde_json::Map::is_empty) {
        return;
    }
    let actual_content_type = response
        .headers
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .expect("a response with a contract body requires Content-Type");
    let media = content
        .and_then(|content| content.get(actual_content_type))
        .unwrap_or_else(|| {
            panic!(
                "{method} {path_template} status {status} does not declare {actual_content_type}"
            )
        });
    if let Some(schema) = media.get("schema") {
        if let Err(error) = validate_schema(document, schema, &response.body, "$") {
            panic!("{method} {path_template} status {status} response violates OpenAPI: {error}");
        }
    }
    if let Some(headers) = declared.get("headers").and_then(Value::as_object) {
        // Two contract headers are conditional by design: an idempotent route sets
        // `Idempotency-Replayed` only on a replay, and a paged authority read sets
        // `Bittery-Next-Cursor` only when another page follows.
        for name in headers.keys().filter(|name| {
            !matches!(
                name.as_str(),
                "Idempotency-Replayed" | "Bittery-Next-Cursor"
            )
        }) {
            let value = response.headers.get(name).unwrap_or_else(|| {
                panic!("{method} {path_template} status {status} requires response header {name}")
            });
            if let Some(schema) = headers[name].get("schema") {
                let value = Value::String(
                    value
                        .to_str()
                        .expect("contract response headers should be visible ASCII")
                        .to_string(),
                );
                if let Err(error) = validate_schema(document, schema, &value, name) {
                    panic!(
                        "{method} {path_template} status {status} header violates OpenAPI: {error}"
                    );
                }
            }
        }
    }
}

fn matching_operation<'a>(
    document: &'a Value,
    method: &Method,
    request_path: &str,
) -> Option<(&'a str, &'a Value)> {
    let method = method.as_str().to_ascii_lowercase();
    document["paths"]
        .as_object()?
        .iter()
        .filter(|(template, _)| path_matches(template, request_path))
        .filter_map(|(template, item)| {
            item.get(&method).map(|operation| {
                let literal_segments = template
                    .split('/')
                    .filter(|segment| !segment.starts_with('{'))
                    .count();
                (literal_segments, template.as_str(), operation)
            })
        })
        .max_by_key(|(literal_segments, _, _)| *literal_segments)
        .map(|(_, template, operation)| (template, operation))
}

fn path_matches(template: &str, request_path: &str) -> bool {
    let template = template.trim_matches('/').split('/').collect::<Vec<_>>();
    let request = request_path
        .trim_matches('/')
        .split('/')
        .collect::<Vec<_>>();
    template.len() == request.len()
        && template.iter().zip(request).all(|(expected, actual)| {
            (!actual.is_empty() && expected.starts_with('{') && expected.ends_with('}'))
                || *expected == actual
        })
}

fn validate_schema(
    document: &Value,
    schema: &Value,
    instance: &Value,
    pointer: &str,
) -> Result<(), String> {
    if let Some(reference) = schema.get("$ref").and_then(Value::as_str) {
        let target = document
            .pointer(reference.strip_prefix('#').ok_or_else(|| {
                format!("{pointer}: external schema reference is unsupported: {reference}")
            })?)
            .ok_or_else(|| format!("{pointer}: unresolved schema reference {reference}"))?;
        return validate_schema(document, target, instance, pointer);
    }
    if let Some(options) = schema.get("oneOf").and_then(Value::as_array) {
        let matches = options
            .iter()
            .filter(|option| validate_schema(document, option, instance, pointer).is_ok())
            .count();
        if matches != 1 {
            return Err(format!(
                "{pointer}: expected exactly one oneOf schema, matched {matches}"
            ));
        }
    }
    if let Some(values) = schema.get("enum").and_then(Value::as_array) {
        if !values.contains(instance) {
            return Err(format!(
                "{pointer}: value {instance} is outside enum {values:?}"
            ));
        }
    }
    if let Some(schema_type) = schema.get("type") {
        let accepts = match schema_type {
            Value::String(kind) => instance_has_type(instance, kind),
            Value::Array(kinds) => kinds
                .iter()
                .filter_map(Value::as_str)
                .any(|kind| instance_has_type(instance, kind)),
            _ => true,
        };
        if !accepts {
            return Err(format!(
                "{pointer}: {instance} does not match type {schema_type}"
            ));
        }
    }
    if let Some(object) = instance.as_object() {
        if let Some(required) = schema.get("required").and_then(Value::as_array) {
            for name in required.iter().filter_map(Value::as_str) {
                if !object.contains_key(name) {
                    return Err(format!("{pointer}: missing required property {name}"));
                }
            }
        }
        if let Some(properties) = schema.get("properties").and_then(Value::as_object) {
            for (name, value) in object {
                if let Some(property_schema) = properties.get(name) {
                    validate_schema(
                        document,
                        property_schema,
                        value,
                        &format!("{pointer}/{name}"),
                    )?;
                } else if schema.get("additionalProperties") == Some(&Value::Bool(false)) {
                    return Err(format!("{pointer}: unexpected property {name}"));
                } else if let Some(additional_schema) = schema
                    .get("additionalProperties")
                    .filter(|value| value.is_object())
                {
                    validate_schema(
                        document,
                        additional_schema,
                        value,
                        &format!("{pointer}/{name}"),
                    )?;
                }
            }
        }
    }
    if let Some(array) = instance.as_array() {
        if let Some(minimum) = schema.get("minItems").and_then(Value::as_u64) {
            if array.len() < minimum as usize {
                return Err(format!("{pointer}: array is shorter than {minimum}"));
            }
        }
        if let Some(maximum) = schema.get("maxItems").and_then(Value::as_u64) {
            if array.len() > maximum as usize {
                return Err(format!("{pointer}: array is longer than {maximum}"));
            }
        }
        if let Some(item_schema) = schema.get("items") {
            for (index, value) in array.iter().enumerate() {
                validate_schema(document, item_schema, value, &format!("{pointer}/{index}"))?;
            }
        }
    }
    if let Some(value) = instance.as_str() {
        if let Some(minimum) = schema.get("minLength").and_then(Value::as_u64) {
            if value.chars().count() < minimum as usize {
                return Err(format!("{pointer}: string is shorter than {minimum}"));
            }
        }
        if let Some(maximum) = schema.get("maxLength").and_then(Value::as_u64) {
            if value.chars().count() > maximum as usize {
                return Err(format!("{pointer}: string is longer than {maximum}"));
            }
        }
        if let Some(pattern) = schema.get("pattern").and_then(Value::as_str) {
            let pattern = regex::Regex::new(pattern)
                .map_err(|error| format!("{pointer}: invalid contract pattern: {error}"))?;
            if !pattern.is_match(value) {
                return Err(format!("{pointer}: string does not match {pattern}"));
            }
        }
    }
    if let Some(value) = instance.as_f64() {
        if let Some(minimum) = schema.get("minimum").and_then(Value::as_f64) {
            if value < minimum {
                return Err(format!("{pointer}: number is less than {minimum}"));
            }
        }
        if let Some(maximum) = schema.get("maximum").and_then(Value::as_f64) {
            if value > maximum {
                return Err(format!("{pointer}: number is greater than {maximum}"));
            }
        }
    }
    Ok(())
}

fn instance_has_type(instance: &Value, schema_type: &str) -> bool {
    match schema_type {
        "null" => instance.is_null(),
        "boolean" => instance.is_boolean(),
        "integer" => instance.as_i64().is_some() || instance.as_u64().is_some(),
        "number" => instance.is_number(),
        "string" => instance.is_string(),
        "array" => instance.is_array(),
        "object" => instance.is_object(),
        _ => true,
    }
}

fn next_test_client_id() -> u64 {
    static NEXT_CLIENT_ID: AtomicU64 = AtomicU64::new(1);
    NEXT_CLIENT_ID.fetch_add(1, Ordering::Relaxed)
}

pub(crate) fn authenticated_json_headers(token: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    headers.insert(
        "bittery-client-platform",
        HeaderValue::from_static("desktop"),
    );
    headers.insert(
        "bittery-client-id",
        HeaderValue::from_static("integration-test"),
    );
    headers.insert(
        AUTHORIZATION,
        HeaderValue::from_str(&format!("Bearer {token}"))
            .expect("authorization header should be valid"),
    );
    headers
}

fn env_lock() -> &'static tokio::sync::Mutex<()> {
    static LOCK: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| tokio::sync::Mutex::new(()))
}

pub(crate) struct EnvLockGuard {
    _guard: tokio::sync::MutexGuard<'static, ()>,
}

pub(crate) async fn acquire_env_lock_async() -> EnvLockGuard {
    EnvLockGuard {
        _guard: env_lock().lock().await,
    }
}

/// Sets env vars for the duration of a test and restores them on drop, so an
/// assertion failure unwinding out of the test body cannot poison later tests.
pub(crate) struct EnvVarGuard {
    previous: Vec<(String, Option<String>)>,
}

impl EnvVarGuard {
    pub(crate) fn set(vars: &[(&str, &str)]) -> Self {
        let mut previous = Vec::new();
        for (key, value) in vars {
            previous.push(((*key).to_string(), std::env::var(key).ok()));
            unsafe { std::env::set_var(key, value) };
        }
        Self { previous }
    }
}

impl Drop for EnvVarGuard {
    fn drop(&mut self) {
        for (key, previous) in &self.previous {
            match previous {
                Some(value) => unsafe { std::env::set_var(key, value) },
                None => unsafe { std::env::remove_var(key) },
            }
        }
    }
}

pub(crate) async fn seed_user(pool: &PgPool, user_id: &str, name: &str, email: &str) {
    seed_user_with_kdf(pool, user_id, name, email, 600_000).await;
}

pub(crate) async fn seed_user_with_kdf(
    pool: &PgPool,
    user_id: &str,
    name: &str,
    email: &str,
    kdf_iterations: i32,
) {
    query(
		"INSERT INTO \"user\" (id, name, email, email_verified, secret_key_hint, encrypted_master_key, recovery_key_hint, srp_salt, srp_verifier, public_key, encrypted_private_key, kdf_algorithm, kdf_iterations, kdf_schema_version) VALUES ($1, $2, $3, true, NULL, NULL, NULL, $4, $5, $6, $7, 'pbkdf2-sha256', $8, 1)",
	)
	.bind(user_id)
	.bind(name)
	.bind(email)
	.bind("salt")
	.bind("verifier")
	.bind("public-key")
	.bind("encrypted-private-key")
	.bind(kdf_iterations)
	.execute(pool)
	.await
	.expect("user should seed");
}

pub(crate) async fn seed_team(
    pool: &PgPool,
    team_id: &str,
    name: &str,
    owner_user_id: &str,
    team_type: &str,
    billing_plan: &str,
    billing_status: &str,
) {
    query(
		"INSERT INTO team (id, name, owner_id, type, billing_plan, billing_status) VALUES ($1, $2, $3, $4::team_type, $5::billing_plan, $6::billing_status)",
	)
	.bind(team_id)
	.bind(name)
	.bind(owner_user_id)
	.bind(team_type)
	.bind(billing_plan)
	.bind(billing_status)
	.execute(pool)
	.await
	.expect("team should seed");
}

pub(crate) async fn assign_user_to_team(pool: &PgPool, user_id: &str, team_id: &str, role: &str) {
    query("UPDATE \"user\" SET team_id = $1, role = $2::team_role WHERE id = $3")
        .bind(team_id)
        .bind(role)
        .bind(user_id)
        .execute(pool)
        .await
        .expect("user team should update");
}

pub(crate) async fn seed_vault(
    pool: &PgPool,
    vault_id: &str,
    name: &str,
    vault_type: &str,
    created_by_id: &str,
    team_id: Option<&str>,
) {
    query(
		"INSERT INTO vault (id, name, type, created_by_id, team_id) VALUES ($1, $2, $3::vault_type, $4, $5)",
	)
	.bind(vault_id)
	.bind(name)
	.bind(vault_type)
	.bind(created_by_id)
	.bind(team_id)
	.execute(pool)
	.await
	.expect("vault should seed");
}

pub(crate) async fn seed_vault_key(
    pool: &PgPool,
    vault_key_id: &str,
    vault_id: &str,
    user_id: &str,
    encrypted_vault_key: &str,
    role: &str,
) {
    query(
		"INSERT INTO vault_key (id, vault_id, user_id, encrypted_vault_key, role) VALUES ($1, $2, $3, $4, $5::vault_role)",
	)
	.bind(vault_key_id)
	.bind(vault_id)
	.bind(user_id)
	.bind(encrypted_vault_key)
	.bind(role)
	.execute(pool)
	.await
	.expect("vault key should seed");
}

pub(crate) async fn seed_item(
    pool: &PgPool,
    item_id: &str,
    vault_id: &str,
    category: &str,
    encrypted_data: &str,
    encryption_iv: &str,
    last_modified_by: &str,
) {
    // A freshly seeded item sits at version 1, so its ciphertext is bound to encryption
    // version 1 and to the seeding user — the same context item creation writes in production.
    query(
		"INSERT INTO item (id, vault_id, category, encrypted_data, encryption_iv, last_modified_by, encryption_version, encrypted_by_user_id) VALUES ($1, $2, $3::item_category, $4, $5, $6, 1, $6)",
	)
	.bind(item_id)
	.bind(vault_id)
	.bind(category)
	.bind(encrypted_data)
	.bind(encryption_iv)
	.bind(last_modified_by)
	.execute(pool)
	.await
	.expect("item should seed");
}

/// Provision an empty test database WITHOUT running migrations.
///
/// Used by migration-level tests that need to apply the migration chain
/// manually (e.g. to reproduce a legacy row shape before a backfill migration).
pub(crate) async fn with_raw_test_db<T, F, Fut>(test_name: &str, test_fn: F) -> T
where
    F: FnOnce(PgPool) -> Fut,
    Fut: Future<Output = T>,
{
    let database = TestDatabase::create(test_name).await;
    let pool = db::connect(&database.database_url)
        .await
        .expect("test database should connect");

    let result = std::panic::AssertUnwindSafe(test_fn(pool))
        .catch_unwind()
        .await;

    database.cleanup().await;

    match result {
        Ok(result) => result,
        Err(panic_payload) => std::panic::resume_unwind(panic_payload),
    }
}

pub(crate) async fn with_api_test_app<T, F, Fut>(test_name: &str, test_fn: F) -> T
where
    F: FnOnce(ApiTestApp) -> Fut,
    Fut: Future<Output = T>,
{
    with_api_test_app_state(test_name, |state| state, test_fn).await
}

pub(crate) async fn with_api_test_app_state<T, C, F, Fut>(
    test_name: &str,
    configure_state: C,
    test_fn: F,
) -> T
where
    C: FnOnce(AppState) -> AppState,
    F: FnOnce(ApiTestApp) -> Fut,
    Fut: Future<Output = T>,
{
    let database = TestDatabase::create_migrated(test_name).await;
    let pool = db::connect(&database.database_url)
        .await
        .expect("test database should connect");

    let state = AppState::from_pool(pool.clone());
    let object_storage =
        crate::integrations::storage::object_storage_from_config(&state.config.storage)
            .expect("test storage configuration should be complete");
    let state = configure_state(state.with_object_storage(object_storage));
    let router = create_test_router(state.clone());

    let result = std::panic::AssertUnwindSafe(test_fn(ApiTestApp {
        pool,
        state,
        router,
    }))
    .catch_unwind()
    .await;

    database.cleanup().await;

    match result {
        Ok(result) => result,
        Err(panic_payload) => std::panic::resume_unwind(panic_payload),
    }
}

struct TestDatabase {
    admin_database_url: String,
    database_url: String,
    name: String,
}

/// A migrated database that every test copies, which is much cheaper than running the whole
/// migration chain again. The name carries the checksum of the migrations, so runs share it.
static MIGRATED_TEMPLATE: tokio::sync::OnceCell<String> = tokio::sync::OnceCell::const_new();

async fn build_migrated_template() -> String {
    load_dotenv_once();
    let base_database_url = std::env::var("DATABASE_URL")
        .expect("DATABASE_URL must be set to run server integration tests");
    let migrations = sqlx::migrate::Migrator::new(db::default_migrations_dir())
        .await
        .expect("migrations should load");
    let mut checksum = Sha256::new();
    for migration in migrations.iter() {
        checksum.update(&migration.checksum);
    }
    let checksum = hex::encode(&checksum.finalize()[..8]);
    let template = format!("{DATABASE_PREFIX}template_{checksum}");
    let mut admin = PgConnection::connect(&admin_database_url(&base_database_url))
        .await
        .expect("admin database should connect");
    // Two test processes may start together. The lock ends with this connection.
    query("SELECT pg_advisory_lock(hashtext('bittery_test_template'))")
        .execute(&mut admin)
        .await
        .expect("template lock should be granted");
    let exists: bool = query_scalar("SELECT EXISTS (SELECT FROM pg_database WHERE datname = $1)")
        .bind(&template)
        .fetch_one(&mut admin)
        .await
        .expect("template lookup should run");
    if !exists {
        // Migrated under another name, so an interrupted run never leaves a half-built template.
        let database = TestDatabase::create("template_build").await;
        let pool = db::connect(&database.database_url)
            .await
            .expect("template database should connect");
        db::run_migrations(&pool)
            .await
            .expect("test database migrations should run");
        pool.close().await;
        query(AssertSqlSafe(format!(
            "ALTER DATABASE {} RENAME TO {template}",
            database.name
        )))
        .execute(&mut admin)
        .await
        .expect("template database should be published");
    }
    template
}

impl TestDatabase {
    async fn create(test_name: &str) -> Self {
        Self::create_from(test_name, "template1").await
    }

    async fn create_migrated(test_name: &str) -> Self {
        let template = MIGRATED_TEMPLATE.get_or_init(build_migrated_template).await;
        Self::create_from(test_name, template).await
    }

    async fn create_from(test_name: &str, template: &str) -> Self {
        load_dotenv_once();
        let base_database_url = std::env::var("DATABASE_URL")
            .expect("DATABASE_URL must be set to run server integration tests");
        let admin_database_url = admin_database_url(&base_database_url);
        let name = next_database_name(test_name);
        let database_url = database_url_for_name(&base_database_url, &name);
        let admin_pool = db::connect(&admin_database_url)
            .await
            .expect("admin database should connect");

        query(AssertSqlSafe(format!(
            "CREATE DATABASE {name} TEMPLATE {template}"
        )))
        .execute(&admin_pool)
        .await
        .expect("test database should be created");

        Self {
            admin_database_url,
            database_url,
            name,
        }
    }

    async fn cleanup(self) {
        let admin_pool = db::connect(&self.admin_database_url)
            .await
            .expect("admin database should reconnect for cleanup");

        query(
			"SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE datname = $1 AND pid <> pg_backend_pid()",
		)
		.bind(&self.name)
		.execute(&admin_pool)
		.await
		.expect("test database connections should terminate");

        query(AssertSqlSafe(format!(
            "DROP DATABASE IF EXISTS {}",
            self.name
        )))
        .execute(&admin_pool)
        .await
        .expect("test database should drop");
    }
}

fn admin_database_url(database_url: &str) -> String {
    let mut url = Url::parse(database_url).expect("DATABASE_URL should be a valid URL");
    url.set_path("/postgres");
    url.to_string()
}

fn database_url_for_name(database_url: &str, name: &str) -> String {
    let mut url = Url::parse(database_url).expect("DATABASE_URL should be a valid URL");
    url.set_path(&format!("/{name}"));
    url.to_string()
}

fn sanitize_test_name(test_name: &str) -> String {
    test_name
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect()
}

fn next_database_name(test_name: &str) -> String {
    let sanitized = sanitize_test_name(test_name);
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time should be after unix epoch")
        .as_millis();
    let sequence = next_test_database_sequence();
    let suffix = format!("_{millis:x}_{sequence:x}");
    let available_name_len =
        MAX_POSTGRES_IDENTIFIER_LEN.saturating_sub(DATABASE_PREFIX.len() + suffix.len());
    let truncated = sanitized
        .chars()
        .take(available_name_len)
        .collect::<String>();
    format!("{DATABASE_PREFIX}{truncated}{suffix}")
}

fn next_test_database_sequence() -> u64 {
    static NEXT_DATABASE_SEQUENCE: AtomicU64 = AtomicU64::new(1);
    NEXT_DATABASE_SEQUENCE.fetch_add(1, Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use std::panic::AssertUnwindSafe;

    use futures_util::FutureExt;
    use rand::random;

    use super::*;

    #[test]
    fn openapi_path_matching_requires_real_nonempty_path_segments() {
        assert!(path_matches(
            "/api/v1/vaults/{vaultId}/items/{itemId}",
            "/api/v1/vaults/vault_fixture/items/item_fixture"
        ));
        assert!(!path_matches(
            "/api/v1/vaults/{vaultId}/items/{itemId}",
            "/api/v1/vaults//items/item_fixture"
        ));
        assert!(!path_matches(
            "/api/v1/vaults/{vaultId}/items/{itemId}",
            "/api/v1/vaults/vault_fixture/items"
        ));
    }

    #[test]
    fn response_schema_validation_resolves_refs_and_required_properties() {
        let document = json!({
            "components": { "schemas": {
                "Response": {
                    "type": "object",
                    "required": ["id"],
                    "properties": { "id": { "type": "string", "minLength": 1 } },
                    "additionalProperties": false
                }
            }}
        });
        let schema = json!({ "$ref": "#/components/schemas/Response" });

        assert!(validate_schema(&document, &schema, &json!({ "id": "item_1" }), "$").is_ok());
        assert!(validate_schema(&document, &schema, &json!({}), "$").is_err());
        assert!(validate_schema(
            &document,
            &schema,
            &json!({ "id": "item_1", "unknown": true }),
            "$"
        )
        .is_err());
    }

    #[test]
    fn response_schema_validation_keeps_one_of_exclusive() {
        let document = json!({});
        let schema = json!({
            "oneOf": [
                { "type": "object" },
                { "type": "object" }
            ]
        });

        assert!(validate_schema(&document, &schema, &json!({}), "$").is_err());
    }

    #[tokio::test]
    async fn with_api_test_app_drops_database_after_panic() {
        let test_name = format!("cleanup_after_panic_{:016x}", random::<u64>());
        let database_name_like = format!("{}{test_name}%", DATABASE_PREFIX);

        assert_eq!(count_test_databases_matching(&database_name_like).await, 0);

        let panic_result = AssertUnwindSafe(with_api_test_app(&test_name, |_app| async move {
            panic!("intentional panic to verify cleanup");
        }))
        .catch_unwind()
        .await;

        assert!(panic_result.is_err());
        assert_eq!(count_test_databases_matching(&database_name_like).await, 0);
    }

    async fn count_test_databases_matching(pattern: &str) -> i64 {
        load_dotenv_once();
        let base_database_url = std::env::var("DATABASE_URL")
            .expect("DATABASE_URL must be set to run server integration tests");
        let admin_pool = db::connect(&admin_database_url(&base_database_url))
            .await
            .expect("admin database should connect");

        query_scalar::<_, i64>("SELECT COUNT(*)::BIGINT FROM pg_database WHERE datname LIKE $1")
            .bind(pattern)
            .fetch_one(&admin_pool)
            .await
            .expect("test databases should count")
    }
}
