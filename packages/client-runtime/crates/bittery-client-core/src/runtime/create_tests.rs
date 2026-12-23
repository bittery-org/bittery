//! Accepted changes of Items: the exact bytes that are kept and sent, the encrypted overlay, and no
//! plaintext or credential in anything that is stored.

use super::*;
use crate::{
    http_transport::{HttpHeader, HttpMethod, SerializedHttpExecutor},
    protocol::Incarnation,
    replica::{
        AuthorityAttachmentRecord, AuthorityItemCategory, AuthorityItemRecord,
        AuthorityVaultRecord, AuthorityVaultRole, AuthorityVaultType, InMemoryReplica, ItemOverlay,
        OperationKind, OperationRecord, ReplicaPersistence, ReplicaPersistenceRequest,
        SerializedReplicaExecutor,
    },
    server_contract::{CreateItemBody, ItemCategory},
    test_fixtures::{personal_vault, TEST_MASTER_UNLOCK_KEY, TEST_VAULT_ID, TEST_VAULT_KEY},
    CustomField, CustomFieldKind, ItemDraft, LoginItemData,
};
use async_trait::async_trait;
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use bittery_crypto_core::{decrypt_with_aad, encrypt_with_aad, AadContext, EncryptedData};
use create::create_item_path;
use serde::Serialize;
use std::sync::atomic::AtomicBool;

#[path = "private_item_commands_tests.rs"]
mod private_item_commands_tests;

const ACCOUNT: &str = "account-1";
const USER: &str = "user-1";
const INCARNATION: &str = "incarnation-1";

/// Records every serialized persistence request so a test can search the durable plan itself.
struct RecordingExecutor {
    state: InMemoryReplica,
    requests: Mutex<Vec<String>>,
    fail_commits: AtomicBool,
    fence_before_commit: AtomicBool,
    cancel_after_commit: Mutex<Option<RequestCancellation>>,
}

pub(super) struct UnusedHttp;

#[async_trait]
impl SerializedHttpExecutor for UnusedHttp {
    async fn invoke(
        &self,
        _request_json: zeroize::Zeroizing<String>,
    ) -> Result<String, RuntimeError> {
        panic!("Share durable acceptance must not invoke HTTP")
    }

    fn cancel(&self, _dispatch_id: &str) {}
}

impl RecordingExecutor {
    fn seeded() -> Arc<Self> {
        Self::seeded_vault(personal_vault(TEST_VAULT_ID, USER))
    }

    fn seeded_vault(vault: AuthorityVaultRecord) -> Arc<Self> {
        Self::holding(vec![vault], Vec::new())
    }

    fn holding(vaults: Vec<AuthorityVaultRecord>, items: Vec<AuthorityItemRecord>) -> Arc<Self> {
        let state = InMemoryReplica::default();
        let account_id = AccountId::from(ACCOUNT);
        state
            .install(
                account_id.clone(),
                USER.to_owned(),
                Incarnation::from(INCARNATION),
            )
            .unwrap();
        state.seed_cache(&account_id, vaults, items);
        Arc::new(Self {
            state,
            requests: Mutex::new(Vec::new()),
            fail_commits: AtomicBool::new(false),
            fence_before_commit: AtomicBool::new(false),
            cancel_after_commit: Mutex::new(None),
        })
    }

    fn seeded_with_item(deleted: bool) -> Arc<Self> {
        Self::seeded_item(deleted, true)
    }

    fn seeded_attachment_free_item(deleted: bool) -> Arc<Self> {
        Self::seeded_item(deleted, false)
    }

    fn seeded_share_item(
        category: AuthorityItemCategory,
        plaintext: serde_json::Value,
    ) -> Arc<Self> {
        Self::seeded_category_item(category, plaintext, false)
    }

    fn seeded_category_item(
        category: AuthorityItemCategory,
        plaintext: serde_json::Value,
        deleted: bool,
    ) -> Arc<Self> {
        let sealed = encrypt_with_aad(
            &serde_json::to_string(&plaintext).unwrap(),
            &TEST_VAULT_KEY,
            &AadContext {
                vault_id: TEST_VAULT_ID.into(),
                entity_id: "item-existing".into(),
                entity_type: "item".into(),
                version: 1,
                user_id: USER.into(),
            },
        )
        .unwrap();
        Self::holding(
            vec![
                personal_vault(TEST_VAULT_ID, USER),
                personal_vault("vault-2", USER),
            ],
            vec![AuthorityItemRecord {
                id: "item-existing".into(),
                vault_id: TEST_VAULT_ID.into(),
                category,
                favorite: true,
                encrypted_data: sealed.ciphertext,
                encryption_iv: sealed.iv,
                encryption_algorithm: sealed.algorithm,
                version: 1,
                encryption_version: 1,
                encrypted_by_user_id: USER.into(),
                last_modified_by: USER.into(),
                created_at: "2026-08-23T00:00:00Z".into(),
                updated_at: "2026-08-23T00:00:00Z".into(),
                deleted_at: deleted.then(|| "2026-08-24T00:00:00Z".into()),
                attachments: Vec::new(),
            }],
        )
    }

    fn seeded_item(deleted: bool, with_attachment: bool) -> Arc<Self> {
        Self::seeded_item_with_attachments(
            deleted,
            with_attachment.then(attachment).into_iter().collect(),
        )
    }

    fn seeded_item_with_attachments(
        deleted: bool,
        attachments: Vec<AuthorityAttachmentRecord>,
    ) -> Arc<Self> {
        let sealed = encrypt_with_aad(
            &create::item_plaintext(&draft()).unwrap(),
            &TEST_VAULT_KEY,
            &AadContext {
                vault_id: TEST_VAULT_ID.into(),
                entity_id: "item-existing".into(),
                entity_type: "item".into(),
                version: 1,
                user_id: USER.into(),
            },
        )
        .unwrap();
        Self::holding(
            vec![
                personal_vault(TEST_VAULT_ID, USER),
                personal_vault("vault-2", USER),
            ],
            vec![AuthorityItemRecord {
                id: "item-existing".into(),
                vault_id: TEST_VAULT_ID.into(),
                category: AuthorityItemCategory::Login,
                favorite: false,
                encrypted_data: sealed.ciphertext,
                encryption_iv: sealed.iv,
                encryption_algorithm: sealed.algorithm,
                version: 1,
                encryption_version: 1,
                encrypted_by_user_id: USER.into(),
                last_modified_by: USER.into(),
                created_at: "2026-08-23T00:00:00Z".into(),
                updated_at: "2026-08-23T00:00:00Z".into(),
                deleted_at: deleted.then(|| "2026-08-24T00:00:00Z".into()),
                attachments,
            }],
        )
    }

    fn recorded(&self) -> Vec<String> {
        self.requests.lock().unwrap().clone()
    }
}

pub(super) fn create_vault_restart_executor() -> Arc<dyn SerializedReplicaExecutor> {
    RecordingExecutor::seeded()
}

pub(super) fn create_vault_fenced_executor() -> Arc<dyn SerializedReplicaExecutor> {
    let executor = RecordingExecutor::seeded();
    executor.fence_before_commit.store(true, Ordering::SeqCst);
    executor
}

#[async_trait]
impl SerializedReplicaExecutor for RecordingExecutor {
    async fn invoke(&self, request_json: String) -> Result<String, RuntimeError> {
        self.requests.lock().unwrap().push(request_json.clone());
        let request: ReplicaPersistenceRequest = serde_json::from_str(&request_json).unwrap();
        let is_commit = matches!(request, ReplicaPersistenceRequest::Commit { .. });
        if matches!(request, ReplicaPersistenceRequest::Commit { .. })
            && self.fail_commits.load(Ordering::SeqCst)
        {
            return Err(RuntimeError::new(
                RuntimeErrorCode::InvariantViolation,
                "injected commit failure",
            ));
        }
        if is_commit && self.fence_before_commit.swap(false, Ordering::SeqCst) {
            self.state
                .edit(&AccountId::from(ACCOUNT), |state| state.lock_epoch += 1);
        }
        let response = self.state.invoke(request).await?;
        if is_commit {
            if let Some(cancellation) = self.cancel_after_commit.lock().unwrap().take() {
                cancellation.cancel();
            }
        }
        Ok(serde_json::to_string(&response).unwrap())
    }
}

/// What an Item looks like to the person while its change waits.
fn pending_overlay(state: &AccountState, item_id: &str) -> ItemOverlay {
    let operation = state.waiting_change_of(item_id).unwrap();
    operation.overlay.clone().unwrap()
}

async fn unlocked_runtime(executor: Arc<RecordingExecutor>) -> (Arc<Runtime>, AccountId) {
    let runtime = Runtime::with_serialized_replica_executor(executor);
    let account_id = AccountId::from(ACCOUNT);
    runtime.replica().load(&account_id).await.unwrap().unwrap();
    runtime.unlock_account(&account_id).await.unwrap();
    (runtime, account_id)
}

