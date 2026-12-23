use super::{operation_fingerprint, Decision, OperationOutcome};
use crate::db::enums::{OperationKind, OperationRejectionCode};
use serde_json::json;

const ITEM_KINDS: [OperationKind; 7] = [
    OperationKind::CreateItem,
    OperationKind::UpdateItem,
    OperationKind::SetItemFavorite,
    OperationKind::TrashItem,
    OperationKind::RestoreItem,
    OperationKind::MoveItem,
    OperationKind::PermanentlyDeleteItem,
];

#[test]
fn a_fingerprint_covers_every_part_of_the_request() {
    let base = operation_fingerprint(OperationKind::UpdateItem, "route", &["a"], b"{}", Some(1));
    for other in [
        operation_fingerprint(OperationKind::TrashItem, "route", &["a"], b"{}", Some(1)),
        operation_fingerprint(OperationKind::UpdateItem, "other", &["a"], b"{}", Some(1)),
        operation_fingerprint(OperationKind::UpdateItem, "route", &["b"], b"{}", Some(1)),
        operation_fingerprint(OperationKind::UpdateItem, "route", &["a"], b"{ }", Some(1)),
        operation_fingerprint(OperationKind::UpdateItem, "route", &["a"], b"{}", Some(2)),
        operation_fingerprint(OperationKind::UpdateItem, "route", &["a"], b"{}", None),
    ] {
        assert_ne!(base, other);
    }
}

#[test]
fn an_applied_decision_becomes_the_documented_outcome_of_its_kind() {
    let share = json!({ "shareLinkId": "share", "baseShareUrl": "https://app.example/share/", "expiresAt": "2026-08-27T00:00:00Z" });
    let others = [
        (OperationKind::CreateShare, share),
        (OperationKind::CreateVault, json!({ "vaultId": "vault" })),
        (OperationKind::UpdateVault, json!({ "vaultId": "vault" })),
        (OperationKind::DeleteVault, json!({ "vaultId": "vault" })),
        (
            OperationKind::ImportItems,
            json!({ "vaultId": "vault", "importedCount": 200 }),
        ),
    ];
    let items = ITEM_KINDS.map(|kind| (kind, json!({ "itemId": "item", "version": 4 })));
    for (kind, fields) in items.into_iter().chain(others) {
        let decision = if ITEM_KINDS.contains(&kind) {
            Decision::AppliedItem {
                item_id: "item".into(),
                version: 4,
            }
        } else {
            Decision::Applied(fields.clone())
        };
        let mut result = fields;
        result["status"] = json!("applied");

        let outcome = decision.into_outcome(kind, "operation").unwrap();

        assert_eq!(
            serde_json::to_value(outcome).unwrap(),
            json!({ "kind": kind.as_str(), "operationId": "operation", "result": result })
        );
    }
}

#[test]
fn a_rejection_belongs_to_its_kind() {
    for (kind, code, allowed) in [
        (
            OperationKind::UpdateItem,
            OperationRejectionCode::VaultReadOnly,
            true,
        ),
        (
            OperationKind::CreateShare,
            OperationRejectionCode::ShareLimitReached,
            true,
        ),
        (
            OperationKind::CreateVault,
            OperationRejectionCode::VaultIdConflict,
            true,
        ),
        (
            OperationKind::UpdateItem,
            OperationRejectionCode::ShareLimitReached,
            false,
        ),
        (
            OperationKind::CreateVault,
            OperationRejectionCode::VaultReadOnly,
            false,
        ),
    ] {
        let outcome = Decision::rejected(code).into_outcome(kind, "operation");
        assert_eq!(outcome.is_ok(), allowed);
        if let Ok(outcome) = outcome {
            assert_eq!(
                serde_json::to_value(outcome).unwrap()["result"],
                json!({ "status": "rejected", "code": code.as_str() })
            );
        }
    }
}

/// An unknown `kind` must fail to parse rather than be read as some other Operation's answer.
#[test]
fn an_unknown_kind_is_refused_rather_than_misread() {
    let unknown = json!({
        "kind": "rotate_vault_key",
        "operationId": "operation-1",
        "result": { "status": "applied", "itemId": "item-1", "version": 1 },
    });
    assert!(serde_json::from_value::<OperationOutcome>(unknown).is_err());
}

