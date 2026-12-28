//! One upload reservation: its size, its scope and its end.
use super::*;
use crate::{
    app::state::AppState, domains::stored_objects::delete_unused,
    jobs::sql::cleanup_pending_attachment_uploads,
};

const FILE_SIZE: i32 = 4;

fn grant_body(vault_id: &str) -> Value {
    json!({"vaultId":vault_id,"vaultKeyVersion":1,"contentType":"application/octet-stream","fileSize":FILE_SIZE})
}

fn metadata(vault_id: &str, grant: &Value) -> Value {
    json!({
        "vaultId":vault_id,"vaultKeyVersion":1,
        "attachmentId":grant["attachmentId"],"storageKey":grant["key"],"fileSize":FILE_SIZE,
        "encryptedAttachmentKey":"key","attachmentKeyIv":"iv",
        "attachmentKeyAlgorithm":"AES-GCM-AAD-V1","envelopeVersion":1,
        "encryptedName":"name","encryptionIv":"iv","encryptionAlgorithm":"AES-GCM-AAD-V1",
        "encryptedContentType":"type","encryptedContentTypeIv":"iv"
    })
}

fn storage_size() -> i64 {
    encrypted_attachment_storage_size(FILE_SIZE)
}

async fn reservations(pool: &PgPool) -> i64 {
    query_scalar("SELECT COUNT(*) FROM pending_attachment_upload")
        .fetch_one(pool)
        .await
        .unwrap()
}

/// Some storage serves a file as whatever its upload was called, also as a page.
#[tokio::test]
async fn an_upload_is_never_called_anything_but_ciphertext() {
    with_api_test_app_state(
        "attachment_upload_type",
        |state| state,
        |app| async move {
            let fixture = build_vault_router_fixture(&app.pool).await;
            let session = app.issue_session(&fixture.owner_user_id).await;
            let path = format!(
                "/api/v1/items/{}/attachment-uploads",
                fixture.movable_item_id
            );
            for claimed in [
                "text/html",
                "image/svg+xml",
                "application/octet-stream; x=text/html",
                "",
            ] {
                let mut body = grant_body(&fixture.main_vault_id);
                body["contentType"] = json!(claimed);
                let headers = authenticated_json_headers(&session.token);
                let answer = app.api_json(Method::POST, &path, Some(body), headers).await;
                assert_eq!(answer.status, StatusCode::BAD_REQUEST, "{claimed:?}");
            }
            assert_eq!(reservations(&app.pool).await, 0);
        },
    )
    .await;
}

#[tokio::test]
async fn an_object_of_another_size_is_never_registered() {
    with_api_test_app_state(
        "attachment_upload_size",
        |state| {
            state.with_object_storage(Arc::new(
                RecordingObjectStorage::succeeding_with_object_size(storage_size() + 1),
            ))
        },
        |app| async move {
            let fixture = build_vault_router_fixture(&app.pool).await;
            let session = app.issue_session(&fixture.owner_user_id).await;
            let headers = authenticated_json_headers(&session.token);
            let item = &fixture.movable_item_id;
            let grant = app
                .api_json(
                    Method::POST,
                    &format!("/api/v1/items/{item}/attachment-uploads"),
                    Some(grant_body(&fixture.main_vault_id)),
                    headers.clone(),
                )
                .await;
            let answer = app
                .api_json(
                    Method::POST,
                    &format!("/api/v1/items/{item}/attachments"),
                    Some(metadata(&fixture.main_vault_id, &grant.body)),
                    headers,
                )
                .await;
            assert_eq!(answer.status, StatusCode::BAD_REQUEST, "{}", answer.body);
            assert_eq!(
                reservations(&app.pool).await,
                1,
                "a retry may still succeed"
            );
        },
    )
    .await;
}