const TITLE: &str = "Zzz-Bank-Title-Marker";
const USERNAME: &str = "Zzz-Username-Marker";
const PASSWORD: &str = "Zzz-Password-Marker";
const NOTES: &str = "Zzz-Notes-Marker";
const FIELD_VALUE: &str = "Zzz-Custom-Field-Marker";
const TAG: &str = "Zzz-Tag-Marker";
const ATTACHMENT_NAME: &str = "Zzz-Attachment-Name.txt";
const ATTACHMENT_CONTENT_TYPE: &str = "text/x-z-marker";

fn attachment() -> AuthorityAttachmentRecord {
    attachment_named("attachment-1")
}

fn attachment_named(attachment_id: &str) -> AuthorityAttachmentRecord {
    let attachment_key = [13u8; 32];
    let context = |entity_type: &str| AadContext {
        vault_id: TEST_VAULT_ID.into(),
        entity_id: attachment_id.into(),
        entity_type: entity_type.into(),
        version: 1,
        user_id: USER.into(),
    };
    let wrapped_key = encrypt_with_aad(
        &BASE64.encode(attachment_key),
        &TEST_VAULT_KEY,
        &context("attachment_key"),
    )
    .unwrap();
    let encrypted_name = encrypt_with_aad(
        ATTACHMENT_NAME,
        &attachment_key,
        &context("attachment_name"),
    )
    .unwrap();
    let encrypted_content_type = encrypt_with_aad(
        ATTACHMENT_CONTENT_TYPE,
        &attachment_key,
        &context("attachment_content_type"),
    )
    .unwrap();
    AuthorityAttachmentRecord {
        id: attachment_id.into(),
        item_id: "item-existing".into(),
        vault_id: TEST_VAULT_ID.into(),
        blob_vault_id: TEST_VAULT_ID.into(),
        storage_key: "attachments/item-existing/file.enc".into(),
        encrypted_name: encrypted_name.ciphertext,
        encryption_iv: encrypted_name.iv,
        encryption_algorithm: encrypted_name.algorithm,
        encrypted_attachment_key: wrapped_key.ciphertext,
        attachment_key_iv: wrapped_key.iv,
        attachment_key_algorithm: wrapped_key.algorithm,
        encrypted_content_type: encrypted_content_type.ciphertext,
        encrypted_content_type_iv: encrypted_content_type.iv,
        envelope_version: 1,
        file_size: 42,
        uploaded_by: USER.into(),
        created_at: "2026-08-23T00:00:00Z".into(),
    }
}

fn draft() -> ItemDraft {
    ItemDraft::Login(LoginItemData {
        title: TITLE.into(),
        url: Some("https://example.test".into()),
        urls: vec!["https://second.example.test".into()],
        username: Some(USERNAME.into()),
        password: Some(PASSWORD.into()),
        password_history: Vec::new(),
        passkeys: Vec::new(),
        notes: Some(NOTES.into()),
        note: None,
        custom_fields: vec![CustomField {
            id: "field-1".into(),
            label: "Recovery".into(),
            value: FIELD_VALUE.into(),
            field_type: CustomFieldKind::Password,
        }],
        tags: vec![TAG.into()],
        totp_secret: None,
        totp_issuer: None,
        totp_account_name: None,
        totp_algorithm: None,
        totp_digits: None,
        totp_period: None,
    })
}

#[tokio::test]
async fn ordinary_login_edit_keeps_real_es256_credential_private_and_signable() {
    let pair = bittery_crypto_core::generate_passkey_keypair().unwrap();
    let mut stored = draft();
    let ItemDraft::Login(login) = &mut stored else {
        unreachable!()
    };
    login.passkeys.push(crate::Passkey {
        credential_id: BASE64.encode([42u8; 32]),
        rp_id: "example.test".into(),
        rp_name: "Example".into(),
        user_handle: BASE64.encode(b"user-1"),
        user_name: "alice".into(),
        user_display_name: "Alice".into(),
        private_key: BASE64.encode(pair.private_key),
        public_key: BASE64.encode(&pair.public_key_cose),
        algorithm: -7,
        sign_count: 5,
        transports: vec!["internal".into()],
        created_at: "2026-09-22T00:00:00Z".into(),
        last_used_at: None,
        status: Some(crate::PasskeyStatus::Active),
        status_reason: None,
        status_updated_at: None,
    });
    let ItemDraft::Login(stored_login) = &stored else {
        unreachable!()
    };
    let original = stored_login.passkeys[0].clone();
    let executor = RecordingExecutor::seeded_share_item(
        AuthorityItemCategory::Login,
        serde_json::to_value(stored_login).unwrap(),
    );
    let (runtime, account_id) = unlocked_runtime(executor).await;
    let before = visible(&runtime, &account_id);
    let public = serde_json::to_string(&before.items[0]).unwrap();
    assert!(!public.contains("privateKey"));
    assert!(!public.contains(&original.private_key));
    let mut edited = draft();
    let ItemDraft::Login(login) = &mut edited else {
        unreachable!()
    };
    login.title = "New title".into();
    runtime
        .request(
            RuntimeRequest::UpdateItem {
                guard: crate::ItemEditGuard::test_fixture(account_id.clone(), "item-existing"),
                account_id: account_id.clone(),
                item_id: "item-existing".into(),
                draft: edited,
            },
            RequestCancellation::new(),
        )
        .await
        .unwrap();
    let snapshot = runtime.replica().snapshot(&account_id).unwrap();
    let overlay = pending_overlay(&snapshot, "item-existing");
    let plaintext = decrypt_with_aad(
        &EncryptedData {
            ciphertext: overlay.encrypted_data.clone(),
            iv: overlay.encryption_iv.clone(),
            algorithm: overlay.encryption_algorithm.clone(),
        },
        &TEST_VAULT_KEY,
        &AadContext {
            vault_id: TEST_VAULT_ID.into(),
            entity_id: "item-existing".into(),
            entity_type: "item".into(),
            version: overlay.encryption_version as u64,
            user_id: USER.into(),
        },
    )
    .unwrap();
    let updated: LoginItemData = serde_json::from_str(&plaintext).unwrap();
    assert_eq!(updated.title, "New title");
    assert!(
        updated.passkeys == vec![original.clone()],
        "stored credential changed"
    );
    let key = BASE64.decode(&updated.passkeys[0].private_key).unwrap();
    let signature = bittery_crypto_core::sign_passkey_assertion(
        &key,
        &updated.passkeys[0].rp_id,
        &[23u8; 32],
        6,
    )
    .unwrap();
    assert!(!signature.signature_der.is_empty());
    let export = runtime
        .projection(&ObservationRequest::VaultExport {
            account_id: account_id.clone(),
            vault_ids: vec![TEST_VAULT_ID.into()],
        })
        .unwrap();
    let RuntimeProjection::VaultExport(export) = export.projection else {
        unreachable!()
    };
    let ItemDraft::Login(exported) = &export.items[0].data else {
        unreachable!()
    };
    assert!(exported.passkeys == vec![original]);
    assert!(serde_json::to_string(&export)
        .unwrap()
        .contains("privateKey"));

    // Import is the explicit private transfer: its frozen encrypted request must carry the
    // credential that ordinary read/edit projections could never supply.
    let import = runtime
        .request(
            RuntimeRequest::ImportItems {
                account_id: account_id.clone(),
                vault_id: TEST_VAULT_ID.into(),
                items: vec![crate::ImportItemDraft {
                    draft: export.items[0].data.clone(),
                    favorite: export.items[0].favorite,
                }],
            },
            RequestCancellation::new(),
        )
        .await
        .unwrap();
    let RuntimeResponse::ImportBatchAccepted {
        operation_id,
        item_ids,
        ..
    } = import
    else {
        unreachable!()
    };
    let snapshot = runtime.replica().snapshot(&account_id).unwrap();
    let operation = snapshot
        .operations
        .values()
        .find(|candidate| candidate.operation_id == operation_id)
        .unwrap();
    let imported = &operation.imported().unwrap().items[0];
    assert_eq!(imported.item_id, item_ids[0]);
    let plaintext = decrypt_with_aad(
        &EncryptedData {
            ciphertext: imported.encrypted_data.clone(),
            iv: imported.encryption_iv.clone(),
            algorithm: imported.encryption_algorithm.clone(),
        },
        &TEST_VAULT_KEY,
        &AadContext {
            vault_id: TEST_VAULT_ID.into(),
            entity_id: imported.item_id.clone(),
            entity_type: "item".into(),
            version: 1,
            user_id: USER.into(),
        },
    )
    .unwrap();
    let reimported: LoginItemData = serde_json::from_str(&plaintext).unwrap();
    assert!(reimported.passkeys == exported.passkeys);
    let key = BASE64.decode(&reimported.passkeys[0].private_key).unwrap();
    let signature = bittery_crypto_core::sign_passkey_assertion(
        &key,
        &reimported.passkeys[0].rp_id,
        &[31u8; 32],
        7,
    )
    .unwrap();
    assert!(!signature.signature_der.is_empty());
}

