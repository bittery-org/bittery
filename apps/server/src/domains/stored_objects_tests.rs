//! Pictures and stored files at the routes and the scheduled job. Only the storage service is fake.
use super::{delete_unused, Picture};
use crate::{
    domains::vaults::tests::build_vault_router_fixture,
    test_support::{
        authenticated_json_headers, overtaken_by, seed_team, with_api_test_app_state, ApiTestApp,
        ApiTestResponse, RecordingObjectStorage,
    },
};
use axum::http::{header::CONTENT_TYPE, Method, StatusCode};
use serde_json::json;
use sqlx::{query, query_scalar};
use std::{sync::Arc, time::Duration};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nfixture";
const VAULT_IMAGE: &str = "/api/v1/vaults/vault_main_team_vault/image";
const TEAM_IMAGE: &str = "/api/v1/teams/vault_paid_team/image";

/// Runs `test` with a Vault, a Team and the given storage service.
async fn with_storage<F: std::future::Future<Output = ()>>(
    storage: RecordingObjectStorage,
    test: impl FnOnce(ApiTestApp, Arc<RecordingObjectStorage>) -> F,
) {
    let storage = Arc::new(storage);
    let observed = storage.clone();
    with_api_test_app_state(
        "stored_objects",
        |state| state.with_object_storage(storage),
        |app| async move {
            build_vault_router_fixture(&app.pool).await;
            test(app, observed).await;
        },
    )
    .await;
}

/// Sends a picture that claims to be a page.
async fn put_picture(app: &ApiTestApp, user: &str, path: &str, bytes: &[u8]) -> ApiTestResponse {
    let session = app.issue_session(user).await;
    let mut headers = authenticated_json_headers(&session.token);
    headers.insert(CONTENT_TYPE, "text/html".parse().unwrap());
    app.api_bytes(Method::PUT, path, bytes.to_vec(), headers)
        .await
}

async fn image_url(app: &ApiTestApp, path: &str) -> Option<String> {
    let session = app.issue_session("vault_owner_user").await;
    let resource = path.trim_end_matches("/image");
    let headers = authenticated_json_headers(&session.token);
    let answer = app.api_json(Method::GET, resource, None, headers).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    answer.body["imageUrl"].as_str().map(str::to_owned)
}

fn uploads(storage: &RecordingObjectStorage) -> Vec<(String, String)> {
    let calls = storage.calls();
    let uploads = calls.iter().filter_map(|call| call.strip_prefix("put:"));
    uploads
        .map(|call| {
            let mut parts = call.split(':');
            let mut next = || parts.next().unwrap().to_owned();
            (next(), next())
        })
        .collect()
}

#[test]
fn only_raster_pictures_are_pictures() {
    let avif = |brands: &[u8]| [&[0, 0, 0, 28], b"ftyp".as_slice(), brands].concat();
    for (bytes, content_type) in [
        (PNG.to_vec(), Some("image/png")),
        (b"\xff\xd8\xff\xe0fixture".to_vec(), Some("image/jpeg")),
        (b"GIF89afixture".to_vec(), Some("image/gif")),
        (b"RIFF\x04\0\0\0WEBPfixture".to_vec(), Some("image/webp")),
        (avif(b"avif\0\0\0\0avifmif1miaf"), Some("image/avif")),
        (avif(b"mif1\0\0\0\0mif1avifmiaf"), Some("image/avif")),
        (avif(b"isom\0\0\0\0isomiso2mp41"), None),
        (b"RIFF\x04\0\0\0WAVEfixture".to_vec(), None),
        (b"<svg xmlns='http://www.w3.org/2000/svg'/>".to_vec(), None),
        (b"<!doctype html><script>alert(1)</script>".to_vec(), None),
        (b"%PDF-1.7".to_vec(), None),
        (b"\0\0\0\xffftypavif".to_vec(), None),
        (Vec::new(), None),
    ] {
        let picture = Picture::from_bytes(bytes.clone().into());
        assert_eq!(
            picture.map(|picture| picture.content_type),
            content_type,
            "{}",
            String::from_utf8_lossy(&bytes)
        );
    }
}

