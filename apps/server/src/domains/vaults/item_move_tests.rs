//! A Move changes who can open a file, not where the file is stored.
use super::*;
use crate::domains::stored_objects::delete_unused;
use crate::test_support::overtaken_by;

const FILE: &str = "move_attachment";

/// Base64 has no underscore, and the IDs here have one.
fn sealed_for(what: &str, vault_id: &str) -> String {
    format!("{what}-for-{vault_id}").replace('_', "-")
}

fn move_body(source: &str, target: &str, files: &[(&str, i32)]) -> Value {
    json!({
        "sourceVaultId": source, "targetVaultId": target, "targetVaultKeyVersion": 1,
        "encryptedData": "moved-item", "encryptionIv": "moved-iv",
        "encryptionAlgorithm": "AES-GCM-AAD-V1",
        "attachments": files.iter().map(|(id, version)| json!({
            "attachmentId": id, "expectedEnvelopeVersion": version,
            "encryptedAttachmentKey": sealed_for("key", target),
            "attachmentKeyIv": "moved-key-iv", "attachmentKeyAlgorithm": "AES-GCM-AAD-V1",
            "encryptedName": sealed_for("name", target), "encryptionIv": "moved-name-iv",
            "encryptedContentType": sealed_for("type", target),
            "encryptedContentTypeIv": "moved-type-iv", "encryptionAlgorithm": "AES-GCM-AAD-V1"
        })).collect::<Vec<_>>()
    })
}

