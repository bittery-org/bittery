use super::{operation_fixtures::*, *};
use crate::VaultIconPatch;
use async_trait::async_trait;

fn vaults(runtime: &Runtime, account_id: &AccountId) -> Vec<crate::VaultProjection> {
    let projection = runtime
        .projection(&ObservationRequest::Items {
            account_id: account_id.clone(),
        })
        .unwrap()
        .projection;
    let RuntimeProjection::Items(items) = projection else {
        panic!("expected Items projection");
    };
    items.vaults
}

struct VaultMutationHttp {
    server: Arc<FakeServer>,
    reject: bool,
}
#[async_trait]
impl SerializedHttpExecutor for VaultMutationHttp {
    async fn invoke(&self, request: zeroize::Zeroizing<String>) -> Result<String, RuntimeError> {
        let value: serde_json::Value = serde_json::from_str(&request).unwrap();
        let mutation_kind = value["url"].as_str().and_then(|url| {
            if url.ends_with("/metadata-updates") {
                Some("update_vault")
            } else if url.ends_with("/deletions") {
                Some("delete_vault")
            } else {
                None
            }
        });
        if let Some(kind) = mutation_kind {
            let operation_id = value["headers"]
                .as_array()
                .unwrap()
                .iter()
                .find(|header| header["name"] == "Idempotency-Key")
                .unwrap()["value"]
                .as_str()
                .unwrap();
            let result = if self.reject {
                serde_json::json!({"status":"rejected","code":"vault_access_denied"})
            } else {
                serde_json::json!({"status":"applied","vaultId":crate::test_fixtures::TEST_VAULT_ID})
            };
            let body = serde_json::json!({"operationId":operation_id,"kind":kind,"result":result});
            return Ok(
                serde_json::json!({"type":"completed","status":200,"headers":[],
                "body":serde_json::to_vec(&body).unwrap()})
                .to_string(),
            );
        }
        self.server.invoke(request).await
    }
    fn cancel(&self, dispatch_id: &str) {
        self.server.cancel(dispatch_id);
    }
}

async fn mutation_harness() -> Harness {
    mutation_harness_with_rejection(false).await
}

async fn mutation_harness_with_rejection(reject: bool) -> Harness {
    let mut h = seeded(true).await;
    h.runtime.close().await;
    h.runtime = Runtime::with_test_dispatch_environment(
        h.replica.clone(),
        h.platform.clone(),
        Arc::new(VaultMutationHttp {
            server: h.server.clone(),
            reject,
        }),
        auth_config(),
        h.clock.clone(),
        h.timer.clone(),
    );
    h.runtime.replica.load(&h.account_id).await.unwrap();
    h.runtime.unlock_account(&h.account_id).await.unwrap();
    h
}

#[tokio::test]
async fn rename_outcome_completes_once_and_requests_current_authority_without_optimistic_metadata()
{
    let h = mutation_harness().await;
    let original_vaults = vaults(&h.runtime, &h.account_id);
    let response = h
        .runtime
        .request(
            RuntimeRequest::UpdateVault {
                account_id: h.account_id.clone(),
                vault_id: crate::test_fixtures::TEST_VAULT_ID.into(),
                name: Some("Renamed Vault".into()),
                icon: VaultIconPatch::Unchanged,
            },
            RequestCancellation::new(),
        )
        .await
        .unwrap();
    let RuntimeResponse::VaultUpdateAccepted { operation_id, .. } = response else {
        panic!("expected update acceptance");
    };
    h.runtime
        .dispatch_once_ignoring_lease(&h.account_id, &operation_id)
        .await;
    let projection = h
        .runtime
        .projection(&ObservationRequest::Operations {
            account_id: h.account_id.clone(),
        })
        .unwrap()
        .projection;
    let RuntimeProjection::Operations(operations) = projection else {
        panic!("expected Operations");
    };
    assert_eq!(operations.operations.len(), 1);
    assert_eq!(operations.operations[0].operation_id, operation_id);
    assert_eq!(
        operations.operations[0].resolution,
        crate::OperationResolution::Applied
    );
    let snapshot = h.runtime.replica.snapshot(&h.account_id).unwrap();
    assert!(snapshot.needs_refresh);
    assert_eq!(snapshot.vaults.len(), original_vaults.len());
    assert_ne!(
        snapshot.vaults.values().next().unwrap().name,
        "Renamed Vault"
    );
    h.runtime.close().await;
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
                icon: VaultIconPatch::Unchanged,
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
        (Some(" x ".into()), VaultIconPatch::Unchanged),
        (Some("x".repeat(201)), VaultIconPatch::Unchanged),
        (
            None,
            VaultIconPatch::Set {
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
            icon: VaultIconPatch::Unchanged,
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
            guard: crate::ItemEditGuard::test_fixture(account_id.clone(), &item_id),
            account_id: account_id.clone(),
            item_id: item_id.clone(),
            draft: draft(),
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
                access_mode: crate::ShareAccessMode::Anyone,
                expires_in: crate::ShareExpiration::SevenDays,
                is_one_time_use: false,
                allowed_emails: vec![],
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
        (VaultIconPatch::Unchanged, "{}"),
        (VaultIconPatch::Clear, r#"{"icon":null}"#),
        (
            VaultIconPatch::Set {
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

#[tokio::test]
async fn retained_delete_completes_exact_identity_and_refreshes_without_erasing_other_work() {
    for reject in [false, true] {
        let h = mutation_harness_with_rejection(reject).await;
        let vault_id = crate::test_fixtures::TEST_VAULT_ID.to_owned();
        h.runtime
            .request(
                RuntimeRequest::CreateItem {
                    account_id: h.account_id.clone(),
                    vault_id: vault_id.clone(),
                    draft: draft(),
                },
                RequestCancellation::new(),
            )
            .await
            .unwrap();
        let response = h
            .runtime
            .request(
                RuntimeRequest::DeleteVault {
                    account_id: h.account_id.clone(),
                    vault_id: vault_id.clone(),
                },
                RequestCancellation::new(),
            )
            .await
            .unwrap();
        let RuntimeResponse::VaultDeletionAccepted { operation_id, .. } = response else {
            panic!("expected actual public DeleteVault acceptance");
        };
        let before = h.runtime.replica.snapshot(&h.account_id).unwrap();
        h.runtime
            .dispatch_once_ignoring_lease(&h.account_id, &operation_id)
            .await;
        let after = h.runtime.replica.snapshot(&h.account_id).unwrap();
        let refused = after
            .operation(&operation_id)
            .and_then(|operation| operation.rejected);
        let expected = reject.then_some(crate::replica::RejectionCode::VaultAccessDenied);
        assert_eq!(refused, expected);
        let others = |state: &AccountState| {
            let mut operations = state.operations.clone();
            operations.remove(&operation_id);
            operations
        };
        assert_eq!(others(&after), others(&before));
        assert_eq!(after.items, before.items);
        assert_eq!(after.vaults, before.vaults);
        assert!(after.needs_refresh);
        h.runtime.close().await;
    }
}