#[test]
fn ordinary_item_requests_reject_injected_private_credentials() {
    for request_type in ["createItem", "updateItem"] {
        let mut value = serde_json::json!({
            "type": request_type, "accountId": ACCOUNT,
            "draft": {"category":"login", "data": {"title": "Forged"}}
        });
        if request_type == "updateItem" {
            value["itemId"] = serde_json::json!("item-existing");
            value["guard"] = serde_json::to_value(crate::ItemEditGuard::test_fixture(
                AccountId::from(ACCOUNT),
                "item-existing",
            ))
            .unwrap();
        } else {
            value["vaultId"] = serde_json::json!(TEST_VAULT_ID);
        }
        assert!(serde_json::from_value::<RuntimeRequest>(value.clone()).is_ok());
        value["draft"]["data"]["passkeys"] = serde_json::json!([{"privateKey":"forged"}]);
        assert!(
            serde_json::from_value::<RuntimeRequest>(value).is_err(),
            "{request_type} accepted injected credentials"
        );
    }
}

#[tokio::test]
async fn ordinary_item_guard_rejects_stale_and_foreign_authority_before_acceptance() {
    let executor = RecordingExecutor::seeded_attachment_free_item(false);
    let (runtime, account_id) = unlocked_runtime(executor).await;
    let guard = visible(&runtime, &account_id).items[0]
        .edit_guard
        .clone()
        .unwrap();
    for changed in [
        {
            let mut value = guard.clone();
            value.item_version += 1;
            value
        },
        {
            let mut value = guard.clone();
            value.account_id = "other-account".into();
            value
        },
        {
            let mut value = guard.clone();
            value.incarnation = "other-incarnation".into();
            value
        },
        {
            let mut value = guard.clone();
            value.item_id = "other-item".into();
            value
        },
        {
            let mut value = guard.clone();
            value.vault_id = "other-vault".into();
            value
        },
        {
            let mut value = guard.clone();
            value.lock_epoch += 1;
            value
        },
    ] {
        let error = runtime
            .request(
                RuntimeRequest::UpdateItem {
                    account_id: account_id.clone(),
                    item_id: "item-existing".into(),
                    guard: changed,
                    draft: draft(),
                },
                RequestCancellation::new(),
            )
            .await
            .unwrap_err();
        assert_eq!(error.code, RuntimeErrorCode::InvariantViolation);
        assert!(runtime
            .replica()
            .snapshot(&account_id)
            .unwrap()
            .operations
            .is_empty());
    }
}

fn plaintext_markers() -> [&'static str; 6] {
    [TITLE, USERNAME, PASSWORD, NOTES, FIELD_VALUE, TAG]
}

fn create(account_id: &AccountId, vault_id: &str) -> RuntimeRequest {
    RuntimeRequest::CreateItem {
        account_id: account_id.clone(),
        vault_id: vault_id.to_owned(),
        draft: draft(),
    }
}

fn accepted(response: RuntimeResponse) -> (String, String, u64) {
    match response {
        RuntimeResponse::Accepted {
            operation_id,
            item_id,
            replica_revision,
        } => (operation_id, item_id, replica_revision),
        other => panic!("expected Accepted, got {other:?}"),
    }
}

#[test]
fn share_plaintext_owner_recursively_wipes_nested_json_before_release() {
    let mut owner = create::ZeroizingJsonValue::new(serde_json::json!({
        "secret-key": ["secret-value", { "nested-key": "nested-value" }]
    }));

    assert_eq!(owner.wipe_now_for_test(), vec![0, 0, 0, 0]);
    assert!(owner.as_value().is_null());
}

/// Opens ciphertext exactly the way the Bootstrap read path opens authoritative Items.
fn open_item(data: EncryptedData, vault_id: &str, item_id: &str) -> String {
    open_item_with_key(data, vault_id, item_id, &TEST_VAULT_KEY)
}

fn open_item_with_key(
    data: EncryptedData,
    vault_id: &str,
    item_id: &str,
    key: &[u8; 32],
) -> String {
    decrypt_with_aad(
        &data,
        key,
        &AadContext {
            vault_id: vault_id.to_owned(),
            entity_id: item_id.to_owned(),
            entity_type: "item".into(),
            version: 1,
            user_id: USER.to_owned(),
        },
    )
    .expect("the overlay opens under the existing Item AAD")
}

#[tokio::test]
async fn accepted_create_seals_the_draft_under_the_existing_item_aad() {
    let executor = RecordingExecutor::seeded();
    let (runtime, account_id) = unlocked_runtime(executor.clone()).await;

    let (operation_id, item_id, replica_revision) = accepted(
        runtime
            .request(
                create(&account_id, TEST_VAULT_ID),
                RequestCancellation::new(),
            )
            .await
            .unwrap(),
    );

    let snapshot = runtime.replica().snapshot(&account_id).unwrap();
    assert_eq!(snapshot.revision, replica_revision);
    assert_eq!(snapshot.operations.len(), 1);

    let operation = snapshot.operations.values().next().unwrap();
    assert_eq!(operation.operation_id, operation_id);
    assert_eq!(operation.kind, OperationKind::CreateItem);
    // One canonical Item ID binds the response, the route, the overlay, and the AAD. There is no
    // temporary identity anywhere in this path.
    assert_eq!(operation.target.item_id(), Some(item_id.as_str()));
    assert_eq!(operation.vault_id(), TEST_VAULT_ID);
    assert_eq!(
        operation.request.path,
        create_item_path(TEST_VAULT_ID, &item_id)
    );
    assert_eq!(operation.request.method, HttpMethod::Put);

    let body: CreateItemBody = serde_json::from_slice(&operation.request.body).unwrap();
    assert!(matches!(body.category, ItemCategory::Login));

    let overlay = pending_overlay(&snapshot, &item_id);
    assert_eq!(overlay.encrypted_by_user_id, USER);
    assert_eq!(overlay.encryption_version, 1);
    // The overlay and the request carry one ciphertext, so what the Server stores is what the
    // Device already reads.
    assert_eq!(overlay.encrypted_data, body.encrypted_data);
    assert_eq!(overlay.encryption_iv, body.encryption_iv);
    assert_eq!(overlay.encryption_algorithm, body.encryption_algorithm);

    let opened = open_item(
        EncryptedData {
            ciphertext: overlay.encrypted_data.clone(),
            iv: overlay.encryption_iv.clone(),
            algorithm: overlay.encryption_algorithm.clone(),
        },
        TEST_VAULT_ID,
        &item_id,
    );
    assert_eq!(opened, create::item_plaintext(&draft()).unwrap());

    // The AAD is bound to this exact Item, so the same ciphertext under another Item ID fails.
    assert!(decrypt_with_aad(
        &EncryptedData {
            ciphertext: overlay.encrypted_data.clone(),
            iv: overlay.encryption_iv.clone(),
            algorithm: overlay.encryption_algorithm.clone(),
        },
        &TEST_VAULT_KEY,
        &AadContext {
            vault_id: TEST_VAULT_ID.into(),
            entity_id: "another-item".into(),
            entity_type: "item".into(),
            version: 1,
            user_id: USER.into(),
        },
    )
    .is_err());

    let projection = match runtime
        .projection(&ObservationRequest::Items {
            account_id: account_id.clone(),
        })
        .unwrap()
        .projection
    {
        RuntimeProjection::Items(items) => items,
        other => panic!("expected an Items projection, got {other:?}"),
    };
    assert_eq!(projection.items.len(), 1);
    assert_eq!(projection.items[0].item_id, item_id);
    assert_eq!(projection.items[0].status, ItemProjectionStatus::Pending);
    assert_eq!(projection.items[0].data.title(), TITLE);
}