#[tokio::test]
async fn create_vault_applied_outcome_requires_the_exact_vault_id_payload() {
    use crate::test_support::{seed_user, with_api_test_app};
    use serde_json::json;
    use sqlx::query;

    with_api_test_app("create_vault_outcome_applied_shape", |app| async move {
        let user_id = "create_vault_outcome_shape_user";
        seed_user(
            &app.pool,
            user_id,
            "Create Vault Outcome Shape User",
            "create-vault-outcome-shape@example.com",
        )
        .await;
        query(
            "INSERT INTO operation_outcome (user_id, operation_id, operation_kind, request_fingerprint, result_status, applied_payload) VALUES ($1, 'valid-create-vault', 'create_vault', $2, 'applied', $3)",
        )
        .bind(user_id)
        .bind(vec![1_u8; 32])
        .bind(json!({ "vaultId": "vault_1" }))
        .execute(&app.pool)
        .await
        .expect("the exact create-Vault payload should be retained");
    })
    .await;
}

#[tokio::test]
async fn create_vault_outcome_accepts_only_its_closed_rejection_codes() {
    use crate::test_support::{seed_user, with_api_test_app};
    use sqlx::query;

    with_api_test_app("create_vault_outcome_rejections", |app| async move {
        let user_id = "create_vault_outcome_rejection_user";
        seed_user(
            &app.pool,
            user_id,
            "Create Vault Outcome Rejection User",
            "create-vault-outcome-rejection@example.com",
        )
        .await;

        for (index, code) in [
            "vault_id_conflict",
            "team_membership_required",
            "vault_sharing_entitlement_denied",
            "shared_vault_limit_reached",
        ]
        .into_iter()
        .enumerate()
        {
            query(
                "INSERT INTO operation_outcome (user_id, operation_id, operation_kind, request_fingerprint, result_status, rejection_code) VALUES ($1, $2, 'create_vault', $3, 'rejected', $4::operation_rejection_code)",
            )
            .bind(user_id)
            .bind(format!("valid-create-vault-rejection-{index}"))
            .bind(vec![index as u8; 32])
            .bind(code)
            .execute(&app.pool)
            .await
            .expect("each decided create-Vault rejection should be retained");
        }
    })
    .await;
}

#[tokio::test]
async fn operation_lookup_returns_the_exact_users_create_vault_outcome_identity() {
    use crate::test_support::{authenticated_json_headers, seed_user, with_api_test_app};
    use axum::http::Method;
    use serde_json::json;
    use sqlx::query;

    with_api_test_app("create_vault_outcome_lookup_identity", |app| async move {
        for (user_id, email, vault_id, fingerprint) in [
            ("create_vault_lookup_user_a", "vault-a@example.com", "vault_a", 1_u8),
            ("create_vault_lookup_user_b", "vault-b@example.com", "vault_b", 2_u8),
        ] {
            seed_user(&app.pool, user_id, user_id, email).await;
            query(
                "INSERT INTO operation_outcome (user_id, operation_id, operation_kind, request_fingerprint, result_status, applied_payload) VALUES ($1, 'shared-operation-id', 'create_vault', $2, 'applied', $3)",
            )
            .bind(user_id)
            .bind(vec![fingerprint; 32])
            .bind(json!({ "vaultId": vault_id }))
            .execute(&app.pool)
            .await
            .expect("create-Vault outcome fixture should seed");

            let session = app.issue_session(user_id).await;
            let response = app
                .api_json(
                    Method::GET,
                    "/api/v1/operations/shared-operation-id",
                    None,
                    authenticated_json_headers(&session.token),
                )
                .await;
            response.assert_contract_status();
            assert_eq!(
                response.body,
                json!({
                    "kind": "create_vault",
                    "operationId": "shared-operation-id",
                    "result": { "status": "applied", "vaultId": vault_id }
                })
            );
        }

        query(
            "INSERT INTO operation_outcome (user_id, operation_id, operation_kind, request_fingerprint, result_status, rejection_code) VALUES ('create_vault_lookup_user_a', 'rejected-operation-id', 'create_vault', $1, 'rejected', 'shared_vault_limit_reached')",
        )
        .bind(vec![3_u8; 32])
        .execute(&app.pool)
        .await
        .expect("rejected create-Vault outcome fixture should seed");
        let session = app.issue_session("create_vault_lookup_user_a").await;
        let rejected = app
            .api_json(
                Method::GET,
                "/api/v1/operations/rejected-operation-id",
                None,
                authenticated_json_headers(&session.token),
            )
            .await;
        rejected.assert_contract_status();
        assert_eq!(
            rejected.body,
            json!({
                "kind": "create_vault",
                "operationId": "rejected-operation-id",
                "result": {
                    "status": "rejected",
                    "code": "shared_vault_limit_reached"
                }
            })
        );
    })
    .await;
}

