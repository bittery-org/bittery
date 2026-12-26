use super::*;
use crate::protocol::DuplicateSourceGuard;

fn real_credential(credential_byte: u8) -> crate::Passkey {
    let pair = bittery_crypto_core::generate_passkey_keypair().unwrap();
    crate::Passkey {
        credential_id: BASE64.encode([credential_byte; 32]),
        rp_id: "example.test".into(),
        rp_name: "Example".into(),
        user_handle: BASE64.encode(b"user-1"),
        user_name: "alice".into(),
        user_display_name: "Alice".into(),
        private_key: BASE64.encode(pair.private_key),
        public_key: BASE64.encode(&pair.public_key_cose),
        algorithm: -7,
        sign_count: 7,
        transports: vec!["internal".into()],
        created_at: "2026-09-22T00:00:00Z".into(),
        last_used_at: Some("2026-09-23T00:00:00Z".into()),
        status: Some(crate::PasskeyStatus::Active),
        status_reason: None,
        status_updated_at: None,
    }
}

fn seeded_login(passkeys: Vec<crate::Passkey>) -> Arc<RecordingExecutor> {
    let mut source = draft();
    let ItemDraft::Login(login) = &mut source else {
        unreachable!()
    };
    login.passkeys = passkeys;
    login.notes = Some("concurrent private metadata".into());
    RecordingExecutor::seeded_share_item(
        AuthorityItemCategory::Login,
        serde_json::to_value(login).unwrap(),
    )
}

fn duplicate_request(account_id: AccountId, item: &ItemProjection, title: &str) -> RuntimeRequest {
    RuntimeRequest::DuplicateItem {
        account_id,
        source_item_id: item.item_id.clone(),
        source_guard: item.duplicate_source_guard.clone().unwrap(),
        title: title.into(),
    }
}

fn decrypted_overlay(runtime: &Runtime, account_id: &AccountId, item_id: &str) -> ItemDraft {
    let snapshot = runtime.replica().snapshot(account_id).unwrap();
    let is_about_it =
        |operation: &&Arc<OperationRecord>| operation.target.item_id() == Some(item_id);
    let operation = snapshot.operations.values().find(is_about_it).unwrap();
    let overlay = operation.overlay.as_ref().unwrap();
    let plaintext = decrypt_with_aad(
        &EncryptedData {
            ciphertext: overlay.encrypted_data.clone(),
            iv: overlay.encryption_iv.clone(),
            algorithm: overlay.encryption_algorithm.clone(),
        },
        &TEST_VAULT_KEY,
        &AadContext {
            vault_id: operation.vault_id().into(),
            entity_id: item_id.into(),
            entity_type: "item".into(),
            version: overlay.encryption_version as u64,
            user_id: USER.into(),
        },
    )
    .unwrap();
    item_content::decode_item_plaintext(&plaintext, &overlay.category).unwrap()
}

#[tokio::test]
async fn duplicate_keeps_real_credential_and_all_categories_in_same_vault() {
    let credential = real_credential(51);
    let mut login = draft();
    let ItemDraft::Login(data) = &mut login else {
        unreachable!()
    };
    data.passkeys.push(credential.clone());
    let cases = [
        (
            AuthorityItemCategory::Login,
            serde_json::to_value(data).unwrap(),
        ),
        (
            AuthorityItemCategory::SecureNote,
            serde_json::json!({"title":"Source","note":"private note","notes":"extra","tags":["tag"]}),
        ),
        (
            AuthorityItemCategory::CreditCard,
            serde_json::json!({"title":"Source","cardholderName":"Holder","cardNumber":"4111111111111111","cvv":"123","tags":["tag"]}),
        ),
        (
            AuthorityItemCategory::Identity,
            serde_json::json!({"title":"Source","firstName":"Ada","addresses":[{"id":"a","street":"Main","city":"X","state":"Y","zip":"123","country":"Z"}]}),
        ),
        (
            AuthorityItemCategory::Totp,
            serde_json::json!({"title":"Source","totpSecret":"secret","linkedItemId":"other-item","tags":["tag"]}),
        ),
    ];
    for (category, plaintext) in cases {
        let executor = RecordingExecutor::seeded_share_item(category.clone(), plaintext.clone());
        let (runtime, account_id) = unlocked_runtime(executor).await;
        let selection = visible(&runtime, &account_id).items.remove(0);
        let source_guard = selection.duplicate_source_guard.clone().unwrap();
        assert!(matches!(
            source_guard.source,
            DuplicateSourceGuard::Authoritative { item_version: 1 }
        ));
        let (_, new_id, _) = accepted(
            runtime
                .request(
                    duplicate_request(account_id.clone(), &selection, "Source copy"),
                    RequestCancellation::new(),
                )
                .await
                .unwrap(),
        );
        assert_ne!(new_id, "item-existing");
        let snapshot = runtime.replica().snapshot(&account_id).unwrap();
        let operation = snapshot
            .operations
            .values()
            .find(|operation| operation.target.item_id() == Some(new_id.as_str()))
            .unwrap();
        assert_eq!(operation.kind, OperationKind::CreateItem);
        assert_eq!(operation.target.vault_id(), TEST_VAULT_ID);
        let overlay = operation.overlay.as_ref().unwrap();
        assert!(overlay.attachments.is_empty());
        assert!(overlay.deleted_at.is_none());
        let duplicated = decrypted_overlay(&runtime, &account_id, &new_id);
        let mut expected = plaintext.clone();
        expected["title"] = serde_json::json!("Source copy");
        assert!(
            serde_json::to_value(&duplicated).unwrap()["data"] == expected,
            "Duplicate changed private Item data for {category:?}"
        );
        if let ItemDraft::Login(duplicated_login) = duplicated {
            assert!(duplicated_login.passkeys == vec![credential.clone()]);
            let key = BASE64
                .decode(&duplicated_login.passkeys[0].private_key)
                .unwrap();
            assert!(!bittery_crypto_core::sign_passkey_assertion(
                &key,
                &credential.rp_id,
                &[3u8; 32],
                8
            )
            .unwrap()
            .signature_der
            .is_empty());
        }
    }
}