pub(super) fn item_category_cases() -> Vec<(ItemDraft, ItemCategory, AuthorityItemCategory)> {
    use crate::{AuthenticatorItemData, CreditCardItemData, IdentityItemData, SecureNoteItemData};
    vec![
        (draft(), ItemCategory::Login, AuthorityItemCategory::Login),
        (
            ItemDraft::SecureNote(SecureNoteItemData {
                title: "Note".into(),
                note: "Body".into(),
                notes: Some("Provider notes".into()),
                custom_fields: vec![],
                tags: vec!["tag".into()],
            }),
            ItemCategory::SecureNote,
            AuthorityItemCategory::SecureNote,
        ),
        (
            ItemDraft::CreditCard(CreditCardItemData {
                title: "Card".into(),
                cardholder_name: Some("Holder".into()),
                card_number: Some("4111".into()),
                cvv: Some("123".into()),
                expiry_date: Some("12/30".into()),
                billing_address: Some("Address".into()),
                notes: Some("Notes".into()),
                custom_fields: vec![],
                totp_secret: Some("card-totp".into()),
                totp_issuer: Some("Issuer".into()),
                totp_account_name: Some("Card".into()),
                totp_algorithm: Some(crate::TotpAlgorithm::Sha1),
                totp_digits: Some(crate::TotpDigits::Six),
                totp_period: Some(30),
                tags: vec!["tag".into()],
            }),
            ItemCategory::CreditCard,
            AuthorityItemCategory::CreditCard,
        ),
        (
            ItemDraft::Identity(IdentityItemData {
                title: "Identity".into(),
                first_name: Some("First".into()),
                middle_name: None,
                last_name: Some("Last".into()),
                email: Some("id@example.test".into()),
                addresses: vec![],
                phone_numbers: vec![],
                ssn: Some("ssn".into()),
                passport_number: None,
                drivers_license: None,
                date_of_birth: None,
                notes: Some("Notes".into()),
                custom_fields: vec![],
                totp_secret: Some("identity-totp".into()),
                totp_issuer: Some("Issuer".into()),
                totp_account_name: Some("Identity".into()),
                totp_algorithm: Some(crate::TotpAlgorithm::Sha256),
                totp_digits: Some(crate::TotpDigits::Eight),
                totp_period: Some(60),
                tags: vec!["tag".into()],
            }),
            ItemCategory::Identity,
            AuthorityItemCategory::Identity,
        ),
        (
            ItemDraft::Authenticator(AuthenticatorItemData {
                title: "Authenticator".into(),
                totp_secret: "secret".into(),
                totp_issuer: Some("Issuer".into()),
                totp_account_name: Some("Account".into()),
                totp_algorithm: None,
                totp_digits: Some(crate::TotpDigits::Six),
                totp_period: Some(30),
                linked_item_id: Some("login-id".into()),
                notes: Some("Notes".into()),
                custom_fields: vec![],
                tags: vec!["tag".into()],
            }),
            ItemCategory::Totp,
            AuthorityItemCategory::Totp,
        ),
    ]
}

#[tokio::test]
async fn create_acceptance_preserves_each_category_in_personal_and_writable_shared_vaults() {
    let cases = item_category_cases();
    for (vault_type, role, key) in [
        (
            AuthorityVaultType::Personal,
            AuthorityVaultRole::Owner,
            TEST_VAULT_KEY,
        ),
        (
            AuthorityVaultType::Team,
            AuthorityVaultRole::Owner,
            [23; 32],
        ),
        (
            AuthorityVaultType::Team,
            AuthorityVaultRole::Admin,
            [23; 32],
        ),
        (
            AuthorityVaultType::Team,
            AuthorityVaultRole::Member,
            [23; 32],
        ),
    ] {
        for (draft, server_category, authority_category) in cases.clone() {
            let mut vault = personal_vault(TEST_VAULT_ID, USER);
            vault.vault_type = vault_type.clone();
            vault.role = role.clone();
            vault.encrypted_vault_key = bittery_crypto_core::encrypt_vault_key_with_muk(
                &key,
                &TEST_MASTER_UNLOCK_KEY,
                &bittery_crypto_core::VaultKeyWrapContext::new(TEST_VAULT_ID, USER, 1),
            )
            .unwrap();
            let executor = RecordingExecutor::seeded_vault(vault);
            let (runtime, account_id) = unlocked_runtime(executor).await;
            let (_, item_id, _) = accepted(
                runtime
                    .request(
                        RuntimeRequest::CreateItem {
                            account_id: account_id.clone(),
                            vault_id: TEST_VAULT_ID.into(),
                            draft: draft.clone(),
                        },
                        RequestCancellation::new(),
                    )
                    .await
                    .unwrap(),
            );
            let snapshot = runtime.replica().snapshot(&account_id).unwrap();
            let body: CreateItemBody =
                serde_json::from_slice(&snapshot.operations.values().next().unwrap().request.body)
                    .unwrap();
            assert_eq!(
                serde_json::to_value(&body.category).unwrap(),
                serde_json::to_value(&server_category).unwrap()
            );
            assert_eq!(
                pending_overlay(&snapshot, &item_id).category,
                authority_category
            );
            assert_eq!(
                open_item_with_key(
                    EncryptedData {
                        ciphertext: body.encrypted_data,
                        iv: body.encryption_iv,
                        algorithm: body.encryption_algorithm
                    },
                    TEST_VAULT_ID,
                    &item_id,
                    &key
                ),
                create::item_plaintext(&draft).unwrap()
            );
            let RuntimeProjection::Items(items) = runtime
                .projection(&ObservationRequest::Items { account_id })
                .unwrap()
                .projection
            else {
                panic!("expected Items")
            };
            assert_eq!(items.items[0].data, crate::PublicItemDraft::from(&draft));
        }
    }
}

#[tokio::test]
async fn category_independent_item_acceptance_has_no_login_admission_guard() {
    let cases = vec![
        (
            AuthorityItemCategory::Login,
            ItemDraft::Login(LoginItemData {
                title: "Login".into(),
                url: None,
                urls: vec![],
                username: None,
                password: None,
                password_history: vec![],
                passkeys: vec![],
                notes: None,
                note: None,
                custom_fields: vec![],
                tags: vec![],
                totp_secret: None,
                totp_issuer: None,
                totp_account_name: None,
                totp_algorithm: None,
                totp_digits: None,
                totp_period: None,
            }),
        ),
        (
            AuthorityItemCategory::SecureNote,
            ItemDraft::SecureNote(crate::SecureNoteItemData {
                title: "Note".into(),
                note: "Body".into(),
                notes: None,
                custom_fields: vec![],
                tags: vec![],
            }),
        ),
        (
            AuthorityItemCategory::CreditCard,
            ItemDraft::CreditCard(crate::CreditCardItemData {
                title: "Card".into(),
                cardholder_name: None,
                card_number: None,
                cvv: None,
                expiry_date: None,
                billing_address: None,
                notes: None,
                custom_fields: vec![],
                totp_secret: None,
                totp_issuer: None,
                totp_account_name: None,
                totp_algorithm: None,
                totp_digits: None,
                totp_period: None,
                tags: vec![],
            }),
        ),
        (
            AuthorityItemCategory::Identity,
            ItemDraft::Identity(crate::IdentityItemData {
                title: "Identity".into(),
                first_name: None,
                middle_name: None,
                last_name: None,
                email: None,
                addresses: vec![],
                phone_numbers: vec![],
                ssn: None,
                passport_number: None,
                drivers_license: None,
                date_of_birth: None,
                notes: None,
                custom_fields: vec![],
                totp_secret: None,
                totp_issuer: None,
                totp_account_name: None,
                totp_algorithm: None,
                totp_digits: None,
                totp_period: None,
                tags: vec![],
            }),
        ),
        (
            AuthorityItemCategory::Totp,
            ItemDraft::Authenticator(crate::AuthenticatorItemData {
                title: "Authenticator".into(),
                totp_secret: "secret".into(),
                totp_issuer: None,
                totp_account_name: None,
                totp_algorithm: None,
                totp_digits: None,
                totp_period: None,
                linked_item_id: None,
                notes: None,
                custom_fields: vec![],
                tags: vec![],
            }),
        ),
    ];
    for (category, draft) in cases {
        for action in [
            RemainingKindCase::Update,
            RemainingKindCase::Favorite,
            RemainingKindCase::Trash,
            RemainingKindCase::Restore,
            RemainingKindCase::Move,
            RemainingKindCase::PermanentlyDelete,
        ] {
            let plaintext = serde_json::from_str(&create::item_plaintext(&draft).unwrap()).unwrap();
            let executor = RecordingExecutor::seeded_category_item(
                category.clone(),
                plaintext,
                action.needs_deleted_authority(),
            );
            let (runtime, account_id) = unlocked_runtime(executor).await;
            let request = match action {
                RemainingKindCase::Update => RuntimeRequest::UpdateItem {
                    guard: crate::ItemEditGuard::test_fixture(account_id.clone(), "item-existing"),
                    account_id,
                    item_id: "item-existing".into(),
                    draft: draft.clone(),
                },
                _ => action.request(account_id),
            };
            assert!(matches!(
                runtime
                    .request(request, RequestCancellation::new())
                    .await
                    .unwrap(),
                RuntimeResponse::Accepted { .. }
            ));
        }
    }
}