#[tokio::test]
async fn a_picture_is_stored_replaced_and_removed() {
    let cdn = RecordingObjectStorage::succeeding(Some("https://cdn.invalid"));
    with_storage(cdn, |app, storage| async move {
        for (path, folder) in [
            (VAULT_IMAGE, "vaults/vault_main_team_vault/"),
            (TEAM_IMAGE, "teams/vault_paid_team/"),
        ] {
            let known = uploads(&storage).len();
            for bytes in [PNG, b"GIF89afixture"] {
                let answer = put_picture(&app, "vault_admin_user", path, bytes).await;
                assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
            }
            let stored = &uploads(&storage)[known..];
            let [(first, png), (second, gif)] = stored else {
                panic!("{stored:?}")
            };
            assert_eq!((png.as_str(), gif.as_str()), ("image/png", "image/gif"));
            assert!(first.starts_with(folder) && second.starts_with(folder));
            assert_ne!(first, second);
            let current = format!("https://cdn.invalid/{second}");
            assert_eq!(image_url(&app, path).await, Some(current));

            run_cleanup(&app.pool, &storage).await;
            assert!(deletions(&storage).contains(first), "the replaced file");
            assert!(!deletions(&storage).contains(second), "the current file");

            let session = app.issue_session("vault_admin_user").await;
            let headers = authenticated_json_headers(&session.token);
            let removed = app.api_json(Method::DELETE, path, None, headers).await;
            assert_eq!(removed.status, StatusCode::OK, "{}", removed.body);
            assert_eq!(image_url(&app, path).await, None);
            run_cleanup(&app.pool, &storage).await;
            assert!(deletions(&storage).contains(second), "the removed file");
        }
        let events: i64 = query_scalar("SELECT COUNT(*) FROM sync_event WHERE event_type = 'vault_updated' AND entity_id = 'vault_main_team_vault'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
        assert_eq!(events, 3, "every other Device hears about each change");
    })
    .await;
}

#[tokio::test]
async fn nobody_changes_a_picture_without_the_role_for_it() {
    with_storage(
        RecordingObjectStorage::succeeding(None),
        |app, storage| async move {
            for (path, user) in [
                (VAULT_IMAGE, "vault_member_user"),
                (VAULT_IMAGE, "vault_readonly_user"),
                (VAULT_IMAGE, "vault_solo_user"),
                (TEAM_IMAGE, "vault_member_user"),
                (TEAM_IMAGE, "vault_solo_user"),
            ] {
                let set = put_picture(&app, user, path, PNG).await;
                let session = app.issue_session(user).await;
                let headers = authenticated_json_headers(&session.token);
                let removed = app.api_json(Method::DELETE, path, None, headers).await;
                assert_eq!(set.status, StatusCode::FORBIDDEN, "{user} {path}");
                assert_eq!(removed.status, StatusCode::FORBIDDEN, "{user} {path}");
            }
            assert!(storage.calls().is_empty());
        },
    )
    .await;
}

#[tokio::test]
async fn a_role_lost_during_the_upload_counts() {
    with_storage(
        RecordingObjectStorage::succeeding(None),
        |app, storage| async move {
            for (path, demotion) in [
                (
                    VAULT_IMAGE,
                    "UPDATE vault_key SET role = 'member' WHERE user_id = 'vault_admin_user'",
                ),
                (
                    TEAM_IMAGE,
                    "UPDATE \"user\" SET role = 'member' WHERE id = 'vault_admin_user'",
                ),
            ] {
                let request = put_picture(&app, "vault_admin_user", path, PNG);
                let answer = overtaken_by(&app.pool, demotion, request).await;

                assert_eq!(answer.status, StatusCode::FORBIDDEN, "{}", answer.body);
                assert_eq!(image_url(&app, path).await, None);
            }
            run_cleanup(&app.pool, &storage).await;
            let mut stored: Vec<_> = uploads(&storage).into_iter().map(|(key, _)| key).collect();
            stored.sort();
            assert_eq!(stored.len(), 2);
            assert_eq!(deletions(&storage), stored);
        },
    )
    .await;
}

#[tokio::test]
async fn an_unusable_file_is_refused_before_it_is_stored() {
    with_storage(
        RecordingObjectStorage::succeeding(None),
        |app, storage| async move {
            for (path, limit) in [
                (VAULT_IMAGE, 2 * 1024 * 1024),
                (TEAM_IMAGE, 5 * 1024 * 1024),
            ] {
                let page =
                    put_picture(&app, "vault_owner_user", path, b"<script>alert(1)</script>").await;
                assert_eq!(page.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
                let mut large = PNG.to_vec();
                large.resize(limit + 1, 0);
                let too_large = put_picture(&app, "vault_owner_user", path, &large).await;
                assert_eq!(too_large.status, StatusCode::PAYLOAD_TOO_LARGE);
                assert!(uploads(&storage)
                    .iter()
                    .all(|(key, _)| !path.contains(key.split('/').nth(1).unwrap())));

                let largest = put_picture(&app, "vault_owner_user", path, &large[..limit]).await;
                assert_eq!(largest.status, StatusCode::OK, "{}", largest.body);
            }
        },
    )
    .await;
}

#[tokio::test]
async fn a_failed_upload_changes_nothing_and_leaves_no_file_behind() {
    with_storage(RecordingObjectStorage::failing(), |app, _| async move {
        for path in [VAULT_IMAGE, TEAM_IMAGE] {
            let answer = put_picture(&app, "vault_owner_user", path, PNG).await;
            assert_eq!(answer.status, StatusCode::INTERNAL_SERVER_ERROR);
            assert_eq!(image_url(&app, path).await, None);
        }
        let working = RecordingObjectStorage::succeeding(None);
        delete_unused(&app.pool, &working).await.unwrap();
        assert!(
            deletions(&working).is_empty(),
            "the upload may still arrive"
        );
        run_cleanup(&app.pool, &working).await;
        assert_eq!(deletions(&working).len(), 2);
    })
    .await;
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

                run_cleanup(&app.pool, &observed).await;

                assert_eq!(deletions(&observed), files, "{path:?}");
            },
        )
        .await;
    }
}