#[tokio::test]
async fn duplicate_uses_exact_readable_overlay_owner_and_refuses_stale_source() {
    let credential = real_credential(52);
    let executor = seeded_login(vec![credential.clone()]);
    let (runtime, account_id) = unlocked_runtime(executor.clone()).await;
    let original = visible(&runtime, &account_id).items.remove(0);
    let stale_authoritative = duplicate_request(account_id.clone(), &original, "Old copy");
    let mut edited = draft();
    let ItemDraft::Login(edited_login) = &mut edited else {
        unreachable!()
    };
    edited_login.title = "New source title".into();
    runtime
        .request(
            RuntimeRequest::UpdateItem {
                account_id: account_id.clone(),
                item_id: "item-existing".into(),
                guard: original.edit_guard.clone().unwrap(),
                draft: edited,
                removed_passkeys: Vec::new(),
                target_vault_id: None,
            },
            RequestCancellation::new(),
        )
        .await
        .unwrap();
    let pending = visible(&runtime, &account_id).items.remove(0);
    assert_eq!(pending.status, ItemProjectionStatus::Pending);
    let pending_guard = pending.duplicate_source_guard.clone().unwrap();
    assert!(matches!(
        &pending_guard.source,
        DuplicateSourceGuard::AcceptedOverlay { .. }
    ));
    let before = runtime.replica().snapshot(&account_id).unwrap();
    assert!(runtime
        .request(stale_authoritative, RequestCancellation::new())
        .await
        .is_err());
    assert_eq!(runtime.replica().snapshot(&account_id).unwrap(), before);

    let (_, new_id, _) = accepted(
        runtime
            .request(
                duplicate_request(account_id.clone(), &pending, "Pending copy"),
                RequestCancellation::new(),
            )
            .await
            .unwrap(),
    );
    let ItemDraft::Login(copy) = decrypted_overlay(&runtime, &account_id, &new_id) else {
        unreachable!()
    };
    assert_eq!(copy.title, "Pending copy");
    assert!(copy.passkeys == vec![credential]);

    // Something else that changed meanwhile, such as the copy, does not matter.
    accepted(
        runtime
            .request(
                duplicate_request(account_id.clone(), &pending, "Another copy"),
                RequestCancellation::new(),
            )
            .await
            .unwrap(),
    );
}

