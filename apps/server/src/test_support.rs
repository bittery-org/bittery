use std::{
    collections::HashMap,
    future::Future,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, LazyLock, Mutex, OnceLock,
    },
    time::{SystemTime, UNIX_EPOCH},
};

fn load_dotenv_once() {
    static LOADED: OnceLock<()> = OnceLock::new();
    LOADED.get_or_init(|| {
        dotenvy::dotenv().ok();
    });
}

use axum::{
    body::{to_bytes, Body, Bytes},
    http::{
        header::{AUTHORIZATION, CONTENT_TYPE},
        HeaderMap, HeaderValue, Method, Request, StatusCode,
    },
    Router,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use bittery_crypto_core::{
    srp6a::SrpClient, EncryptedData, VaultKeyWrapContext, WrappedVaultKeyData,
};
use futures_util::FutureExt;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::{query, query_scalar, AssertSqlSafe, Connection, PgConnection, PgPool};
use tokio::sync::Notify;
use tower::util::ServiceExt;
use tracing_subscriber::util::SubscriberInitExt;
use url::Url;

use crate::integrations::storage::{ObjectStorage, StorageError};
use crate::{create_app, db, AppState, EdgeHttpConfig};

/// A point in the transaction that deletes an Account. A test can stop one request there.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum AccountDeletionPoint {
    Decided,
    BeforeCommit,
}

#[derive(Default)]
pub(crate) struct AccountDeletionPause {
    entered: Notify,
    release: Notify,
}

impl AccountDeletionPause {
    pub(crate) async fn wait_until_entered(&self) {
        self.entered.notified().await;
    }

    pub(crate) fn release(&self) {
        self.release.notify_one();
    }
}

type PausedDeletions = HashMap<(AccountDeletionPoint, String), Arc<AccountDeletionPause>>;
static PAUSED_DELETIONS: LazyLock<Mutex<PausedDeletions>> = LazyLock::new(Mutex::default);

/// The first request with this ID that comes to the point waits there until the test lets it go on.
pub(crate) fn pause_account_deletion(
    at: AccountDeletionPoint,
    request_id: &str,
) -> Arc<AccountDeletionPause> {
    let pause = Arc::<AccountDeletionPause>::default();
    let mut paused = PAUSED_DELETIONS.lock().unwrap();
    paused.insert((at, request_id.to_owned()), pause.clone());
    pause
}

pub(crate) async fn account_deletion_came_to(at: AccountDeletionPoint, request_id: &str) {
    let pause = PAUSED_DELETIONS
        .lock()
        .unwrap()
        .remove(&(at, request_id.to_owned()));
    if let Some(pause) = pause {
        pause.entered.notify_one();
        pause.release.notified().await;
    }
}

pub(crate) fn assert_problem(body: &Value, code: &str, detail: &str) {
    assert_eq!(body["code"], json!(code));
    assert_eq!(body["detail"], json!(detail));
}

pub(crate) fn assert_invalid_params_error(body: &Value) {
    assert!(
        body["code"].is_string(),
        "unexpected invalid params body: {body}"
    );
    let message = body["detail"]
        .as_str()
        .unwrap_or_default()
        .to_ascii_lowercase();
    assert!(
        (matches!(
            body["code"].as_str(),
            Some("INVALID_REQUEST" | "INVALID_JSON")
        ) || message.contains("invalid")),
        "unexpected invalid params body: {body}"
    );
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
    fail: bool,
    public_base: Option<String>,
    object_size: i64,
    /// What was uploaded, by its key. Without it every object is there.
    uploads: Option<std::sync::Mutex<std::collections::HashMap<String, i64>>>,
    fail_delete: bool,
    head_started: Option<std::sync::Arc<tokio::sync::Notify>>,
    head_release: Option<std::sync::Arc<tokio::sync::Notify>>,
    silent: bool,
}