#[tokio::test]
async fn the_persisted_plan_carries_no_plaintext_and_no_credential() {
    let executor = RecordingExecutor::seeded();
    let (runtime, account_id) = unlocked_runtime(executor.clone()).await;
    let (_, item_id, _) = accepted(
        runtime
            .request(
                create(&account_id, TEST_VAULT_ID),
                RequestCancellation::new(),
            )
            .await
            .unwrap(),
    );

    let recorded = executor.recorded();
    assert!(recorded
        .iter()
        .any(|request| request.contains(&item_id) && request.contains("\"commit\"")));
    for request in &recorded {
        for marker in plaintext_markers() {
            assert!(
                !request.contains(marker),
                "durable plan leaked the plaintext marker {marker}"
            );
        }
        let lowered = request.to_ascii_lowercase();
        assert!(!lowered.contains("authorization"));
        assert!(!lowered.contains("bearer"));
        assert!(!lowered.contains("cookie"));
    }

    let operation = runtime
        .replica()
        .snapshot(&account_id)
        .unwrap()
        .operations
        .values()
        .next()
        .unwrap()
        .clone();
    assert_eq!(
        operation.request.headers,
        vec![HttpHeader {
            name: "Content-Type".to_owned(),
            value: "application/json".to_owned(),
        }]
    );
}

#[tokio::test]
async fn the_request_is_identical_after_a_restart() {
    let executor = RecordingExecutor::seeded();
    let (runtime, account_id) = unlocked_runtime(executor.clone()).await;
    accepted(
        runtime
            .request(
                create(&account_id, TEST_VAULT_ID),
                RequestCancellation::new(),
            )
            .await
            .unwrap(),
    );
    let before = runtime
        .replica()
        .snapshot(&account_id)
        .unwrap()
        .operations
        .values()
        .next()
        .unwrap()
        .clone();
    runtime.close().await;
    drop(runtime);

    let restarted = Runtime::with_serialized_replica_executor(executor);
    let after = restarted
        .replica()
        .load(&account_id)
        .await
        .unwrap()
        .unwrap()
        .operations
        .values()
        .next()
        .unwrap()
        .clone();

    // Round tripping through the durable wire reproduces the request byte for byte, including its
    // header order, so a later attempt cannot silently send different bytes.
    assert_eq!(after, before);
    assert_eq!(after.request.body, before.request.body);
    assert_eq!(after.request.headers, before.request.headers);
}

#[tokio::test]
async fn a_failed_commit_never_answers_accepted() {
    let executor = RecordingExecutor::seeded();
    let (runtime, account_id) = unlocked_runtime(executor.clone()).await;
    executor.fail_commits.store(true, Ordering::SeqCst);

    let error = runtime
        .request(
            create(&account_id, TEST_VAULT_ID),
            RequestCancellation::new(),
        )
        .await
        .unwrap_err();

    assert_eq!(error.code, RuntimeErrorCode::InvariantViolation);
    let snapshot = runtime.replica().snapshot(&account_id).unwrap();
    assert!(snapshot.operations.is_empty());
    let projection = match runtime
        .projection(&ObservationRequest::Items {
            account_id: account_id.clone(),
        })
        .unwrap()
        .projection
    {
        RuntimeProjection::Items(items) => items,
        other => panic!("expected an Items projection, got {other:?}"),
    };
    assert!(projection.items.is_empty());
}

#[tokio::test]
async fn create_requires_an_unlocked_account_a_ready_replica_and_a_writable_vault() {
    let executor = RecordingExecutor::seeded();
    let (runtime, account_id) = unlocked_runtime(executor.clone()).await;

    let unknown_vault = runtime
        .request(
            create(&account_id, "vault-unknown"),
            RequestCancellation::new(),
        )
        .await
        .unwrap_err();
    assert_eq!(unknown_vault.code, RuntimeErrorCode::InvariantViolation);

    runtime
        .request(
            RuntimeRequest::Lock {
                account_id: account_id.clone(),
            },
            RequestCancellation::new(),
        )
        .await
        .unwrap();
    let locked = runtime
        .request(
            create(&account_id, TEST_VAULT_ID),
            RequestCancellation::new(),
        )
        .await
        .unwrap_err();
    assert_eq!(locked.code, RuntimeErrorCode::AuthenticationRequired);
    assert!(runtime
        .replica()
        .snapshot(&account_id)
        .unwrap()
        .operations
        .is_empty());

    // A cold Replica has no authoritative Vault to write into yet.
    let cold_account = AccountId::from("account-cold");
    let cold_runtime = Runtime::with_serialized_replica_executor(RecordingExecutor::seeded());
    cold_runtime
        .install_account(
            cold_account.clone(),
            USER.to_owned(),
            Incarnation::from(INCARNATION),
        )
        .unwrap();
    cold_runtime
        .replica()
        .load(&cold_account)
        .await
        .unwrap()
        .unwrap();
    cold_runtime.unlock_account(&cold_account).await.unwrap();
    let cold_error = cold_runtime
        .request(
            create(&cold_account, TEST_VAULT_ID),
            RequestCancellation::new(),
        )
        .await
        .unwrap_err();
    assert_eq!(cold_error.code, RuntimeErrorCode::InvariantViolation);
}

#[tokio::test]
async fn personal_and_shared_read_only_vaults_are_refused() {
    for vault_type in [AuthorityVaultType::Personal, AuthorityVaultType::Team] {
        let mut vault = personal_vault(TEST_VAULT_ID, USER);
        vault.vault_type = vault_type;
        vault.role = AuthorityVaultRole::ReadOnly;
        let (runtime, account_id) = unlocked_runtime(RecordingExecutor::seeded_vault(vault)).await;

        let error = runtime
            .request(
                create(&account_id, TEST_VAULT_ID),
                RequestCancellation::new(),
            )
            .await
            .unwrap_err();
        assert_eq!(
            error.code,
            RuntimeErrorCode::InvariantViolation,
            "a read-only Vault must be refused"
        );
        assert!(runtime
            .replica()
            .snapshot(&account_id)
            .unwrap()
            .operations
            .is_empty());
    }
}

/// The Server refuses a larger Item without an Operation outcome, so an accepted one would be sent
/// forever and never exist on another Device.
#[tokio::test]
async fn an_item_the_server_cannot_store_is_refused_before_acceptance() {
    let (runtime, account_id) =
        unlocked_runtime(RecordingExecutor::seeded_attachment_free_item(false)).await;
    let before = runtime.replica().snapshot(&account_id).unwrap();
    let guard = visible(&runtime, &account_id).items[0]
        .edit_guard
        .clone()
        .unwrap();
    let mut large = draft();
    let ItemDraft::Login(login) = &mut large else {
        panic!("the fixture draft is a Login")
    };
    login.notes = Some("n".repeat(900 * 1024));

    for request in [
        RuntimeRequest::CreateItem {
            account_id: account_id.clone(),
            vault_id: TEST_VAULT_ID.into(),
            draft: large.clone(),
        },
        RuntimeRequest::UpdateItem {
            account_id: account_id.clone(),
            item_id: "item-existing".into(),
            guard,
            draft: large,
        },
    ] {
        let error = runtime
            .request(request, RequestCancellation::new())
            .await
            .unwrap_err();
        assert_eq!(error.code, RuntimeErrorCode::SizeRejected);
    }
    let after = runtime.replica().snapshot(&account_id).unwrap();
    assert_eq!(after.revision, before.revision);
}

#[tokio::test]
async fn shared_vault_create_refuses_foreign_wrappers_and_a_stale_account_key() {
    for (vault_id, user_id, muk, expected) in [
        (
            "other-vault",
            USER,
            TEST_MASTER_UNLOCK_KEY,
            RuntimeErrorCode::InvariantViolation,
        ),
        (
            TEST_VAULT_ID,
            "other-user",
            TEST_MASTER_UNLOCK_KEY,
            RuntimeErrorCode::InvariantViolation,
        ),
        (
            TEST_VAULT_ID,
            USER,
            [99; 32],
            RuntimeErrorCode::AuthenticationRequired,
        ),
    ] {
        let mut vault = personal_vault(TEST_VAULT_ID, USER);
        vault.vault_type = AuthorityVaultType::Team;
        vault.role = AuthorityVaultRole::Member;
        vault.encrypted_vault_key = bittery_crypto_core::encrypt_vault_key_with_muk(
            &[23; 32],
            &muk,
            &bittery_crypto_core::VaultKeyWrapContext::new(vault_id, user_id, 1),
        )
        .unwrap();
        let executor = RecordingExecutor::seeded_vault(vault);
        let (runtime, account_id) = unlocked_runtime(executor.clone()).await;
        let error = runtime
            .request(
                create(&account_id, TEST_VAULT_ID),
                RequestCancellation::new(),
            )
            .await
            .unwrap_err();
        assert_eq!(error.code, expected);
        let snapshot = executor.state.snapshot(&account_id).unwrap();
        assert!(snapshot.operations.is_empty());
        assert!(visible(&runtime, &account_id).items.is_empty());
    }
}

