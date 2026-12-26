//! A write decides who may do what after everything ahead of it in the write order has committed.
use super::tests::build_vault_router_fixture;
use crate::test_support::{
    authenticated_json_headers, overtaken_by, vault_key_for_member, with_api_test_app,
};
use axum::http::{Method, StatusCode};
use serde_json::json;

#[tokio::test]
async fn membership_and_attachment_writes_use_the_authority_at_their_turn() {
    const TARGET_LEFT: &str = "UPDATE \"user\" SET team_id = NULL WHERE id = 'vault_addable_user'";
    const OWNER_DEMOTED: &str =
        "UPDATE vault_key SET role = 'read-only' WHERE user_id = 'vault_owner_user'";
    const OWNER_REMOVED: &str = "DELETE FROM vault_key WHERE user_id = 'vault_owner_user'";
    let add = json!({ "role": "member", "encryptedVaultKey": vault_key_for_member("wrapped"), "vaultKeyVersion": 1 });
    let rename = json!({ "vaultId": "vault_main_team_vault", "vaultKeyVersion": 1, "encryptedName": "name", "encryptionIv": "iv", "encryptionAlgorithm": "AES-GCM-AAD-V1" });
    let member = "/api/v1/vaults/vault_main_team_vault/members";
    let attachment = "/api/v1/attachments/vault_main_attachment";
    for (method, path, body, change, expected) in [
        (
            Method::PUT,
            format!("{member}/vault_addable_user"),
            Some(add.clone()),
            TARGET_LEFT,
            StatusCode::BAD_REQUEST,
        ),
        (
            Method::PUT,
            format!("{member}/vault_addable_user"),
            Some(add),
            OWNER_DEMOTED,
            StatusCode::FORBIDDEN,
        ),
        (
            Method::PATCH,
            format!("{member}/vault_readonly_user"),
            Some(json!({ "role": "admin" })),
            OWNER_DEMOTED,
            StatusCode::FORBIDDEN,
        ),
        (
            Method::POST,
            "/api/v1/vaults/vault_owner_personal_vault/type-conversions".to_owned(),
            Some(json!({ "targetType": "team" })),
            OWNER_DEMOTED,
            StatusCode::FORBIDDEN,
        ),
        (
            Method::PATCH,
            attachment.to_owned(),
            Some(rename),
            OWNER_REMOVED,
            StatusCode::NOT_FOUND,
        ),
        (
            Method::DELETE,
            attachment.to_owned(),
            None,
            OWNER_REMOVED,
            StatusCode::NOT_FOUND,
        ),
    ] {
        with_api_test_app("write_authority_order", |app| async move {
            build_vault_router_fixture(&app.pool).await;
            let session = app.issue_session("vault_owner_user").await;
            let request = app.api_json(
                method.clone(),
                &path,
                body,
                authenticated_json_headers(&session.token),
            );

            let answer = overtaken_by(&app.pool, change, request).await;

            assert_eq!(
                answer.status, expected,
                "{method} {path} after {change}: {}",
                answer.body
            );
        })
        .await;
    }
}
