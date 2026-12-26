use std::{future::Future, time::Duration as StdDuration};

use axum::{
    body::{to_bytes, Body},
    http::{header::CONTENT_TYPE, HeaderMap, HeaderValue, Method, Request, StatusCode},
    Router as HttpRouter,
};
use rand::random;
use serde_json::{json, Value};
use sqlx::{query, query_as, query_scalar, PgPool};
use time::{macros::datetime, OffsetDateTime};
use tower::util::ServiceExt;

use super::*;
use crate::db::{
    enums::{SyncEntityType, SyncEventType},
    events::{begin_sync_event_transaction, insert_sync_event, lock_sync_event_order},
};
use crate::error::AppErrorCode;
use crate::{
    test_support::{
        authenticated_json_headers, seed_item, seed_user, seed_vault, seed_vault_key,
        with_api_test_app, ApiTestApp, LiveTab,
    },
    AppState,
};

#[tokio::test]
async fn item_authority_equals_the_item_in_bootstrap() {
    with_sync_test_app("item_authority_visibility", |app| async move {
        let fixture = build_sync_router_fixture(&app.pool).await;
        let session = app.issue_session(&fixture.owner_user_id).await;
        let get = |path: String| {
            let headers = authenticated_json_headers(&session.token);
            let app = &app;
            async move { app.api_json(Method::GET, &path, None, headers).await }
        };

        let authority = get(format!(
            "/api/v1/items/{}/authority",
            fixture.primary_item_id
        ))
        .await;

        let bootstrap = get("/api/v1/sync/bootstrap?phase=items".into()).await;
        let expected = bootstrap.body["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["id"] == fixture.primary_item_id)
            .unwrap();
        assert_eq!(&authority.body, expected);
        assert_eq!(authority.body["attachments"].as_array().unwrap().len(), 1);
    })
    .await;
}

#[tokio::test]
async fn item_authority_requires_authentication_and_exact_item_access() {
    with_sync_test_app("item_authority_access", |app| async move {
        let fixture = build_sync_router_fixture(&app.pool).await;
        let path = format!("/api/v1/items/{}/authority", fixture.primary_item_id);
        let anonymous = app
            .api_json(Method::GET, &path, None, HeaderMap::new())
            .await;
        assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED);
        let outsider = app.issue_session(&fixture._outsider_user_id).await;
        let denied = app
            .api_json(
                Method::GET,
                &path,
                None,
                authenticated_json_headers(&outsider.token),
            )
            .await;
        assert_eq!(denied.status, StatusCode::NOT_FOUND);
        let owner = app.issue_session(&fixture.owner_user_id).await;
        let missing = app
            .api_json(
                Method::GET,
                "/api/v1/items/item_missing_authority/authority",
                None,
                authenticated_json_headers(&owner.token),
            )
            .await;
        assert_eq!(missing.status, StatusCode::NOT_FOUND);
        let empty = app
            .api_json(
                Method::GET,
                &format!("/api/v1/items/{}/authority", fixture.secondary_item_id),
                None,
                authenticated_json_headers(&owner.token),
            )
            .await;
        assert_eq!(empty.status, StatusCode::OK);
        assert_eq!(empty.body["id"], fixture.secondary_item_id);
        assert_eq!(empty.body["attachments"], json!([]));
    })
    .await;
}

#[tokio::test]
async fn item_authority_is_complete_and_refuses_oversized_answers() {
    with_sync_test_app("item_authority_bound", |app| async move {
        let fixture = build_sync_router_fixture(&app.pool).await;
        let session = app.issue_session(&fixture.owner_user_id).await;
        let headers = authenticated_json_headers(&session.token);
        let path = format!("/api/v1/items/{}/authority", fixture.primary_item_id);
        let authority = app
            .api_json(Method::GET, &path, None, headers.clone())
            .await;
        assert_eq!(authority.status, StatusCode::OK);
        assert_eq!(authority.body["attachments"][0]["id"], "attachment_sync_01");
        query("UPDATE item SET deleted_at = NOW() WHERE id = $1")
            .bind(&fixture.primary_item_id)
            .execute(&app.pool)
            .await
            .unwrap();
        let trashed = app
            .api_json(Method::GET, &path, None, headers.clone())
            .await;
        assert_eq!(trashed.status, StatusCode::OK);
        assert!(trashed.body["deletedAt"].is_string());
        // Keep ciphertext within the per-Item limit; escaped Attachment metadata alone can
        // overflow the complete wire answer and must never become a truncated Attachment list.
        query("UPDATE item_attachment SET encrypted_name = $1 WHERE item_id = $2")
            .bind("\"".repeat(2_100_000))
            .bind(&fixture.primary_item_id)
            .execute(&app.pool)
            .await
            .unwrap();
        let oversized = app
            .api_json(Method::GET, &path, None, headers.clone())
            .await;
        assert_eq!(oversized.status, StatusCode::PAYLOAD_TOO_LARGE);
        assert!(oversized.body.get("attachments").is_none());
        query("UPDATE item_attachment SET encrypted_name = $1 WHERE item_id = $2")
            .bind("x".repeat(4_200_000))
            .bind(&fixture.primary_item_id)
            .execute(&app.pool)
            .await
            .unwrap();
        let prebounded = app.api_json(Method::GET, &path, None, headers).await;
        assert_eq!(prebounded.status, StatusCode::PAYLOAD_TOO_LARGE);
        assert!(prebounded.body_bytes < crate::http::pagination::RESPONSE_PAGE_BYTES);
    })
    .await;
}

#[test]
fn validate_resource_id_accepts_uuid_and_slug_variants() {
    assert!(validate_resource_id("550e8400-e29b-41d4-a716-446655440000").is_ok());
    assert!(validate_resource_id("resource_01").is_ok());
    assert!(validate_resource_id("short").is_err());
    assert!(validate_resource_id("resource.with.dot").is_err());
    assert!(validate_resource_id(&"a".repeat(65)).is_err());
}