#[tokio::test]
async fn each_create_mints_a_new_identity_and_one_item_owes_one_operation() {
    let executor = RecordingExecutor::seeded();
    let (runtime, account_id) = unlocked_runtime(executor.clone()).await;
    let (first_operation, first_item, _) = accepted(
        runtime
            .request(
                create(&account_id, TEST_VAULT_ID),
                RequestCancellation::new(),
            )
            .await
            .unwrap(),
    );
    let (second_operation, second_item, _) = accepted(
        runtime
            .request(
                create(&account_id, TEST_VAULT_ID),
                RequestCancellation::new(),
            )
            .await
            .unwrap(),
    );
    assert_ne!(first_operation, second_operation);
    assert_ne!(first_item, second_item);

    let snapshot = runtime.replica().snapshot(&account_id).unwrap();
    assert_eq!(snapshot.operations.len(), 2);
    let conflicting = OperationRecord {
        operation_id: "operation-conflicting".into(),
        ..crate::test_fixtures::rows(&snapshot.operations).remove(0)
    };
    let error = runtime
        .edit_account(&account_id, |state| state.accept(conflicting.clone()))
        .unwrap_err();
    assert_eq!(error.code, RuntimeErrorCode::InvariantViolation);
}

// ---------------------------------------------------------------- slice D: what the host sees

/// What an Items observer would receive right now, without opening one.
fn visible(runtime: &Runtime, account_id: &AccountId) -> ItemsProjection {
    match runtime
        .projection(&ObservationRequest::Items {
            account_id: account_id.clone(),
        })
        .expect("an unlocked Account projects Items")
        .projection
    {
        RuntimeProjection::Items(items) => items,
        other => panic!("expected an Items projection, got {other:?}"),
    }
}

#[tokio::test]
async fn an_offline_create_is_visible_as_pending_at_once_and_after_a_restart() {
    // This executor has no transport at all, so nothing can reach a Server here by construction.
    let executor = RecordingExecutor::seeded();
    let (runtime, account_id) = unlocked_runtime(executor.clone()).await;

    let (_, item_id, _) = accepted(
        runtime
            .request(
                create(&account_id, TEST_VAULT_ID),
                RequestCancellation::new(),
            )
            .await
            .unwrap(),
    );

    let before = visible(&runtime, &account_id).items;
    assert_eq!(before.len(), 1, "the accepted Item is visible at once");
    assert_eq!(before[0].item_id, item_id);
    assert_eq!(before[0].data.title(), TITLE);
    assert_eq!(before[0].status, ItemProjectionStatus::Pending);
    // A list that sorts by time has to be able to read these. An empty string is not a date.
    assert!(
        !before[0].created_at.is_empty(),
        "a pending Item has a date"
    );
    assert_eq!(before[0].updated_at, before[0].created_at);
    let created_at = before[0].created_at.clone();

    // A killed Worker never gets to close politely, so this restart does not either.
    drop(runtime);

    let restarted = Runtime::with_serialized_replica_executor(executor);
    restarted
        .replica()
        .load(&account_id)
        .await
        .unwrap()
        .unwrap();
    restarted.unlock_account(&account_id).await.unwrap();

    let after = visible(&restarted, &account_id).items;
    assert_eq!(after.len(), 1, "the restarted process still shows the Item");
    assert_eq!(after[0].item_id, item_id);
    assert_eq!(after[0].data.title(), TITLE);
    assert_eq!(after[0].status, ItemProjectionStatus::Pending);
    // The date is durable too: a restart must not reshuffle a list that sorts by it.
    assert_eq!(after[0].created_at, created_at);
}

#[tokio::test]
async fn the_items_projection_names_the_vaults_a_host_may_offer() {
    let executor = RecordingExecutor::seeded();
    let (runtime, account_id) = unlocked_runtime(executor).await;

    let vaults = visible(&runtime, &account_id).vaults;
    assert_eq!(vaults.len(), 1);
    assert_eq!(vaults[0].vault_id, TEST_VAULT_ID);
    assert_eq!(vaults[0].name, "Personal");
    assert_eq!(vaults[0].vault_type, VaultProjectionType::Personal);
    assert_eq!(
        vaults[0].role,
        VaultProjectionRole::Owner,
        "an owned personal Vault is where a create goes"
    );
}

#[tokio::test]
async fn a_read_only_vault_is_projected_as_one() {
    let mut vault = personal_vault(TEST_VAULT_ID, USER);
    vault.role = AuthorityVaultRole::ReadOnly;
    let (runtime, account_id) = unlocked_runtime(RecordingExecutor::seeded_vault(vault)).await;

    let vaults = visible(&runtime, &account_id).vaults;
    assert_eq!(vaults.len(), 1);
    assert_eq!(
        vaults[0].role,
        VaultProjectionRole::ReadOnly,
        "the same refusal the create path makes, before the user tries"
    );
}

#[derive(Clone, Copy)]
enum RemainingKindCase {
    Update,
    Favorite,
    Trash,
    Restore,
    Move,
    PermanentlyDelete,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ExpectedUpdateBody<'a> {
    encrypted_data: &'a str,
    encryption_algorithm: &'a str,
    encryption_iv: &'a str,
    vault_id: &'a str,
    vault_key_version: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ExpectedMoveBody<'a> {
    attachments: &'a [()],
    encrypted_data: &'a str,
    encryption_algorithm: &'a str,
    encryption_iv: &'a str,
    source_vault_id: &'a str,
    target_vault_id: &'a str,
    target_vault_key_version: i32,
}

impl RemainingKindCase {
    fn operation_kind(self) -> OperationKind {
        match self {
            Self::Update => OperationKind::UpdateItem,
            Self::Favorite => OperationKind::SetItemFavorite,
            Self::Trash => OperationKind::TrashItem,
            Self::Restore => OperationKind::RestoreItem,
            Self::Move => OperationKind::MoveItem,
            Self::PermanentlyDelete => OperationKind::PermanentlyDeleteItem,
        }
    }

    fn needs_deleted_authority(self) -> bool {
        matches!(self, Self::Restore | Self::PermanentlyDelete)
    }

    fn request(self, account_id: AccountId) -> RuntimeRequest {
        match self {
            Self::Update => RuntimeRequest::UpdateItem {
                guard: crate::ItemEditGuard::test_fixture(account_id.clone(), "item-existing"),
                account_id,
                item_id: "item-existing".into(),
                draft: draft(),
            },
            Self::Favorite => RuntimeRequest::SetItemFavorite {
                account_id,
                item_id: "item-existing".into(),
                favorite: true,
            },
            Self::Trash => RuntimeRequest::TrashItem {
                account_id,
                item_id: "item-existing".into(),
            },
            Self::Restore => RuntimeRequest::RestoreItem {
                account_id,
                item_id: "item-existing".into(),
            },
            Self::Move => RuntimeRequest::MoveItem {
                account_id,
                item_id: "item-existing".into(),
                target_vault_id: "vault-2".into(),
            },
            Self::PermanentlyDelete => RuntimeRequest::PermanentlyDeleteItem {
                account_id,
                item_id: "item-existing".into(),
            },
        }
    }

    fn method(self) -> HttpMethod {
        match self {
            Self::Update | Self::Favorite => HttpMethod::Patch,
            Self::Trash | Self::PermanentlyDelete => HttpMethod::Delete,
            Self::Restore | Self::Move => HttpMethod::Post,
        }
    }

    fn path(self) -> &'static str {
        match self {
            Self::Update | Self::Trash => "/api/v1/items/item-existing",
            Self::Favorite => "/api/v1/items/item-existing/favorite",
            Self::Restore => "/api/v1/items/item-existing/restore",
            Self::Move => "/api/v1/items/item-existing/moves",
            Self::PermanentlyDelete => "/api/v1/items/item-existing/permanent",
        }
    }
}

fn assert_remaining_projection(case: RemainingKindCase, projection: &ItemsProjection) {
    match case {
        RemainingKindCase::Favorite => assert!(projection.items[0].favorite),
        RemainingKindCase::Trash => assert!(projection.items[0].deleted_at.is_some()),
        RemainingKindCase::Restore => assert!(projection.items[0].deleted_at.is_none()),
        RemainingKindCase::Move => assert_eq!(projection.items[0].vault_id, "vault-2"),
        RemainingKindCase::PermanentlyDelete => assert!(projection.items.is_empty()),
        RemainingKindCase::Update => assert_eq!(projection.items[0].data.title(), TITLE),
    }
}