impl RecordingObjectStorage {
    pub(crate) fn succeeding(public_base: Option<&str>) -> Self {
        Self {
            calls: std::sync::Mutex::new(Vec::new()),
            fail: false,
            public_base: public_base.map(str::to_owned),
            object_size: 1,
            uploads: None,
            fail_delete: false,
            head_started: None,
            head_release: None,
            silent: false,
        }
    }
    /// Accepts every request and never answers it.
    pub(crate) fn silent() -> Self {
        Self {
            silent: true,
            ..Self::succeeding(None)
        }
    }
    async fn answer(&self) {
        if self.silent {
            std::future::pending::<()>().await;
        }
    }
    pub(crate) fn succeeding_with_object_size(object_size: i64) -> Self {
        Self {
            object_size,
            ..Self::succeeding(None)
        }
    }
    /// Has only what `upload` has put there.
    pub(crate) fn empty() -> Self {
        Self {
            uploads: Some(std::sync::Mutex::default()),
            ..Self::succeeding(None)
        }
    }
    pub(crate) fn upload(&self, key: &str, size: i64) {
        let uploads = self.uploads.as_ref().expect("an empty storage");
        let mut uploads = uploads.lock().expect("uploads lock");
        uploads.insert(key.to_owned(), size);
    }
    pub(crate) fn succeeding_with_delayed_head(
        object_size: i64,
        head_started: std::sync::Arc<tokio::sync::Notify>,
        head_release: std::sync::Arc<tokio::sync::Notify>,
    ) -> Self {
        Self {
            head_started: Some(head_started),
            head_release: Some(head_release),
            ..Self::succeeding_with_object_size(object_size)
        }
    }
    pub(crate) fn failing_delete() -> Self {
        Self {
            fail_delete: true,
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
    fn record(&self, call: String) -> Result<(), StorageError> {
        self.calls.lock().expect("storage calls lock").push(call);
        if self.fail {
            Err(StorageError::MissingConfig)
        } else {
            Ok(())
        }
    }
}

/// What this thread writes into the log of the Server until the guard goes.
#[derive(Clone, Default)]
pub(crate) struct Log(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

impl Log {
    pub(crate) fn listen() -> (Self, tracing::subscriber::DefaultGuard) {
        let log = Self::default();
        let writer = log.clone();
        let guard = tracing_subscriber::fmt()
            .with_env_filter("info")
            .with_ansi(false)
            .with_writer(move || writer.clone())
            .set_default();
        (log, guard)
    }
    pub(crate) fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }
}

impl std::io::Write for Log {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().write(bytes)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[async_trait::async_trait]
impl ObjectStorage for RecordingObjectStorage {
    async fn presign_upload(
        &self,
        key: &str,
        _content_type: &str,
        _content_length: Option<i64>,
        _expires: Option<u64>,
    ) -> Result<String, StorageError> {
        self.record(format!("presign_upload:{key}"))?;
        Ok(format!("https://upload.invalid/{key}"))
    }
    async fn presign_download(
        &self,
        key: &str,
        _expires: Option<u64>,
    ) -> Result<String, StorageError> {
        self.record(format!("presign_download:{key}"))?;
        Ok(format!("https://download.invalid/{key}"))
    }
    async fn put(&self, key: &str, content_type: &str, bytes: Bytes) -> Result<(), StorageError> {
        self.record(format!("put:{key}:{content_type}:{}", bytes.len()))?;
        self.answer().await;
        Ok(())
    }
    async fn head(&self, key: &str) -> Result<Option<i64>, StorageError> {
        self.record(format!("head:{key}"))?;
        self.answer().await;
        if let (Some(started), Some(release)) = (&self.head_started, &self.head_release) {
            started.notify_one();
            release.notified().await;
        }
        Ok(match &self.uploads {
            None => Some(self.object_size),
            Some(uploads) => uploads.lock().expect("uploads lock").get(key).copied(),
        })
    }
    async fn delete(&self, key: &str) -> Result<(), StorageError> {
        self.record(format!("delete:{key}"))?;
        self.answer().await;
        if self.fail_delete {
            return Err(StorageError::DeleteObject(
                "injected delete failure".to_owned(),
            ));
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
    /// The last part of the link that whoever invites passes on.
    pub(crate) fn invitation_token(&self) -> String {
        let link = self.body["link"].as_str().expect("a link");
        let start = format!("https://bittery.test/open#{TEST_DOOR_KEY}/");
        link.strip_prefix(&start)
            .expect("the whole address")
            .to_owned()
    }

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

impl ApiTestApp {
    /// The same Server after somebody has changed its settings.
    pub(crate) fn restarted_with(&self, settings: &[(&str, &str)]) -> Self {
        let state = with_test_config(self.state.clone(), settings);
        Self {
            pool: self.pool.clone(),
            router: create_test_router(state.clone()),
            state,
        }
    }
}

pub(crate) const TEST_DOOR_KEY: &str = "test-test-test-test-test";
/// How a client calls the Server of the tests.
pub(crate) const TEST_SERVER_NAME: &str = "origin:https://bittery.test";

/// As a client sends them with a new verifier.
pub(crate) fn current_kdf_params() -> serde_json::Value {
    serde_json::to_value(bittery_crypto_core::current_kdf_profile())
        .expect("the profile serializes")
}

/// The whole Server for somebody who knows its address. `door_tests.rs` has those who do not.
pub(crate) fn create_test_router(state: AppState) -> Router {
    create_app(state, EdgeHttpConfig::default()).layer(axum::middleware::map_request(
        |mut request: Request<Body>| async move {
            let secret = HeaderValue::from_static(TEST_DOOR_KEY);
            request
                .headers_mut()
                .insert(crate::domains::door::DOOR_HEADER, secret);
            request
        },
    ))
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

    /// Proves the master password of this User, as a client does for a request that asks for it. Somebody
    /// whose new credentials are only words in a test gets the seeded ones again.
    pub(crate) async fn proof(&self, user_id: &str) -> Value {
        let (email, verifier): (String, String) =
            sqlx::query_as("SELECT email, srp_verifier FROM \"user\" WHERE id = $1")
                .bind(user_id)
                .fetch_one(&self.pool)
                .await
                .expect("the test user should exist");
        let private_key = |verifier: &str| SIGN_INS.lock().unwrap().get(verifier).cloned();
        let private_key = match private_key(&verifier) {
            Some(known) => known,
            None => {
                query("UPDATE \"user\" SET srp_salt = $1, srp_verifier = $2 WHERE id = $3")
                    .bind(SEEDED_SALT)
                    .bind(seeded_verifier())
                    .bind(user_id)
                    .execute(&self.pool)
                    .await
                    .expect("the seeded credentials should be stored");
                private_key(seeded_verifier()).unwrap()
            }
        };
        let client = SrpClient::default();
        let ephemeral = client.generate_ephemeral();
        let attempt = json!({
            "email": email, "clientPublicKey": ephemeral.public, "serverName": TEST_SERVER_NAME,
        });
        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        let path = "/api/v1/auth/login-attempts";
        let attempt = self.api_json(Method::POST, path, Some(attempt), headers);
        let attempt = attempt.await.body;
        let session = client.derive_session(
            &ephemeral.secret,
            attempt["serverPublicKey"]
                .as_str()
                .expect("a sign-in should begin"),
            attempt["salt"].as_str().unwrap(),
            TEST_SERVER_NAME,
            &private_key,
        );
        json!({
            "attemptId": attempt["attemptId"], "clientPublicKey": ephemeral.public,
            "clientProof": session.unwrap().proof,
        })
    }

    /// The same as [`Self::api_json`], with a new proof of whoever has this Session where the route takes one.
    pub(crate) async fn api_json_proved(
        &self,
        method: Method,
        uri: &str,
        mut payload: Option<Value>,
        headers: HeaderMap,
    ) -> ApiTestResponse {
        let takes_a_proof = match uri.strip_prefix("/api/v1/users/me") {
            Some("") => method == Method::DELETE,
            Some("/recovery-key") => method == Method::PUT,
            Some(
                "/password-changes"
                | "/email-changes"
                | "/secret-key-rotations"
                | "/email-change-codes",
            ) => true,
            _ => false,
        };
        if let (true, Some(payload)) = (takes_a_proof, &mut payload) {
            let token = headers[AUTHORIZATION].to_str().unwrap();
            let token = token.strip_prefix("Bearer ").unwrap();
            let session = self.state.sessions.verify_token(token).await.unwrap();
            if let Some(session) = session {
                payload["proof"] = self.proof(&session.user_id).await;
            }
        }
        self.api_json(method, uri, payload, headers).await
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
    let retry_after = response.headers.get("retry-after");
    // Some limits last until somebody does something, so nobody knows a time.
    if response.status == StatusCode::SERVICE_UNAVAILABLE {
        assert!(
            retry_after.is_some(),
            "{method} {path_template} status {status} requires Retry-After"
        );
    }
    if let Some(retry_after) = retry_after {
        let retry_after = retry_after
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
        // An idempotent route sets `Idempotency-Replayed` only on a replay.
        for name in headers
            .keys()
            .filter(|name| name.as_str() != "Idempotency-Replayed")
        {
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

/// Lets the database refuse every new entry of this log, or take them again.
pub(crate) async fn accept_log_entries(app: &ApiTestApp, log: &str, accepted: bool) {
    let change = if accepted {
        "DROP CONSTRAINT refuses_entries"
    } else {
        "ADD CONSTRAINT refuses_entries CHECK (false) NOT VALID"
    };
    query(AssertSqlSafe(format!("ALTER TABLE {log} {change}")))
        .execute(&app.pool)
        .await
        .unwrap();
}

/// Bytes that are the same for the same name.
fn bytes_of<const N: usize>(name: &str) -> [u8; N] {
    let digest = Sha256::digest(name);
    std::array::from_fn(|index| digest[index % digest.len()])
}

/// The public key of a person, another one for each name.
pub(crate) fn public_key(name: &str) -> String {
    let private_key = format!("BSK1-{}", STANDARD.encode(bytes_of::<32>(name)));
    bittery_crypto_core::public_key_from_private(&private_key).expect("the seed should be valid")
}

/// What a Vault key looks like that is wrapped for somebody. It opens nothing.
pub(crate) fn vault_key_for_member(name: &str) -> String {
    format!("BWK1-{}", STANDARD.encode(bytes_of::<1168>(name)))
}

/// The same for the one that an owner keeps, which names what it is for.
pub(crate) fn own_vault_key(vault_id: &str, user_id: &str, key_version: i32) -> String {
    let context = VaultKeyWrapContext::new(vault_id, user_id, key_version as u64);
    let name = format!("{context:?}");
    let wrapped = WrappedVaultKeyData {
        encrypted: EncryptedData {
            ciphertext: STANDARD.encode(bytes_of::<60>(&name)),
            iv: STANDARD.encode(bytes_of::<12>(&name)),
            algorithm: "AES-GCM-AAD-V1".into(),
        },
        context,
    };
    serde_json::to_string(&wrapped).expect("a wrapped key should serialize")
}

/// Everybody whom [`seed_user`] makes signs in with the same credentials.
const SEEDED_SALT: &str = "5a17000000000000000000000000000000000000000000000000000000000000";

/// The private SRP key to each verifier of these tests, so that a test can prove a password.
static SIGN_INS: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Mutex::default);

pub(crate) fn remember_sign_in(verifier: &str, private_key: &str) {
    let mut known = SIGN_INS.lock().unwrap();
    known.insert(verifier.to_owned(), private_key.to_owned());
}

pub(crate) fn seeded_verifier() -> &'static str {
    static VERIFIER: LazyLock<String> = LazyLock::new(|| {
        let client = SrpClient::default();
        let private_key = client.private_key_of(SEEDED_SALT, &[7; 32]).unwrap();
        let verifier = client.derive_verifier(&private_key).unwrap();
        remember_sign_in(&verifier, &private_key);
        verifier
    });
    &VERIFIER
}

pub(crate) async fn seed_user(pool: &PgPool, user_id: &str, name: &str, email: &str) {
    query(
		"INSERT INTO \"user\" (id, name, email, email_verified, secret_key_hint, encrypted_master_key, recovery_key_hint, srp_salt, srp_verifier, public_key, encrypted_private_key) VALUES ($1, $2, $3, true, NULL, NULL, NULL, $4, $5, $6, $7)",
	)
	.bind(user_id)
	.bind(name)
	.bind(email)
	.bind(SEEDED_SALT)
	.bind(seeded_verifier())
	.bind("public-key")
	.bind("encrypted-private-key")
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
) {
    query("INSERT INTO team (id, name, owner_id, type) VALUES ($1, $2, $3, $4::team_type)")
        .bind(team_id)
        .bind(name)
        .bind(owner_user_id)
        .bind(team_type)
        .execute(pool)
        .await
        .expect("team should seed");
}

pub(crate) async fn assign_user_to_team(pool: &PgPool, user_id: &str, team_id: &str, role: &str) {
    query("UPDATE \"user\" SET team_id = $1, role = $2::team_role, team_joined_at = '2000-01-01' WHERE id = $3")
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

/// Commits `change` ahead of a `request` that already waits for its turn in the Server-wide write
/// order. A request that answers without waiting is not overtaken.
pub(crate) async fn overtaken_by<T>(
    pool: &PgPool,
    change: &'static str,
    request: impl Future<Output = T>,
) -> T {
    let mut ahead = db::events::begin_sync_event_transaction(pool)
        .await
        .expect("the write order should be free");
    let mut request = std::pin::pin!(request);
    loop {
        tokio::select! {
            answer = &mut request => return answer,
            () = tokio::time::sleep(std::time::Duration::from_millis(10)) => {}
        }
        let waiting: bool = query_scalar(
            "SELECT EXISTS(SELECT 1 FROM pg_locks WHERE NOT granted AND locktype = 'advisory' AND database = (SELECT oid FROM pg_database WHERE datname = current_database()))",
        )
        .fetch_one(&mut *ahead)
        .await
        .expect("waiting requests should load");
        if waiting {
            break;
        }
    }
    query(change)
        .execute(&mut *ahead)
        .await
        .expect("the change ahead should apply");
    ahead
        .commit()
        .await
        .expect("the change ahead should commit");
    request.await
}

pub(crate) async fn wait_for_advisory_waiters(pool: &PgPool, expected: i64) {
    for _ in 0..200 {
        let waiters = query_scalar::<_, i64>(
            "SELECT COUNT(*)::bigint FROM pg_stat_activity WHERE datname = current_database() AND wait_event = 'advisory'",
        )
        .fetch_one(pool)
        .await
        .unwrap();
        if waiters >= expected {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    panic!("expected {expected} advisory-lock waiters");
}

/// An empty database, for the tests of the migrations themselves.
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
    let mut checksum = Sha256::new();
    for migration in db::MIGRATIONS.iter() {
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

/// The open stream of one tab.
pub(crate) struct LiveTab {
    stream: axum::body::BodyDataStream,
    pub(crate) token: String,
}

impl LiveTab {
    pub(crate) async fn open(app: &ApiTestApp, user_id: &str, tab: &str) -> Self {
        let verifier: String =
            sqlx::query_scalar("SELECT srp_verifier FROM \"user\" WHERE id = $1")
                .bind(user_id)
                .fetch_one(&app.pool)
                .await
                .unwrap();
        let request = crate::domains::sessions::service::RequestMetadata {
            client_id: Some("browser".into()),
            client_tab: Some(tab.into()),
            app_platform: Some("web".into()),
            ..Default::default()
        };
        let sessions = &app.state.sessions;
        let session = sessions
            .create_session(user_id, &verifier, &request, None)
            .await;
        Self::with_token(app, session.unwrap().token).await
    }

    pub(crate) async fn with_token(app: &ApiTestApp, token: String) -> Self {
        let request = Request::builder()
            .uri(crate::domains::sync::SSE_EVENTS_PATH)
            .header("authorization", format!("Bearer {token}"));
        let response = create_test_router(app.state.clone())
            .oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let stream = response.into_body().into_data_stream();
        let mut tab = Self { stream, token };
        assert!(tab.next().await.unwrap().starts_with("event: connected"));
        assert!(tab.next().await.unwrap().starts_with(": heartbeat"));
        tab
    }

    /// The next event, or nothing once the Server closed the stream. That is long before the next beat.
    pub(crate) async fn next(&mut self) -> Option<String> {
        let next = futures_util::StreamExt::next(&mut self.stream);
        let next = tokio::time::timeout(std::time::Duration::from_secs(5), next);
        let bytes = next.await.expect("the stream says nothing")?;
        Some(String::from_utf8(bytes.unwrap().to_vec()).unwrap())
    }

    pub(crate) async fn is_live(&mut self, app: &ApiTestApp) -> bool {
        app.state.notify_sync();
        let next = self.next().await;
        next.is_some_and(|event| event.starts_with("event: sync"))
    }

    pub(crate) async fn is_closed_by_the_server(&mut self) {
        while self.next().await.is_some() {}
    }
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