#[tokio::test]
async fn a_file_that_never_arrived_is_not_registered_until_it_does() {
    let storage = Arc::new(RecordingObjectStorage::empty());
    let service = storage.clone();
    with_api_test_app_state(
        "attachment_upload_missing",
        |state| state.with_object_storage(service),
        |app| async move {
            let fixture = build_vault_router_fixture(&app.pool).await;
            let session = app.issue_session(&fixture.owner_user_id).await;
            let item = &fixture.movable_item_id;
            let post = async |path: String, body| {
                let headers = authenticated_json_headers(&session.token);
                app.api_json(Method::POST, &path, Some(body), headers).await
            };
            let grant = post(
                format!("/api/v1/items/{item}/attachment-uploads"),
                grant_body(&fixture.main_vault_id),
            )
            .await;
            let register = || {
                post(
                    format!("/api/v1/items/{item}/attachments"),
                    metadata(&fixture.main_vault_id, &grant.body),
                )
            };
            let files = async || {
                query_scalar::<_, i64>("SELECT COUNT(*) FROM item_attachment WHERE id=$1")
                    .bind(grant.body["attachmentId"].as_str().unwrap())
                    .fetch_one(&app.pool)
                    .await
                    .unwrap()
            };
            let unused = async || {
                query_scalar::<_, i64>(
                    "SELECT COUNT(*) FROM pending_attachment_upload WHERE consumed_at IS NULL",
                )
                .fetch_one(&app.pool)
                .await
                .unwrap()
            };

            let refused = register().await;
            assert_eq!(refused.status, StatusCode::BAD_REQUEST);
            assert_eq!(
                refused.body["detail"],
                "Uploaded attachment does not match the reserved encrypted size."
            );
            assert_eq!((files().await, unused().await), (0, 1));

            storage.upload(grant.body["key"].as_str().unwrap(), storage_size());
            let stored = register().await;
            assert_eq!(stored.status, StatusCode::OK, "{}", stored.body);
            assert_eq!((files().await, unused().await), (1, 0));
        },
    )
    .await;
}

#[tokio::test]
async fn a_reservation_ends_with_the_item_vault_or_user_it_belongs_to() {
    for parent in ["item", "vault", "user"] {
        with_api_test_app_state(
            &format!("attachment_upload_without_{parent}"),
            |state| state.with_object_storage(Arc::new(RecordingObjectStorage::succeeding(None))),
            |app| async move {
                let fixture = build_vault_router_fixture(&app.pool).await;
                let actor = match parent {
                    "user" => &fixture.admin_user_id,
                    _ => &fixture.owner_user_id,
                };
                let item = match parent {
                    "team" => &fixture.personal_item_id,
                    _ => &fixture.movable_item_id,
                };
                let vault = match parent {
                    "team" => &fixture.owner_personal_vault_id,
                    _ => &fixture.main_vault_id,
                };
                let session = app.issue_session(actor).await;
                let grant = app
                    .api_json(
                        Method::POST,
                        &format!("/api/v1/items/{item}/attachment-uploads"),
                        Some(grant_body(vault)),
                        authenticated_json_headers(&session.token),
                    )
                    .await;
                assert_eq!(grant.status, StatusCode::OK, "{}", grant.body);
                let (delete, id) = match parent {
                    "item" => ("DELETE FROM item WHERE id=$1", item),
                    "vault" => ("DELETE FROM vault WHERE id=$1", &fixture.main_vault_id),
                    _ => ("DELETE FROM \"user\" WHERE id=$1", actor),
                };
                query(delete).bind(id).execute(&app.pool).await.unwrap();
                assert_eq!(reservations(&app.pool).await, 0, "{parent}");
            },
        )
        .await;
    }
}

