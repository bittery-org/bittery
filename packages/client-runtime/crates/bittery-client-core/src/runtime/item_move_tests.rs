//! Moving an Item with files, from the request a person makes to the file they open afterwards.
use super::attachment_tests::{DownloadSinkState, DownloadTransfer, TestDownloadSinkPort};
use super::operation_fixtures::*;
use super::*;
use crate::{
    replica::{AuthorityAttachmentRecord, AuthorityItemRecord, OperationRecord},
    test_fixtures::{personal_vault, TEST_MASTER_UNLOCK_KEY, TEST_VAULT_ID, TEST_VAULT_KEY},
    ItemProjectionStatus,
};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use bittery_crypto_core::{
    decrypt_with_aad, encrypt_vault_key_with_muk, encrypt_with_aad, rewrap_attachment_key,
    AadContext, EncryptedData, VaultKeyWrapContext,
};
use serde_json::json;

const FILE_KEY: [u8; 32] = [13; 32];
const CONTENT: &[u8] = b"what the file says";

fn scope(vault_id: &str, file: &str, entity_type: &str, version: u64) -> AadContext {
    AadContext {
        vault_id: vault_id.into(),
        entity_id: file.into(),
        entity_type: entity_type.into(),
        version,
        user_id: USER.into(),
    }
}

/// A file as its upload into the first Vault left it.
fn uploaded_file(id: &str, name: &str) -> AuthorityAttachmentRecord {
    let seal = |plaintext: &str, key: &[u8], entity_type: &str| {
        encrypt_with_aad(plaintext, key, &scope(TEST_VAULT_ID, id, entity_type, 1)).unwrap()
    };
    let key = seal(&BASE64.encode(FILE_KEY), &TEST_VAULT_KEY, "attachment_key");
    let sealed_name = seal(name, &FILE_KEY, "attachment_name");
    let content_type = seal("text/plain", &FILE_KEY, "attachment_content_type");
    AuthorityAttachmentRecord {
        id: id.into(),
        item_id: "item-existing".into(),
        vault_id: TEST_VAULT_ID.into(),
        blob_vault_id: TEST_VAULT_ID.into(),
        storage_key: format!("attachments/{id}"),
        encrypted_name: sealed_name.ciphertext,
        encryption_iv: sealed_name.iv,
        encryption_algorithm: sealed_name.algorithm,
        encrypted_attachment_key: key.ciphertext,
        attachment_key_iv: key.iv,
        attachment_key_algorithm: key.algorithm,
        encrypted_content_type: content_type.ciphertext,
        encrypted_content_type_iv: content_type.iv,
        envelope_version: 1,
        file_size: CONTENT.len() as i32,
        uploaded_by: USER.into(),
        created_at: "2026-08-23T00:00:00Z".into(),
    }
}

/// The stored object. No test replaces it: a Move must not need that.
fn stored_object(id: &str) -> Vec<u8> {
    let sealed = encrypt_with_aad(
        &BASE64.encode(CONTENT),
        &FILE_KEY,
        &scope(TEST_VAULT_ID, id, "attachment_blob", 1),
    )
    .unwrap();
    serde_json::to_vec(&sealed).unwrap()
}

async fn item_with_file() -> Harness {
    let mut item = existing_item();
    item.attachments = vec![uploaded_file("file-1", "notes.txt")];
    let vaults = [TEST_VAULT_ID, "vault-2", "vault-3"];
    seeded_with(
        false,
        vaults.map(|id| personal_vault(id, USER)).into(),
        vec![item],
    )
    .await
}

impl Harness {
    async fn accept_move(&self, target: &str) -> String {
        self.accept_existing(RuntimeRequest::MoveItem {
            account_id: self.account_id.clone(),
            item_id: "item-existing".into(),
            target_vault_id: target.into(),
        })
        .await
        .0
    }

    async fn send(&self, operation_id: &str) {
        self.runtime
            .dispatch_once_ignoring_lease(&self.account_id, operation_id)
            .await;
    }

    async fn send_until_done(&self) {
        let dispatcher = tokio::spawn(Arc::clone(&self.runtime).run_operation_dispatch());
        until("the Move is finished", || self.pending().is_empty()).await;
        self.runtime.close().await;
        dispatcher.await.unwrap();
    }

    fn pending(&self) -> Vec<OperationRecord> {
        let snapshot = self.runtime.replica().snapshot(&self.account_id).unwrap();
        assert_eq!(snapshot.failure, None);
        snapshot
            .waiting()
            .map(|work| work.as_ref().clone())
            .collect()
    }

    fn stored_item(&self) -> AuthorityItemRecord {
        let snapshot = self.runtime.replica().snapshot(&self.account_id).unwrap();
        crate::test_fixtures::rows(&snapshot.items).remove(0)
    }

    fn shown_item(&self) -> ItemProjection {
        let request = ObservationRequest::Items {
            account_id: self.account_id.clone(),
        };
        match self.runtime.projection(&request).unwrap().projection {
            RuntimeProjection::Items(items) => items.items[0].clone(),
            other => panic!("expected Items, got {other:?}"),
        }
    }

