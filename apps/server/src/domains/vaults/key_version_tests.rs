//! Whatever is sealed or wrapped under a Vault key is stored only while that key is the current one.
use std::sync::Arc;

use axum::http::{HeaderValue, Method, StatusCode};
use serde_json::{json, Value};
use sqlx::{query, query_scalar, PgPool};

use super::tests::build_vault_router_fixture;
use crate::test_support::{
    authenticated_json_headers, overtaken_by, with_api_test_app_state, with_test_config,
    ApiTestApp, ApiTestResponse, RecordingObjectStorage,
};

const TEAM_VAULT: &str = "vault_main_team_vault";
const REPLACED: &str = "UPDATE vault SET key_version = key_version + 1";
const FILE_SIZE: i32 = 12;

/// Every request that carries something sealed or wrapped. `KEPT` marks what it would store.
#[derive(Clone, Copy, Debug)]
enum Write {
    Create,
    Update,
    Import,
    Move,
    Grant,
    Register,
    Rename,
    AddMember,
    Invite,
    ChangePassword,
    ChangeEmail,
    ReplaceSecretKey,
}

const KEPT: &str = "sealed-content";
const EVERY_WRITE: [Write; 12] = [
    Write::Create,
    Write::Update,
    Write::Import,
    Write::Move,
    Write::Grant,
    Write::Register,
    Write::Rename,
    Write::AddMember,
    Write::Invite,
    Write::ChangePassword,
    Write::ChangeEmail,
    Write::ReplaceSecretKey,
];

impl Write {
    /// An Operation is decided once and its answer is retained. The others are answered at once.
    fn is_operation(self) -> bool {
        matches!(
            self,
            Self::Create | Self::Update | Self::Import | Self::Move
        )
    }

    fn request(self, key_version: i32, grant: &Value) -> (Method, String, Value) {
        let content = json!({ "encryptedData": KEPT, "encryptionIv": "iv", "encryptionAlgorithm": "AES-GCM-AAD-V1" });
        let with = |fields: Value| {
            let mut body = json!({ "vaultKeyVersion": key_version });
            for part in [&content, &fields] {
                for (name, value) in part.as_object().unwrap() {
                    body[name] = value.clone();
                }
            }
            body
        };
        let credentials = json!({
            "srpSalt": "aa", "srpVerifier": "bb", "encryptedPrivateKey": "private",
            "encryptedVaultKeys": [{ "vaultId": TEAM_VAULT, "encryptedVaultKey": KEPT, "vaultKeyVersion": key_version }],
            "kdfParams": { "schemaVersion": 1, "algorithm": "pbkdf2-sha256", "iterations": 600000 }
        });
        let mut account = credentials;
        let vault = format!("/api/v1/vaults/{TEAM_VAULT}");
        match self {
            Self::Create => (
                Method::PUT,
                format!("{vault}/items/item_created"),
                with(json!({ "category": "login" })),
            ),
            Self::Update => (
                Method::PATCH,
                "/api/v1/items/vault_active_item".into(),
                with(json!({ "vaultId": TEAM_VAULT })),
            ),
            Self::Import => {
                let mut item = content.clone();
                item["itemId"] = json!("item_imported");
                item["category"] = json!("login");
                (
                    Method::POST,
                    format!("{vault}/item-imports"),
                    json!({ "vaultKeyVersion": key_version, "items": [item] }),
                )
            }
            // The key of the Vault that the Item goes to.
            Self::Move => (
                Method::POST,
                "/api/v1/items/vault_movable_item/moves".into(),
                {
                    let mut body = content.clone();
                    body["sourceVaultId"] = json!(TEAM_VAULT);
                    body["targetVaultId"] = json!("vault_target_team_vault");
                    body["targetVaultKeyVersion"] = json!(key_version);
                    body["attachments"] = json!([]);
                    body
                },
            ),
            Self::Grant => (
                Method::POST,
                "/api/v1/items/vault_active_item/attachment-uploads".into(),
                json!({ "vaultId": TEAM_VAULT, "vaultKeyVersion": key_version, "fileName": "file.enc", "contentType": "application/octet-stream", "fileSize": FILE_SIZE }),
            ),
            Self::Register => (
                Method::POST,
                "/api/v1/items/vault_active_item/attachments".into(),
                json!({
                    "vaultId": TEAM_VAULT, "vaultKeyVersion": key_version,
                    "attachmentId": grant["attachmentId"], "storageKey": grant["key"],
                    "fileSize": FILE_SIZE, "envelopeVersion": 1,
                    "encryptedAttachmentKey": KEPT, "attachmentKeyIv": "iv", "attachmentKeyAlgorithm": "AES-GCM-AAD-V1",
                    "encryptedName": "name", "encryptionIv": "iv", "encryptionAlgorithm": "AES-GCM-AAD-V1",
                    "encryptedContentType": "type", "encryptedContentTypeIv": "iv"
                }),
            ),
            Self::Rename => (
                Method::PATCH,
                "/api/v1/attachments/vault_main_attachment".into(),
                json!({ "vaultId": TEAM_VAULT, "vaultKeyVersion": key_version, "encryptedName": KEPT, "encryptionIv": "iv", "encryptionAlgorithm": "AES-GCM-AAD-V1" }),
            ),
            Self::AddMember => (
                Method::PUT,
                format!("{vault}/members/vault_addable_user"),
                json!({ "role": "member", "encryptedVaultKey": KEPT, "vaultKeyVersion": key_version }),
            ),
            Self::Invite => (
                Method::POST,
                "/api/v1/teams/vault_team/invitations".into(),
                json!({ "email": "new@example.com", "pendingVaultKeys": [{ "vaultId": TEAM_VAULT, "encryptedVaultKey": KEPT, "vaultKeyVersion": key_version }] }),
            ),
            Self::ChangePassword => (
                Method::POST,
                "/api/v1/users/me/password-changes".into(),
                account,
            ),
            Self::ChangeEmail => {
                account["newEmail"] = json!("changed@example.com");
                (
                    Method::POST,
                    "/api/v1/users/me/email-changes".into(),
                    account,
                )
            }
            Self::ReplaceSecretKey => {
                account["secretKeyHint"] = json!("SK1-TEST");
                (
                    Method::POST,
                    "/api/v1/users/me/secret-key-rotations".into(),
                    account,
                )
            }
        }
    }

