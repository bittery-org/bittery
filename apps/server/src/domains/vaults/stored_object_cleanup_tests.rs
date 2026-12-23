//! PostgreSQL locking/ownership regressions; object storage remains an explicit capability fixture.
use super::{stored_object_cleanup, tests::build_vault_router_fixture, UpdateVaultInput};
use crate::test_support::{
    authenticated_json_headers, seed_user, seed_vault, seed_vault_key, with_api_test_app,
    with_api_test_app_state, RecordingObjectStorage,
};
use axum::http::{Method, StatusCode};
use serde_json::json;
use sqlx::{query, query_scalar};
use std::sync::Arc;

#[tokio::test]
async fn a_vault_image_is_an_existing_upload_of_the_caller_for_that_vault() {
    for (key, exists, expected) in [
        ("vaults/user/vault/1-image.png", true, StatusCode::OK),
        (
            "vaults/user/vault/1-image.png",
            false,
            StatusCode::BAD_REQUEST,
        ),
        (
            "vaults/user/other/1-image.png",
            true,
            StatusCode::BAD_REQUEST,
        ),
        (
            "vaults/else/vault/1-image.png",
            true,
            StatusCode::BAD_REQUEST,
        ),
        ("attachments/file", true, StatusCode::BAD_REQUEST),
    ] {
        let storage = if exists {
            RecordingObjectStorage::succeeding(None)
        } else {
            RecordingObjectStorage::succeeding_with_absent_object()
        };
        with_api_test_app_state(
            "vault_image_key_rules",
            |state| state.with_object_storage(Arc::new(storage)),
            |app| async move {
                seed_user(&app.pool, "user", "Owner", "image@example.com").await;
                seed_vault(&app.pool, "vault", "Vault", "personal", "user", None).await;
                seed_vault_key(&app.pool, "key", "vault", "user", "wrapped", "owner").await;
                let session = app.issue_session("user").await;

                let answer = app
                    .api_json(
                        Method::PATCH,
                        "/api/v1/vaults/vault",
                        Some(json!({ "imageKey": key })),
                        authenticated_json_headers(&session.token),
                    )
                    .await;

                assert_eq!(answer.status, expected, "{key}: {}", answer.body);
            },
        )
        .await;
    }
}

/// However an Item, a Vault or an Attachment disappears, its files go too.
#[tokio::test]
async fn deleting_leaves_no_stored_file_behind() {
    let trash = "UPDATE item SET deleted_at = now() - INTERVAL '100 days', version = 1 WHERE id = 'vault_active_item'";
    for (path, prepare, files) in [
        (
            Some("/api/v1/attachments/vault_main_attachment"),
            "SELECT 1",
            vec!["attachments/vault_main_attachment"],
        ),
        (
            Some("/api/v1/items/vault_active_item/permanent"),
            trash,
            vec!["attachments/vault_main_attachment"],
        ),
        (None, trash, vec!["attachments/vault_main_attachment"]),
        (
            Some("/api/v1/vaults/vault_main_team_vault"),
            "UPDATE vault SET image_key = 'vaults/image' WHERE id = 'vault_main_team_vault'",
            vec!["attachments/vault_main_attachment", "vaults/image"],
        ),
    ] {
        let storage = Arc::new(RecordingObjectStorage::succeeding(None));
        let observed = storage.clone();
        with_api_test_app_state(
            "deletion_removes_files",
            |state| state.with_object_storage(storage),
            |app| async move {
                build_vault_router_fixture(&app.pool).await;
                query(prepare).execute(&app.pool).await.unwrap();
                match path {
                    Some(path) => {
                        let session = app.issue_session("vault_owner_user").await;
                        let mut headers = authenticated_json_headers(&session.token);
                        headers.insert("if-match", "\"1\"".parse().unwrap());
                        headers.insert("idempotency-key", "delete".parse().unwrap());
                        let answer = app.api_json(Method::DELETE, path, None, headers).await;
                        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
                    }
                    None => {
                        crate::jobs::sql::cleanup_tombstones(&app.pool)
                            .await
                            .unwrap();
                    }
                }

                stored_object_cleanup::cleanup_pending(&app.pool, observed.as_ref())
                    .await
                    .unwrap();

                let mut deleted: Vec<String> = observed
                    .calls()
                    .into_iter()
                    .filter_map(|call| call.strip_prefix("delete:").map(str::to_owned))
                    .collect();
                deleted.sort();
                assert_eq!(deleted, files, "{path:?}");
            },
        )
        .await;
    }
}