async fn delete_vault(pool: &PgPool, vault_id: &str) {
    query("DELETE FROM vault WHERE id = $1")
        .bind(vault_id)
        .execute(pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn a_file_keeps_its_object_and_upload_vault_through_moves_and_a_deleted_vault() {
    let size = encrypted_attachment_storage_size(4);
    let storage = Arc::new(RecordingObjectStorage::succeeding_with_object_size(size));
    let used = storage.clone();
    with_api_test_app_state(
        "item_move_keeps_files",
        move |state| state.with_object_storage(storage),
        |app| async move {
            let fixture = build_vault_router_fixture(&app.pool).await;
            let session = app.issue_session(&fixture.owner_user_id).await;
            let headers = authenticated_json_headers(&session.token);
            let (first, second, third) = (
                &fixture.main_vault_id,
                &fixture.target_vault_id,
                &fixture.owner_personal_vault_id,
            );
            let item = format!("/api/v1/items/{}", fixture.movable_item_id);
            let grant = app
                .api_json(
                    Method::POST,
                    &format!("{item}/attachment-uploads"),
                    Some(json!({
                        "vaultId": first, "vaultKeyVersion": 1, "fileName": "file", "fileSize": 4,
                        "contentType": "application/octet-stream"
                    })),
                    headers.clone(),
                )
                .await;
            assert_eq!(grant.status, StatusCode::OK, "{}", grant.body);
            let file = grant.body["attachmentId"].as_str().unwrap().to_owned();
            let registered = app
                .api_json(
                    Method::POST,
                    &format!("{item}/attachments"),
                    Some(json!({
                        "vaultId": first, "vaultKeyVersion": 1, "attachmentId": file, "fileSize": 4,
                        "storageKey": grant.body["key"], "envelopeVersion": 1,
                        "encryptedAttachmentKey": "key", "attachmentKeyIv": "iv",
                        "attachmentKeyAlgorithm": "AES-GCM-AAD-V1",
                        "encryptedName": "name", "encryptionIv": "iv",
                        "encryptedContentType": "type", "encryptedContentTypeIv": "iv",
                        "encryptionAlgorithm": "AES-GCM-AAD-V1"
                    })),
                    headers.clone(),
                )
                .await;
            assert_eq!(registered.status, StatusCode::OK, "{}", registered.body);

            for (source, target, version, operation) in [
                (first, second, 1, "first-move"),
                (second, third, 2, "second-move"),
            ] {
                let body = move_body(source, target, &[(&file, version)]);
                // The second request repeats the first one after a lost answer.
                for _ in 0..2 {
                    let moved = app
                        .api_json(
                            Method::POST,
                            &format!("{item}/moves"),
                            Some(body.clone()),
                            idempotent_item_headers(&session.token, version, operation),
                        )
                        .await;
                    assert_eq!(moved.status, StatusCode::OK, "{}", moved.body);
                    assert_applied(
                        &moved.body,
                        "move_item",
                        &fixture.movable_item_id,
                        version + 1,
                    );
                }
            }
            delete_vault(&app.pool, first).await;
            delete_unused(&app.pool, used.as_ref()).await.unwrap();

            let files = app
                .api_json(
                    Method::GET,
                    &format!("{item}/attachments"),
                    None,
                    headers.clone(),
                )
                .await;
            assert_eq!(files.body["items"].as_array().unwrap().len(), 1);
            let row = &files.body["items"][0];
            assert_eq!(row["vaultId"], json!(third));
            assert_eq!(row["blobVaultId"], json!(first));
            assert_eq!(row["storageKey"], grant.body["key"]);
            assert_eq!(row["envelopeVersion"], json!(3));
            assert_eq!(row["encryptedName"], json!(sealed_for("name", third)));
            assert_eq!(
                row["encryptedAttachmentKey"],
                json!(sealed_for("key", third))
            );
            let download = app
                .api_json(
                    Method::POST,
                    &format!("/api/v1/attachments/{file}/download-urls"),
                    None,
                    headers,
                )
                .await;
            assert_eq!(download.status, StatusCode::OK, "{}", download.body);
            assert_eq!(download.body["blobVaultId"], json!(first));
            let deleted = format!("delete:{}", grant.body["key"].as_str().unwrap());
            assert!(!used.calls().contains(&deleted), "{:?}", used.calls());
        },
    )
    .await;
}

#[tokio::test]
async fn a_move_names_exactly_the_files_the_item_has() {
    with_api_test_app("item_move_file_set", |app| async move {
        let fixture = build_vault_router_fixture(&app.pool).await;
        let (item, source) = (&fixture.movable_item_id, &fixture.main_vault_id);
        for id in [FILE, "second_file"] {
            seed_attachment(&app.pool, id, item, source, &fixture.owner_user_id).await;
        }
        let session = app.issue_session(&fixture.owner_user_id).await;
        for (operation, files) in [
            ("file-added-since", vec![(FILE, 1)]),
            (
                "file-removed-since",
                vec![(FILE, 1), ("second_file", 1), ("removed_file", 1)],
            ),
            (
                "file-key-replaced-since",
                vec![(FILE, 1), ("second_file", 2)],
            ),
            ("no-files", vec![]),
        ] {
            let answer = app
                .api_json(
                    Method::POST,
                    &format!("/api/v1/items/{item}/moves"),
                    Some(move_body(source, &fixture.target_vault_id, &files)),
                    idempotent_item_headers(&session.token, 1, operation),
                )
                .await;
            assert_rejected(&answer.body, "move_item", "attachment_state_conflict");
        }
        // The order of the files means nothing.
        let answer = app
            .api_json(
                Method::POST,
                &format!("/api/v1/items/{item}/moves"),
                Some(move_body(
                    source,
                    &fixture.target_vault_id,
                    &[("second_file", 1), (FILE, 1)],
                )),
                idempotent_item_headers(&session.token, 1, "sealed-again"),
            )
            .await;
        assert_applied(&answer.body, "move_item", item, 2);
    })
    .await;
}

#[tokio::test]
async fn a_move_stores_only_content_that_a_rotation_can_carry() {
    with_api_test_app("item_move_storable", |app| async move {
        let fixture = build_vault_router_fixture(&app.pool).await;
        let (item, source) = (&fixture.movable_item_id, &fixture.main_vault_id);
        seed_attachment(&app.pool, FILE, item, source, &fixture.owner_user_id).await;
        let session = app.issue_session(&fixture.owner_user_id).await;
        let whole = move_body(source, &fixture.target_vault_id, &[(FILE, 1)]);
        let fields = |value: &Value| {
            let keys = value.as_object().unwrap().keys().cloned();
            keys.filter(|key| key.starts_with("encrypt") || key.starts_with("attachmentKey"))
                .collect::<Vec<_>>()
        };
        let (of_item, of_file) = (fields(&whole), fields(&whole["attachments"][0]));
        assert_eq!((of_item.len(), of_file.len()), (3, 8));
        for (pointer, field) in of_item
            .iter()
            .map(|field| ("", field))
            .chain(of_file.iter().map(|field| ("/attachments/0", field)))
        {
            let is_label = !field.starts_with("encrypted") || field.ends_with("Iv");
            let too_long = "x".repeat(if is_label { 65 } else { 1024 * 1024 + 1 });
            for bad in ["", &too_long] {
                // So much for one file does not fit into the request at all.
                if !is_label && !bad.is_empty() && !pointer.is_empty() {
                    continue;
                }
                let mut body = whole.clone();
                body.pointer_mut(pointer).unwrap()[field] = json!(bad);
                let operation: &'static str = format!("storable-{field}{pointer}-{}", bad.len())
                    .replace('/', "-")
                    .leak();
                let answer = app
                    .api_json(
                        Method::POST,
                        &format!("/api/v1/items/{item}/moves"),
                        Some(body),
                        idempotent_item_headers(&session.token, 1, operation),
                    )
                    .await;
                assert_rejected(&answer.body, "move_item", "invalid_ciphertext");
            }
        }
        let vault: String = query_scalar("SELECT vault_id FROM item WHERE id = $1")
            .bind(item)
            .fetch_one(&app.pool)
            .await
            .unwrap();
        assert_eq!(&vault, source);
    })
    .await;
}

#[tokio::test]
async fn a_move_uses_the_authority_at_its_turn() {
    const SOURCE_LOST: &str = "DELETE FROM vault_key WHERE user_id = 'vault_owner_user' AND vault_id = 'vault_main_team_vault'";
    const TARGET_LOST: &str = "DELETE FROM vault_key WHERE user_id = 'vault_owner_user' AND vault_id = 'vault_target_team_vault'";
    const TARGET_READ_ONLY: &str = "UPDATE vault_key SET role = 'read-only' WHERE user_id = 'vault_owner_user' AND vault_id = 'vault_target_team_vault'";
    const FILE_RENAMED: &str = "UPDATE item SET version = 2 WHERE id = 'vault_movable_item'";
    const FILE_REMOVED: &str = "DELETE FROM item_attachment WHERE id = 'move_attachment'";
    for (change, code) in [
        (SOURCE_LOST, "vault_access_denied"),
        (TARGET_LOST, "target_vault_access_denied"),
        (TARGET_READ_ONLY, "target_vault_read_only"),
        (FILE_RENAMED, "item_version_conflict"),
        (FILE_REMOVED, "attachment_state_conflict"),
    ] {
        with_api_test_app("item_move_authority_order", |app| async move {
            let fixture = build_vault_router_fixture(&app.pool).await;
            let (item, source) = (&fixture.movable_item_id, &fixture.main_vault_id);
            seed_attachment(&app.pool, FILE, item, source, &fixture.owner_user_id).await;
            let session = app.issue_session(&fixture.owner_user_id).await;
            let path = format!("/api/v1/items/{item}/moves");
            let request = app.api_json(
                Method::POST,
                &path,
                Some(move_body(source, &fixture.target_vault_id, &[(FILE, 1)])),
                idempotent_item_headers(&session.token, 1, "overtaken-move"),
            );

            let answer = overtaken_by(&app.pool, change, request).await;

            assert_rejected(&answer.body, "move_item", code);
            let vault: String = query_scalar("SELECT vault_id FROM item WHERE id = $1")
                .bind(item)
                .fetch_one(&app.pool)
                .await
                .unwrap();
            assert_eq!(&vault, source, "{change}");
        })
        .await;
    }
}

/// Encrypted content belongs to one Vault. What was encrypted for the Vault an Item has left is a
/// conflict like any other outdated change.
/// Somebody may be in only one of the two Vaults, or have only one of them with them.
#[tokio::test]
async fn whoever_reads_about_a_move_does_not_learn_the_other_vault() {
    with_api_test_app("item_move_other_vault", |app| async move {
        let fixture = build_vault_router_fixture(&app.pool).await;
        let session = app.issue_session(&fixture.owner_user_id).await;
        let item = &fixture.movable_item_id;
        let (first, second, personal) = (
            &fixture.main_vault_id,
            &fixture.target_vault_id,
            &fixture.owner_personal_vault_id,
        );
        for (source, target, version) in [(first, second, 1), (second, personal, 2)] {
            let moved = app
                .api_json(
                    Method::POST,
                    &format!("/api/v1/items/{item}/moves"),
                    Some(move_body(source, target, &[])),
                    idempotent_item_headers(&session.token, version, &format!("move-{version}")),
                )
                .await;
            assert_applied(&moved.body, "move_item", item, version + 1);
        }

        let events: Vec<Option<String>> =
            query_scalar("SELECT metadata FROM sync_event WHERE event_type = 'item_moved'")
                .fetch_all(&app.pool)
                .await
                .unwrap();
        assert_eq!(events, [None, None, None, None]);
        let logged: Vec<Value> = query_scalar(
            "SELECT metadata::jsonb FROM audit_log WHERE action = 'item_moved' ORDER BY metadata::jsonb->>'version'",
        )
        .fetch_all(&app.pool)
        .await
        .unwrap();
        assert_eq!(
            logged,
            [
                json!({ "vaultId": second, "version": 2 }),
                json!({ "vaultId": second, "version": 3 }),
            ]
        );
    })
    .await;
}

#[tokio::test]
async fn a_change_encrypted_for_the_vault_an_item_left_is_a_conflict() {
    let storage = Arc::new(RecordingObjectStorage::succeeding(None));
    with_api_test_app_state(
        "item_move_outdated_vault",
        move |state| state.with_object_storage(storage),
        |app| async move {
            let fixture = build_vault_router_fixture(&app.pool).await;
            let (item, source) = (&fixture.movable_item_id, &fixture.main_vault_id);
            seed_attachment(&app.pool, FILE, item, source, &fixture.owner_user_id).await;
            let session = app.issue_session(&fixture.owner_user_id).await;
            let headers = authenticated_json_headers(&session.token);
            let uploads = format!("/api/v1/items/{item}/attachment-uploads");
            let upload = |vault: &str| {
                json!({
                    "vaultId": vault, "vaultKeyVersion": 1, "fileName": "file", "fileSize": 4,
                    "contentType": "application/octet-stream"
                })
            };
            let grant = app
                .api_json(
                    Method::POST,
                    &uploads,
                    Some(upload(source)),
                    headers.clone(),
                )
                .await;
            assert_eq!(grant.status, StatusCode::OK, "{}", grant.body);
            let moved = app
                .api_json(
                    Method::POST,
                    &format!("/api/v1/items/{item}/moves"),
                    Some(move_body(source, &fixture.target_vault_id, &[(FILE, 1)])),
                    idempotent_item_headers(&session.token, 1, "move-away"),
                )
                .await;
            assert_applied(&moved.body, "move_item", item, 2);

            for (method, path, body) in [
                (Method::POST, uploads.clone(), upload(source)),
                (
                    Method::POST,
                    format!("/api/v1/items/{item}/attachments"),
                    json!({
                        "vaultId": source, "vaultKeyVersion": 1, "attachmentId": grant.body["attachmentId"],
                        "storageKey": grant.body["key"], "fileSize": 4, "envelopeVersion": 1,
                        "encryptedAttachmentKey": "key", "attachmentKeyIv": "iv",
                        "attachmentKeyAlgorithm": "AES-GCM-AAD-V1",
                        "encryptedName": "name", "encryptionIv": "iv",
                        "encryptedContentType": "type", "encryptedContentTypeIv": "iv",
                        "encryptionAlgorithm": "AES-GCM-AAD-V1"
                    }),
                ),
                (
                    Method::PATCH,
                    format!("/api/v1/attachments/{FILE}"),
                    json!({
                        "vaultId": source, "vaultKeyVersion": 1, "encryptedName": "outdated", "encryptionIv": "iv",
                        "encryptionAlgorithm": "AES-GCM-AAD-V1"
                    }),
                ),
            ] {
                let answer = app
                    .api_json(method, &path, Some(body), headers.clone())
                    .await;
                assert_eq!(
                    answer.status,
                    StatusCode::CONFLICT,
                    "{path} {}",
                    answer.body
                );
            }
            let update = app
                .api_json(
                    Method::PATCH,
                    &format!("/api/v1/items/{item}"),
                    Some(json!({ "vaultId": source, "vaultKeyVersion": 1, "encryptedData": "outdated" })),
                    idempotent_item_headers(&session.token, 2, "outdated-update"),
                )
                .await;
            assert_rejected(&update.body, "update_item", "item_version_conflict");
        },
    )
    .await;
}
