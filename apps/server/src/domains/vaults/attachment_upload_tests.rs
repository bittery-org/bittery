//! One upload reservation: its quota, its scope and its end.
use super::*;
use crate::jobs::sql::cleanup_pending_attachment_uploads;

const FILE_SIZE: i32 = 4;

fn grant_body(vault_id: &str) -> Value {
    json!({"vaultId":vault_id,"fileName":"opaque.enc","contentType":"application/octet-stream","fileSize":FILE_SIZE})
}

fn metadata(vault_id: &str, grant: &Value) -> Value {
    json!({
        "vaultId":vault_id,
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

#[tokio::test]
async fn an_open_upload_holds_exactly_its_quota_until_it_expires() {
    with_api_test_app_state(
        "attachment_upload_quota",
        |state| state.with_object_storage(Arc::new(RecordingObjectStorage::succeeding(None))),
        |app| async move {
            let fixture = build_vault_router_fixture(&app.pool).await;
            let session = app.issue_session(&fixture.owner_user_id).await;
            let headers = authenticated_json_headers(&session.token);
            let path = format!(
                "/api/v1/items/{}/attachment-uploads",
                fixture.movable_item_id
            );
            query("UPDATE item_attachment SET storage_size=$1 WHERE id=$2")
                .bind(1024_i64 * 1024 * 1024 - storage_size())
                .bind(&fixture.attachment_id)
                .execute(&app.pool)
                .await
                .unwrap();
            let upload = || {
                app.api_json(
                    Method::POST,
                    &path,
                    Some(grant_body(&fixture.main_vault_id)),
                    headers.clone(),
                )
            };

            // Only one file still fits, also when two devices ask at once.
            let (first, second) = tokio::join!(upload(), upload());
            let mut statuses = [first.status, second.status];
            statuses.sort();
            assert_eq!(
                statuses[0],
                StatusCode::OK,
                "{} {}",
                first.body,
                second.body
            );
            assert!(!statuses[1].is_success(), "{} {}", first.body, second.body);
            assert_eq!(reservations(&app.pool).await, 1);

            query("UPDATE pending_attachment_upload SET expires_at=NOW()-INTERVAL '1 second'")
                .execute(&app.pool)
                .await
                .unwrap();
            let next = upload().await;
            assert_eq!(next.status, StatusCode::OK, "{}", next.body);
        },
    )
    .await;
}

#[tokio::test]
async fn an_object_of_another_size_is_never_registered() {
    with_api_test_app_state(
        "attachment_upload_size",
        |state| {
            state.with_object_storage(Arc::new(RecordingObjectStorage::succeeding_exact_object(
                storage_size() + 1,
                "application/octet-stream",
                &"a".repeat(64),
            )))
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
async fn a_reservation_ends_with_the_item_vault_user_or_team_it_belongs_to() {
    for parent in ["item", "vault", "user", "team"] {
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
                if parent == "team" {
                    // A Team is only deleted after its members and Vaults have left it.
                    for detach in [
                        "UPDATE \"user\" SET team_id=NULL WHERE team_id=$1",
                        "DELETE FROM vault WHERE team_id=$1",
                    ] {
                        query(detach)
                            .bind(&fixture.paid_team_id)
                            .execute(&app.pool)
                            .await
                            .unwrap();
                    }
                }
                let (delete, id) = match parent {
                    "item" => ("DELETE FROM item WHERE id=$1", item),
                    "vault" => ("DELETE FROM vault WHERE id=$1", &fixture.main_vault_id),
                    "user" => ("DELETE FROM \"user\" WHERE id=$1", actor),
                    _ => ("DELETE FROM team WHERE id=$1", &fixture.paid_team_id),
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
    let storage = Arc::new(RecordingObjectStorage::succeeding_with_delayed_exact_head(
        storage_size(),
        "application/octet-stream",
        &"a".repeat(64),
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
                let storage = app.state.object_storage.as_ref();
                let cleaned = cleanup_pending_attachment_uploads(&app.pool, storage).await;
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
