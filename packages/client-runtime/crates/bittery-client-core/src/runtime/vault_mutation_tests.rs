use super::{operation_fixtures::*, *};
use crate::VaultTextPatch;

fn vaults(runtime: &Runtime, account_id: &AccountId) -> Vec<crate::VaultProjection> {
    let projection = runtime
        .shown(&ObservationRequest::Items {
            account_id: account_id.clone(),
        })
        .unwrap();
    let RuntimeProjection::Items(items) = projection else {
        panic!("expected Items projection");
    };
    items.vaults
}

#[tokio::test]
async fn rename_is_durably_accepted_without_publishing_unconfirmed_vault_authority() {
    let h = seeded(true).await;
    let before = vaults(&h.runtime, &h.account_id);
    let response = h
        .runtime
        .request(
            RuntimeRequest::UpdateVault {
                account_id: h.account_id.clone(),
                vault_id: crate::test_fixtures::TEST_VAULT_ID.into(),
                name: Some("  Renamed Vault  ".into()),
                icon: VaultTextPatch::Unchanged,
                short_form: crate::VaultTextPatch::Unchanged,
                color: None,
            },
            RequestCancellation::new(),
        )
        .await
        .unwrap();
    let RuntimeResponse::VaultUpdateAccepted {
        operation_id,
        vault_id,
        ..
    } = response
    else {
        panic!("expected durable Vault update acceptance");
    };
    assert_eq!(vault_id, crate::test_fixtures::TEST_VAULT_ID);
    let after = vaults(&h.runtime, &h.account_id);
    assert_eq!(before, after, "accepted intent is not confirmed metadata");
    let operation = h.operation().expect("durable accepted operation");
    assert_eq!(operation.operation_id, operation_id);
    assert_eq!(operation.request.body, br#"{"name":"Renamed Vault"}"#);
    assert_eq!(
        operation.request.path,
        format!("/api/v1/vaults/{vault_id}/metadata-updates")
    );
    assert!(
        h.server.requests.lock().unwrap().is_empty(),
        "acceptance needs no online Server"
    );
    h.runtime.close().await;
}

#[tokio::test]
async fn invalid_metadata_is_rejected_before_durable_acceptance() {
    let h = seeded(true).await;
    for (name, icon) in [
        (Some("  ".into()), VaultTextPatch::Unchanged),
        (Some("x".repeat(201)), VaultTextPatch::Unchanged),
        (
            None,
            VaultTextPatch::Set {
                value: "i".repeat(129),
            },
        ),
    ] {
        let error = h
            .runtime
            .request(
                RuntimeRequest::UpdateVault {
                    account_id: h.account_id.clone(),
                    vault_id: crate::test_fixtures::TEST_VAULT_ID.into(),
                    name,
                    icon,
                    short_form: crate::VaultTextPatch::Unchanged,
                    color: None,
                },
                RequestCancellation::new(),
            )
            .await
            .unwrap_err();
        assert_eq!(error.code, RuntimeErrorCode::InvariantViolation);
        assert!(h.operation().is_none());
    }
    assert!(h.server.requests.lock().unwrap().is_empty());
    h.runtime.close().await;
}

#[tokio::test]
async fn deletion_is_durable_offline_and_does_not_publish_unconfirmed_absence() {
    let h = seeded(true).await;
    let before = vaults(&h.runtime, &h.account_id);
    let response = h
        .runtime
        .request(
            RuntimeRequest::DeleteVault {
                account_id: h.account_id.clone(),
                vault_id: crate::test_fixtures::TEST_VAULT_ID.into(),
            },
            RequestCancellation::new(),
        )
        .await
        .unwrap();
    let RuntimeResponse::VaultDeletionAccepted { operation_id, .. } = response else {
        panic!("expected durable deletion");
    };
    let operation = h.operation().unwrap();
    assert_eq!(operation.operation_id, operation_id);
    assert_eq!(operation.request.body, b"{}");
    assert_eq!(
        operation.request.path,
        format!(
            "/api/v1/vaults/{}/deletions",
            crate::test_fixtures::TEST_VAULT_ID
        )
    );
    assert_eq!(vaults(&h.runtime, &h.account_id), before);
    assert!(h.server.requests.lock().unwrap().is_empty());
    h.runtime.close().await;
}

#[tokio::test]
async fn pending_deletion_refuses_new_item_import_and_metadata_work_but_keeps_reads() {
    let h = seeded(true).await;
    let before = vaults(&h.runtime, &h.account_id);
    h.runtime
        .request(
            RuntimeRequest::DeleteVault {
                account_id: h.account_id.clone(),
                vault_id: crate::test_fixtures::TEST_VAULT_ID.into(),
            },
            RequestCancellation::new(),
        )
        .await
        .unwrap();
    for request in [
        RuntimeRequest::CreateItem {
            account_id: h.account_id.clone(),
            vault_id: crate::test_fixtures::TEST_VAULT_ID.into(),
            draft: draft(),
        },
        RuntimeRequest::ImportItems {
            account_id: h.account_id.clone(),
            vault_id: crate::test_fixtures::TEST_VAULT_ID.into(),
            items: vec![],
        },
        RuntimeRequest::UpdateVault {
            account_id: h.account_id.clone(),
            vault_id: crate::test_fixtures::TEST_VAULT_ID.into(),
            name: Some("Later rename".into()),
            icon: VaultTextPatch::Unchanged,
            short_form: crate::VaultTextPatch::Unchanged,
            color: None,
        },
        RuntimeRequest::DeleteVault {
            account_id: h.account_id.clone(),
            vault_id: crate::test_fixtures::TEST_VAULT_ID.into(),
        },
    ] {
        let error = h
            .runtime
            .request(request, RequestCancellation::new())
            .await
            .unwrap_err();
        assert_eq!(error.code, RuntimeErrorCode::AccessDenied);
    }
    assert_eq!(
        h.runtime
            .replica
            .snapshot(&h.account_id)
            .unwrap()
            .operations
            .len(),
        1
    );
    assert_eq!(vaults(&h.runtime, &h.account_id), before);
    h.runtime.close().await;
}

#[tokio::test]
async fn pending_deletion_refuses_existing_item_and_share_work_only_in_its_vault() {
    let h = seeded_with_existing_item(true, false).await;
    let account_id = h.account_id.clone();
    let item_id = "item-existing".to_owned();
    h.runtime
        .request(
            RuntimeRequest::DeleteVault {
                account_id: account_id.clone(),
                vault_id: crate::test_fixtures::TEST_VAULT_ID.into(),
            },
            RequestCancellation::new(),
        )
        .await
        .unwrap();
    for request in [
        RuntimeRequest::UpdateItem {
            guard: h.runtime.edit_guard_of(&account_id, &item_id),
            account_id: account_id.clone(),
            item_id: item_id.clone(),
            draft: draft(),
            removed_passkeys: Vec::new(),
            target_vault_id: None,
        },
        RuntimeRequest::SetItemFavorite {
            account_id: account_id.clone(),
            item_id: item_id.clone(),
            favorite: true,
        },
        RuntimeRequest::TrashItem {
            account_id: account_id.clone(),
            item_id: item_id.clone(),
        },
        RuntimeRequest::RestoreItem {
            account_id: account_id.clone(),
            item_id: item_id.clone(),
        },
        RuntimeRequest::PermanentlyDeleteItem {
            account_id: account_id.clone(),
            item_id: item_id.clone(),
        },
        RuntimeRequest::MoveItem {
            account_id: account_id.clone(),
            item_id: item_id.clone(),
            target_vault_id: "vault-2".into(),
        },
        RuntimeRequest::CreateShare {
            account_id: account_id.clone(),
            item_id,
            draft: crate::CreateShareDraft {
                access_mode: crate::server_contract::ShareLinkAccessMode::Anyone,
                expires_in: crate::ShareExpiration::SevenDays,
                is_one_time_use: false,
                allowed_email: None,
                show_sender_name: false,
                include_one_time_secret: false,
            },
        },
    ] {
        let error = h
            .runtime
            .request(request, RequestCancellation::new())
            .await
            .unwrap_err();
        assert_eq!(error.code, RuntimeErrorCode::AccessDenied);
    }
    assert_eq!(
        h.runtime
            .replica
            .snapshot(&account_id)
            .unwrap()
            .operations
            .len(),
        1
    );
    assert!(h.server.requests.lock().unwrap().is_empty());
    assert!(matches!(
        h.runtime
            .request(
                RuntimeRequest::CreateItem {
                    account_id,
                    vault_id: "vault-2".into(),
                    draft: draft(),
                },
                RequestCancellation::new()
            )
            .await
            .unwrap(),
        RuntimeResponse::Accepted { .. }
    ));
    h.runtime.close().await;
}

#[tokio::test]
async fn pending_destination_deletion_refuses_move_and_preserves_source_writes() {
    let h = seeded_with_existing_item(true, false).await;
    h.runtime
        .request(
            RuntimeRequest::DeleteVault {
                account_id: h.account_id.clone(),
                vault_id: "vault-2".into(),
            },
            RequestCancellation::new(),
        )
        .await
        .unwrap();
    let error = h
        .runtime
        .request(
            RuntimeRequest::MoveItem {
                account_id: h.account_id.clone(),
                item_id: "item-existing".into(),
                target_vault_id: "vault-2".into(),
            },
            RequestCancellation::new(),
        )
        .await
        .unwrap_err();
    assert_eq!(error.code, RuntimeErrorCode::AccessDenied);
    assert_eq!(
        h.runtime
            .replica
            .snapshot(&h.account_id)
            .unwrap()
            .operations
            .len(),
        1
    );
    assert!(matches!(
        h.runtime
            .request(
                RuntimeRequest::SetItemFavorite {
                    account_id: h.account_id.clone(),
                    item_id: "item-existing".into(),
                    favorite: true,
                },
                RequestCancellation::new()
            )
            .await
            .unwrap(),
        RuntimeResponse::Accepted { .. }
    ));
    h.runtime.close().await;
}

#[tokio::test]
async fn an_icon_patch_keeps_its_exact_three_state_bytes() {
    for (icon, expected) in [
        (VaultTextPatch::Unchanged, "{}"),
        (VaultTextPatch::Clear, r#"{"icon":null}"#),
        (
            VaultTextPatch::Set {
                value: "star".into(),
            },
            r#"{"icon":"star"}"#,
        ),
    ] {
        let h = seeded(true).await;
        let before = vaults(&h.runtime, &h.account_id);
        h.runtime
            .request(
                RuntimeRequest::UpdateVault {
                    account_id: h.account_id.clone(),
                    vault_id: crate::test_fixtures::TEST_VAULT_ID.into(),
                    name: None,
                    icon,
                    short_form: crate::VaultTextPatch::Unchanged,
                    color: None,
                },
                RequestCancellation::new(),
            )
            .await
            .unwrap();
        assert_eq!(h.operation().unwrap().request.body, expected.as_bytes());
        assert_eq!(vaults(&h.runtime, &h.account_id), before);
        h.runtime.close().await;
    }
}