/// A slow storage service may delay the one who waits for it, but nobody else.
#[tokio::test]
async fn object_storage_is_asked_outside_the_write_order() {
    let register = json!({
        "attachmentId": "attachment_upload", "fileSize": 4,
        "encryptedAttachmentKey": "key", "attachmentKeyIv": "iv",
        "attachmentKeyAlgorithm": "AES-GCM-AAD-V1", "envelopeVersion": 1,
        "encryptedName": "name", "encryptionIv": "iv", "encryptionAlgorithm": "AES-GCM-AAD-V1",
        "encryptedContentType": "type", "encryptedContentTypeIv": "iv"
    });
    for (method, path, mut body) in [
        (
            Method::PATCH,
            "/api/v1/vaults/vault_main_team_vault",
            json!({ "imageKey": "vaults/vault_owner_user/vault_main_team_vault/1-image.png" }),
        ),
        (
            Method::POST,
            "/api/v1/items/vault_active_item/attachments",
            register,
        ),
    ] {
        let started = Arc::new(tokio::sync::Notify::new());
        let release = Arc::new(tokio::sync::Notify::new());
        let storage = RecordingObjectStorage::succeeding_with_delayed_exact_head(
            102,
            "application/octet-stream",
            &"a".repeat(64),
            started.clone(),
            release.clone(),
        );
        with_api_test_app_state(
            "storage_outside_write_order",
            |state| state.with_object_storage(Arc::new(storage)),
            |app| async move {
                build_vault_router_fixture(&app.pool).await;
                let session = app.issue_session("vault_owner_user").await;
                let headers = authenticated_json_headers(&session.token);
                if method == Method::POST {
                    let grant = app
                        .api_json(
                            Method::POST,
                            "/api/v1/items/vault_active_item/attachment-uploads",
                            Some(json!({
                                "fileName": "file", "contentType": "application/octet-stream",
                                "fileSize": 4,
                                "durableUpload": {
                                    "attachmentId": "attachment_upload", "ciphertextSha256": "a".repeat(64)
                                }
                            })),
                            headers.clone(),
                        )
                        .await;
                    assert_eq!(grant.status, StatusCode::OK, "{}", grant.body);
                    body["storageKey"] = grant.body["key"].clone();
                }
                let request = app.api_json(method, path, Some(body), headers);
                let other_write = async {
                    tokio::time::timeout(std::time::Duration::from_secs(5), started.notified())
                        .await
                        .expect("the request should ask the storage service");
                    let free = tokio::time::timeout(
                        std::time::Duration::from_secs(2),
                        crate::db::events::begin_sync_event_transaction(&app.pool),
                    )
                    .await
                    .is_ok();
                    release.notify_one();
                    free
                };

                let (answer, free) = tokio::join!(request, other_write);

                assert!(free, "{path} held up everybody else");
                assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
            },
        )
        .await;
    }
}

#[tokio::test]
async fn legacy_readoption_cancels_obsolete_cleanup_before_the_worker_can_delete() {
    with_api_test_app("image_readoption_wins", |app| async move {
        let user = "image_readoption_user";
        let vault = "image_readoption_vault";
        let key = "vaults/image_readoption_user/image_readoption_vault/1-image.png";
        seed_user(&app.pool, user, "Owner", "image-readoption@example.com").await;
        seed_vault(&app.pool, vault, "Vault", "personal", user, None).await;
        seed_vault_key(
            &app.pool,
            "image_readoption_key",
            vault,
            user,
            "wrapped-key",
            "owner",
        )
        .await;
        query("INSERT INTO stored_object_cleanup(object_key) VALUES($1)")
            .bind(key)
            .execute(&app.pool)
            .await
            .unwrap();
        let storage = RecordingObjectStorage::succeeding(None);
        super::update_vault(
            &app.pool,
            &storage,
            user,
            None,
            UpdateVaultInput {
                vault_id: vault.to_owned(),
                name: None,
                icon: None,
                image_key: Some(Some(key.to_owned())),
                client_id: None,
            },
        )
        .await
        .unwrap();
        stored_object_cleanup::cleanup_pending(&app.pool, &storage)
            .await
            .unwrap();
        assert!(!storage.calls().contains(&format!("delete:{key}")));
        assert_eq!(
            query_scalar::<_, Option<String>>("SELECT image_key FROM vault WHERE id=$1")
                .bind(vault)
                .fetch_one(&app.pool)
                .await
                .unwrap(),
            Some(key.to_owned())
        );
        assert_eq!(
            query_scalar::<_, i64>("SELECT COUNT(*) FROM stored_object_cleanup")
                .fetch_one(&app.pool)
                .await
                .unwrap(),
            0
        );
    })
    .await;
}