#[tokio::test]
async fn create_vault_schema_rejects_malformed_cross_kind_and_unknown_rows_atomically() {
    use crate::test_support::{seed_user, with_api_test_app};
    use serde_json::{json, Value};
    use sqlx::{query, query_scalar};

    with_api_test_app("create_vault_outcome_closed_schema", |app| async move {
        let user_id = "create_vault_closed_schema_user";
        seed_user(
            &app.pool,
            user_id,
            "Create Vault Closed Schema User",
            "create-vault-closed-schema@example.com",
        )
        .await;

        for (index, payload) in [
            Value::Null,
            json!({}),
            json!({ "vaultId": 1 }),
            json!({ "vaultId": "vault_1", "extra": true }),
            json!({
                "shareLinkId": "share_1",
                "baseShareUrl": "https://app.example/share/",
                "expiresAt": "2026-08-31T00:00:00Z"
            }),
        ]
        .into_iter()
        .enumerate()
        {
            let result = query(
                "INSERT INTO operation_outcome (user_id, operation_id, operation_kind, request_fingerprint, result_status, applied_payload) VALUES ($1, $2, 'create_vault', $3, 'applied', $4)",
            )
            .bind(user_id)
            .bind(format!("malformed-create-vault-{index}"))
            .bind(vec![index as u8; 32])
            .bind(payload)
            .execute(&app.pool)
            .await;
            assert!(result.is_err(), "malformed payload {index} was retained");
        }

        for (operation_id, kind, code) in [
            ("foreign-create-vault-code", "create_vault", "vault_read_only"),
            ("vault-code-on-item", "update_item", "vault_id_conflict"),
            ("vault-code-on-share", "create_share", "shared_vault_limit_reached"),
        ] {
            let result = query(
                "INSERT INTO operation_outcome (user_id, operation_id, operation_kind, request_fingerprint, result_status, rejection_code) VALUES ($1, $2, $3::operation_kind, $4, 'rejected', $5::operation_rejection_code)",
            )
            .bind(user_id)
            .bind(operation_id)
            .bind(kind)
            .bind(vec![9_u8; 32])
            .bind(code)
            .execute(&app.pool)
            .await;
            assert!(result.is_err(), "cross-kind rejection {operation_id} was retained");
        }

        let unknown_kind = query(
            "INSERT INTO operation_outcome (user_id, operation_id, operation_kind, request_fingerprint, result_status, applied_payload) VALUES ($1, 'unknown-kind', 'future_vault_kind', $2, 'applied', $3)",
        )
        .bind(user_id)
        .bind(vec![10_u8; 32])
        .bind(json!({ "vaultId": "vault_1" }))
        .execute(&app.pool)
        .await;
        assert!(unknown_kind.is_err());

        let mut transaction = app.pool.begin().await.expect("transaction should begin");
        query(
            "INSERT INTO operation_outcome (user_id, operation_id, operation_kind, request_fingerprint, result_status, applied_payload) VALUES ($1, 'rolled-back-create-vault', 'create_vault', $2, 'applied', $3)",
        )
        .bind(user_id)
        .bind(vec![11_u8; 32])
        .bind(json!({ "vaultId": "vault_rollback" }))
        .execute(&mut *transaction)
        .await
        .expect("valid row should enter the uncommitted transaction");
        let invalid = query(
            "INSERT INTO operation_outcome (user_id, operation_id, operation_kind, request_fingerprint, result_status, applied_payload) VALUES ($1, 'forces-rollback', 'create_vault', $2, 'applied', $3)",
        )
        .bind(user_id)
        .bind(vec![12_u8; 32])
        .bind(json!({ "vaultId": "vault_rollback", "foreign": true }))
        .execute(&mut *transaction)
        .await;
        assert!(invalid.is_err());
        transaction.rollback().await.expect("rollback should succeed");

        let retained: i64 = query_scalar(
            "SELECT COUNT(*)::bigint FROM operation_outcome WHERE user_id = $1 AND operation_id = 'rolled-back-create-vault'",
        )
        .bind(user_id)
        .fetch_one(&app.pool)
        .await
        .expect("rollback probe should load");
        assert_eq!(retained, 0);
    })
    .await;
}