#[tokio::test]
async fn login_password_update_retains_previous_password_in_encrypted_history_after_restart() {
    let executor = RecordingExecutor::seeded_attachment_free_item(false);
    let (runtime, account_id) = unlocked_runtime(executor.clone()).await;
    let mut next = draft();
    let ItemDraft::Login(login) = &mut next else {
        unreachable!()
    };
    login.password = Some("replacement-password".into());
    runtime
        .request(
            RuntimeRequest::UpdateItem {
                guard: crate::ItemEditGuard::test_fixture(account_id.clone(), "item-existing"),
                account_id: account_id.clone(),
                item_id: "item-existing".into(),
                draft: next,
            },
            RequestCancellation::new(),
        )
        .await
        .unwrap();
    let projected = visible(&runtime, &account_id);
    let crate::PublicItemDraft::Login(login) = &projected.items[0].data else {
        unreachable!()
    };
    assert_eq!(login.password.as_deref(), Some("replacement-password"));
    assert_eq!(login.password_history.len(), 1);
    assert_eq!(login.password_history[0].password, PASSWORD);
    assert_eq!(
        login.password_history[0].changed_at,
        projected.items[0].updated_at
    );
    for request in executor.recorded() {
        assert!(!request.contains(PASSWORD));
        assert!(!request.contains("replacement-password"));
    }
    drop(runtime);
    let (restarted, account_id) = unlocked_runtime(executor).await;
    assert_eq!(
        visible(&restarted, &account_id).items[0].data,
        projected.items[0].data
    );
}

#[tokio::test]
async fn login_password_history_preserves_restore_normalization_and_ten_entry_limit() {
    let history = serde_json::json!([
        { "password": "restored", "changedAt": "2026-01-01" },
        { "password": "older", "changedAt": "2025-01-01" },
        { "password": "older", "changedAt": "duplicate" },
        { "password": "", "changedAt": "empty password" },
        { "password": "invalid-date", "changedAt": "" }
    ]);
    for (previous, next, expected) in [
        ("current", "restored", vec!["current", "older"]),
        ("current", "current", vec!["restored", "older"]),
        ("", "replacement", vec!["restored", "older"]),
        ("current", "", vec!["current", "restored", "older"]),
    ] {
        let original = serde_json::json!({
            "title": "History", "password": previous, "passwordHistory": history,
            "urls": ["https://preserved.example.test"],
            "totpSecret": "JBSWY3DPEHPK3PXP"
        });
        let executor =
            RecordingExecutor::seeded_share_item(AuthorityItemCategory::Login, original.clone());
        let (runtime, account_id) = unlocked_runtime(executor).await;
        let mut update = original;
        update["password"] = next.into();
        let draft =
            serde_json::from_value(serde_json::json!({ "category": "login", "data": update }))
                .unwrap();
        runtime
            .request(
                RuntimeRequest::UpdateItem {
                    guard: crate::ItemEditGuard::test_fixture(account_id.clone(), "item-existing"),
                    account_id: account_id.clone(),
                    item_id: "item-existing".into(),
                    draft,
                },
                RequestCancellation::new(),
            )
            .await
            .unwrap();
        let projection = visible(&runtime, &account_id);
        let crate::PublicItemDraft::Login(login) = &projection.items[0].data else {
            unreachable!()
        };
        assert_eq!(
            login
                .password_history
                .iter()
                .map(|entry| entry.password.as_str())
                .collect::<Vec<_>>(),
            expected
        );
        assert_eq!(login.urls, ["https://preserved.example.test"]);
        assert_eq!(login.totp_secret.as_deref(), Some("JBSWY3DPEHPK3PXP"));
    }

    let history: Vec<_> = (0..12)
        .map(|index| {
            serde_json::json!({
                "password": format!("past-{index}"), "changedAt": "2025-01-01"
            })
        })
        .collect();
    let original = serde_json::json!({ "title": "History", "password": "current", "passwordHistory": history });
    let executor =
        RecordingExecutor::seeded_share_item(AuthorityItemCategory::Login, original.clone());
    let (runtime, account_id) = unlocked_runtime(executor).await;
    let mut update = original;
    update["password"] = "replacement".into();
    runtime
        .request(
            RuntimeRequest::UpdateItem {
                guard: crate::ItemEditGuard::test_fixture(account_id.clone(), "item-existing"),
                account_id: account_id.clone(),
                item_id: "item-existing".into(),
                draft: serde_json::from_value(
                    serde_json::json!({ "category": "login", "data": update }),
                )
                .unwrap(),
            },
            RequestCancellation::new(),
        )
        .await
        .unwrap();
    let projection = visible(&runtime, &account_id);
    let crate::PublicItemDraft::Login(login) = &projection.items[0].data else {
        unreachable!()
    };
    assert_eq!(
        login
            .password_history
            .iter()
            .map(|entry| entry.password.as_str())
            .collect::<Vec<_>>(),
        [
            "current", "past-0", "past-1", "past-2", "past-3", "past-4", "past-5", "past-6",
            "past-7", "past-8"
        ]
    );
}

#[tokio::test]
async fn failed_password_history_acceptance_preserves_prior_authority() {
    let executor = RecordingExecutor::seeded_attachment_free_item(false);
    let (runtime, account_id) = unlocked_runtime(executor.clone()).await;
    let before = visible(&runtime, &account_id);
    let mut update = draft();
    let ItemDraft::Login(login) = &mut update else {
        unreachable!()
    };
    login.password = Some("not-accepted".into());
    executor.fail_commits.store(true, Ordering::SeqCst);
    assert!(runtime
        .request(
            RuntimeRequest::UpdateItem {
                guard: crate::ItemEditGuard::test_fixture(account_id.clone(), "item-existing"),
                account_id: account_id.clone(),
                item_id: "item-existing".into(),
                draft: update,
            },
            RequestCancellation::new()
        )
        .await
        .is_err());
    assert_eq!(visible(&runtime, &account_id), before);
    let snapshot = runtime.replica().snapshot(&account_id).unwrap();
    assert!(snapshot.operations.is_empty());
}