    fn shown_files(&self) -> Vec<String> {
        let mut names: Vec<_> = self
            .shown_item()
            .attachments
            .into_iter()
            .map(|file| file.name)
            .collect();
        names.sort();
        names
    }

    async fn open_file(&self, id: &str) -> Vec<u8> {
        let state = Arc::new(Mutex::new(DownloadSinkState::default()));
        self.runtime
            .install_attachment_download(AttachmentDownloadFacade::new(
                Arc::new(DownloadTransfer::new(stored_object(id))),
                Arc::new(TestDownloadSinkPort {
                    state: Arc::clone(&state),
                }),
            ));
        self.runtime
            .request(
                RuntimeRequest::DownloadAttachment {
                    account_id: self.account_id.clone(),
                    attachment_id: id.into(),
                    sink_capability_id: "sink".into(),
                },
                RequestCancellation::new(),
            )
            .await
            .unwrap();
        let published = state.lock().unwrap().published.take();
        published.expect("the file should be written completely")
    }

    fn move_requests(&self) -> Vec<RecordedRequest> {
        self.server
            .existing_item_mutation_requests()
            .into_iter()
            .filter(|request| request.url.ends_with("/moves"))
            .collect()
    }
}

#[tokio::test]
async fn a_file_opens_after_one_move_and_after_two() {
    let harness = item_with_file().await;
    assert_eq!(harness.open_file("file-1").await, CONTENT);

    for target in ["vault-2", "vault-3"] {
        let operation_id = harness.accept_move(target).await;

        // Until the Server answers, the Item is already shown in its new Vault with its file.
        let shown = harness.shown_item();
        assert_eq!(shown.status, ItemProjectionStatus::Pending);
        assert_eq!(shown.vault_id, target);
        assert_eq!(harness.shown_files(), ["notes.txt"]);

        harness.send(&operation_id).await;

        assert_eq!(harness.pending(), []);
        let item = harness.stored_item();
        assert_eq!(item.vault_id, target);
        assert_eq!(item.attachments[0].vault_id, target);
        assert_eq!(item.attachments[0].blob_vault_id, TEST_VAULT_ID);
        assert_eq!(harness.shown_files(), ["notes.txt"]);
        assert_eq!(harness.open_file("file-1").await, CONTENT);
    }
}

#[tokio::test]
async fn a_moved_file_opens_after_a_new_vault_key_and_without_its_first_vault() {
    let harness = item_with_file().await;
    let operation_id = harness.accept_move("vault-2").await;
    harness.send(&operation_id).await;

    // What a rotation of the second Vault leaves behind, while the first Vault is gone.
    let new_key = [29; 32];
    let mut item = harness.stored_item();
    let item_scope = |item: &AuthorityItemRecord| AadContext {
        vault_id: item.vault_id.clone(),
        entity_id: item.id.clone(),
        entity_type: "item".into(),
        version: item.encryption_version as u64,
        user_id: item.encrypted_by_user_id.clone(),
    };
    let plaintext = decrypt_with_aad(
        &EncryptedData {
            ciphertext: item.encrypted_data.clone(),
            iv: item.encryption_iv.clone(),
            algorithm: item.encryption_algorithm.clone(),
        },
        &TEST_VAULT_KEY,
        &item_scope(&item),
    )
    .unwrap();
    let sealed = encrypt_with_aad(&plaintext, &new_key, &item_scope(&item)).unwrap();
    item.encrypted_data = sealed.ciphertext;
    item.encryption_iv = sealed.iv;
    let file = &mut item.attachments[0];
    let key_scope = scope(
        "vault-2",
        "file-1",
        "attachment_key",
        file.envelope_version as u64,
    );
    let wrapped = rewrap_attachment_key(
        &EncryptedData {
            ciphertext: file.encrypted_attachment_key.clone(),
            iv: file.attachment_key_iv.clone(),
            algorithm: file.attachment_key_algorithm.clone(),
        },
        &TEST_VAULT_KEY,
        &new_key,
        &key_scope,
        &key_scope,
    )
    .unwrap();
    file.encrypted_attachment_key = wrapped.ciphertext;
    file.attachment_key_iv = wrapped.iv;
    let mut vault = personal_vault("vault-2", USER);
    vault.key_version = 2;
    vault.encrypted_vault_key = encrypt_vault_key_with_muk(
        &new_key,
        &TEST_MASTER_UNLOCK_KEY,
        &VaultKeyWrapContext::new("vault-2", USER, 2),
    )
    .unwrap();

    let rotated = seeded_with(false, vec![vault], vec![item]).await;

    assert_eq!(rotated.shown_files(), ["notes.txt"]);
    assert_eq!(rotated.open_file("file-1").await, CONTENT);
}