/// Registering an Attachment asks the storage service first and takes the write order afterwards.
#[tokio::test]
async fn object_storage_is_asked_outside_the_write_order() {
    let started = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Notify::new());
    let storage = RecordingObjectStorage::succeeding_with_delayed_exact_head(
        102,
        "application/octet-stream",
        &"a".repeat(64),
        started.clone(),
        release.clone(),
    );
    with_storage(storage, |app, _| async move {
        let session = app.issue_session("vault_owner_user").await;
        let headers = authenticated_json_headers(&session.token);
        let grant = app
            .api_json(
                Method::POST,
                "/api/v1/items/vault_active_item/attachment-uploads",
                Some(json!({
                    "fileName": "file", "contentType": "application/octet-stream", "fileSize": 4,
                    "durableUpload": {
                        "attachmentId": "attachment_upload", "ciphertextSha256": "a".repeat(64)
                    }
                })),
                headers.clone(),
            )
            .await;
        assert_eq!(grant.status, StatusCode::OK, "{}", grant.body);
        let register = json!({
            "attachmentId": "attachment_upload", "storageKey": grant.body["key"], "fileSize": 4,
            "encryptedAttachmentKey": "key", "attachmentKeyIv": "iv",
            "attachmentKeyAlgorithm": "AES-GCM-AAD-V1", "envelopeVersion": 1,
            "encryptedName": "name", "encryptionIv": "iv",
            "encryptionAlgorithm": "AES-GCM-AAD-V1",
            "encryptedContentType": "type", "encryptedContentTypeIv": "iv"
        });
        let path = "/api/v1/items/vault_active_item/attachments";
        let request = app.api_json(Method::POST, path, Some(register), headers);
        let other_write = async {
            tokio::time::timeout(Duration::from_secs(5), started.notified())
                .await
                .expect("the request should ask the storage service");
            let free = tokio::time::timeout(
                Duration::from_secs(2),
                crate::db::events::begin_sync_event_transaction(&app.pool),
            )
            .await
            .is_ok();
            release.notify_one();
            free
        };

        let (answer, free) = tokio::join!(request, other_write);

        assert!(free, "the request held up everybody else");
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    })
    .await;
}

fn deletions(storage: &RecordingObjectStorage) -> Vec<String> {
    let mut deleted: Vec<String> = storage
        .calls()
        .into_iter()
        .filter_map(|call| call.strip_prefix("delete:").map(str::to_owned))
        .collect();
    deleted.sort();
    deleted
}