#[test]
fn sync_event_dto_parses_metadata_and_rejects_invalid_json() {
    let payload = sync_event_dto(DbSyncEventRow {
        id: "event-1".to_string(),
        seq: 1,
        event_type: SyncEventType::ItemUpdated,
        entity_id: "item-1".to_string(),
        entity_type: SyncEntityType::Item,
        vault_id: Some("vault-1".to_string()),
        version: 2,
        client_id: Some("client-1".to_string()),
        user_id: "user-1".to_string(),
        metadata: Some(r#"{"reason":"bulk_import"}"#.to_string()),
        created_at: OffsetDateTime::now_utc(),
    })
    .expect("sync event dto should parse metadata");

    let metadata = payload.metadata.expect("metadata should be present");
    assert_eq!(metadata["reason"], "bulk_import");

    let error = sync_event_dto(DbSyncEventRow {
        id: "event-2".to_string(),
        seq: 2,
        event_type: SyncEventType::ItemUpdated,
        entity_id: "item-1".to_string(),
        entity_type: SyncEntityType::Item,
        vault_id: Some("vault-1".to_string()),
        version: 3,
        client_id: None,
        user_id: "user-1".to_string(),
        metadata: Some("not-json".to_string()),
        created_at: OffsetDateTime::now_utc(),
    })
    .expect_err("invalid metadata json should error");

    assert_eq!(error.code, AppErrorCode::InternalServerError);
    assert_eq!(error.message, "Failed to parse sync event metadata");
}

#[derive(Clone)]
struct SyncHttpTestApp {
    router: HttpRouter,
}

struct SyncHttpTestResponse {
    status: StatusCode,
    body: String,
}

impl SyncHttpTestApp {
    fn new(state: AppState) -> Self {
        let router = crate::test_support::create_test_router(state);

        Self { router }
    }

    async fn get(&self, path: &str, headers: HeaderMap) -> SyncHttpTestResponse {
        let mut builder = Request::builder().method("GET").uri(path);
        for (name, value) in &headers {
            builder = builder.header(name, value);
        }

        let response = self
            .router
            .clone()
            .oneshot(
                builder
                    .body(Body::empty())
                    .expect("sync HTTP request should build"),
            )
            .await
            .expect("sync HTTP request should resolve");

        let status = response.status();
        let bytes = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("sync HTTP response body should be readable");

        SyncHttpTestResponse {
            status,
            body: String::from_utf8_lossy(&bytes).into_owned(),
        }
    }
}

struct SyncRouterFixture {
    owner_user_id: String,
    _outsider_user_id: String,
    primary_vault_id: String,
    secondary_vault_id: String,
    hidden_vault_id: String,
    primary_item_id: String,
    secondary_item_id: String,
    old_primary_event_id: String,
    latest_primary_event_id: String,
    secondary_event_id: String,
}

fn unauthenticated_json_headers() -> HeaderMap {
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
    headers
}

fn assert_handler_error(body: &Value, code: &str, message: &str) {
    assert_eq!(body["code"], json!(code));
    assert_eq!(body["detail"], json!(message));
}

fn assert_transport_error(body: &Value, code: &str, message: &str) {
    assert_eq!(body["detail"], json!(message));
    assert_eq!(body["code"], json!(code));
}

async fn with_sync_test_app<T, F, Fut>(test_name: &str, test_fn: F) -> T
where
    F: FnOnce(ApiTestApp) -> Fut,
    Fut: Future<Output = T>,
{
    let unique_name = format!("{test_name}_{:016x}", random::<u64>());
    with_api_test_app(&unique_name, test_fn).await
}

async fn build_sync_router_fixture(pool: &PgPool) -> SyncRouterFixture {
    let owner_user_id = "user_sync_owner".to_string();
    let outsider_user_id = "user_sync_outsider".to_string();
    let primary_vault_id = "vault_sync_primary".to_string();
    let secondary_vault_id = "vault_sync_secondary".to_string();
    let hidden_vault_id = "vault_sync_hidden".to_string();
    let primary_item_id = "item_sync_01".to_string();
    let secondary_item_id = "item_sync_02".to_string();
    let hidden_item_id = "item_sync_hidden".to_string();
    let old_primary_event_id = "event_sync_01".to_string();
    let hidden_event_id = "event_sync_hidden".to_string();
    let latest_primary_event_id = "event_sync_02".to_string();
    let secondary_event_id = "event_sync_03".to_string();

    seed_user(pool, &owner_user_id, "Sync Owner", "sync-owner@example.com").await;
    seed_user(
        pool,
        &outsider_user_id,
        "Sync Outsider",
        "sync-outsider@example.com",
    )
    .await;

    seed_vault(
        pool,
        &primary_vault_id,
        "Primary Vault",
        "personal",
        &owner_user_id,
        None,
    )
    .await;
    seed_vault(
        pool,
        &secondary_vault_id,
        "Secondary Vault",
        "personal",
        &owner_user_id,
        None,
    )
    .await;
    seed_vault(
        pool,
        &hidden_vault_id,
        "Hidden Vault",
        "personal",
        &outsider_user_id,
        None,
    )
    .await;

    seed_vault_key(
        pool,
        "vault_key_sync_primary_owner",
        &primary_vault_id,
        &owner_user_id,
        "encrypted-vault-key-primary",
        "owner",
    )
    .await;
    seed_vault_key(
        pool,
        "vault_key_sync_secondary_owner",
        &secondary_vault_id,
        &owner_user_id,
        "encrypted-vault-key-secondary",
        "owner",
    )
    .await;
    seed_vault_key(
        pool,
        "vault_key_sync_hidden_outsider",
        &hidden_vault_id,
        &outsider_user_id,
        "encrypted-vault-key-hidden",
        "owner",
    )
    .await;

    seed_item(
        pool,
        &primary_item_id,
        &primary_vault_id,
        "login",
        "encrypted-primary-item",
        "iv-primary-item",
        &owner_user_id,
    )
    .await;
    seed_item(
        pool,
        &secondary_item_id,
        &secondary_vault_id,
        "login",
        "encrypted-secondary-item",
        "iv-secondary-item",
        &owner_user_id,
    )
    .await;
    seed_item(
        pool,
        &hidden_item_id,
        &hidden_vault_id,
        "login",
        "encrypted-hidden-item",
        "iv-hidden-item",
        &outsider_user_id,
    )
    .await;

    seed_sync_event(
        pool,
        &old_primary_event_id,
        "item_updated",
        &primary_item_id,
        "item",
        Some(&primary_vault_id),
        &owner_user_id,
        2,
        Some("client-sync-1"),
        Some(r#"{"reason":"import"}"#),
        datetime!(2025-05-01 10:00 UTC),
    )
    .await;
    seed_sync_event(
        pool,
        &hidden_event_id,
        "item_updated",
        &hidden_item_id,
        "item",
        Some(&hidden_vault_id),
        &outsider_user_id,
        1,
        Some("client-hidden"),
        None,
        datetime!(2025-05-01 11:00 UTC),
    )
    .await;
    seed_sync_event(
        pool,
        &latest_primary_event_id,
        "item_updated",
        &primary_item_id,
        "item",
        Some(&primary_vault_id),
        &owner_user_id,
        3,
        Some("client-sync-2"),
        Some(r#"{"reason":"rotation"}"#),
        datetime!(2025-05-01 12:00 UTC),
    )
    .await;
    // Targeted events can name a vault for cache cleanup, but they are visible
    // only to their user. Other members of that vault must not process someone
    // else's access revocation and delete their own local copy.
    seed_sync_event(
        pool,
        "event_sync_outsider_revoked",
        "vault_access_revoked",
        &primary_vault_id,
        "vault_member",
        Some(&primary_vault_id),
        &outsider_user_id,
        4,
        None,
        None,
        datetime!(2025-05-01 12:30 UTC),
    )
    .await;
    seed_sync_event(
        pool,
        &secondary_event_id,
        "item_updated",
        &secondary_item_id,
        "item",
        Some(&secondary_vault_id),
        &owner_user_id,
        1,
        Some("client-sync-3"),
        None,
        datetime!(2025-05-01 13:00 UTC),
    )
    .await;
    seed_attachment(
        pool,
        "attachment_sync_01",
        &primary_item_id,
        &primary_vault_id,
        &owner_user_id,
        datetime!(2025-05-01 14:00 UTC),
    )
    .await;

    SyncRouterFixture {
        owner_user_id,
        _outsider_user_id: outsider_user_id,
        primary_vault_id,
        secondary_vault_id,
        hidden_vault_id,
        primary_item_id,
        secondary_item_id,
        old_primary_event_id,
        latest_primary_event_id,
        secondary_event_id,
    }
}

#[allow(clippy::too_many_arguments)]
async fn seed_sync_event(
    pool: &PgPool,
    event_id: &str,
    event_type: &str,
    entity_id: &str,
    entity_type: &str,
    vault_id: Option<&str>,
    user_id: &str,
    version: i32,
    client_id: Option<&str>,
    metadata: Option<&str>,
    created_at: OffsetDateTime,
) {
    query(
			"INSERT INTO sync_event (id, event_type, entity_id, entity_type, vault_id, user_id, version, client_id, metadata, created_at) VALUES ($1, $2::sync_event_type, $3, $4::sync_entity_type, $5, $6, $7, $8, $9, $10)",
		)
		.bind(event_id)
		.bind(event_type)
		.bind(entity_id)
		.bind(entity_type)
		.bind(vault_id)
		.bind(user_id)
		.bind(version)
		.bind(client_id)
		.bind(metadata)
		.bind(created_at)
		.execute(pool)
		.await
		.expect("sync event should seed");
}

async fn seed_attachment(
    pool: &PgPool,
    attachment_id: &str,
    item_id: &str,
    vault_id: &str,
    uploaded_by: &str,
    created_at: OffsetDateTime,
) {
    query(
			"INSERT INTO item_attachment (id, item_id, vault_id, blob_vault_id, storage_key, encrypted_attachment_key, attachment_key_iv, attachment_key_algorithm, envelope_version, encrypted_name, encrypted_content_type, encryption_iv, encrypted_content_type_iv, encryption_algorithm, file_size, uploaded_by, created_at) VALUES ($1, $2, $3, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16)",
		)
		.bind(attachment_id)
		.bind(item_id)
		.bind(vault_id)
		.bind(format!("attachments/{attachment_id}"))
		.bind("encrypted-attachment-key")
		.bind("attachment-key-iv")
		.bind("AES-GCM-AAD-V1")
		.bind(1_i32)
		.bind("encrypted-attachment-name")
		.bind("encrypted-content-type")
		.bind("attachment-iv")
		.bind(Some("attachment-content-type-iv"))
		.bind("AES-GCM-AAD-V1")
		.bind(128_i32)
		.bind(uploaded_by)
		.bind(created_at)
		.execute(pool)
		.await
		.expect("attachment should seed");
}

async fn seed_commit_order_fixture(pool: &PgPool) -> (String, String, String) {
    let first_user_id = "sync_order_user_first".to_owned();
    let second_user_id = "sync_order_user_second".to_owned();
    let vault_id = "sync_order_vault_shared".to_owned();
    seed_user(
        pool,
        &first_user_id,
        "First observer",
        "sync-order-first@example.com",
    )
    .await;
    seed_user(
        pool,
        &second_user_id,
        "Second observer",
        "sync-order-second@example.com",
    )
    .await;
    seed_vault(
        pool,
        &vault_id,
        "Shared sync order vault",
        "personal",
        &first_user_id,
        None,
    )
    .await;
    seed_vault_key(
        pool,
        "sync_order_key_first",
        &vault_id,
        &first_user_id,
        "encrypted-key-first",
        "owner",
    )
    .await;
    seed_vault_key(
        pool,
        "sync_order_key_second",
        &vault_id,
        &second_user_id,
        "encrypted-key-second",
        "member",
    )
    .await;
    (first_user_id, second_user_id, vault_id)
}

async fn wait_until_backend_waits_for_advisory_lock(pool: &PgPool, backend_pid: i32) {
    tokio::time::timeout(StdDuration::from_secs(2), async {
        loop {
            let is_waiting: bool = query_scalar(
                "SELECT EXISTS(SELECT 1 FROM pg_locks WHERE pid = $1 AND locktype = 'advisory' AND NOT granted)",
            )
            .bind(backend_pid)
            .fetch_one(pool)
            .await
            .expect("advisory lock wait should be observable");
            if is_waiting {
                return;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("second backend should reach the sync order fence");
}

#[tokio::test]
async fn sync_event_cursor_order_survives_inverse_commit_attempt() {
    with_sync_test_app("sync_event_inverse_commit", |app| async move {
        let (first_user_id, second_user_id, vault_id) = seed_commit_order_fixture(&app.pool).await;
        let first_entity_id = "sync_order_entity_first";
        let second_entity_id = "sync_order_entity_second";

        let mut first = begin_sync_event_transaction(&app.pool)
            .await
            .expect("first transaction should begin");
        insert_sync_event(
            &mut first,
            SyncEventType::ItemUpdated,
            first_entity_id,
            SyncEntityType::Item,
            &vault_id,
            &first_user_id,
            1,
            None,
            None,
        )
        .await
        .expect("first event should be allocated");

        let second_pool = app.pool.clone();
        let second_vault_id = vault_id.clone();
        let second_actor_id = second_user_id.clone();
        let (backend_pid_tx, backend_pid_rx) = tokio::sync::oneshot::channel();
        let second = tokio::spawn(async move {
            let mut transaction = second_pool
                .begin()
                .await
                .expect("second transaction should begin");
            let backend_pid: i32 = query_scalar("SELECT pg_backend_pid()")
                .fetch_one(&mut *transaction)
                .await
                .expect("second backend pid should load");
            backend_pid_tx
                .send(backend_pid)
                .expect("parent should receive the second backend pid");
            insert_sync_event(
                &mut transaction,
                SyncEventType::ItemUpdated,
                second_entity_id,
                SyncEntityType::Item,
                &second_vault_id,
                &second_actor_id,
                1,
                None,
                None,
            )
            .await
            .expect("second event should eventually be allocated");
            transaction
                .commit()
                .await
                .expect("second transaction should commit");
        });

        let backend_pid = backend_pid_rx
            .await
            .expect("second backend should report readiness");
        wait_until_backend_waits_for_advisory_lock(&app.pool, backend_pid).await;
        assert!(!second.is_finished());
        first
            .commit()
            .await
            .expect("first transaction should commit");
        second.await.expect("second event task should finish");

        let first_event_id: String =
            query_scalar("SELECT id FROM sync_event WHERE entity_id = $1 AND user_id = $2")
                .bind(first_entity_id)
                .bind(&first_user_id)
                .fetch_one(&app.pool)
                .await
                .expect("first event should be visible");
        let first_page = get_events_since(
            &app.pool,
            &first_user_id,
            GetEventsSinceInput {
                since_id: None,
                vault_ids: None,
                limit: Some(1),
            },
        )
        .await
        .expect("first changes page should load");
        assert_eq!(first_page.events[0].id, first_event_id);
        assert!(first_page.has_more);

        let next_page = get_events_since(
            &app.pool,
            &first_user_id,
            GetEventsSinceInput {
                since_id: Some(first_page.cursor.id),
                vault_ids: None,
                limit: Some(10),
            },
        )
        .await
        .expect("changes after the first cursor should load");
        assert_eq!(next_page.events.len(), 1);
        assert_eq!(next_page.events[0].entity_id, second_entity_id);
        assert!(!next_page.requires_full_refresh);
    })
    .await;
}

#[tokio::test]
async fn sync_event_order_lock_rollback_releases_waiters() {
    with_sync_test_app("sync_event_lock_rollback", |app| async move {
        let mut first = begin_sync_event_transaction(&app.pool)
            .await
            .expect("first transaction should begin");
        let lock_count: i64 = query_scalar(
            "SELECT COUNT(*) FROM pg_locks WHERE locktype = 'advisory' AND pid = pg_backend_pid() AND granted",
        )
        .fetch_one(&mut *first)
        .await
        .expect("held advisory locks should be countable");
        assert_eq!(lock_count, 1, "the transaction should hold one order lock");

        let second_pool = app.pool.clone();
        let (backend_pid_tx, backend_pid_rx) = tokio::sync::oneshot::channel();
        let second = tokio::spawn(async move {
            let mut transaction = second_pool
                .begin()
                .await
                .expect("second transaction should begin");
            let backend_pid: i32 = query_scalar("SELECT pg_backend_pid()")
                .fetch_one(&mut *transaction)
                .await
                .expect("second backend pid should load");
            backend_pid_tx
                .send(backend_pid)
                .expect("parent should receive the second backend pid");
            lock_sync_event_order(&mut transaction)
                .await
                .expect("second transaction should acquire the released lock");
            transaction
                .commit()
                .await
                .expect("second transaction should commit");
        });
        let backend_pid = backend_pid_rx
            .await
            .expect("second backend should report readiness");
        wait_until_backend_waits_for_advisory_lock(&app.pool, backend_pid).await;
        assert!(!second.is_finished());
        first
            .rollback()
            .await
            .expect("rolling back should release transaction locks");
        tokio::time::timeout(StdDuration::from_secs(2), second)
            .await
            .expect("rollback should unblock the waiter")
            .expect("waiter task should finish");
    })
    .await;
}

#[tokio::test]
async fn sync_handlers_require_authentication() {
    with_sync_test_app("sync_handlers_require_authentication", |app| async move {
        let protected_calls = ["/api/v1/sync/bootstrap", "/api/v1/sync/changes"];

        for path in protected_calls {
            let response = app
                .api_json(Method::GET, path, None, unauthenticated_json_headers())
                .await;
            response.assert_contract_status();
            assert_transport_error(
                &response.body,
                "UNAUTHORIZED",
                "A valid bearer session is required.",
            );
        }
    })
    .await;
}

#[tokio::test]
async fn sync_handlers_reject_malformed_request_input() {
    with_sync_test_app(
        "sync_handlers_reject_malformed_request_input",
        |app| async move {
            let fixture = build_sync_router_fixture(&app.pool).await;
            let session = app.issue_session(&fixture.owner_user_id).await;
            let headers = authenticated_json_headers(&session.token);

            let cases = [
                (
                    "/api/v1/sync/bootstrap?phase=vaults&limit=0",
                    "BAD_REQUEST",
                    "Invalid params",
                ),
                (
                    "/api/v1/sync/changes?sinceId=bad!",
                    "BAD_REQUEST",
                    "Invalid sync cursor",
                ),
            ];

            for (path, code, message) in cases {
                let response = app.api_json(Method::GET, path, None, headers.clone()).await;
                response.assert_contract_status();
                assert_handler_error(&response.body, code, message);
            }
        },
    )
    .await;
}

/// The place in the log right after this event, as every answer names it.
async fn place_after(pool: &PgPool, event_id: &str) -> String {
    query_scalar("SELECT history.id || '_' || event.seq || '_' || event.id FROM sync_event event, sync_history history WHERE event.id = $1")
        .bind(event_id)
        .fetch_one(pool)
        .await
        .expect("the event should have a place in the log")
}

#[tokio::test]
async fn get_events_since_paginates_filters_and_requires_full_refresh() {
    with_sync_test_app("sync_get_events_since_paths", |app| async move {
        let fixture = build_sync_router_fixture(&app.pool).await;
        let session = app.issue_session(&fixture.owner_user_id).await;
        let headers = authenticated_json_headers(&session.token);

        let first_page = app
            .api_json(
                Method::GET,
                "/api/v1/sync/changes?limit=1",
                None,
                headers.clone(),
            )
            .await;
        first_page.assert_contract_status();
        assert_eq!(
            first_page.body["events"]
                .as_array()
                .expect("events should be an array")
                .len(),
            1
        );
        assert_eq!(
            first_page.body["events"][0]["id"],
            json!(fixture.old_primary_event_id)
        );
        assert_eq!(
            first_page.body["events"][0]["metadata"]["reason"],
            json!("import")
        );
        assert_eq!(first_page.body["hasMore"], json!(true));
        let after_the_first = place_after(&app.pool, &fixture.old_primary_event_id).await;
        assert_eq!(first_page.body["cursor"]["id"], json!(after_the_first));

        let filtered_path = format!(
            "/api/v1/sync/changes?vaultIds={}&vaultIds={}",
            fixture.secondary_vault_id, fixture.hidden_vault_id
        );
        let filtered = app
            .api_json(Method::GET, &filtered_path, None, headers.clone())
            .await;
        filtered.assert_contract_status();
        assert_eq!(
            filtered.body["events"]
                .as_array()
                .expect("events should be an array")
                .len(),
            1
        );
        assert_eq!(
            filtered.body["events"][0]["id"],
            json!(fixture.secondary_event_id)
        );

        let next_page_path = format!("/api/v1/sync/changes?sinceId={after_the_first}");
        let next_page = app
            .api_json(Method::GET, &next_page_path, None, headers.clone())
            .await;
        next_page.assert_contract_status();
        assert_eq!(
            next_page.body["events"]
                .as_array()
                .expect("events should be an array")
                .len(),
            2
        );
        assert_eq!(
            next_page.body["events"][0]["id"],
            json!(fixture.latest_primary_event_id)
        );
        assert_eq!(
            next_page.body["events"][1]["id"],
            json!(fixture.secondary_event_id)
        );
        assert_eq!(next_page.body["hasMore"], json!(false));

        let latest = place_after(&app.pool, &fixture.secondary_event_id).await;
        assert_eq!(next_page.body["cursor"]["id"], json!(latest));
        // Nothing names a place in the log, so nobody can say what is missing.
        for unknown in ["another-history_1", "event_sync_hidden", "no-place-at-all"] {
            let path = format!("/api/v1/sync/changes?sinceId={unknown}");
            let full_refresh = app
                .api_json(Method::GET, &path, None, headers.clone())
                .await;
            full_refresh.assert_contract_status();
            assert_eq!(full_refresh.body["events"], json!([]));
            assert_eq!(full_refresh.body["requiresFullRefresh"], json!(true));
            assert_eq!(full_refresh.body["wasRestored"], json!(false));
            assert_eq!(full_refresh.body["cursor"]["id"], json!(latest));
        }
    })
    .await;
}

#[tokio::test]
async fn vault_deleted_event_remains_visible_after_its_vault_is_deleted() {
    with_sync_test_app("sync_deleted_vault_cursor", |app| async move {
        let owner_user_id = "user_sync_delete_owner";
        let outsider_user_id = "user_sync_delete_outsider";
        let retained_vault_id = "vault_sync_delete_retained";
        let deleted_vault_id = "vault_sync_delete_target";
        let baseline_event_id = "event_sync_delete_baseline";
        let deleted_vault_prior_event_id = "event_sync_delete_target_prior";

        seed_user(
            &app.pool,
            owner_user_id,
            "Sync Delete Owner",
            "sync-delete-owner@example.com",
        )
        .await;
        seed_user(
            &app.pool,
            outsider_user_id,
            "Sync Delete Outsider",
            "sync-delete-outsider@example.com",
        )
        .await;
        seed_vault(
            &app.pool,
            retained_vault_id,
            "Retained Vault",
            "personal",
            owner_user_id,
            None,
        )
        .await;
        seed_vault(
            &app.pool,
            deleted_vault_id,
            "Deleted Vault",
            "personal",
            owner_user_id,
            None,
        )
        .await;
        seed_vault_key(
            &app.pool,
            "vault_key_sync_delete_retained",
            retained_vault_id,
            owner_user_id,
            "encrypted-retained-key",
            "owner",
        )
        .await;
        seed_vault_key(
            &app.pool,
            "vault_key_sync_delete_target",
            deleted_vault_id,
            owner_user_id,
            "encrypted-deleted-key",
            "owner",
        )
        .await;
        seed_sync_event(
            &app.pool,
            baseline_event_id,
            "vault_updated",
            retained_vault_id,
            "vault",
            Some(retained_vault_id),
            owner_user_id,
            1,
            Some("offline-client"),
            None,
            datetime!(2025-05-01 10:00 UTC),
        )
        .await;
        seed_sync_event(
            &app.pool,
            deleted_vault_prior_event_id,
            "vault_updated",
            deleted_vault_id,
            "vault",
            Some(deleted_vault_id),
            owner_user_id,
            1,
            Some("offline-client"),
            None,
            datetime!(2025-05-01 11:00 UTC),
        )
        .await;

        let owner_session = app.issue_session(owner_user_id).await;
        let owner_headers = authenticated_json_headers(&owner_session.token);
        let with_operation_id = |id: &str| {
            let mut headers = owner_headers.clone();
            headers.insert("idempotency-key", id.parse().unwrap());
            headers
        };
        let delete_response = app
            .api_json(
                Method::POST,
                &format!("/api/v1/vaults/{deleted_vault_id}/deletions"),
                Some(json!({ "items": 0, "trashed": 0 })),
                with_operation_id("delete-the-vault"),
            )
            .await;
        delete_response.assert_contract_status();
        assert_eq!(delete_response.body["result"]["status"], "applied");

        let (deleted_event_id, deleted_event_vault_id) =
            query_as::<_, (String, Option<String>)>(
                "SELECT id, vault_id FROM sync_event WHERE user_id = $1 AND event_type = 'vault_deleted'::sync_event_type ORDER BY seq DESC LIMIT 1",
            )
            .bind(owner_user_id)
            .fetch_one(&app.pool)
            .await
            .expect("vault deletion event should survive the vault deletion");
        assert_eq!(deleted_event_vault_id, None);

        let offline_catch_up = app
            .api_json(
                Method::GET,
                &format!(
                    "/api/v1/sync/changes?sinceId={}",
                    place_after(&app.pool, baseline_event_id).await
                ),
                None,
                owner_headers.clone(),
            )
            .await;
        offline_catch_up.assert_contract_status();
        assert_eq!(offline_catch_up.body["requiresFullRefresh"], json!(false));
        // The second one says what became of the Operation.
        assert_eq!(offline_catch_up.body["events"].as_array().map(Vec::len), Some(2));
        assert_eq!(offline_catch_up.body["events"][1]["type"], json!("operation_resolved"));
        assert_eq!(offline_catch_up.body["events"][0]["id"], json!(deleted_event_id));
        assert_eq!(offline_catch_up.body["events"][0]["type"], json!("vault_deleted"));
        assert_eq!(
            offline_catch_up.body["events"][0]["entityId"],
            json!(deleted_vault_id)
        );
        assert_eq!(offline_catch_up.body["events"][0]["vaultId"], Value::Null);
        let after_the_deletion = offline_catch_up.body["cursor"]["id"].as_str().unwrap();

        let already_caught_up = app
            .api_json(
                Method::GET,
                &format!("/api/v1/sync/changes?sinceId={after_the_deletion}"),
                None,
                owner_headers.clone(),
            )
            .await;
        already_caught_up.assert_contract_status();
        assert_eq!(already_caught_up.body["events"], json!([]));
        assert_eq!(already_caught_up.body["requiresFullRefresh"], json!(false));

        // A Device that saw the last change of the Vault hears of its end like any other.
        let place = place_after(&app.pool, deleted_vault_prior_event_id).await;
        let from_the_deleted_vault = app
            .api_json(
                Method::GET,
                &format!("/api/v1/sync/changes?sinceId={place}"),
                None,
                owner_headers.clone(),
            )
            .await;
        from_the_deleted_vault.assert_contract_status();
        assert_eq!(
            from_the_deleted_vault.body["events"][0]["id"],
            json!(deleted_event_id)
        );

        let delete_last_vault = app
            .api_json(
                Method::POST,
                &format!("/api/v1/vaults/{retained_vault_id}/deletions"),
                Some(json!({ "items": 0, "trashed": 0 })),
                with_operation_id("delete-the-last-vault"),
            )
            .await;
        delete_last_vault.assert_contract_status();
        let last_event_id: String = query_scalar("SELECT id FROM sync_event ORDER BY seq DESC LIMIT 1")
            .fetch_one(&app.pool)
            .await
            .unwrap();
        let no_remaining_vaults = app
            .api_json(
                Method::GET,
                &format!(
                    "/api/v1/sync/changes?sinceId={}",
                    place_after(&app.pool, &last_event_id).await
                ),
                None,
                owner_headers,
            )
            .await;
        no_remaining_vaults.assert_contract_status();
        assert_eq!(no_remaining_vaults.body["events"], json!([]));
        assert_eq!(no_remaining_vaults.body["requiresFullRefresh"], json!(false));

        let outsider_session = app.issue_session(outsider_user_id).await;
        let outsider_probe = app
            .api_json(
                Method::GET,
                &format!("/api/v1/sync/changes?sinceId={after_the_deletion}"),
                None,
                authenticated_json_headers(&outsider_session.token),
            )
            .await;
        outsider_probe.assert_contract_status();
        assert_eq!(outsider_probe.body["events"], json!([]));
    })
    .await;
}

#[tokio::test]
async fn operation_resolved_continues_through_count_bounded_sync_pages() {
    with_sync_test_app("sync_operation_count_pages", |app| async move {
        let fixture = build_sync_router_fixture(&app.pool).await;
        let session = app.issue_session(&fixture.owner_user_id).await;
        let headers = authenticated_json_headers(&session.token);
        seed_sync_event(
            &app.pool,
            "sync_operation_count_event",
            "operation_resolved",
            "operation_count_1",
            "operation",
            None,
            &fixture.owner_user_id,
            1,
            Some("operation-client"),
            None,
            datetime!(2025-05-02 10:00 UTC),
        )
        .await;
        seed_sync_event(
            &app.pool,
            "sync_item_after_operation",
            "item_updated",
            &fixture.primary_item_id,
            "item",
            Some(&fixture.primary_vault_id),
            &fixture.owner_user_id,
            10,
            Some("operation-client"),
            None,
            datetime!(2025-05-02 10:01 UTC),
        )
        .await;

        let first = app
            .api_json(
                Method::GET,
                &format!(
                    "/api/v1/sync/changes?limit=1&sinceId={}",
                    place_after(&app.pool, &fixture.secondary_event_id).await
                ),
                None,
                headers.clone(),
            )
            .await;
        first.assert_contract_status();
        assert_eq!(first.body["events"].as_array().map(Vec::len), Some(1));
        assert_eq!(first.body["events"][0]["type"], "operation_resolved");
        assert_eq!(first.body["events"][0]["entityId"], "operation_count_1");
        assert_eq!(first.body["hasMore"], json!(true));

        let second = app
            .api_json(
                Method::GET,
                &format!(
                    "/api/v1/sync/changes?limit=1&sinceId={}",
                    first.body["cursor"]["id"]
                        .as_str()
                        .expect("count-bounded page should continue")
                ),
                None,
                headers,
            )
            .await;
        second.assert_contract_status();
        assert_eq!(second.body["events"].as_array().map(Vec::len), Some(1));
        assert_eq!(second.body["events"][0]["id"], "sync_item_after_operation");
        assert_eq!(second.body["hasMore"], json!(false));
    })
    .await;
}

#[tokio::test]
async fn large_sync_event_pages_stay_byte_bounded_and_continue() {
    with_sync_test_app("sync_changes_byte_budget", |app| async move {
        let fixture = build_sync_router_fixture(&app.pool).await;
        let session = app.issue_session(&fixture.owner_user_id).await;
        let headers = authenticated_json_headers(&session.token);
        let metadata = format!(r#"{{"payload":"{}"}}"#, "x".repeat(1_048_000));
        let expected_ids: Vec<String> = (0..6)
            .map(|index| format!("sync_budget_event_{index}"))
            .collect();
        for (index, event_id) in expected_ids.iter().enumerate() {
            let is_operation = index % 2 == 0;
            seed_sync_event(
                &app.pool,
                event_id,
                if is_operation {
                    "operation_resolved"
                } else {
                    "item_updated"
                },
                if is_operation {
                    event_id
                } else {
                    &fixture.primary_item_id
                },
                if is_operation { "operation" } else { "item" },
                if is_operation {
                    None
                } else {
                    Some(&fixture.primary_vault_id)
                },
                &fixture.owner_user_id,
                index as i32 + 10,
                Some("budget-client"),
                Some(&metadata),
                datetime!(2025-05-02 10:00 UTC),
            )
            .await;
        }

        let mut since_id = place_after(&app.pool, &fixture.secondary_event_id).await;
        let mut seen_ids = Vec::new();
        for _ in 0..3 {
            let response = app
                .api_json(
                    Method::GET,
                    &format!("/api/v1/sync/changes?limit=500&sinceId={since_id}"),
                    None,
                    headers.clone(),
                )
                .await;
            response.assert_contract_status();
            assert!(
                response.body_bytes <= crate::http::pagination::RESPONSE_PAGE_BYTES,
                "serialized sync page was {} bytes",
                response.body_bytes
            );
            let events = response.body["events"]
                .as_array()
                .expect("bounded sync page should contain events");
            assert!(
                events.len() <= 3,
                "pre-budget query materialized too many maximum-size events"
            );
            seen_ids.extend(
                events
                    .iter()
                    .filter_map(|event| event["id"].as_str().map(str::to_string)),
            );
            if response.body["hasMore"] == json!(false) {
                break;
            }
            since_id = response.body["cursor"]["id"]
                .as_str()
                .expect("continued sync page should have a cursor")
                .to_string();
        }

        for event_id in expected_ids {
            assert_eq!(
                seen_ids.iter().filter(|seen| **seen == event_id).count(),
                1,
                "sync event {event_id} should occur exactly once"
            );
        }
    })
    .await;
}

#[tokio::test]
async fn bootstrap_vault_phase_returns_an_accessible_personal_vault_with_zero_items() {
    with_sync_test_app("sync_bootstrap_empty_vault", |app| async move {
        let user_id = "user_sync_empty_vault";
        let vault_id = "vault_sync_empty_personal";
        seed_user(
            &app.pool,
            user_id,
            "Empty Vault Owner",
            "sync-empty-vault@example.com",
        )
        .await;
        seed_vault(
            &app.pool,
            vault_id,
            "Encrypted Empty Vault",
            "personal",
            user_id,
            None,
        )
        .await;
        seed_vault_key(
            &app.pool,
            "vault_key_sync_empty_personal",
            vault_id,
            user_id,
            "encrypted-empty-vault-key",
            "owner",
        )
        .await;

        let session = app.issue_session(user_id).await;
        let response = app
            .api_json(
                Method::GET,
                "/api/v1/sync/bootstrap?phase=vaults",
                None,
                authenticated_json_headers(&session.token),
            )
            .await;

        response.assert_contract_status();
        assert_eq!(response.body["phase"], json!("vaults"));
        assert_eq!(response.body["hasMore"], json!(false));
        assert_eq!(response.body["nextCursor"], Value::Null);
        assert_eq!(response.body["vaults"].as_array().unwrap().len(), 1);
        assert_eq!(response.body["vaults"][0]["id"], json!(vault_id));
        assert_eq!(
            response.body["vaults"][0]["encryptedVaultKey"],
            json!("encrypted-empty-vault-key")
        );
        assert!(response.body.get("items").is_none());
    })
    .await;
}

#[tokio::test]
async fn bootstrap_reports_the_current_key_version_of_every_vault() {
    with_sync_test_app("sync_bootstrap_vault_key_version", |app| async move {
        let fixture = build_sync_router_fixture(&app.pool).await;
        let session = app.issue_session(&fixture.owner_user_id).await;
        query("UPDATE vault SET key_version = 7 WHERE id = $1")
            .bind(&fixture.secondary_vault_id)
            .execute(&app.pool)
            .await
            .unwrap();

        let page = app
            .api_json(
                Method::GET,
                "/api/v1/sync/bootstrap?phase=vaults",
                None,
                authenticated_json_headers(&session.token),
            )
            .await;

        page.assert_contract_status();
        let version = |vault_id: &str| {
            page.body["vaults"]
                .as_array()
                .unwrap()
                .iter()
                .find(|vault| vault["id"] == vault_id)
                .unwrap()["keyVersion"]
                .clone()
        };
        assert_eq!(version(&fixture.primary_vault_id), json!(1));
        assert_eq!(version(&fixture.secondary_vault_id), json!(7));
    })
    .await;
}

#[tokio::test]
async fn bootstrap_phases_paginate_vaults_then_items_with_one_pinned_watermark() {
    with_sync_test_app("sync_bootstrap_items_success", |app| async move {
        let fixture = build_sync_router_fixture(&app.pool).await;
        let session = app.issue_session(&fixture.owner_user_id).await;
        let headers = authenticated_json_headers(&session.token);
        let watermark = place_after(&app.pool, &fixture.secondary_event_id).await;

        let first_vault_page = app
            .api_json(
                Method::GET,
                "/api/v1/sync/bootstrap?phase=vaults&limit=1",
                None,
                headers.clone(),
            )
            .await;
        first_vault_page.assert_contract_status();
        assert_eq!(first_vault_page.body["phase"], json!("vaults"));
        assert_eq!(
            first_vault_page.body["vaults"]
                .as_array()
                .expect("vaults should be an array")
                .len(),
            1
        );
        assert_eq!(
            first_vault_page.body["vaults"][0]["id"],
            json!(fixture.primary_vault_id)
        );
        assert_eq!(
            first_vault_page.body["vaults"][0]["encryptedVaultKey"],
            json!("encrypted-vault-key-primary")
        );
        assert_eq!(first_vault_page.body["hasMore"], json!(true));
        assert_eq!(
            first_vault_page.body["nextCursor"],
            json!(fixture.primary_vault_id)
        );
        assert_eq!(first_vault_page.body["syncCursor"]["id"], json!(watermark));

        let later_event_id = "event_sync_after_bootstrap_page_1";
        seed_sync_event(
            &app.pool,
            later_event_id,
            "item_updated",
            &fixture.secondary_item_id,
            "item",
            Some(&fixture.secondary_vault_id),
            &fixture.owner_user_id,
            2,
            Some("client-sync-after-page-1"),
            None,
            datetime!(2025-05-01 15:00 UTC),
        )
        .await;

        let second_vault_page_path = format!(
            "/api/v1/sync/bootstrap?phase=vaults&cursor={}&syncCursor={}&limit=1",
            fixture.primary_vault_id, watermark
        );
        let second_vault_page = app
            .api_json(Method::GET, &second_vault_page_path, None, headers.clone())
            .await;
        second_vault_page.assert_contract_status();
        assert_eq!(
            second_vault_page.body["vaults"]
                .as_array()
                .expect("vaults should be an array")
                .len(),
            1
        );
        assert_eq!(
            second_vault_page.body["vaults"][0]["id"],
            json!(fixture.secondary_vault_id)
        );
        assert_eq!(second_vault_page.body["hasMore"], json!(false));
        assert_eq!(second_vault_page.body["nextCursor"], Value::Null);
        assert_eq!(second_vault_page.body["syncCursor"]["id"], json!(watermark));

        let first_item_page = app
            .api_json(
                Method::GET,
                &format!("/api/v1/sync/bootstrap?phase=items&syncCursor={watermark}&limit=1"),
                None,
                headers.clone(),
            )
            .await;
        first_item_page.assert_contract_status();
        assert_eq!(first_item_page.body["phase"], json!("items"));
        assert_eq!(
            first_item_page.body["items"][0]["id"],
            json!(fixture.primary_item_id)
        );
        assert_eq!(
            first_item_page.body["items"][0]["attachments"]
                .as_array()
                .expect("attachments should be an array")
                .len(),
            1
        );
        assert!(first_item_page.body["items"][0].get("vault").is_none());
        assert_eq!(first_item_page.body["hasMore"], json!(true));

        let second_item_page = app
            .api_json(
                Method::GET,
                &format!(
                    "/api/v1/sync/bootstrap?phase=items&cursor={}&syncCursor={}&limit=1",
                    fixture.primary_item_id, watermark
                ),
                None,
                headers,
            )
            .await;
        second_item_page.assert_contract_status();
        assert_eq!(
            second_item_page.body["items"][0]["id"],
            json!(fixture.secondary_item_id)
        );
        assert_eq!(second_item_page.body["hasMore"], json!(false));
        assert_eq!(second_item_page.body["nextCursor"], Value::Null);
        assert_eq!(second_item_page.body["syncCursor"]["id"], json!(watermark));
    })
    .await;
}

#[tokio::test]
async fn bootstrap_rejects_a_place_that_is_not_in_this_history() {
    with_sync_test_app("sync_bootstrap_cursor_visibility", |app| async move {
        let fixture = build_sync_router_fixture(&app.pool).await;
        let session = app.issue_session(&fixture.owner_user_id).await;
        let headers = authenticated_json_headers(&session.token);

        for (sync_cursor, expected_detail) in [
            ("bad!", "Invalid sync cursor"),
            ("another-history_1", "Invalid params"),
        ] {
            let response = app
                .api_json(
                    Method::GET,
                    &format!("/api/v1/sync/bootstrap?phase=vaults&syncCursor={sync_cursor}"),
                    None,
                    headers.clone(),
                )
                .await;

            assert_eq!(response.status, StatusCode::BAD_REQUEST);
            assert_handler_error(&response.body, "BAD_REQUEST", expected_detail);
        }
    })
    .await;
}

#[tokio::test]
async fn bootstrap_captures_sync_cursor_before_fetching_the_first_item_page() {
    with_sync_test_app("sync_bootstrap_capture_order", |app| async move {
            let fixture = build_sync_router_fixture(&app.pool).await;
            let session = app.issue_session(&fixture.owner_user_id).await;
            let headers = authenticated_json_headers(&session.token);

            let mut item_lock = app.pool.begin().await.expect("item lock should begin");
            query("LOCK TABLE item IN ACCESS EXCLUSIVE MODE")
                .execute(&mut *item_lock)
                .await
                .expect("item reads should be held until the watermark is captured");

            let request_app = app.clone();
            let response_task = tokio::spawn(async move {
                request_app
                    .api_json(
                        Method::GET,
                        "/api/v1/sync/bootstrap?phase=items&limit=1",
                        None,
                        headers,
                    )
                    .await
            });

            tokio::time::timeout(std::time::Duration::from_secs(5), async {
                loop {
                    let item_fetch_is_waiting = query_scalar::<_, bool>(
                        "SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE datname = current_database() AND wait_event_type = 'Lock' AND query LIKE '%WITH sized AS (%')",
                    )
                    .fetch_one(&app.pool)
                    .await
                    .expect("blocked bootstrap query should be observable");
                    if item_fetch_is_waiting {
                        break;
                    }
                    tokio::task::yield_now().await;
                }
            })
            .await
            .expect("bootstrap should reach the blocked item fetch");

            let later_event_id = "event_sync_during_first_bootstrap_page";
            seed_sync_event(
                &app.pool,
                later_event_id,
                "item_updated",
                &fixture.primary_item_id,
                "item",
                Some(&fixture.primary_vault_id),
                &fixture.owner_user_id,
                4,
                Some("client-sync-during-bootstrap"),
                None,
                datetime!(2025-05-01 15:00 UTC),
            )
            .await;
            item_lock.commit().await.expect("item fetch should resume");

            let response = response_task.await.expect("bootstrap task should finish");
            response.assert_contract_status();
            let watermark = place_after(&app.pool, &fixture.secondary_event_id).await;
            assert_eq!(response.body["syncCursor"]["id"], json!(watermark));
    })
    .await;
}

/// A person whose first load brought no event, and a Device that was away for longer than the log.
#[tokio::test]
async fn whoever_was_away_for_longer_than_the_log_loads_everything_again() {
    with_sync_test_app("sync_away_too_long", |app| async move {
        seed_user(&app.pool, "quiet", "Quiet", "quiet@example.com").await;
        seed_vault(&app.pool, "quiet_vault", "Quiet", "personal", "quiet", None).await;
        seed_vault_key(
            &app.pool,
            "quiet_key",
            "quiet_vault",
            "quiet",
            "key",
            "owner",
        )
        .await;
        let session = app.issue_session("quiet").await;
        let headers = authenticated_json_headers(&session.token);
        let get = |path: String| {
            let (app, headers) = (&app, headers.clone());
            async move {
                let answer = app.api_json(Method::GET, &path, None, headers).await;
                assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
                answer.body
            }
        };
        let since = |body: &Value, field: &str| {
            let place = body[field]["id"]
                .as_str()
                .expect("every answer names a place");
            format!("/api/v1/sync/changes?sinceId={place}")
        };
        let event = |id: &'static str, created_at: OffsetDateTime| {
            let pool = &app.pool;
            async move {
                let vault = Some("quiet_vault");
                seed_sync_event(
                    pool,
                    id,
                    "item_created",
                    id,
                    "item",
                    vault,
                    "quiet",
                    1,
                    None,
                    None,
                    created_at,
                )
                .await;
            }
        };
        let now = OffsetDateTime::now_utc();

        let first_load = get("/api/v1/sync/bootstrap?phase=vaults".into()).await;
        let nothing_yet = get(since(&first_load, "syncCursor")).await;
        assert_eq!(nothing_yet["requiresFullRefresh"], json!(false));
        event("event_before_it", now - time::Duration::days(40)).await;
        event("event_long_ago", now - time::Duration::days(39)).await;
        event("event_of_today", now).await;
        let changes = get(since(&nothing_yet, "cursor")).await;
        assert_eq!(changes["events"].as_array().map(Vec::len), Some(3));

        let saw_the_first = place_after(&app.pool, "event_long_ago").await;
        crate::jobs::sql::prune_sync_events(&app.pool)
            .await
            .unwrap();

        // Whoever was away before that misses something, and whoever saw it does not.
        for path in [
            since(&first_load, "syncCursor"),
            "/api/v1/sync/changes".into(),
        ] {
            let away = get(path).await;
            assert_eq!(away["requiresFullRefresh"], json!(true));
            assert_eq!(away["wasRestored"], json!(false));
            assert_eq!(away["events"], json!([]));
        }
        let went_on = get(format!("/api/v1/sync/changes?sinceId={saw_the_first}")).await;
        assert_eq!(went_on["requiresFullRefresh"], json!(false));
        assert_eq!(went_on["events"][0]["id"], "event_of_today");

        // Also when nothing has happened for that long, its end is still a place to go on from.
        query("UPDATE sync_event SET created_at = now() - interval '31 days'")
            .execute(&app.pool)
            .await
            .unwrap();
        crate::jobs::sql::prune_sync_events(&app.pool)
            .await
            .unwrap();
        let up_to_date = get(since(&changes, "cursor")).await;
        assert_eq!(up_to_date["requiresFullRefresh"], json!(false));
        let away = get(since(&first_load, "syncCursor")).await;
        assert_eq!(away["requiresFullRefresh"], json!(true));
    })
    .await;
}

/// The log is shortened after the place of the Device was checked and before its page is read.
#[tokio::test]
async fn a_page_misses_nothing_while_the_log_is_shortened() {
    with_sync_test_app("sync_shortened_meanwhile", |app| async move {
        let fixture = build_sync_router_fixture(&app.pool).await;
        let session = app.issue_session(&fixture.owner_user_id).await;
        let headers = authenticated_json_headers(&session.token);
        let place = place_after(&app.pool, &fixture.old_primary_event_id).await;
        // Holds the request at the Vaults, which it reads between the two.
        let mut vaults = app.pool.begin().await.unwrap();
        query("LOCK TABLE vault_key IN ACCESS EXCLUSIVE MODE")
            .execute(&mut *vaults)
            .await
            .unwrap();
        let request = tokio::spawn({
            let app = app.clone();
            async move {
                let path = format!("/api/v1/sync/changes?sinceId={place}");
                app.api_json(Method::GET, &path, None, headers).await
            }
        });
        tokio::time::timeout(StdDuration::from_secs(5), async {
            let waits = "SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE datname = current_database() AND wait_event_type = 'Lock' AND query LIKE '%FROM vault_key%')";
            while !query_scalar::<_, bool>(waits).fetch_one(&app.pool).await.unwrap() {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("the request should wait for the Vaults");

        crate::jobs::sql::prune_sync_events(&app.pool).await.unwrap();
        vaults.commit().await.unwrap();

        let answer = request.await.unwrap();
        assert_eq!(answer.body["requiresFullRefresh"], json!(false));
        assert_eq!(answer.body["events"].as_array().map(Vec::len), Some(2));
    })
    .await;
}

/// Whichever way the database comes back from a backup: a place names its event, and that one is not there.
#[tokio::test]
async fn a_restored_server_says_that_it_never_had_an_event() {
    with_sync_test_app("sync_restored", |app| async move {
        let fixture = build_sync_router_fixture(&app.pool).await;
        let session = app.issue_session(&fixture.owner_user_id).await;
        let headers = authenticated_json_headers(&session.token);
        let get = |path: String| {
            let (app, headers) = (&app, headers.clone());
            async move { app.api_json(Method::GET, &path, None, headers).await }
        };
        let changes_since = |place: &str| {
            let answer = get(format!("/api/v1/sync/changes?sinceId={place}"));
            async move {
                let body = answer.await.body;
                (body["requiresFullRefresh"] == true, body["wasRestored"] == true)
            }
        };
        let sql = |statement: &'static str| query(statement).execute(&app.pool);
        let before_the_backup = place_after(&app.pool, &fixture.latest_primary_event_id).await;
        let after_the_backup = place_after(&app.pool, &fixture.secondary_event_id).await;
        assert_eq!(changes_since(&after_the_backup).await, (false, false));

        let lost: i64 =
            query_scalar("DELETE FROM sync_event WHERE id = $1 RETURNING seq")
                .bind(&fixture.secondary_event_id)
                .fetch_one(&app.pool)
                .await
                .unwrap();
        assert_eq!(changes_since(&after_the_backup).await, (true, true));
        // Something else takes its place, and it still is not the same.
        query("INSERT INTO sync_event (seq, id, event_type, entity_id, entity_type, user_id, version) VALUES ($1, 'event_since', 'vault_updated', 'vault', 'vault', $2, 1)")
            .bind(lost)
            .bind(&fixture.owner_user_id)
            .execute(&app.pool)
            .await
            .unwrap();
        assert_eq!(changes_since(&after_the_backup).await, (true, true));
        // Without a new ID of the log, whoever stopped before the backup goes on from there.
        assert_eq!(changes_since(&before_the_backup).await, (false, false));

        // `./bittery restore` runs this statement at its end. Pages of one refresh do not go on after it, and
        // every Device compares once. It may have a change whose event it had not read yet.
        let page = format!("/api/v1/sync/bootstrap?phase=items&syncCursor={before_the_backup}");
        assert_eq!(get(page.clone()).await.status, StatusCode::OK);
        sql("UPDATE sync_history SET id = DEFAULT").await.unwrap();
        assert_eq!(get(page).await.status, StatusCode::BAD_REQUEST);
        assert_eq!(changes_since(&before_the_backup).await, (true, true));
        // The answer names the beginning of the log, so a Device still hears what ended since the restore.
        let place = get(format!("/api/v1/sync/changes?sinceId={after_the_backup}")).await.body;
        let place = place["cursor"]["id"].as_str().expect("every answer names a place");
        let log = get(format!("/api/v1/sync/changes?sinceId={place}")).await.body;
        assert_eq!(log["requiresFullRefresh"], json!(false));
        assert_eq!(log["events"][0]["id"], json!(fixture.old_primary_event_id));
        // The Server knows it even about an event that it would not keep any more.
        crate::jobs::sql::prune_sync_events(&app.pool).await.unwrap();
        assert_eq!(changes_since(&before_the_backup).await, (true, true));
        assert_eq!(changes_since(&after_the_backup).await, (true, true));
        let place = get(format!("/api/v1/sync/changes?sinceId={after_the_backup}")).await.body;
        let place = place["cursor"]["id"].as_str().expect("every answer names a place");
        assert_eq!(changes_since(place).await, (false, false));
    })
    .await;
}

#[tokio::test]
async fn max_ciphertext_bootstrap_pages_stay_byte_bounded_and_continue() {
    with_sync_test_app("sync_bootstrap_byte_budget", |app| async move {
        let fixture = build_sync_router_fixture(&app.pool).await;
        let session = app.issue_session(&fixture.owner_user_id).await;
        let headers = authenticated_json_headers(&session.token);
        let ciphertext = "x".repeat(1_048_576);
        let expected_ids: Vec<String> = (0..6)
            .map(|index| format!("zz_sync_budget_{index}"))
            .collect();
        for item_id in &expected_ids {
            seed_item(
                &app.pool,
                item_id,
                &fixture.primary_vault_id,
                "login",
                &ciphertext,
                "budget-iv",
                &fixture.owner_user_id,
            )
            .await;
        }

        let mut cursor = None;
        let mut seen_ids = Vec::new();
        for _ in 0..4 {
            let query = cursor.as_deref().map_or_else(
                || "phase=items&limit=500".to_string(),
                |cursor| format!("phase=items&limit=500&cursor={cursor}"),
            );
            let response = app
                .api_json(
                    Method::GET,
                    &format!("/api/v1/sync/bootstrap?{query}"),
                    None,
                    headers.clone(),
                )
                .await;
            response.assert_contract_status();
            assert!(
                response.body_bytes <= crate::http::pagination::RESPONSE_PAGE_BYTES,
                "serialized bootstrap page was {} bytes",
                response.body_bytes
            );
            let items = response.body["items"]
                .as_array()
                .expect("bounded bootstrap page should contain items");
            assert!(
                items
                    .iter()
                    .filter(|item| {
                        item["encryptedData"]
                            .as_str()
                            .is_some_and(|value| value.len() >= 1_048_576)
                    })
                    .count()
                    <= 3,
                "pre-budget query materialized too many maximum-size rows"
            );
            seen_ids.extend(
                items
                    .iter()
                    .filter_map(|item| item["id"].as_str().map(str::to_string)),
            );
            if response.body["hasMore"] == json!(false) {
                break;
            }
            cursor = Some(
                response.body["nextCursor"]
                    .as_str()
                    .expect("continued bootstrap page should have a cursor")
                    .to_string(),
            );
        }

        for item_id in expected_ids {
            assert_eq!(
                seen_ids.iter().filter(|seen| **seen == item_id).count(),
                1,
                "bootstrap item {item_id} should occur exactly once"
            );
        }
    })
    .await;
}

/// No Item can become so large. If one is all the same, it is in nobody's way.
#[tokio::test]
async fn an_item_that_fits_into_no_page_stops_no_other() {
    with_sync_test_app("sync_bootstrap_oversized_item", |app| async move {
        let fixture = build_sync_router_fixture(&app.pool).await;
        let session = app.issue_session(&fixture.owner_user_id).await;
        let vault = &fixture.primary_vault_id;
        let user = &fixture.owner_user_id;
        for item_id in ["zz_item_first", "zz_item_large", "zz_item_other"] {
            seed_item(&app.pool, item_id, vault, "login", "data", "iv", user).await;
        }
        query("UPDATE item SET encrypted_data = $1 WHERE id = 'zz_item_large'")
            .bind("x".repeat(4_200_000))
            .execute(&app.pool)
            .await
            .unwrap();
        for limit in [1, 500] {
            let mut seen = Vec::new();
            let mut cursor = String::new();
            loop {
                let path = format!("/api/v1/sync/bootstrap?phase=items&limit={limit}{cursor}");
                let headers = authenticated_json_headers(&session.token);
                let page = app.api_json(Method::GET, &path, None, headers).await;
                assert_eq!(page.status, StatusCode::OK, "{}", page.body["code"]);
                for item in page.body["items"].as_array().unwrap() {
                    seen.push(item["id"].as_str().unwrap().to_owned());
                }
                match page.body["nextCursor"].as_str() {
                    Some(next) => cursor = format!("&cursor={next}"),
                    None => break,
                }
            }
            seen.retain(|id| id.starts_with("zz_"));
            assert_eq!(seen, ["zz_item_first", "zz_item_other"], "{limit}");
        }
    })
    .await;
}

#[tokio::test]
async fn large_vault_metadata_bootstrap_pages_stay_bounded_and_continue() {
    with_sync_test_app("sync_bootstrap_vault_metadata_budget", |app| async move {
        let fixture = build_sync_router_fixture(&app.pool).await;
        let session = app.issue_session(&fixture.owner_user_id).await;
        let headers = authenticated_json_headers(&session.token);
        let large_name = "n".repeat(crate::domains::vaults::VAULT_NAME_MAX_CHARS);
        let large_key = "k".repeat(crate::domains::vaults::key::ENCRYPTED_VAULT_KEY_MAX_BYTES);
        let expected_ids: Vec<String> = (0..70)
            .map(|index| format!("sync_metadata_vault_{index:03}"))
            .collect();
        for (index, vault_id) in expected_ids.iter().enumerate() {
            seed_vault(
                &app.pool,
                vault_id,
                &large_name,
                "personal",
                &fixture.owner_user_id,
                None,
            )
            .await;
            seed_vault_key(
                &app.pool,
                &format!("sync_metadata_key_{index:03}"),
                vault_id,
                &fixture.owner_user_id,
                &large_key,
                "owner",
            )
            .await;
        }

        let mut cursor = None;
        let mut seen_ids = Vec::new();
        for _ in 0..4 {
            let query = cursor.as_deref().map_or_else(
                || "phase=vaults&limit=500".to_string(),
                |cursor| format!("phase=vaults&limit=500&cursor={cursor}"),
            );
            let response = app
                .api_json(
                    Method::GET,
                    &format!("/api/v1/sync/bootstrap?{query}"),
                    None,
                    headers.clone(),
                )
                .await;
            response.assert_contract_status();
            assert!(response.body_bytes <= crate::http::pagination::RESPONSE_PAGE_BYTES);
            seen_ids.extend(
                response.body["vaults"]
                    .as_array()
                    .expect("bootstrap page should contain vaults")
                    .iter()
                    .filter_map(|item| item["id"].as_str().map(str::to_string)),
            );
            if response.body["hasMore"] == json!(false) {
                break;
            }
            cursor = Some(
                response.body["nextCursor"]
                    .as_str()
                    .expect("continued bootstrap page should have a cursor")
                    .to_string(),
            );
        }
        for vault_id in expected_ids {
            assert_eq!(seen_ids.iter().filter(|seen| **seen == vault_id).count(), 1);
        }
    })
    .await;
}

#[tokio::test]
async fn signing_out_closes_the_stream_of_this_tab_and_no_other() {
    with_sync_test_app("sync_sign_out_one_tab", |app| async move {
        let fixture = build_sync_router_fixture(&app.pool).await;
        let user = &fixture.owner_user_id;
        let mut leaving = LiveTab::open(&app, user, "1").await;
        let mut staying = LiveTab::open(&app, user, "2").await;
        let mut neighbour = LiveTab::open(&app, &fixture._outsider_user_id, "1").await;

        let sign_out = || {
            app.api_json(
                Method::DELETE,
                "/api/v1/sessions/current",
                None,
                authenticated_json_headers(&leaving.token),
            )
        };
        let signed_out = sign_out().await;
        assert_eq!(signed_out.status, StatusCode::OK, "{}", signed_out.body);
        assert_eq!(signed_out.body, json!({ "success": true }));
        assert_eq!(sign_out().await.status, StatusCode::UNAUTHORIZED);

        assert_eq!(leaving.next().await, None);
        assert!(staying.is_live(&app).await);
        assert!(neighbour.is_live(&app).await);
    })
    .await;
}

#[tokio::test]
async fn a_tab_that_closes_cuts_nobody_off() {
    with_sync_test_app("sync_close_one_tab", |app| async move {
        let fixture = build_sync_router_fixture(&app.pool).await;
        let user = &fixture.owner_user_id;
        let mut staying = LiveTab::open(&app, user, "1").await;
        for _ in 0..3 {
            drop(LiveTab::open(&app, user, "2").await);
        }
        assert!(staying.is_live(&app).await);

        // It still hears when its own Session ends.
        query("DELETE FROM session WHERE user_id = $1")
            .bind(user)
            .execute(&app.pool)
            .await
            .unwrap();
        app.state.notify_sessions_ended(user);
        assert_eq!(staying.next().await, None);
    })
    .await;
}

#[tokio::test]
async fn a_renewed_session_keeps_its_stream_when_another_one_ends() {
    with_sync_test_app("sync_renewed_stream", |app| async move {
        let fixture = build_sync_router_fixture(&app.pool).await;
        let user = &fixture.owner_user_id;
        let mut renewed = LiveTab::open(&app, user, "1").await;
        let headers = authenticated_json_headers(&renewed.token);
        let path = "/api/v1/sessions/current/refresh";
        let answer = app.api_json(Method::POST, path, None, headers).await;
        assert_eq!(answer.status, StatusCode::OK);

        let mut other = LiveTab::open(&app, user, "2").await;
        let headers = authenticated_json_headers(&other.token);
        let path = "/api/v1/sessions/current";
        let answer = app.api_json(Method::DELETE, path, None, headers).await;
        assert_eq!(answer.status, StatusCode::OK);

        assert_eq!(other.next().await, None);
        assert!(renewed.is_live(&app).await);
    })
    .await;
}

/// The renewal is stored after the Server looked at the token of the sign-out.
#[tokio::test]
async fn signing_out_ends_a_session_that_is_renewed_at_the_same_moment() {
    with_sync_test_app("sync_sign_out_during_renewal", |app| async move {
        let fixture = build_sync_router_fixture(&app.pool).await;
        let seen = app.issue_session(&fixture.owner_user_id).await;
        let sessions = &app.state.sessions;
        let renewed = sessions.refresh_session(&seen).await.unwrap();

        sessions.delete_session(&seen.session_id).await.unwrap();

        let left = sessions.verify_token(&renewed.token).await.unwrap();
        assert!(left.is_none());
    })
    .await;
}

#[tokio::test]
async fn a_device_that_somebody_signs_out_hears_it_at_once() {
    with_sync_test_app("sync_revoked_device", |app| async move {
        let fixture = build_sync_router_fixture(&app.pool).await;
        let user = &fixture.owner_user_id;
        let revoked = app.issue_session(user).await;
        let here = app.issue_session(user).await;
        let mut stream = LiveTab::with_token(&app, revoked.token.clone()).await;
        let mut staying = LiveTab::with_token(&app, here.token.clone()).await;

        let answer = app
            .api_json(
                Method::DELETE,
                &format!("/api/v1/sessions/{}", revoked.session_id),
                None,
                authenticated_json_headers(&here.token),
            )
            .await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);

        // It asks again then, and the answer says why.
        assert_eq!(stream.next().await, None);
        assert!(staying.is_live(&app).await);
        let events: Vec<String> = sqlx::query_scalar("SELECT action FROM audit_log")
            .fetch_all(&app.pool)
            .await
            .unwrap();
        assert_eq!(events, ["device_revoked"]);
    })
    .await;
}

#[tokio::test]
async fn the_stream_needs_a_session() {
    with_sync_test_app("sync_stream_needs_a_session", |app| async move {
        let http_app = SyncHttpTestApp::new(app.state.clone());
        let unauthorized = http_app.get(SSE_EVENTS_PATH, HeaderMap::new()).await;
        assert_eq!(unauthorized.status, StatusCode::UNAUTHORIZED);
        assert!(unauthorized.body.contains(r#""code":"UNAUTHORIZED""#));
    })
    .await;
}