#[tokio::test]
async fn an_upload_that_expires_while_its_object_is_checked_is_not_registered() {
    let started = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Notify::new());
    let storage = Arc::new(RecordingObjectStorage::succeeding_with_delayed_head(
        storage_size(),
        started.clone(),
        release.clone(),
    ));
    with_api_test_app_state(
        "attachment_upload_expires",
        move |state| state.with_object_storage(storage),
        |app| async move {
            let fixture = build_vault_router_fixture(&app.pool).await;
            let session = app.issue_session(&fixture.owner_user_id).await;
            let headers = authenticated_json_headers(&session.token);
            let item = &fixture.movable_item_id;
            let grant = app
                .api_json(
                    Method::POST,
                    &format!("/api/v1/items/{item}/attachment-uploads"),
                    Some(grant_body(&fixture.main_vault_id)),
                    headers.clone(),
                )
                .await;
            let path = format!("/api/v1/items/{item}/attachments");
            let register = app.api_json(
                Method::POST,
                &path,
                Some(metadata(&fixture.main_vault_id, &grant.body)),
                headers,
            );
            // Nothing is locked meanwhile, so the cleanup may take the expired object.
            let expire = async {
                tokio::time::timeout(std::time::Duration::from_secs(5), started.notified())
                    .await
                    .expect("the registration should ask the storage service");
                query("UPDATE pending_attachment_upload SET expires_at=NOW()-INTERVAL '1 second'")
                    .execute(&app.pool)
                    .await
                    .unwrap();
                let cleaned = cleanup_pending_attachment_uploads(&app.pool).await;
                release.notify_one();
                cleaned.unwrap()
            };
            let (answer, cleaned) = tokio::join!(register, expire);
            assert_eq!(cleaned, 1);
            assert_eq!(answer.status, StatusCode::BAD_REQUEST, "{}", answer.body);
            let registered: i64 = query_scalar("SELECT COUNT(*) FROM item_attachment WHERE id=$1")
                .bind(grant.body["attachmentId"].as_str().unwrap())
                .fetch_one(&app.pool)
                .await
                .unwrap();
            assert_eq!(registered, 0);
        },
    )
    .await;
}

#[tokio::test]
async fn an_abandoned_upload_request_stops_waiting_for_the_write_order() {
    with_api_test_app_state(
        "attachment_upload_abandoned",
        |state| state.with_object_storage(Arc::new(RecordingObjectStorage::succeeding(None))),
        |app| async move {
            let fixture = build_vault_router_fixture(&app.pool).await;
            let session = app.issue_session(&fixture.owner_user_id).await;
            let hold = crate::db::events::begin_sync_event_transaction(&app.pool)
                .await
                .unwrap();
            let path = format!("/api/v1/items/{}/attachment-uploads", fixture.movable_item_id);
            let caller = app.clone();
            let vault = fixture.main_vault_id.clone();
            let request = tokio::spawn(async move {
                let headers = authenticated_json_headers(&session.token);
                caller.api_json(Method::POST, &path, Some(grant_body(&vault)), headers).await
            });
            let waiting = || async {
                query_scalar::<_, i64>("SELECT COUNT(*) FROM pg_stat_activity WHERE datname=current_database() AND wait_event='advisory'")
                    .fetch_one(&app.pool).await.unwrap()
            };
            let until = |wanted: bool, seconds| {
                let waiting = &waiting;
                tokio::time::timeout(std::time::Duration::from_secs(seconds), async move {
                    while (waiting().await > 0) != wanted {
                        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                    }
                })
            };
            let entered = until(true, 5).await;
            request.abort();
            let _ = request.await;
            let drained = until(false, 32).await;
            hold.rollback().await.unwrap();
            entered.expect("the grant should wait for the write order");
            drained.expect("the abandoned request must give up its database wait");
            assert_eq!(reservations(&app.pool).await, 0);
        },
    )
    .await;
}