#[tokio::test]
async fn remaining_item_kinds_are_durably_accepted_under_explicit_account_scope() {
    let cases = [
        RemainingKindCase::Update,
        RemainingKindCase::Favorite,
        RemainingKindCase::Trash,
        RemainingKindCase::Restore,
        RemainingKindCase::Move,
        RemainingKindCase::PermanentlyDelete,
    ];
    for case in cases {
        let fixture = |deleted| match case {
            RemainingKindCase::Move => RecordingExecutor::seeded_attachment_free_item(deleted),
            _ => RecordingExecutor::seeded_with_item(deleted),
        };
        let failed_executor = fixture(case.needs_deleted_authority());
        let (failed_runtime, failed_account_id) = unlocked_runtime(failed_executor.clone()).await;
        failed_executor.fail_commits.store(true, Ordering::SeqCst);
        assert!(failed_runtime
            .request(
                case.request(failed_account_id.clone()),
                RequestCancellation::new(),
            )
            .await
            .is_err());
        let failed_snapshot = failed_runtime
            .replica()
            .snapshot(&failed_account_id)
            .unwrap();
        assert!(failed_snapshot.operations.is_empty());

        let executor = fixture(case.needs_deleted_authority());
        let (runtime, account_id) = unlocked_runtime(executor.clone()).await;
        let (_, item_id, revision) = accepted(
            runtime
                .request(case.request(account_id.clone()), RequestCancellation::new())
                .await
                .unwrap(),
        );
        assert_eq!(item_id, "item-existing");
        let snapshot = runtime.replica().snapshot(&account_id).unwrap();
        assert_eq!(snapshot.revision, revision);
        assert_eq!(snapshot.operations.len(), 1);
        let operation = snapshot.operations.values().next().unwrap().clone();
        let overlay = pending_overlay(&snapshot, &item_id);
        assert_eq!(operation.kind, case.operation_kind());
        assert_eq!(operation.target.item_id(), Some("item-existing"));
        assert_eq!(operation.request.method, case.method());
        assert_eq!(operation.request.path, case.path());
        assert_eq!(overlay.version, 2);
        assert!(operation
            .request
            .headers
            .iter()
            .any(|header| header.name == "If-Match" && header.value == "\"1\""));
        match case {
            RemainingKindCase::Update => {
                assert_eq!(operation.request.headers.len(), 2);
                assert_eq!(operation.request.headers[0].name, "Content-Type");
                assert_eq!(
                    operation.request.headers[0].value,
                    "application/merge-patch+json"
                );
                assert_eq!(
                    operation.request.body,
                    serde_json::to_vec(&ExpectedUpdateBody {
                        encrypted_data: &overlay.encrypted_data,
                        encryption_algorithm: &overlay.encryption_algorithm,
                        encryption_iv: &overlay.encryption_iv,
                        vault_id: operation.vault_id(),
                        vault_key_version: 1,
                    })
                    .unwrap()
                );
            }
            RemainingKindCase::Favorite => {
                assert_eq!(operation.request.headers.len(), 2);
                assert_eq!(operation.request.headers[0].name, "Content-Type");
                assert_eq!(
                    operation.request.headers[0].value,
                    "application/merge-patch+json"
                );
                assert_eq!(operation.request.body, br#"{"favorite":true}"#);
            }
            RemainingKindCase::Move => {
                assert_eq!(operation.request.headers.len(), 2);
                assert_eq!(operation.request.headers[0].name, "Content-Type");
                assert_eq!(operation.request.headers[0].value, "application/json");
                assert_eq!(
                    operation.request.body,
                    serde_json::to_vec(&ExpectedMoveBody {
                        attachments: &[],
                        encrypted_data: &overlay.encrypted_data,
                        encryption_algorithm: &overlay.encryption_algorithm,
                        encryption_iv: &overlay.encryption_iv,
                        source_vault_id: TEST_VAULT_ID,
                        target_vault_id: "vault-2",
                        target_vault_key_version: 1,
                    })
                    .unwrap()
                );
            }
            RemainingKindCase::Trash
            | RemainingKindCase::Restore
            | RemainingKindCase::PermanentlyDelete => {
                assert!(operation.request.body.is_empty());
                assert_eq!(operation.request.headers.len(), 1);
            }
        }

        for request in executor.recorded() {
            for marker in plaintext_markers() {
                assert!(
                    !request.contains(marker),
                    "durable {:?} plan leaked {marker}",
                    case.operation_kind()
                );
            }
        }

        assert_remaining_projection(case, &visible(&runtime, &account_id));

        drop(runtime);
        let restarted = Runtime::with_serialized_replica_executor(executor);
        restarted
            .replica()
            .load(&account_id)
            .await
            .unwrap()
            .unwrap();
        restarted.unlock_account(&account_id).await.unwrap();
        let restored = restarted.replica().snapshot(&account_id).unwrap();
        assert_eq!(restored.operations, snapshot.operations);
        assert_remaining_projection(case, &visible(&restarted, &account_id));
    }
}

#[tokio::test]
async fn remaining_item_acceptance_never_infers_an_active_account() {
    let executor = RecordingExecutor::seeded_with_item(false);
    let (runtime, account_id) = unlocked_runtime(executor).await;
    let error = runtime
        .request(
            RuntimeRequest::TrashItem {
                account_id: AccountId::from("another-account"),
                item_id: "item-existing".into(),
            },
            RequestCancellation::new(),
        )
        .await
        .unwrap_err();
    assert_eq!(error.code, RuntimeErrorCode::AccountMissing);
    assert!(runtime
        .replica()
        .snapshot(&account_id)
        .unwrap()
        .operations
        .is_empty());
}

#[tokio::test]
async fn existing_item_cancellation_has_one_durable_acceptance_boundary() {
    let pre_executor = RecordingExecutor::seeded_with_item(false);
    let (pre_runtime, account_id) = unlocked_runtime(pre_executor).await;
    let pre_cancelled = RequestCancellation::new();
    pre_cancelled.cancel();
    let error = pre_runtime
        .request(
            RemainingKindCase::Trash.request(account_id.clone()),
            pre_cancelled,
        )
        .await
        .unwrap_err();
    assert_eq!(error.code, RuntimeErrorCode::Cancelled);
    assert!(pre_runtime
        .replica()
        .snapshot(&account_id)
        .unwrap()
        .operations
        .is_empty());

    let post_executor = RecordingExecutor::seeded_with_item(false);
    let (post_runtime, account_id) = unlocked_runtime(post_executor.clone()).await;
    let post_cancelled = RequestCancellation::new();
    *post_executor.cancel_after_commit.lock().unwrap() = Some(post_cancelled.clone());
    let error = post_runtime
        .request(
            RemainingKindCase::Trash.request(account_id.clone()),
            post_cancelled,
        )
        .await
        .unwrap_err();
    assert_eq!(error.code, RuntimeErrorCode::Cancelled);
    let snapshot = post_runtime.replica().snapshot(&account_id).unwrap();
    assert_eq!(snapshot.operations.len(), 1);
}

#[tokio::test]
async fn a_lock_racing_the_existing_item_commit_fences_without_accepting_work() {
    let executor = RecordingExecutor::seeded_with_item(false);
    let (runtime, account_id) = unlocked_runtime(executor.clone()).await;
    executor.fence_before_commit.store(true, Ordering::SeqCst);

    let error = runtime
        .request(
            RemainingKindCase::Trash.request(account_id.clone()),
            RequestCancellation::new(),
        )
        .await
        .unwrap_err();
    assert_eq!(error.code, RuntimeErrorCode::AuthenticationRequired);
    let snapshot = executor.state.snapshot(&account_id).unwrap();
    assert_eq!(snapshot.lock_epoch, 1);
    assert!(snapshot.operations.is_empty());
}

#[tokio::test]
async fn a_second_pending_operation_for_one_item_is_refused_without_changing_state() {
    let executor = RecordingExecutor::seeded_with_item(false);
    let (runtime, account_id) = unlocked_runtime(executor).await;
    runtime
        .request(
            RemainingKindCase::Favorite.request(account_id.clone()),
            RequestCancellation::new(),
        )
        .await
        .unwrap();
    let before = runtime.replica().snapshot(&account_id).unwrap();

    let error = runtime
        .request(
            RemainingKindCase::Trash.request(account_id.clone()),
            RequestCancellation::new(),
        )
        .await
        .unwrap_err();
    assert_eq!(error.code, RuntimeErrorCode::InvariantViolation);
    assert_eq!(runtime.replica().snapshot(&account_id).unwrap(), before);
}

#[tokio::test]
async fn attachment_bearing_move_accepts_without_mutating_source_authority() {
    let executor = RecordingExecutor::seeded_with_item(false);
    let (runtime, account_id) = unlocked_runtime(executor.clone()).await;
    let before_snapshot = runtime.replica().snapshot(&account_id).unwrap();
    let before_projection = visible(&runtime, &account_id);

    let response = runtime
        .request(
            RemainingKindCase::Move.request(account_id.clone()),
            RequestCancellation::new(),
        )
        .await
        .unwrap();
    let _ = accepted(response);
    let after = runtime.replica().snapshot(&account_id).unwrap();
    assert_eq!(after.items, before_snapshot.items);
    assert_eq!(after.operations.len(), 1);
    let pending = visible(&runtime, &account_id);
    assert_eq!(pending.items[0].vault_id, "vault-2");
    assert_eq!(pending.items[0].status, ItemProjectionStatus::Pending);
    assert_eq!(pending.items[0].attachments.len(), 1);
    assert_eq!(pending.items[0].attachments[0].name, ATTACHMENT_NAME);
    assert_eq!(before_projection.items[0].attachments.len(), 1);
    assert_eq!(
        before_projection.items[0].attachments[0].name,
        ATTACHMENT_NAME
    );
    assert!(executor
        .recorded()
        .iter()
        .any(|request| request.contains("\"type\":\"commit\"")));

    drop(runtime);
    let restarted = Runtime::with_serialized_replica_executor(executor);
    restarted
        .replica()
        .load(&account_id)
        .await
        .unwrap()
        .unwrap();
    restarted.unlock_account(&account_id).await.unwrap();
    let restored = visible(&restarted, &account_id);
    assert_eq!(restored.items[0].status, ItemProjectionStatus::Pending);
    assert_eq!(restored.items[0].attachments.len(), 1);
    assert_eq!(restored.items[0].attachments[0].name, ATTACHMENT_NAME);
}

#[tokio::test]
async fn items_projection_includes_deleted_items_and_decrypted_attachment_authority() {
    let executor = RecordingExecutor::seeded_with_item(true);
    let (runtime, account_id) = unlocked_runtime(executor.clone()).await;
    let projection = visible(&runtime, &account_id);

    assert_eq!(projection.account_id, account_id);
    assert_eq!(projection.items.len(), 1);
    let item = &projection.items[0];
    assert_eq!(item.item_id, "item-existing");
    assert_eq!(item.deleted_at.as_deref(), Some("2026-08-24T00:00:00Z"));
    assert_eq!(item.attachments.len(), 1);
    let attachment = &item.attachments[0];
    assert_eq!(attachment.account_id, account_id);
    assert_eq!(attachment.name, ATTACHMENT_NAME);
    assert_eq!(attachment.content_type, ATTACHMENT_CONTENT_TYPE);
    assert_eq!(attachment.file_size, 42);
    for request in executor.recorded() {
        assert!(!request.contains(ATTACHMENT_NAME));
        assert!(!request.contains(ATTACHMENT_CONTENT_TYPE));
    }
}