#[tokio::test]
async fn a_move_is_sealed_again_for_files_that_changed_meanwhile() {
    type Change = fn(&FakeServer);
    let added: Change = |server| {
        let file = serde_json::to_value(uploaded_file("file-2", "added.txt")).unwrap();
        server.attachments.lock().unwrap().push(file);
    };
    let removed: Change = |server| server.attachments.lock().unwrap().clear();
    let renamed: Change = |server| {
        let file = serde_json::to_value(uploaded_file("file-1", "renamed.txt")).unwrap();
        server.attachments.lock().unwrap()[0] = file;
        // A rename advances the Item, not the key of the file.
        server.created_items.lock().unwrap()[0].version = 2;
    };
    for (change, files) in [
        (added, vec!["added.txt", "notes.txt"]),
        (removed, vec![]),
        (renamed, vec!["renamed.txt"]),
    ] {
        let harness = item_with_file().await;
        let refused = harness.accept_move("vault-2").await;
        change(&harness.server);

        harness.send(&refused).await;

        let [again] = &harness.pending()[..] else {
            panic!("the Move is still wanted: {files:?}");
        };
        assert_ne!(again.operation_id, refused);
        let shown = harness.shown_item();
        assert_eq!(shown.status, ItemProjectionStatus::Pending);
        assert_eq!(shown.vault_id, "vault-2");
        assert_eq!(harness.shown_files(), files);

        harness.send(&again.operation_id).await;

        assert_eq!(harness.pending(), []);
        assert_eq!(harness.stored_item().vault_id, "vault-2");
        assert_eq!(harness.shown_files(), files);
        for file in harness.stored_item().attachments {
            assert_eq!(harness.open_file(&file.id).await, CONTENT);
        }
    }
}

#[tokio::test]
async fn a_lost_answer_moves_an_item_once() {
    let harness = item_with_file().await;
    let operation_id = harness.accept_move("vault-2").await;
    harness.server.lose_next_response();

    harness.send(&operation_id).await;
    assert_eq!(harness.pending().len(), 1);
    harness.send_until_done().await;

    let item = harness.stored_item();
    assert_eq!((item.version, item.vault_id.as_str()), (2, "vault-2"));
    let requests = harness.move_requests();
    assert!(requests
        .iter()
        .all(|request| request.body == requests[0].body
            && request.header("idempotency-key") == Some(&operation_id)));
    assert_eq!(harness.server.outcomes.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn a_refused_move_ends_when_repeating_it_would_change_nothing() {
    // The last two name a conflict, but the Item is still what the request described. That is how
    // the Server answers when the plan of the Team no longer includes files.
    for code in [
        "vault_access_denied",
        "target_vault_access_denied",
        "target_vault_read_only",
        "attachment_state_conflict",
        "item_version_conflict",
    ] {
        let harness = item_with_file().await;
        let operation_id = harness.accept_move("vault-2").await;
        harness.server.reject_next(code);

        harness.send(&operation_id).await;

        assert_eq!(harness.pending(), [], "{code}");
        assert_eq!(harness.move_requests().len(), 1, "{code}");
        let shown = harness.shown_item();
        assert_eq!(shown.vault_id, TEST_VAULT_ID, "{code}");
        assert_eq!(shown.status, ItemProjectionStatus::Authoritative, "{code}");
        assert_eq!(harness.open_file("file-1").await, CONTENT, "{code}");
    }
}

#[tokio::test]
async fn a_repeated_move_uses_only_the_target_key_the_person_moved_to() {
    let harness = item_with_file().await;
    let operation_id = harness.accept_move("vault-2").await;
    harness.server.attachments.lock().unwrap().clear();
    let mut replaced = personal_vault("vault-2", USER);
    replaced.encrypted_vault_key = encrypt_vault_key_with_muk(
        &[31; 32],
        &TEST_MASTER_UNLOCK_KEY,
        &VaultKeyWrapContext::new("vault-2", USER, 1),
    )
    .unwrap();
    // What a refresh notes about a key that replaces another one of the same version.
    replaced.confirmed_from = 2;
    let item = harness.stored_item();
    harness.replica.state.seed_cache(
        &harness.account_id,
        vec![personal_vault(TEST_VAULT_ID, USER), replaced],
        vec![item],
    );
    harness
        .runtime
        .replica()
        .load(&harness.account_id)
        .await
        .unwrap();

    harness.send(&operation_id).await;

    assert_eq!(harness.pending(), []);
    assert_eq!(harness.move_requests().len(), 1);
    assert_eq!(harness.stored_item().vault_id, TEST_VAULT_ID);
}

#[tokio::test]
async fn a_move_waits_offline_and_carries_no_plaintext() {
    let harness = item_with_file().await;
    harness.server.script([Fault::NetworkFailure]);
    let operation_id = harness.accept_move("vault-2").await;
    harness.send(&operation_id).await;

    let [waiting] = &harness.pending()[..] else {
        panic!("an offline Move stays accepted");
    };
    let body = String::from_utf8(waiting.request.body.clone()).unwrap();
    for secret in ["notes.txt", "text/plain", &BASE64.encode(FILE_KEY)] {
        assert!(!body.contains(secret));
    }
    let body: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(body["attachments"][0]["attachmentId"], json!("file-1"));

    harness.send_until_done().await;
    assert_eq!(harness.stored_item().vault_id, "vault-2");
}