#[tokio::test]
async fn a_person_can_open_so_many_uploads_of_such_a_size() {
    with_api_test_app_state(
        "attachment_open_uploads",
        |state| {
            state.with_object_storage(Arc::new(
                RecordingObjectStorage::succeeding_with_object_size(storage_size()),
            ))
        },
        |app| async move {
            let fixture = build_vault_router_fixture(&app.pool).await;
            let owner = app.issue_session(&fixture.owner_user_id).await;
            let admin = app.issue_session(&fixture.admin_user_id).await;
            let item = &fixture.movable_item_id;
            let vault = &fixture.main_vault_id;
            let grant = async |token: &str, size: i32| {
                let mut body = grant_body(vault);
                body["fileSize"] = size.into();
                let path = format!("/api/v1/items/{item}/attachment-uploads");
                let headers = authenticated_json_headers(token);
                app.api_json(Method::POST, &path, Some(body), headers).await
            };
            let most = 100 * 1024 * 1024;
            let too_large = grant(&owner.token, most + 1).await;
            assert_eq!(
                too_large.status,
                StatusCode::PAYLOAD_TOO_LARGE,
                "{}",
                too_large.body
            );
            assert_eq!(grant(&owner.token, most).await.status, StatusCode::OK);

            let mut last = Value::Null;
            for _ in 1..20 {
                last = grant(&owner.token, FILE_SIZE).await.body;
            }
            let one_more = grant(&owner.token, FILE_SIZE).await;
            assert_eq!(
                one_more.status,
                StatusCode::TOO_MANY_REQUESTS,
                "{}",
                one_more.body
            );
            assert_eq!(grant(&admin.token, FILE_SIZE).await.status, StatusCode::OK);

            // A file that has arrived makes room, and so does an upload that has run out.
            let path = format!("/api/v1/items/{item}/attachments");
            let headers = authenticated_json_headers(&owner.token);
            let stored = app
                .api_json(Method::POST, &path, Some(metadata(vault, &last)), headers)
                .await;
            assert_eq!(stored.status, StatusCode::OK, "{}", stored.body);
            assert_eq!(grant(&owner.token, FILE_SIZE).await.status, StatusCode::OK);
            assert_eq!(
                grant(&owner.token, FILE_SIZE).await.status,
                StatusCode::TOO_MANY_REQUESTS
            );
            query("UPDATE pending_attachment_upload SET expires_at = now() WHERE file_size = $1")
                .bind(most)
                .execute(&app.pool)
                .await
                .unwrap();
            assert_eq!(grant(&owner.token, FILE_SIZE).await.status, StatusCode::OK);
        },
    )
    .await;
}

/// More than half of the one megabyte that everybody has in these tests.
const LARGE: i32 = 600_000;

fn one_megabyte(state: AppState, storage: RecordingObjectStorage) -> AppState {
    with_test_config(state, &[("FILE_LIMIT_PER_USER_MB", "1")])
        .with_object_storage(Arc::new(storage))
}

fn large_body(vault_id: &str) -> Value {
    let mut body = grant_body(vault_id);
    body["fileSize"] = LARGE.into();
    body
}