#[tokio::test]
async fn staged_cleanup_transfers_ownership_when_legacy_catalog_adopted_the_object() {
    with_api_test_app("image_stage_reference_cleanup", |app| async move {
        let user = "image_stage_adopter_user";
        let vault = "image_stage_adopter_vault";
        seed_user(&app.pool, user, "Owner", "image-stage-adopter@example.com").await;
        seed_vault(&app.pool, vault, "Vault", "personal", user, None).await;
        seed_vault_key(
            &app.pool,
            "image_stage_adopter_key",
            vault,
            user,
            "wrapped-key",
            "owner",
        )
        .await;
        let storage = RecordingObjectStorage::succeeding(None);
        let binding = super::VaultImageStagingBinding {
            operation_id: "image_stage_aborted_operation".to_owned(),
            vault_id: vault.to_owned(),
            raw_sha256: "a".repeat(64),
            raw_length: 1,
            content_type: "image/png".to_owned(),
        };
        let grant = super::grant_vault_image_staging(&app.pool, &storage, user, binding.clone())
            .await
            .unwrap();
        super::update_vault(
            &app.pool,
            &storage,
            user,
            None,
            UpdateVaultInput {
                vault_id: vault.to_owned(),
                name: None,
                icon: None,
                image_key: Some(Some(grant.object_key.clone())),
                client_id: None,
            },
        )
        .await
        .unwrap();
        super::request_vault_image_staging_cleanup(&app.pool, user, &binding)
            .await
            .unwrap();
        crate::jobs::sql::cleanup_vault_image_staging(&app.pool, &storage)
            .await
            .unwrap();
        assert!(!storage
            .calls()
            .contains(&format!("delete:{}", grant.object_key)));
        assert_eq!(
            query_scalar::<_, i64>("SELECT COUNT(*) FROM vault_image_staging WHERE user_id=$1")
                .bind(user)
                .fetch_one(&app.pool)
                .await
                .unwrap(),
            0
        );
        assert_eq!(
            query_scalar::<_, Option<String>>("SELECT image_key FROM vault WHERE id=$1")
                .bind(vault)
                .fetch_one(&app.pool)
                .await
                .unwrap(),
            Some(grant.object_key)
        );
    })
    .await;
}

#[tokio::test]
async fn failing_oldest_cleanup_batch_does_not_starve_later_objects() {
    with_api_test_app("image_cleanup_fair_progress",|app|async move {
        query("INSERT INTO stored_object_cleanup(object_key) SELECT 'fair-image-' || lpad(value::text,3,'0') FROM generate_series(0,100) value").execute(&app.pool).await.unwrap();
        let failing=RecordingObjectStorage::failing_delete();
        stored_object_cleanup::cleanup_pending(&app.pool,&failing).await.unwrap();
        assert_eq!(failing.calls().len(),100);
        let succeeding=RecordingObjectStorage::succeeding(None);
        stored_object_cleanup::cleanup_pending(&app.pool,&succeeding).await.unwrap();
        assert!(succeeding.calls().contains(&"delete:fair-image-100".to_owned()),"later work must get a turn after the oldest batch failed");
    }).await;
}

#[tokio::test]
async fn successful_object_delete_with_failed_database_finish_retains_the_duty() {
    with_api_test_app("image_cleanup_commit_retry",|app|async move {
        query("INSERT INTO stored_object_cleanup(object_key) VALUES('commit-retry-image')").execute(&app.pool).await.unwrap();
        query("CREATE FUNCTION fail_image_cleanup_finish() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'injected cleanup finish failure'; END $$").execute(&app.pool).await.unwrap();
        query("CREATE TRIGGER fail_image_cleanup_finish BEFORE DELETE ON stored_object_cleanup FOR EACH ROW EXECUTE FUNCTION fail_image_cleanup_finish()").execute(&app.pool).await.unwrap();
        let storage=RecordingObjectStorage::succeeding(None);
        assert!(stored_object_cleanup::cleanup_key(&app.pool,&storage,"commit-retry-image").await.is_err());
        assert_eq!(storage.calls(),vec!["delete:commit-retry-image"]);
        assert_eq!(query_scalar::<_,i64>("SELECT COUNT(*) FROM stored_object_cleanup").fetch_one(&app.pool).await.unwrap(),1);
        query("DROP TRIGGER fail_image_cleanup_finish ON stored_object_cleanup").execute(&app.pool).await.unwrap();
        assert_eq!(stored_object_cleanup::cleanup_key(&app.pool,&storage,"commit-retry-image").await.unwrap(),1);
        assert_eq!(storage.calls(),vec!["delete:commit-retry-image","delete:commit-retry-image"]);
        assert_eq!(query_scalar::<_,i64>("SELECT COUNT(*) FROM stored_object_cleanup").fetch_one(&app.pool).await.unwrap(),0);
    }).await;
}