    async fn send(self, app: &ApiTestApp, key_version: i32, grant: &Value) -> ApiTestResponse {
        let session = app.issue_session("vault_owner_user").await;
        let mut headers = authenticated_json_headers(&session.token);
        if self.is_operation() {
            headers.insert("idempotency-key", HeaderValue::from_static("operation-1"));
            headers.insert("if-match", HeaderValue::from_static("\"1\""));
        }
        let (method, path, body) = self.request(key_version, grant);
        app.api_json(method, &path, Some(body), headers).await
    }
}

/// How many rows hold something of the request.
async fn kept(pool: &PgPool) -> i64 {
    query_scalar(
        "SELECT (SELECT COUNT(*) FROM item WHERE encrypted_data = $1)
              + (SELECT COUNT(*) FROM vault_key WHERE encrypted_vault_key = $1)
              + (SELECT COUNT(*) FROM item_attachment WHERE $1 IN (encrypted_attachment_key, encrypted_name))
              + (SELECT COUNT(*) FROM team_invitation WHERE pending_vault_keys::text LIKE '%' || $1 || '%')
              + (SELECT COUNT(*) FROM pending_attachment_upload WHERE consumed_at IS NULL)",
    )
    .bind(KEPT)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn with_vault<F, Fut>(name: &str, test: F)
where
    F: FnOnce(ApiTestApp) -> Fut,
    Fut: std::future::Future<Output = ()>,
{
    let storage = RecordingObjectStorage::succeeding_with_object_size(
        super::encrypted_attachment_storage_size(FILE_SIZE),
    );
    with_api_test_app_state(
        name,
        // Without mail the new address needs no code.
        |state| {
            with_test_config(state, &[("BITTERY_ENABLE_DEV_AUTH_STUBS", "false")])
                .with_object_storage(Arc::new(storage))
        },
        |app| async move {
            build_vault_router_fixture(&app.pool).await;
            test(app).await;
        },
    )
    .await;
}

/// The upload that a registration belongs to.
async fn grant_for(write: Write, app: &ApiTestApp) -> Value {
    match write {
        Write::Register => Write::Grant.send(app, 1, &Value::Null).await.body,
        _ => Value::Null,
    }
}

#[tokio::test]
async fn a_write_that_a_new_key_overtakes_stores_nothing() {
    for write in EVERY_WRITE {
        with_vault("key_version_overtaken", |app| async move {
            let grant = grant_for(write, &app).await;
            let before = kept(&app.pool).await;

            let answer = overtaken_by(&app.pool, REPLACED, write.send(&app, 1, &grant)).await;

            answer.assert_contract_status();
            if write.is_operation() {
                assert_eq!(answer.status, StatusCode::OK, "{write:?}: {}", answer.body);
                assert_eq!(
                    answer.body["result"],
                    json!({ "status": "rejected", "code": "vault_key_superseded" }),
                    "{write:?}"
                );
                // The reply may get lost. Sending it again finds the same answer.
                let repeated = write.send(&app, 1, &grant).await;
                assert_eq!(repeated.body, answer.body, "{write:?}");
            } else {
                assert_eq!(
                    (answer.status, &answer.body["code"]),
                    (StatusCode::CONFLICT, &json!("VAULT_KEY_SUPERSEDED")),
                    "{write:?}: {}",
                    answer.body
                );
            }
            assert_eq!(kept(&app.pool).await, before, "{write:?}");
        })
        .await;
    }
}

#[tokio::test]
async fn a_write_under_the_new_key_is_stored() {
    for write in EVERY_WRITE {
        with_vault("key_version_current", |app| async move {
            let grant = grant_for(write, &app).await;
            query(REPLACED).execute(&app.pool).await.unwrap();

            let answer = write.send(&app, 2, &grant).await;

            answer.assert_contract_status();
            assert!(answer.status.is_success(), "{write:?}: {}", answer.body);
            if write.is_operation() {
                assert_eq!(answer.body["result"]["status"], "applied", "{write:?}");
            }
            assert_eq!(kept(&app.pool).await, 1, "{write:?}");
        })
        .await;
    }
}

/// Access comes before the key, and the key before the version of the Item.
#[tokio::test]
async fn an_update_is_refused_for_the_first_reason_that_applies() {
    const REVOKED: &str = "DELETE FROM vault_key WHERE user_id = 'vault_owner_user'";
    const CHANGED: &str = "UPDATE item SET version = version + 1";
    const MOVED: &str = "UPDATE item SET vault_id = 'vault_target_team_vault'";
    for (changes, expected) in [
        (vec![REVOKED, REPLACED, CHANGED], "vault_access_denied"),
        (vec![REPLACED, CHANGED], "vault_key_superseded"),
        (vec![CHANGED], "item_version_conflict"),
        (vec![MOVED, REPLACED], "item_version_conflict"),
    ] {
        with_vault("key_version_reasons", |app| async move {
            for change in changes {
                query(change).execute(&app.pool).await.unwrap();
            }
            let answer = Write::Update.send(&app, 1, &Value::Null).await;
            assert_eq!(answer.body["result"]["code"], expected, "{}", answer.body);
            assert_eq!(kept(&app.pool).await, 0);
        })
        .await;
    }
}

/// Losing a Vault does not stop anybody from changing their password.
#[tokio::test]
async fn a_password_change_skips_a_vault_that_is_not_theirs_any_more() {
    with_vault("key_version_lost_vault", |app| async move {
        const REMOVED: &str = "WITH gone AS (DELETE FROM vault_key WHERE user_id = 'vault_owner_user') UPDATE vault SET key_version = key_version + 1";
        let change = Write::ChangePassword.send(&app, 1, &Value::Null);

        let answer = overtaken_by(&app.pool, REMOVED, change).await;

        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        assert_eq!(kept(&app.pool).await, 0);
    })
    .await;
}