#[tokio::test]
async fn a_file_takes_the_space_of_its_uploader_until_it_is_really_gone() {
    let size = encrypted_attachment_storage_size(LARGE);
    with_api_test_app_state(
        "attachment_space",
        |state| one_megabyte(state, RecordingObjectStorage::succeeding_with_object_size(size)),
        |app| async move {
            let fixture = build_vault_router_fixture(&app.pool).await;
            let owner = app.issue_session(&fixture.owner_user_id).await;
            let admin = app.issue_session(&fixture.admin_user_id).await;
            let (item, vault) = (&fixture.movable_item_id, &fixture.main_vault_id);
            let grant = async |token: &str| {
                let path = format!("/api/v1/items/{item}/attachment-uploads");
                let headers = authenticated_json_headers(token);
                app.api_json(Method::POST, &path, Some(large_body(vault)), headers).await
            };
            let is_full = async |token: &str| {
                let refused = grant(token).await;
                if refused.status == StatusCode::OK {
                    return false;
                }
                assert_eq!(refused.status, StatusCode::CONFLICT, "{}", refused.body);
                assert_eq!(refused.body["code"], "FILE_LIMIT_REACHED");
                assert_eq!(refused.body["limitMegabytes"], 1);
                true
            };
            let gone = RecordingObjectStorage::succeeding(None);

            let first = grant(&owner.token).await;
            assert_eq!(first.status, StatusCode::OK, "{}", first.body);
            assert!(is_full(&owner.token).await, "an open upload counts");
            assert!(!is_full(&admin.token).await, "the Vault is the same, the person is not");

            let mut announced = metadata(vault, &first.body);
            announced["fileSize"] = LARGE.into();
            let path = format!("/api/v1/items/{item}/attachments");
            let headers = authenticated_json_headers(&owner.token);
            let stored = app.api_json(Method::POST, &path, Some(announced), headers.clone()).await;
            assert_eq!(stored.status, StatusCode::OK, "{}", stored.body);
            assert!(is_full(&owner.token).await, "a file counts");

            let path = format!("/api/v1/attachments/{}", first.body["attachmentId"].as_str().unwrap());
            let deleted = app.api_json(Method::DELETE, &path, None, headers).await;
            assert!(deleted.status.is_success(), "{}", deleted.body);
            // Somebody can still send the file to its address, so it goes only after that has ended.
            assert_eq!(delete_unused(&app.pool, &gone).await.unwrap(), 0);
            assert!(is_full(&owner.token).await, "its address is still valid");
            let ends_with_its_address: bool = query_scalar(
                "SELECT due_at = expires_at FROM stored_object_cleanup JOIN pending_attachment_upload ON storage_key = object_key",
            )
            .fetch_one(&app.pool)
            .await
            .unwrap();
            assert!(ends_with_its_address);
            query("UPDATE stored_object_cleanup SET due_at = now()").execute(&app.pool).await.unwrap();
            let refusing = RecordingObjectStorage::failing_delete();
            assert!(delete_unused(&app.pool, &refusing).await.is_err());
            assert!(is_full(&owner.token).await, "the storage still has it");
            delete_unused(&app.pool, &gone).await.unwrap();
            assert!(!is_full(&owner.token).await);

            // The admin never sent anything.
            assert!(is_full(&admin.token).await);
            query("UPDATE pending_attachment_upload SET expires_at = now() - INTERVAL '1 second' WHERE created_by = $1")
                .bind(&fixture.admin_user_id)
                .execute(&app.pool)
                .await
                .unwrap();
            assert_eq!(cleanup_pending_attachment_uploads(&app.pool).await.unwrap(), 1);
            assert!(is_full(&admin.token).await, "something may have arrived");
            delete_unused(&app.pool, &gone).await.unwrap();
            assert!(!is_full(&admin.token).await);
        },
    )
    .await;
}

#[tokio::test]
async fn two_uploads_at_the_same_time_do_not_get_past_the_limit() {
    with_api_test_app_state(
        "attachment_space_at_once",
        |state| one_megabyte(state, RecordingObjectStorage::succeeding(None)),
        |app| async move {
            let fixture = build_vault_router_fixture(&app.pool).await;
            let owner = app.issue_session(&fixture.owner_user_id).await;
            let grant = async |item: &str, vault: &str| {
                let path = format!("/api/v1/items/{item}/attachment-uploads");
                let headers = authenticated_json_headers(&owner.token);
                app.api_json(Method::POST, &path, Some(large_body(vault)), headers)
                    .await
                    .status
            };
            let (one, other) = tokio::join!(
                grant(&fixture.movable_item_id, &fixture.main_vault_id),
                grant(&fixture.personal_item_id, &fixture.owner_personal_vault_id),
            );
            let mut answers = [one, other];
            answers.sort();
            assert_eq!(answers, [StatusCode::OK, StatusCode::CONFLICT]);
            assert_eq!(reservations(&app.pool).await, 1);
        },
    )
    .await;
}