#[tokio::test]
async fn duplicate_reads_a_failed_overlay_without_inventing_confirmed_authority() {
    let credential = real_credential(53);
    let executor = seeded_login(vec![credential.clone()]);
    let (runtime, account_id) = unlocked_runtime(executor).await;
    let original = visible(&runtime, &account_id).items.remove(0);
    let mut edited = draft();
    let ItemDraft::Login(edited_login) = &mut edited else {
        unreachable!()
    };
    edited_login.title = "Failed local title".into();
    let (operation_id, _, _) = accepted(
        runtime
            .request(
                RuntimeRequest::UpdateItem {
                    account_id: account_id.clone(),
                    item_id: "item-existing".into(),
                    guard: original.edit_guard.clone().unwrap(),
                    draft: edited,
                    removed_passkeys: Vec::new(),
                    target_vault_id: None,
                },
                RequestCancellation::new(),
            )
            .await
            .unwrap(),
    );
    runtime.edit_account(&account_id, |state| {
        state.change_waiting(&operation_id, |operation| {
            operation.rejected = Some(crate::replica::RejectionCode::VaultKeySuperseded);
        })
    });
    let failed = visible(&runtime, &account_id).items.remove(0);
    assert_eq!(failed.status, ItemProjectionStatus::Failed);
    assert!(failed.edit_guard.is_none());
    assert!(matches!(
        failed.duplicate_source_guard.as_ref().unwrap().source,
        DuplicateSourceGuard::AcceptedOverlay { .. }
    ));
    let mut foreign_owner = duplicate_request(account_id.clone(), &failed, "Wrong");
    if let RuntimeRequest::DuplicateItem { source_guard, .. } = &mut foreign_owner {
        source_guard.source = DuplicateSourceGuard::AcceptedOverlay {
            operation_id: "other-operation".into(),
        };
    }
    assert!(runtime
        .request(foreign_owner, RequestCancellation::new())
        .await
        .is_err());
    let (_, new_id, _) = accepted(
        runtime
            .request(
                duplicate_request(account_id.clone(), &failed, "Failed copy"),
                RequestCancellation::new(),
            )
            .await
            .unwrap(),
    );
    let ItemDraft::Login(copy) = decrypted_overlay(&runtime, &account_id, &new_id) else {
        unreachable!()
    };
    assert_eq!(copy.title, "Failed copy");
    assert!(copy.passkeys == vec![credential]);
}

#[tokio::test]
async fn duplicate_accepts_readable_trashed_source_and_refuses_wrong_guard_scope() {
    let executor = RecordingExecutor::seeded_category_item(
        AuthorityItemCategory::SecureNote,
        serde_json::json!({"title":"Deleted","note":"preserve"}),
        true,
    );
    let (runtime, account_id) = unlocked_runtime(executor).await;
    let selection = visible(&runtime, &account_id).items.remove(0);
    assert!(selection.deleted_at.is_some());
    let guard = selection.duplicate_source_guard.clone().unwrap();
    let mut wrong_account = guard.clone();
    wrong_account.account_id = "other-account".into();
    let mut wrong_incarnation = guard.clone();
    wrong_incarnation.incarnation_id = "other-incarnation".into();
    let mut wrong_epoch = guard.clone();
    wrong_epoch.lock_epoch += 1;
    let mut wrong_item = guard.clone();
    wrong_item.source_item_id = "other-item".into();
    let mut wrong_vault = guard.clone();
    wrong_vault.vault_id = "vault-2".into();
    let mut wrong_version = guard.clone();
    let DuplicateSourceGuard::Authoritative { item_version } = &mut wrong_version.source else {
        unreachable!()
    };
    *item_version += 1;
    for changed in [
        wrong_account,
        wrong_incarnation,
        wrong_epoch,
        wrong_item,
        wrong_vault,
        wrong_version,
    ] {
        let mut request = duplicate_request(account_id.clone(), &selection, "Wrong");
        let RuntimeRequest::DuplicateItem { source_guard, .. } = &mut request else {
            unreachable!()
        };
        *source_guard = changed;
        let before = runtime.replica().snapshot(&account_id).unwrap();
        assert!(runtime
            .request(request, RequestCancellation::new())
            .await
            .is_err());
        assert_eq!(runtime.replica().snapshot(&account_id).unwrap(), before);
    }
    let mut wrong_request_item = duplicate_request(account_id.clone(), &selection, "Wrong");
    let RuntimeRequest::DuplicateItem { source_item_id, .. } = &mut wrong_request_item else {
        unreachable!()
    };
    *source_item_id = "other-item".into();
    assert!(runtime
        .request(wrong_request_item, RequestCancellation::new())
        .await
        .is_err());
    let (_, new_id, _) = accepted(
        runtime
            .request(
                duplicate_request(account_id.clone(), &selection, "Copy"),
                RequestCancellation::new(),
            )
            .await
            .unwrap(),
    );
    let copy = decrypted_overlay(&runtime, &account_id, &new_id);
    assert_eq!(copy.title(), "Copy");
    let shown = visible(&runtime, &account_id).items;
    let copy = shown.iter().find(|item| item.item_id == new_id).unwrap();
    assert!(copy.deleted_at.is_none());
}