/// More people wait than the Server has database connections, and everybody else still gets an
/// answer.
#[tokio::test]
async fn a_storage_service_that_does_not_answer_stops_nobody_else() {
    with_storage(RecordingObjectStorage::silent(), |app, storage| async move {
        query("INSERT INTO item_attachment SELECT (jsonb_populate_record(a, jsonb_build_object('id', 'attachment_' || n, 'storage_key', 'attachments/' || n))).* FROM item_attachment a, generate_series(1, 8) n WHERE a.id = 'vault_main_attachment'")
            .execute(&app.pool)
            .await
            .unwrap();
        let session = app.issue_session("vault_owner_user").await;
        let headers = authenticated_json_headers(&session.token);
        let waiting: Vec<_> = (1..=8)
            .map(|n| {
                let app = app.clone();
                let path = if n % 2 == 0 { VAULT_IMAGE } else { TEAM_IMAGE };
                tokio::spawn(async move { put_picture(&app, "vault_owner_user", path, PNG).await })
            })
            .collect();
        while uploads(&storage).len() < 8 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }

        let others = tokio::time::timeout(Duration::from_secs(5), async {
            for n in 1..=8 {
                let path = format!("/api/v1/attachments/attachment_{n}");
                let answer = app.api_json(Method::DELETE, &path, None, headers.clone()).await;
                assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
            }
            let path = VAULT_IMAGE.trim_end_matches("/image");
            let name = Some(json!({ "name": "Renamed" }));
            app.api_json(Method::PATCH, path, name, headers.clone()).await
        })
        .await;

        for request in waiting {
            request.abort();
        }
        let renamed = others.expect("nobody else should wait");
        assert_eq!(renamed.status, StatusCode::OK, "{}", renamed.body);
    })
    .await;
}

/// The job claims a file, waits for the storage service and holds nothing meanwhile.
#[tokio::test]
async fn the_file_deletion_holds_no_lock_while_the_storage_service_is_silent() {
    with_storage(
        RecordingObjectStorage::silent(),
        |app, storage| async move {
            query("UPDATE vault SET image_key = 'vaults/picture'")
                .execute(&app.pool)
                .await
                .unwrap();
            query("UPDATE vault SET image_key = NULL")
                .execute(&app.pool)
                .await
                .unwrap();
            let (pool, silent) = (app.pool.clone(), storage.clone());
            let job = tokio::spawn(async move { delete_unused(&pool, silent.as_ref()).await });
            while storage.calls().is_empty() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }

            let touched = tokio::time::timeout(
                Duration::from_secs(3),
                query("UPDATE stored_object_cleanup SET due_at = now()").execute(&app.pool),
            )
            .await;

            job.abort();
            touched.expect("the entry should be free").unwrap();
        },
    )
    .await;
}

#[tokio::test]
async fn a_file_that_cannot_be_deleted_waits_behind_the_others() {
    with_storage(RecordingObjectStorage::failing_delete(), |app, failing| async move {
        query("INSERT INTO stored_object_cleanup (object_key, due_at) VALUES ('first', now() - INTERVAL '2 hours'), ('second', now() - INTERVAL '1 hour')")
            .execute(&app.pool)
            .await
            .unwrap();
        for _ in 0..3 {
            assert!(delete_unused(&app.pool, failing.as_ref()).await.is_err());
        }
        assert_eq!(
            failing.calls(),
            ["delete:first", "delete:second", "delete:first"]
        );

        // The file goes, but the database does not take note of it.
        let trigger = "CREATE FUNCTION refuse() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'refused'; END $$";
        query(trigger).execute(&app.pool).await.unwrap();
        query("CREATE TRIGGER refuse BEFORE DELETE ON stored_object_cleanup EXECUTE FUNCTION refuse()")
            .execute(&app.pool)
            .await
            .unwrap();
        let storage = RecordingObjectStorage::succeeding(None);
        assert!(delete_unused(&app.pool, &storage).await.is_err());
        query("DROP TRIGGER refuse ON stored_object_cleanup").execute(&app.pool).await.unwrap();
        assert_eq!(delete_unused(&app.pool, &storage).await.unwrap(), 2);
        assert_eq!(delete_unused(&app.pool, &storage).await.unwrap(), 0);
        assert_eq!(deletions(&storage), ["first", "second", "second"]);
    })
    .await;
}

#[tokio::test]
async fn the_file_of_an_existing_attachment_is_never_deleted() {
    with_storage(RecordingObjectStorage::succeeding(None), |app, storage| async move {
        query("INSERT INTO stored_object_cleanup (object_key) SELECT storage_key FROM item_attachment")
            .execute(&app.pool)
            .await
            .unwrap();
        run_cleanup(&app.pool, &storage).await;
        assert!(storage.calls().is_empty());
    })
    .await;
}