/// The row of the upload is the only proof, so nothing in it may differ.
#[tokio::test]
async fn a_file_is_registered_once_as_it_was_announced() {
    with_api_test_app_state(
        "attachment_upload_proof",
        |state| {
            state.with_object_storage(Arc::new(
                RecordingObjectStorage::succeeding_with_object_size(storage_size()),
            ))
        },
        |app| async move {
            let fixture = build_vault_router_fixture(&app.pool).await;
            let owner = app.issue_session(&fixture.owner_user_id).await;
            let admin = app.issue_session(&fixture.admin_user_id).await;
            let vault = &fixture.main_vault_id;
            let ask = async |token: &str, item: &str, what: &str, body: Value| {
                let path = format!("/api/v1/items/{item}/{what}");
                let headers = authenticated_json_headers(token);
                app.api_json(Method::POST, &path, Some(body), headers).await
            };
            let item = &fixture.movable_item_id;
            let grant = ask(&owner.token, item, "attachment-uploads", grant_body(vault))
                .await
                .body;
            let other = ask(&owner.token, item, "attachment-uploads", grant_body(vault))
                .await
                .body;
            let with = |field: &str, value: Value| {
                let mut body = metadata(vault, &grant);
                body[field] = value;
                body
            };
            let as_announced = || metadata(vault, &grant);
            for (what, token, item, body) in [
                ("person", &admin.token, item, as_announced()),
                (
                    "Item",
                    &owner.token,
                    &fixture.active_item_id,
                    as_announced(),
                ),
                (
                    "Vault",
                    &owner.token,
                    item,
                    with("vaultId", json!(fixture.owner_personal_vault_id)),
                ),
                (
                    "size",
                    &owner.token,
                    item,
                    with("fileSize", json!(FILE_SIZE + 1)),
                ),
                (
                    "key",
                    &owner.token,
                    item,
                    with("storageKey", other["key"].clone()),
                ),
                (
                    "upload",
                    &owner.token,
                    item,
                    with("attachmentId", other["attachmentId"].clone()),
                ),
            ] {
                let refused = ask(token, item, "attachments", body).await;
                assert!(
                    refused.status.is_client_error(),
                    "another {what}: {}",
                    refused.body
                );
            }
            let stored = ask(&owner.token, item, "attachments", as_announced()).await;
            assert_eq!(stored.status, StatusCode::OK, "{}", stored.body);
            let again = ask(&owner.token, item, "attachments", as_announced()).await;
            assert_eq!(again.status, StatusCode::BAD_REQUEST, "{}", again.body);
            let files: i64 =
                query_scalar("SELECT COUNT(*) FROM item_attachment WHERE file_size = $1")
                    .bind(FILE_SIZE)
                    .fetch_one(&app.pool)
                    .await
                    .unwrap();
            assert_eq!(files, 1);
        },
    )
    .await;
}

#[tokio::test]
async fn whoever_is_in_no_vault_any_more_uploads_nothing() {
    with_api_test_app_state(
        "attachment_upload_after_removal",
        |state| {
            state.with_object_storage(Arc::new(
                RecordingObjectStorage::succeeding_with_object_size(storage_size()),
            ))
        },
        |app| async move {
            let fixture = build_vault_router_fixture(&app.pool).await;
            let session = app.issue_session(&fixture.admin_user_id).await;
            let headers = authenticated_json_headers(&session.token);
            let item = format!("/api/v1/items/{}", fixture.movable_item_id);
            let vault = &fixture.main_vault_id;
            let uploads = format!("{item}/attachment-uploads");
            let ask = |path: String, body: Value| {
                let (app, headers) = (&app, headers.clone());
                async move { app.api_json(Method::POST, &path, Some(body), headers).await }
            };
            let grant = ask(uploads.clone(), grant_body(vault)).await;
            assert_eq!(grant.status, StatusCode::OK, "{}", grant.body);
            query("DELETE FROM vault_key WHERE user_id = $1")
                .bind(&fixture.admin_user_id)
                .execute(&app.pool)
                .await
                .unwrap();
            let refused = ask(uploads, grant_body(vault)).await;
            assert_eq!(refused.status, StatusCode::FORBIDDEN, "{}", refused.body);
            let refused = ask(format!("{item}/attachments"), metadata(vault, &grant.body)).await;
            assert_eq!(refused.status, StatusCode::FORBIDDEN, "{}", refused.body);
        },
    )
    .await;
}