#[tokio::test]
async fn import_items_persistence_lookup_and_rollback_are_closed() {
    use crate::test_support::{authenticated_json_headers, seed_user, with_api_test_app};
    use axum::http::Method;
    use serde_json::{json, Value};
    use sqlx::{query, query_scalar};

    with_api_test_app("import_items_outcome_foundation", |app| async move {
        let user_id = "import_items_outcome_user";
        seed_user(
            &app.pool,
            user_id,
            "Import Items Outcome User",
            "import-items-outcome@example.com",
        )
        .await;
        let other_user_id = "import_items_outcome_other_user";
        seed_user(
            &app.pool,
            other_user_id,
            "Import Items Outcome Other User",
            "import-items-outcome-other@example.com",
        )
        .await;

        for (index, imported_count) in [0, 200].into_iter().enumerate() {
            query("INSERT INTO operation_outcome (user_id, operation_id, operation_kind, request_fingerprint, result_status, applied_payload) VALUES ($1, $2, 'import_items', $3, 'applied', $4)")
                .bind(user_id)
                .bind(format!("applied-import-{index}"))
                .bind(vec![index as u8; 32])
                .bind(json!({ "vaultId": "vault_1", "importedCount": imported_count }))
                .execute(&app.pool)
                .await
                .expect("the exact Import payload should be retained");
        }
        query("INSERT INTO operation_outcome (user_id, operation_id, operation_kind, request_fingerprint, result_status, applied_payload) VALUES ($1, 'applied-import-0', 'import_items', $2, 'applied', $3)")
            .bind(other_user_id)
            .bind(vec![8_u8; 32])
            .bind(json!({ "vaultId": "vault_other", "importedCount": 17 }))
            .execute(&app.pool)
            .await
            .expect("the same Operation ID remains scoped to the other User");
        for (index, code) in [
            "invalid_ciphertext",
            "vault_access_denied",
            "vault_read_only",
            "item_id_conflict",
            "vault_key_superseded",
        ]
        .into_iter()
        .enumerate()
        {
            query("INSERT INTO operation_outcome (user_id, operation_id, operation_kind, request_fingerprint, result_status, rejection_code) VALUES ($1, $2, 'import_items', $3, 'rejected', $4::operation_rejection_code)")
                .bind(user_id)
                .bind(format!("rejected-import-{index}"))
                .bind(vec![(index + 2) as u8; 32])
                .bind(code)
                .execute(&app.pool)
                .await
                .expect("each closed Import rejection should be retained");
        }

        let session = app.issue_session(user_id).await;
        for (operation_id, expected) in [
            (
                "applied-import-0",
                json!({
                    "kind": "import_items",
                    "operationId": "applied-import-0",
                    "result": { "status": "applied", "vaultId": "vault_1", "importedCount": 0 }
                }),
            ),
            (
                "rejected-import-2",
                json!({
                    "kind": "import_items",
                    "operationId": "rejected-import-2",
                    "result": { "status": "rejected", "code": "vault_read_only" }
                }),
            ),
        ] {
            let response = app
                .api_json(
                    Method::GET,
                    &format!("/api/v1/operations/{operation_id}"),
                    None,
                    authenticated_json_headers(&session.token),
                )
                .await;
            response.assert_contract_status();
            assert_eq!(response.body, expected);
        }
        let other_session = app.issue_session(other_user_id).await;
        let other_response = app
            .api_json(
                Method::GET,
                "/api/v1/operations/applied-import-0",
                None,
                authenticated_json_headers(&other_session.token),
            )
            .await;
        other_response.assert_contract_status();
        assert_eq!(
            other_response.body,
            json!({
                "kind": "import_items",
                "operationId": "applied-import-0",
                "result": { "status": "applied", "vaultId": "vault_other", "importedCount": 17 }
            })
        );

        for (index, payload) in [
            Value::Null,
            json!({}),
            json!({ "vaultId": "vault_1" }),
            json!({ "vaultId": "vault_1", "importedCount": -1 }),
            json!({ "vaultId": "vault_1", "importedCount": 1.5 }),
            json!({ "vaultId": "vault_1", "importedCount": 201 }),
            json!({ "vaultId": 1, "importedCount": 1 }),
            json!({ "vaultId": "vault_1", "importedCount": 1, "extra": true }),
            json!({ "itemId": "item_1", "version": 1 }),
        ]
        .into_iter()
        .enumerate()
        {
            let result = query("INSERT INTO operation_outcome (user_id, operation_id, operation_kind, request_fingerprint, result_status, applied_payload) VALUES ($1, $2, 'import_items', $3, 'applied', $4)")
                .bind(user_id)
                .bind(format!("malformed-import-{index}"))
                .bind(vec![(index + 9) as u8; 32])
                .bind(payload)
                .execute(&app.pool)
                .await;
            assert!(result.is_err(), "malformed Import payload {index} was retained");
        }
        for (operation_id, kind, code) in [
            ("foreign-import-code", "import_items", "item_not_found"),
            ("import-code-on-vault", "create_vault", "vault_access_denied"),
            ("import-code-on-share", "create_share", "vault_access_denied"),
        ] {
            let result = query("INSERT INTO operation_outcome (user_id, operation_id, operation_kind, request_fingerprint, result_status, rejection_code) VALUES ($1, $2, $3::operation_kind, $4, 'rejected', $5::operation_rejection_code)")
                .bind(user_id)
                .bind(operation_id)
                .bind(kind)
                .bind(vec![20_u8; 32])
                .bind(code)
                .execute(&app.pool)
                .await;
            assert!(result.is_err(), "cross-kind rejection {operation_id} was retained");
        }

        let mut transaction = app.pool.begin().await.expect("transaction should begin");
        query("INSERT INTO operation_outcome (user_id, operation_id, operation_kind, request_fingerprint, result_status, applied_payload) VALUES ($1, 'rolled-back-import', 'import_items', $2, 'applied', $3)")
            .bind(user_id)
            .bind(vec![21_u8; 32])
            .bind(json!({ "vaultId": "vault_1", "importedCount": 1 }))
            .execute(&mut *transaction)
            .await
            .expect("valid row should enter the uncommitted transaction");
        let invalid = query("INSERT INTO operation_outcome (user_id, operation_id, operation_kind, request_fingerprint, result_status, applied_payload) VALUES ($1, 'forces-import-rollback', 'import_items', $2, 'applied', $3)")
            .bind(user_id)
            .bind(vec![22_u8; 32])
            .bind(json!({ "vaultId": "vault_1", "importedCount": 1, "foreign": true }))
            .execute(&mut *transaction)
            .await;
        assert!(invalid.is_err());
        transaction.rollback().await.expect("rollback should succeed");
        let retained: i64 = query_scalar("SELECT COUNT(*)::bigint FROM operation_outcome WHERE user_id = $1 AND operation_id = 'rolled-back-import'")
            .bind(user_id)
            .fetch_one(&app.pool)
            .await
            .expect("rollback probe should load");
        assert_eq!(retained, 0);
    })
    .await;
}