/// The app closed after the upload, before it registered the Attachment.
#[tokio::test]
async fn an_upload_that_was_never_registered_leaves_no_file_behind() {
    for deletion in [
        "UPDATE pending_attachment_upload SET expires_at = now() - INTERVAL '1 minute'",
        "DELETE FROM item WHERE id = 'vault_active_item'",
        "DELETE FROM vault WHERE id = 'vault_main_team_vault'",
    ] {
        with_api_test_app_state(
            "unregistered_upload",
            |state| state.with_object_storage(Arc::new(RecordingObjectStorage::succeeding(None))),
            |app| async move {
                build_vault_router_fixture(&app.pool).await;
                query("DELETE FROM item_attachment")
                    .execute(&app.pool)
                    .await
                    .unwrap();
                query("DELETE FROM stored_object_cleanup")
                    .execute(&app.pool)
                    .await
                    .unwrap();
                let session = app.issue_session("vault_owner_user").await;
                let grant = app
                    .api_json(
                        Method::POST,
                        "/api/v1/items/vault_active_item/attachment-uploads",
                        Some(json!({
                            "fileName": "file", "contentType": "application/octet-stream", "fileSize": 4
                        })),
                        authenticated_json_headers(&session.token),
                    )
                    .await;
                assert_eq!(grant.status, StatusCode::OK, "{}", grant.body);
                query(deletion).execute(&app.pool).await.unwrap();

                let storage = RecordingObjectStorage::succeeding(None);
                run_cleanup(&app.pool, &storage).await;

                assert_eq!(
                    deletions(&storage),
                    [grant.body["key"].as_str().unwrap()],
                    "{deletion}"
                );
            },
        )
        .await;
    }
}

/// Runs the scheduled jobs after every waiting period.
async fn run_cleanup(pool: &sqlx::PgPool, storage: &RecordingObjectStorage) {
    crate::jobs::sql::cleanup_pending_attachment_uploads(pool, storage)
        .await
        .unwrap();
    query("UPDATE stored_object_cleanup SET due_at = now()")
        .execute(pool)
        .await
        .unwrap();
    delete_unused(pool, storage).await.unwrap();
}

#[tokio::test]
async fn a_deleted_team_takes_its_picture_along() {
    with_storage(
        RecordingObjectStorage::succeeding(None),
        |app, storage| async move {
            let (plan, status) = ("team", "active");
            seed_team(
                &app.pool,
                "team",
                "Team",
                "vault_solo_user",
                "organization",
                plan,
                status,
            )
            .await;
            for change in [
                "UPDATE team SET image_key = 'teams/team/picture' WHERE id = 'team'",
                "DELETE FROM team WHERE id = 'team'",
            ] {
                query(change).execute(&app.pool).await.unwrap();
            }

            run_cleanup(&app.pool, &storage).await;

            assert_eq!(deletions(&storage), ["teams/team/picture"]);
        },
    )
    .await;
}

/// The job waits for the storage service while somebody deletes the Item of that upload.
#[tokio::test]
async fn the_upload_cleanup_holds_no_lock_while_the_storage_service_is_silent() {
    with_api_test_app_state(
        "silent_upload_cleanup",
        |state| state.with_object_storage(Arc::new(RecordingObjectStorage::succeeding(None))),
        |app| async move {
            build_vault_router_fixture(&app.pool).await;
            let session = app.issue_session("vault_owner_user").await;
            let grant = app
                .api_json(
                    Method::POST,
                    "/api/v1/items/vault_active_item/attachment-uploads",
                    Some(json!({
                        "fileName": "file", "contentType": "application/octet-stream", "fileSize": 4,
                        "durableUpload": {
                            "attachmentId": "attachment_upload", "ciphertextSha256": "a".repeat(64)
                        }
                    })),
                    authenticated_json_headers(&session.token),
                )
                .await;
            assert_eq!(grant.status, StatusCode::OK, "{}", grant.body);
            query("UPDATE pending_attachment_upload SET expires_at = now(), next_cleanup_at = now()")
                .execute(&app.pool)
                .await
                .unwrap();
            let storage = Arc::new(RecordingObjectStorage::silent());
            let (pool, silent) = (app.pool.clone(), storage.clone());
            let job = tokio::spawn(async move {
                crate::jobs::sql::cleanup_pending_attachment_uploads(&pool, silent.as_ref())
                    .await
                    .map_err(|error| error.to_string())
            });
            while storage.calls().is_empty() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }

            let deleted = tokio::time::timeout(
                Duration::from_secs(3),
                query("DELETE FROM item WHERE id = 'vault_active_item'").execute(&app.pool),
            )
            .await;

            job.abort();
            deleted.expect("the deletion should not wait").unwrap();
        },
    )
    .await;
}