/// An Item comes with the names of all its files, and one large name would be in the way of the others.
#[tokio::test]
async fn the_names_and_the_number_of_files_are_bounded() {
    with_api_test_app_state(
        "attachment_limits",
        |state| {
            state.with_object_storage(Arc::new(
                RecordingObjectStorage::succeeding_with_object_size(storage_size()),
            ))
        },
        |app| async move {
            let fixture = build_vault_router_fixture(&app.pool).await;
            let session = app.issue_session(&fixture.owner_user_id).await;
            let headers = authenticated_json_headers(&session.token);
            let item = &fixture.movable_item_id;
            let vault = &fixture.main_vault_id;
            let ask = async |method, path: String, body| {
                let answer = app.api_json(method, &path, Some(body), headers.clone());
                answer.await
            };
            let grant = || {
                let path = format!("/api/v1/items/{item}/attachment-uploads");
                ask(Method::POST, path, grant_body(vault))
            };
            let granted = grant().await;
            let register = async |change: Value| {
                let mut body = metadata(vault, &granted.body);
                body.as_object_mut().unwrap().extend(change.as_object().unwrap().clone());
                ask(Method::POST, format!("/api/v1/items/{item}/attachments"), body).await
            };
            for refused in [
                json!({ "encryptedName": "x".repeat(4097) }),
                json!({ "encryptedName": "\u{1}" }),
                json!({ "encryptedContentType": "x".repeat(4097) }),
                json!({ "encryptedContentType": "a b" }),
                json!({ "encryptionIv": "x".repeat(65) }),
            ] {
                let answer = register(refused).await;
                assert_eq!(answer.status, StatusCode::BAD_REQUEST, "{}", answer.body);
            }
            let stored = register(json!({ "encryptedName": "x".repeat(4096) })).await;
            assert_eq!(stored.status, StatusCode::OK, "{}", stored.body);

            let file = granted.body["attachmentId"].as_str().unwrap();
            for (name, status) in [
                ("\"".to_owned(), StatusCode::BAD_REQUEST),
                ("x".repeat(4097), StatusCode::BAD_REQUEST),
                ("renamed".to_owned(), StatusCode::OK),
            ] {
                let body = json!({
                    "vaultId": vault, "vaultKeyVersion": 1, "encryptedName": name,
                    "encryptionIv": "iv", "encryptionAlgorithm": "AES-GCM-AAD-V1"
                });
                let renamed = ask(Method::PATCH, format!("/api/v1/attachments/{file}"), body).await;
                assert_eq!(renamed.status, status, "{}", renamed.body);
            }

            let files: i64 = query_scalar("SELECT COUNT(*) FROM item_attachment WHERE item_id = $1")
                .bind(item)
                .fetch_one(&app.pool)
                .await
                .unwrap();
            query("INSERT INTO item_attachment (id, item_id, vault_id, blob_vault_id, storage_key, encrypted_name, encrypted_content_type, encryption_iv, encrypted_content_type_iv, encryption_algorithm, encrypted_attachment_key, attachment_key_iv, attachment_key_algorithm, file_size, uploaded_by) SELECT 'file_' || n, $1, $2, $2, 'key_' || n, 'name', 'type', 'iv', 'iv', 'a', 'key', 'iv', 'a', 1, $3 FROM generate_series(1, $4) AS n")
                .bind(item)
                .bind(vault)
                .bind(&fixture.owner_user_id)
                .bind(99 - files)
                .execute(&app.pool)
                .await
                .unwrap();
            assert_eq!(grant().await.status, StatusCode::OK);
            query("INSERT INTO item_attachment (id, item_id, vault_id, blob_vault_id, storage_key, encrypted_name, encrypted_content_type, encryption_iv, encrypted_content_type_iv, encryption_algorithm, encrypted_attachment_key, attachment_key_iv, attachment_key_algorithm, file_size, uploaded_by) VALUES ('last', $1, $2, $2, 'last', 'name', 'type', 'iv', 'iv', 'a', 'key', 'iv', 'a', 1, $3)")
                .bind(item)
                .bind(vault)
                .bind(&fixture.owner_user_id)
                .execute(&app.pool)
                .await
                .unwrap();
            assert_eq!(grant().await.status, StatusCode::BAD_REQUEST);
        },
    )
    .await;
}
