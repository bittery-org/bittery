//! Accepted work and a Vault key that is replaced before it arrives, from the request a person makes
//! to what the Server stores and what the person sees.
use super::attachment_tests::TestUploadSourcePort;
use super::dispatch::DispatchPass;
use super::operation_fixtures::*;
use super::*;
use crate::{
    http_transport::SerializedHttpExecutor,
    replica::{
        AuthorityAttachmentRecord, AuthorityItemRecord, AuthorityVaultRecord, AuthorityVaultType,
    },
    test_fixtures::{
        personal_vault, rsa_identity, TEST_MASTER_UNLOCK_KEY, TEST_VAULT_ID, TEST_VAULT_KEY,
    },
    ImportItemDraft, ItemDraft, ItemProjectionStatus, OperationResolution,
};
use async_trait::async_trait;
use bittery_crypto_core::{
    decrypt_vault_key_with_muk, decrypt_with_aad, encrypt, encrypt_vault_key_for_member,
    encrypt_vault_key_with_muk, encrypt_with_aad, rewrap_attachment_key, AadContext, EncryptedData,
    VaultKeyWrapContext,
};
use serde_json::{json, Value};

const TARGET: &str = "vault-2";
const NEW_KEY: [u8; 32] = [41; 32];
const NEW_MASTER_UNLOCK_KEY: [u8; 32] = [42; 32];

/// How this Account holds the key of the shared Vaults.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Holds {
    AsOwner,
    AsMember,
}

struct ServerState {
    vaults: Vec<AuthorityVaultRecord>,
    items: Vec<AuthorityItemRecord>,
    outcomes: BTreeMap<String, Value>,
    /// Every write that was applied, by the Operation that did it.
    applied: Vec<String>,
    writes: Vec<(String, Value)>,
    lose_replies: usize,
    offline: bool,
    events: Vec<Value>,
    refreshes: usize,
    /// The online requests about files, and the key version that each one named.
    file_requests: Vec<(&'static str, Value)>,
    refuses_files: bool,
}

struct KeyServer(Mutex<ServerState>);

type BTreeMap<K, V> = std::collections::BTreeMap<K, V>;

impl ServerState {
    fn refusal(&self, vault_id: &str, key_version: &Value) -> Option<&'static str> {
        match self.vaults.iter().find(|vault| vault.id == vault_id) {
            None => Some("vault_access_denied"),
            Some(vault) if json!(vault.key_version) != *key_version => Some("vault_key_superseded"),
            Some(_) => None,
        }
    }

    fn write(&mut self, call: &str, body: &Value, if_match: Option<i32>) -> (&'static str, Value) {
        let steps: Vec<&str> = call.split('/').skip(3).collect();
        let rejected = |code: &str| json!({ "status": "rejected", "code": code });
        let applied = |item: &AuthorityItemRecord| json!({ "status": "applied", "itemId": item.id, "version": item.version });
        let sealed = |item: &mut AuthorityItemRecord, body: &Value| {
            item.encrypted_data = body["encryptedData"].as_str().unwrap().into();
            item.encryption_iv = body["encryptionIv"].as_str().unwrap().into();
            item.encryption_version = item.version;
        };
        let version = &body["vaultKeyVersion"];
        match steps[..] {
            ["vaults", vault_id, "items", item_id] => (
                "create_item",
                match self.refusal(vault_id, version) {
                    Some(code) => rejected(code),
                    None => {
                        let mut item = existing_item();
                        item.id = item_id.into();
                        item.vault_id = vault_id.into();
                        sealed(&mut item, body);
                        self.items.push(item.clone());
                        applied(&item)
                    }
                },
            ),
            ["vaults", vault_id, "item-imports"] => (
                "import_items",
                match self.refusal(vault_id, version) {
                    Some(code) => rejected(code),
                    None => {
                        let imported = body["items"].as_array().unwrap();
                        for value in imported {
                            let mut item = existing_item();
                            item.id = value["itemId"].as_str().unwrap().into();
                            item.vault_id = vault_id.into();
                            sealed(&mut item, value);
                            self.items.push(item);
                        }
                        json!({ "status": "applied", "vaultId": vault_id, "importedCount": imported.len() })
                    }
                },
            ),
            ["items", item_id, ref action @ ..] => {
                let (kind, vault_id, version) = match action {
                    ["moves"] => (
                        "move_item",
                        &body["targetVaultId"],
                        &body["targetVaultKeyVersion"],
                    ),
                    ["favorite"] => ("set_item_favorite", &Value::Null, &Value::Null),
                    _ => ("update_item", &body["vaultId"], version),
                };
                if let Some(code) = vault_id
                    .as_str()
                    .and_then(|vault_id| self.refusal(vault_id, version))
                {
                    return (kind, rejected(code));
                }
                let item = self
                    .items
                    .iter_mut()
                    .find(|item| item.id == item_id)
                    .unwrap();
                if Some(item.version) != if_match {
                    return (kind, rejected("item_version_conflict"));
                }
                item.version += 1;
                match kind {
                    "set_item_favorite" => item.favorite = body["favorite"] == true,
                    "move_item" => {
                        sealed(item, body);
                        item.vault_id = TARGET.into();
                        for (file, moved) in item
                            .attachments
                            .iter_mut()
                            .zip(body["attachments"].as_array().unwrap())
                        {
                            file.vault_id = TARGET.into();
                            file.envelope_version += 1;
                            let text = |name: &str| moved[name].as_str().unwrap().to_owned();
                            file.encrypted_attachment_key = text("encryptedAttachmentKey");
                            file.attachment_key_iv = text("attachmentKeyIv");
                            file.encrypted_name = text("encryptedName");
                            file.encryption_iv = text("encryptionIv");
                            file.encrypted_content_type = text("encryptedContentType");
                            file.encrypted_content_type_iv = text("encryptedContentTypeIv");
                        }
                    }
                    _ => sealed(item, body),
                }
                (kind, applied(item))
            }
            _ => panic!("unexpected write {call}"),
        }
    }

    fn file_request(&mut self, method: &str, path: &str, body: &Value) -> Option<Value> {
        let steps: Vec<&str> = path.split('/').skip(3).collect();
        let step = match (method, &steps[..]) {
            ("GET", ["items", item_id, "attachments"]) => {
                let item = self.items.iter().find(|item| item.id == *item_id).unwrap();
                let page =
                    json!({ "items": item.attachments, "hasMore": false, "nextCursor": null });
                return Some(completed(200, serde_json::to_vec(&page).unwrap()));
            }
            ("POST", ["items", _, "attachment-uploads"]) => "grant",
            ("POST", ["items", _, "attachments"]) => "register",
            ("PATCH", ["attachments", _]) => "rename",
            _ => return None,
        };
        let version = &body["vaultKeyVersion"];
        self.file_requests.push((step, version.clone()));
        let refusal = self.refusal(body["vaultId"].as_str().unwrap(), version);
        if self.refuses_files || refusal == Some("vault_key_superseded") {
            let problem = json!({
                "type": "about:blank", "title": "Conflict", "status": 409,
                "detail": "Vault key was replaced", "instance": "/", "requestId": "request-1",
                "code": "VAULT_KEY_SUPERSEDED", "retryable": false
            });
            let mut response = completed(409, serde_json::to_vec(&problem).unwrap());
            response["headers"][0]["value"] = json!("application/problem+json");
            return Some(response);
        }
        assert_eq!(refusal, None);
        let text = |name: &str| body[name].as_str().unwrap().to_owned();
        let answer = match step {
            "grant" => json!({
                "attachmentId": "uploaded", "key": "attachments/uploaded",
                "uploadUrl": "https://objects.example.test/upload"
            }),
            "register" => {
                let mut items = self.items.iter_mut();
                let item = items.find(|item| item.id == steps[1]).unwrap();
                item.attachments.push(AuthorityAttachmentRecord {
                    id: text("attachmentId"),
                    storage_key: text("storageKey"),
                    encrypted_name: text("encryptedName"),
                    encryption_iv: text("encryptionIv"),
                    encrypted_attachment_key: text("encryptedAttachmentKey"),
                    attachment_key_iv: text("attachmentKeyIv"),
                    encrypted_content_type: text("encryptedContentType"),
                    encrypted_content_type_iv: text("encryptedContentTypeIv"),
                    file_size: i32::try_from(body["fileSize"].as_i64().unwrap()).unwrap(),
                    ..file()
                });
                json!({ "attachmentId": body["attachmentId"] })
            }
            _ => {
                let mut files = self.items.iter_mut().flat_map(|item| &mut item.attachments);
                let file = files.find(|file| file.id == steps[1]).unwrap();
                file.encrypted_name = text("encryptedName");
                file.encryption_iv = text("encryptionIv");
                json!({ "success": true })
            }
        };
        Some(completed(200, serde_json::to_vec(&answer).unwrap()))
    }

    /// What the rotation of a person who may do it leaves on the Server.
    fn rotate(&mut self, holds: Holds, vault_id: &str, old: &[u8; 32], new: &[u8; 32]) {
        for item in &mut self.items {
            if item.vault_id != vault_id {
                continue;
            }
            let context = scope(vault_id, &item.id, "item", item.encryption_version);
            let content = decrypt_with_aad(
                &EncryptedData {
                    ciphertext: item.encrypted_data.clone(),
                    iv: item.encryption_iv.clone(),
                    algorithm: item.encryption_algorithm.clone(),
                },
                old,
                &context,
            )
            .unwrap();
            let sealed = encrypt_with_aad(&content, new, &context).unwrap();
            item.encrypted_data = sealed.ciphertext;
            item.encryption_iv = sealed.iv;
            for file in &mut item.attachments {
                let context = scope(vault_id, &file.id, "attachment_key", file.envelope_version);
                let current = EncryptedData {
                    ciphertext: file.encrypted_attachment_key.clone(),
                    iv: file.attachment_key_iv.clone(),
                    algorithm: file.attachment_key_algorithm.clone(),
                };
                let wrapped =
                    rewrap_attachment_key(&current, old, new, &context, &context).unwrap();
                file.encrypted_attachment_key = wrapped.ciphertext;
                file.attachment_key_iv = wrapped.iv;
            }
        }
        self.hand_out(holds, vault_id, new);
    }

    /// Names a key as the next one of the Vault, whether or not its content is sealed under it.
    fn hand_out(&mut self, holds: Holds, vault_id: &str, key: &[u8; 32]) {
        let mut vaults = self.vaults.iter_mut();
        let vault = vaults.find(|vault| vault.id == vault_id).unwrap();
        vault.key_version += 1;
        vault.encrypted_vault_key = wrapped(holds, vault_id, key, vault.key_version);
    }
}

#[async_trait]
impl SerializedHttpExecutor for KeyServer {
    async fn invoke(&self, request: zeroize::Zeroizing<String>) -> Result<String, RuntimeError> {
        let request: Value = serde_json::from_str(&request).unwrap();
        let url = url::Url::parse(request["url"].as_str().unwrap()).unwrap();
        let path = url.path().to_owned();
        let header = |name: &str| {
            let headers = request["headers"].as_array().unwrap().iter();
            headers
                .filter(|header| header["name"].as_str().unwrap().eq_ignore_ascii_case(name))
                .map(|header| header["value"].as_str().unwrap().to_owned())
                .next()
        };
        let answer = |body: &Value| completed(200, serde_json::to_vec(body).unwrap());
        let mut state = self.0.lock().unwrap();
        if state.offline {
            return Ok(json!({ "type": "networkFailure" }).to_string());
        }
        if let Some(operation_id) = header("idempotency-key") {
            let body: Vec<u8> = serde_json::from_value(request["body"].clone()).unwrap();
            let body: Value = serde_json::from_slice(&body).unwrap();
            state.writes.push((operation_id.clone(), body.clone()));
            let outcome = match state.outcomes.get(&operation_id) {
                Some(outcome) => outcome.clone(),
                None => {
                    let if_match =
                        header("if-match").map(|value| value.trim_matches('"').parse().unwrap());
                    let (kind, result) = state.write(&path, &body, if_match);
                    if result["status"] == "applied" {
                        state.applied.push(operation_id.clone());
                    }
                    let outcome =
                        json!({ "operationId": operation_id, "kind": kind, "result": result });
                    state.outcomes.insert(operation_id, outcome.clone());
                    outcome
                }
            };
            if state.lose_replies > 0 {
                state.lose_replies -= 1;
                return Ok(json!({ "type": "networkFailure" }).to_string());
            }
            return Ok(answer(&outcome).to_string());
        }
        let body: Vec<u8> = serde_json::from_value(request["body"].clone()).unwrap();
        let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        if let Some(answer) = state.file_request(request["method"].as_str().unwrap(), &path, &body)
        {
            return Ok(answer.to_string());
        }
        let response = if let Some(operation_id) = path.strip_prefix("/api/v1/operations/") {
            match state.outcomes.get(operation_id) {
                Some(outcome) => answer(outcome),
                None => completed(404, b"{}".to_vec()),
            }
        } else if path.ends_with("/travel-mode") {
            answer(
                &json!({ "enabled": false, "hiddenVaultIds": [], "enabledAt": null,
                "updatedAt": "2023-11-14T22:13:20Z" }),
            )
        } else if path.ends_with("/sync/changes") {
            let events = std::mem::take(&mut state.events);
            let cursor = events.last().map(|event| json!({ "id": event["id"] }));
            answer(
                &json!({ "events": events, "cursor": cursor, "hasMore": false,
                "requiresFullRefresh": false }),
            )
        } else if path.ends_with("/sync/bootstrap") {
            let mut page = json!({ "nextCursor": null, "syncCursor": null, "hasMore": false });
            if url.query().unwrap().contains("phase=vaults") {
                state.refreshes += 1;
                page["phase"] = json!("vaults");
                page["vaults"] = crate::test_fixtures::as_sent(&state.vaults);
            } else {
                page["phase"] = json!("items");
                page["items"] = json!(state.items);
            }
            answer(&page)
        } else if let Some(item_id) = path.strip_prefix("/api/v1/items/") {
            let item_id = item_id.trim_end_matches("/authority");
            match state.items.iter().find(|item| item.id == item_id) {
                Some(item) => {
                    let mut value = serde_json::to_value(item).unwrap();
                    if !path.ends_with("/authority") {
                        value.as_object_mut().unwrap().remove("attachments");
                    }
                    answer(&value)
                }
                None => completed(404, b"{}".to_vec()),
            }
        } else {
            panic!("unexpected request {path}");
        };
        Ok(response.to_string())
    }
    fn cancel(&self, _: &str) {}
}

fn scope(vault_id: &str, id: &str, entity_type: &str, version: i32) -> AadContext {
    AadContext {
        vault_id: vault_id.into(),
        entity_id: id.into(),
        entity_type: entity_type.into(),
        version: version as u64,
        user_id: USER.into(),
    }
}

fn wrapped(holds: Holds, vault_id: &str, key: &[u8; 32], version: i32) -> String {
    match holds {
        Holds::AsOwner => encrypt_vault_key_with_muk(
            key,
            &TEST_MASTER_UNLOCK_KEY,
            &VaultKeyWrapContext::new(vault_id, USER, version as u64),
        ),
        Holds::AsMember => encrypt_vault_key_for_member(key, &rsa_identity().public_key),
    }
    .unwrap()
}

fn login(title: &str) -> ItemDraft {
    let ItemDraft::Login(mut login) = draft() else {
        unreachable!()
    };
    login.title = title.into();
    ItemDraft::Login(login)
}

fn reseal_as(item: &mut AuthorityItemRecord, content: &ItemDraft, key: &[u8; 32]) {
    let content = super::create::item_plaintext(content).unwrap();
    let context = scope(&item.vault_id, &item.id, "item", item.encryption_version);
    let sealed = encrypt_with_aad(&content, key, &context).unwrap();
    item.encrypted_data = sealed.ciphertext;
    item.encryption_iv = sealed.iv;
}

fn file() -> AuthorityAttachmentRecord {
    use base64::Engine as _;
    let key = [13; 32];
    let seal = |plaintext: &str, key: &[u8], entity_type: &str| {
        encrypt_with_aad(
            plaintext,
            key,
            &scope(TEST_VAULT_ID, "file", entity_type, 1),
        )
        .unwrap()
    };
    let encoded = base64::engine::general_purpose::STANDARD.encode(key);
    let wrapped = seal(&encoded, &TEST_VAULT_KEY, "attachment_key");
    let name = seal("notes.txt", &key, "attachment_name");
    let content_type = seal("text/plain", &key, "attachment_content_type");
    AuthorityAttachmentRecord {
        id: "file".into(),
        item_id: "item-existing".into(),
        vault_id: TEST_VAULT_ID.into(),
        blob_vault_id: TEST_VAULT_ID.into(),
        storage_key: "attachments/file".into(),
        encrypted_name: name.ciphertext,
        encryption_iv: name.iv,
        encryption_algorithm: name.algorithm,
        encrypted_attachment_key: wrapped.ciphertext,
        attachment_key_iv: wrapped.iv,
        attachment_key_algorithm: wrapped.algorithm,
        encrypted_content_type: content_type.ciphertext,
        encrypted_content_type_iv: content_type.iv,
        envelope_version: 1,
        file_size: 4,
        uploaded_by: USER.into(),
        created_at: "2026-08-23T00:00:00Z".into(),
    }
}

struct Setup {
    runtime: Arc<Runtime>,
    server: Arc<KeyServer>,
    seed: Harness,
    holds: Holds,
}

/// Two shared Vaults with two Items each. The first Item has a file.
async fn setup(holds: Holds) -> Setup {
    let vaults = [TEST_VAULT_ID, TARGET].map(|id| AuthorityVaultRecord {
        vault_type: AuthorityVaultType::Team,
        encrypted_vault_key: wrapped(holds, id, &TEST_VAULT_KEY, 1),
        ..personal_vault(id, USER)
    });
    let mut item = existing_item();
    item.attachments = vec![file()];
    let other = |id: &str, vault_id: &str| {
        let mut other = existing_item();
        other.id = id.into();
        other.vault_id = vault_id.into();
        reseal_as(&mut other, &login("Other"), &TEST_VAULT_KEY);
        other
    };
    let items = vec![
        item,
        other("other-1", TEST_VAULT_ID),
        other("other-2", TARGET),
        other("other-3", TARGET),
    ];
    let seed = seeded_with(true, vaults.to_vec(), items.clone()).await;
    let server = Arc::new(KeyServer(Mutex::new(ServerState {
        vaults: vaults.to_vec(),
        items,
        outcomes: BTreeMap::new(),
        applied: Vec::new(),
        writes: Vec::new(),
        lose_replies: 0,
        offline: false,
        events: Vec::new(),
        refreshes: 0,
        file_requests: Vec::new(),
        refuses_files: false,
    })));
    let runtime = started(&seed, &server).await;
    runtime.unlock_account(&seed.account_id).await.unwrap();
    Setup {
        runtime,
        server,
        seed,
        holds,
    }
}

async fn started(seed: &Harness, server: &Arc<KeyServer>) -> Arc<Runtime> {
    let runtime = Runtime::with_test_dispatch_environment(
        seed.replica.clone(),
        seed.platform.clone(),
        server.clone(),
        auth_config(),
        seed.clock.clone(),
        seed.timer.clone(),
    );
    let loaded = runtime.replica.load(&seed.account_id).await.unwrap();
    assert!(loaded.is_some());
    runtime
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Work {
    Create,
    Update,
    Import,
    Move,
}

const EVERY_WORK: [Work; 4] = [Work::Create, Work::Update, Work::Import, Work::Move];

impl Work {
    /// The Vault whose key seals it.
    fn vault(self) -> &'static str {
        match self {
            Self::Move => TARGET,
            _ => TEST_VAULT_ID,
        }
    }
}

impl Setup {
    fn state(&self) -> std::sync::MutexGuard<'_, ServerState> {
        self.server.0.lock().unwrap()
    }

    fn snapshot(&self) -> crate::replica::AccountState {
        let snapshot = self.runtime.replica.snapshot(&self.seed.account_id);
        let snapshot = snapshot.unwrap();
        assert_eq!(snapshot.failure, None);
        snapshot.as_ref().clone()
    }

    async fn request(&self, request: RuntimeRequest) -> Result<RuntimeResponse, RuntimeError> {
        self.runtime
            .request(request, RequestCancellation::new())
            .await
    }

    /// Answers the identity the host was given, and the Items that carry "Offline".
    async fn accept(&self, work: Work) -> (String, Vec<String>) {
        let account_id = self.seed.account_id.clone();
        let answer = self
            .request(match work {
                Work::Create => RuntimeRequest::CreateItem {
                    account_id,
                    vault_id: TEST_VAULT_ID.into(),
                    draft: login("Offline"),
                },
                Work::Update => RuntimeRequest::UpdateItem {
                    account_id,
                    item_id: "item-existing".into(),
                    guard: self.shown("item-existing").edit_guard.unwrap(),
                    draft: login("Offline"),
                },
                Work::Import => RuntimeRequest::ImportItems {
                    account_id,
                    vault_id: TEST_VAULT_ID.into(),
                    items: [true, false]
                        .map(|favorite| ImportItemDraft {
                            draft: login("Offline"),
                            favorite,
                        })
                        .into(),
                },
                Work::Move => RuntimeRequest::MoveItem {
                    account_id,
                    item_id: "item-existing".into(),
                    target_vault_id: TARGET.into(),
                },
            })
            .await
            .unwrap();
        match answer {
            RuntimeResponse::Accepted {
                operation_id,
                item_id,
                ..
            } => (operation_id, vec![item_id]),
            RuntimeResponse::ImportBatchAccepted {
                operation_id,
                item_ids,
                ..
            } => (operation_id, item_ids),
            other => panic!("expected acceptance, got {other:?}"),
        }
    }

    /// Another device gives the Vault a new key.
    fn rotate(&self, vault_id: &str, old: &[u8; 32], new: &[u8; 32]) {
        self.state().rotate(self.holds, vault_id, old, new);
    }

    /// Runs the dispatcher and every refresh it needs until nothing is left to do.
    async fn deliver(&self) {
        for _ in 0..40 {
            match self.runtime.dispatch_eligible_operations().await {
                DispatchPass::Progressed => {}
                DispatchPass::WaitFor { milliseconds } => self.seed.clock.advance(milliseconds),
                DispatchPass::Parked => {
                    if !self.snapshot().needs_refresh {
                        return;
                    }
                    self.refresh().await;
                }
            }
        }
        panic!("the work never settles: {:?}", self.snapshot().operations);
    }

    async fn refresh(&self) {
        self.runtime
            .bootstrap_account(&self.seed.account_id, RequestCancellation::new())
            .await
            .unwrap();
    }

    fn shown(&self, item_id: &str) -> crate::ItemProjection {
        let request = ObservationRequest::Items {
            account_id: self.seed.account_id.clone(),
        };
        match self.runtime.projection(&request).unwrap().projection {
            RuntimeProjection::Items(items) => items
                .items
                .iter()
                .find(|item| item.item_id == item_id)
                .unwrap_or_else(|| panic!("{item_id} is not visible"))
                .clone(),
            other => panic!("expected Items, got {other:?}"),
        }
    }

    fn assert_shown(&self, item_id: &str, title: &str, status: ItemProjectionStatus) {
        let shown = self.shown(item_id);
        let data = serde_json::to_value(&shown.data).unwrap();
        assert!(data.to_string().contains(title), "{data}");
        assert_eq!(shown.status, status);
    }

    /// What the host learns about the identity it was given.
    fn resolution(&self, operation_id: &str) -> OperationResolution {
        let request = ObservationRequest::Operations {
            account_id: self.seed.account_id.clone(),
        };
        match self.runtime.projection(&request).unwrap().projection {
            RuntimeProjection::Operations(operations) => {
                let mut known = operations
                    .operations
                    .into_iter()
                    .filter(|operation| operation.operation_id == operation_id);
                let resolution = known.next().unwrap().resolution;
                assert!(known.next().is_none(), "one answer for each identity");
                resolution
            }
            other => panic!("expected Operations, got {other:?}"),
        }
    }

    /// The content of an Item on the Server, which has to open with this key.
    fn stored(&self, item_id: &str, key: &[u8; 32]) -> String {
        let state = self.state();
        let item = state.items.iter().find(|item| item.id == item_id).unwrap();
        decrypt_with_aad(
            &EncryptedData {
                ciphertext: item.encrypted_data.clone(),
                iv: item.encryption_iv.clone(),
                algorithm: item.encryption_algorithm.clone(),
            },
            key,
            &scope(&item.vault_id, &item.id, "item", item.encryption_version),
        )
        .expect("the stored Item opens with the current key")
    }
}

#[tokio::test]
async fn work_is_sealed_again_once_when_a_new_key_comes_first() {
    for holds in [Holds::AsOwner, Holds::AsMember] {
        for work in EVERY_WORK {
            let setup = setup(holds).await;
            let (given, items) = setup.accept(work).await;
            setup.rotate(work.vault(), &TEST_VAULT_KEY, &NEW_KEY);
            setup.refresh().await;
            if work != Work::Import {
                // Before it is sent, the new key already replaced the one it is sealed under.
                setup.assert_shown(&items[0], "", ItemProjectionStatus::Pending);
            }

            setup.deliver().await;

            let label = format!("{holds:?} {work:?}");
            assert!(setup.snapshot().operations.is_empty(), "{label}");
            assert_eq!(setup.resolution(&given), OperationResolution::Applied);
            let title = if work == Work::Move {
                "Bank"
            } else {
                "Offline"
            };
            for item in &items {
                assert!(setup.stored(item, &NEW_KEY).contains(title), "{label}");
                setup.assert_shown(item, title, ItemProjectionStatus::Authoritative);
            }
            if work == Work::Move {
                assert_eq!(setup.shown(&items[0]).vault_id, TARGET);
                assert_eq!(setup.shown(&items[0]).attachments[0].name, "notes.txt");
            }
            let state = setup.state();
            assert_eq!(state.applied.len(), 1, "{label}");
            // Refused once under the identity the host knows, applied under another.
            assert_ne!(state.applied[0], given, "{label}");
            assert_eq!(state.outcomes.len(), 2, "{label}");
        }
    }
}

#[tokio::test]
async fn work_that_arrived_before_the_new_key_is_not_repeated() {
    for work in EVERY_WORK {
        let setup = setup(Holds::AsMember).await;
        let (given, items) = setup.accept(work).await;
        setup.state().lose_replies = 1;
        assert!(matches!(
            setup.runtime.dispatch_eligible_operations().await,
            DispatchPass::Progressed
        ));
        assert_eq!(setup.snapshot().operations.len(), 1);
        setup.rotate(work.vault(), &TEST_VAULT_KEY, &NEW_KEY);

        setup.deliver().await;
        setup.refresh().await;

        assert!(setup.snapshot().operations.is_empty(), "{work:?}");
        assert_eq!(setup.resolution(&given), OperationResolution::Applied);
        assert_eq!(setup.state().applied, [given], "{work:?}");
        for item in &items {
            setup.assert_shown(item, "", ItemProjectionStatus::Authoritative);
        }
    }
}

#[tokio::test]
async fn work_survives_several_new_keys_and_a_lost_reply() {
    let setup = setup(Holds::AsMember).await;
    let (given, items) = setup.accept(Work::Create).await;
    setup.rotate(TEST_VAULT_ID, &TEST_VAULT_KEY, &NEW_KEY);
    setup.rotate(TEST_VAULT_ID, &NEW_KEY, &[43; 32]);
    setup.state().lose_replies = 1;

    // Refused, and sealed again with the third key.
    while setup.state().writes.len() < 2
        || setup
            .snapshot()
            .operations
            .values()
            .next()
            .unwrap()
            .superseded
    {
        assert!(!matches!(
            setup.runtime.dispatch_eligible_operations().await,
            DispatchPass::WaitFor { milliseconds: 0 }
        ));
        setup.seed.clock.advance(1_000);
        if setup.snapshot().needs_refresh {
            setup.refresh().await;
        }
    }
    // And once more before it is sent.
    setup.rotate(TEST_VAULT_ID, &[43; 32], &[44; 32]);
    setup.deliver().await;

    assert_eq!(setup.resolution(&given), OperationResolution::Applied);
    assert!(setup.stored(&items[0], &[44; 32]).contains("Offline"));
    assert_eq!(setup.state().applied.len(), 1);
}

/// Locking ends every use of the keys, but not the sending of what was accepted.
#[tokio::test]
async fn a_locked_account_seals_again_after_the_next_unlock() {
    let setup = setup(Holds::AsMember).await;
    let (given, items) = setup.accept(Work::Create).await;
    setup.rotate(TEST_VAULT_ID, &TEST_VAULT_KEY, &NEW_KEY);
    setup
        .runtime
        .mark_account_locked(&setup.seed.account_id)
        .await
        .unwrap();

    for _ in 0..4 {
        setup.runtime.dispatch_eligible_operations().await;
    }

    let waiting = crate::test_fixtures::rows(&setup.snapshot().operations).remove(0);
    assert!(waiting.superseded);
    assert_eq!(setup.state().writes.len(), 1);
    assert_eq!(setup.resolution(&given), OperationResolution::Pending);

    // It waits just as well through a restart.
    let runtime = started(&setup.seed, &setup.server).await;
    let setup = Setup { runtime, ..setup };
    setup
        .runtime
        .unlock_account(&setup.seed.account_id)
        .await
        .unwrap();
    setup.assert_shown(&items[0], "Offline", ItemProjectionStatus::Pending);
    setup.deliver().await;

    assert_eq!(setup.resolution(&given), OperationResolution::Applied);
    assert!(setup.stored(&items[0], &NEW_KEY).contains("Offline"));
}

#[tokio::test]
async fn the_end_of_a_refresh_wakes_the_work_that_waits_for_it() {
    let setup = setup(Holds::AsOwner).await;
    setup.accept(Work::Update).await;
    setup.rotate(TEST_VAULT_ID, &TEST_VAULT_KEY, &NEW_KEY);
    let dispatcher = tokio::spawn(Arc::clone(&setup.runtime).run_operation_dispatch());
    until("the update is refused", || {
        setup
            .snapshot()
            .operations
            .values()
            .next()
            .unwrap()
            .superseded
    })
    .await;
    settle().await;
    assert_eq!(setup.state().writes.len(), 1);

    setup.refresh().await;
    until("the update is applied", || {
        setup.snapshot().operations.is_empty()
    })
    .await;

    setup.runtime.close().await;
    dispatcher.await.unwrap();
}

/// A Member gets the wrapped key from the Server as it is, so the Server could name any key. Work is
/// sealed under it only if it opens what this Device already had, and waits otherwise.
#[tokio::test]
async fn nothing_is_sealed_under_a_key_the_server_chose() {
    const CHOSEN: [u8; 32] = [99; 32];
    type Change = fn(&mut ServerState);
    // The Items stay as they are and do not open.
    let as_they_were: Change = |_| {};
    // The Items open, but they say something else.
    let made_up: Change = |state| {
        for item in &mut state.items {
            reseal_as(item, &login("Made up"), &CHOSEN);
            item.attachments.clear();
        }
    };
    // Somebody told the Server what one Item of each Vault says.
    let one_known: Change = |state| {
        for item in &mut state.items {
            let known = match item.id.as_str() {
                "item-existing" => draft(),
                "other-2" => login("Other"),
                _ => login("Made up"),
            };
            reseal_as(item, &known, &CHOSEN);
            item.attachments.clear();
        }
    };
    // There is nothing to compare.
    let gone: Change = |state| state.items.clear();
    for change in [as_they_were, made_up, one_known, gone] {
        for work in EVERY_WORK {
            let setup = setup(Holds::AsMember).await;
            let (given, items) = setup.accept(work).await;
            {
                let mut state = setup.state();
                change(&mut state);
                state.hand_out(setup.holds, work.vault(), &CHOSEN);
            }

            setup.deliver().await;

            assert_eq!(setup.snapshot().waiting().count(), 1, "{work:?}");
            assert_eq!(setup.resolution(&given), OperationResolution::Pending);
            assert_eq!(
                setup.state().writes.len(),
                1,
                "{work:?} is never sent again"
            );
            if work == Work::Import {
                // Its Items are shown once the Server has them.
                continue;
            }
            // It stays, also through a restart.
            let runtime = started(&setup.seed, &setup.server).await;
            let setup = Setup { runtime, ..setup };
            setup
                .runtime
                .unlock_account(&setup.seed.account_id)
                .await
                .unwrap();
            let title = if work == Work::Move {
                "Bank"
            } else {
                "Offline"
            };
            setup.assert_shown(&items[0], title, ItemProjectionStatus::Pending);
        }
    }
}

/// The failed change is the only copy of what the person wrote.
#[tokio::test]
async fn a_change_that_could_not_be_saved_blocks_no_other_and_stays() {
    let setup = setup(Holds::AsMember).await;
    setup.accept(Work::Update).await;
    setup.rotate(TEST_VAULT_ID, &TEST_VAULT_KEY, &NEW_KEY);
    // It is refused. Then this person loses access before it is sealed again, and gets it back.
    setup.runtime.dispatch_eligible_operations().await;
    let vault = setup.state().vaults.remove(0);
    setup.deliver().await;
    setup.state().vaults.push(vault);
    setup
        .runtime
        .require_authority_refresh(&setup.seed.account_id)
        .await
        .unwrap();
    setup.deliver().await;

    setup
        .request(RuntimeRequest::SetItemFavorite {
            account_id: setup.seed.account_id.clone(),
            item_id: "item-existing".into(),
            favorite: true,
        })
        .await
        .unwrap();
    setup.deliver().await;

    assert_eq!(setup.state().applied.len(), 1);
    setup.assert_shown("item-existing", "Offline", ItemProjectionStatus::Failed);
}

/// Another person changed the Item as well. That is a conflict under the new key like under the old.
#[tokio::test]
async fn an_edit_of_somebody_else_is_still_a_conflict() {
    let setup = setup(Holds::AsMember).await;
    let (given, _) = setup.accept(Work::Update).await;
    setup.rotate(TEST_VAULT_ID, &TEST_VAULT_KEY, &NEW_KEY);
    {
        let mut state = setup.state();
        state.items[0].version = 2;
        state.items[0].favorite = true;
    }

    setup.deliver().await;

    assert_eq!(setup.resolution(&given), OperationResolution::Rejected);
    assert!(setup.state().applied.is_empty());
    assert!(setup.stored("item-existing", &NEW_KEY).contains("Bank"));
}

/// The Server says that the key was replaced and still names the old one as the current.
#[tokio::test]
async fn a_server_that_contradicts_itself_is_asked_less_and_less_often() {
    let setup = setup(Holds::AsMember).await;
    let (given, items) = setup.accept(Work::Create).await;
    let refused = json!({ "operationId": given, "kind": "create_item",
        "result": { "status": "rejected", "code": "vault_key_superseded" } });
    setup.state().outcomes.insert(given.clone(), refused);

    let mut waits = Vec::new();
    while waits.len() < 4 {
        match setup.runtime.dispatch_eligible_operations().await {
            DispatchPass::WaitFor { milliseconds } => {
                waits.push(milliseconds);
                setup.seed.clock.advance(milliseconds);
            }
            _ if setup.snapshot().needs_refresh => {
                setup.refresh().await;
            }
            _ => {}
        }
    }

    assert_eq!(waits, [1_000, 2_000, 4_000, 8_000]);
    assert_eq!(setup.state().writes.len(), 1);
    setup.assert_shown(&items[0], "Offline", ItemProjectionStatus::Pending);
}

/// The feed names the refused Operation while it waits for the refresh that the same page asks for.
#[tokio::test]
async fn refused_work_does_not_hold_up_the_feed() {
    let setup = setup(Holds::AsMember).await;
    let (given, _) = setup.accept(Work::Create).await;
    setup.rotate(TEST_VAULT_ID, &TEST_VAULT_KEY, &NEW_KEY);
    let event = |id: &str, kind: &str, entity: &str, entity_id: &str| {
        json!({ "id": id, "type": kind, "entityType": entity, "entityId": entity_id, "userId": USER,
            "vaultId": null, "clientId": null, "metadata": null, "timestamp": "1700000000000",
            "version": 1 })
    };
    setup.runtime.dispatch_eligible_operations().await;
    assert!(
        setup
            .snapshot()
            .operations
            .values()
            .next()
            .unwrap()
            .superseded
    );
    setup.refresh().await;
    setup.state().events = vec![event("1", "operation_resolved", "operation", &given)];

    setup.refresh().await;

    let cursor = setup.snapshot().cursor;
    assert_eq!(
        cursor,
        crate::replica::SyncCursor::CapturedValue { id: "1".into() }
    );
}

/// An Item that does not open means that its Vault has a new key, not that the Account is broken.
#[tokio::test]
async fn an_item_under_an_unknown_key_asks_for_a_refresh() {
    // As the answer to a change that carries no content, and as a change on another device.
    for own_change in [true, false] {
        let setup = setup(Holds::AsMember).await;
        setup.rotate(TEST_VAULT_ID, &TEST_VAULT_KEY, &NEW_KEY);
        if own_change {
            setup
                .request(RuntimeRequest::SetItemFavorite {
                    account_id: setup.seed.account_id.clone(),
                    item_id: "item-existing".into(),
                    favorite: true,
                })
                .await
                .unwrap();
            setup.deliver().await;
        } else {
            setup.state().events = vec![json!({ "id": "1", "type": "item_updated",
                "entityType": "item", "entityId": "item-existing", "userId": USER,
                "vaultId": TEST_VAULT_ID, "clientId": null, "metadata": null,
                "timestamp": "1700000000000", "version": 1 })];
            setup.refresh().await;
        }

        assert_eq!(setup.state().refreshes, 1);
        assert!(!setup.snapshot().needs_refresh);
        setup.assert_shown("item-existing", "Bank", ItemProjectionStatus::Authoritative);
        assert_eq!(setup.shown("item-existing").favorite, own_change);
    }
}

impl Setup {
    /// What a sign-in leaves here after the password was changed on another device.
    fn sign_in_with_the_new_password(&self) {
        let private_key = encrypt(&rsa_identity().private_key, &NEW_MASTER_UNLOCK_KEY).unwrap();
        let mut state = self.state();
        for vault in &mut state.vaults {
            if self.holds == Holds::AsOwner {
                let context = VaultKeyWrapContext::new(&vault.id, USER, vault.key_version as u64);
                let key = decrypt_vault_key_with_muk(
                    &vault.encrypted_vault_key,
                    &TEST_MASTER_UNLOCK_KEY,
                    &context,
                )
                .unwrap();
                vault.encrypted_vault_key =
                    encrypt_vault_key_with_muk(&key, &NEW_MASTER_UNLOCK_KEY, &context).unwrap();
            }
        }
        self.runtime.live_master_unlock_keys.lock().unwrap().insert(
            (self.seed.account_id.clone(), INCARNATION.into()),
            LiveMasterUnlockKey::with_private_key(
                Zeroizing::new(NEW_MASTER_UNLOCK_KEY),
                Some(serde_json::to_string(&private_key).unwrap()),
            ),
        );
    }
}

#[tokio::test]
async fn a_password_change_on_another_device_leaves_accepted_work_readable() {
    for holds in [Holds::AsOwner, Holds::AsMember] {
        let setup = setup(holds).await;
        let (given, items) = setup.accept(Work::Create).await;
        setup.rotate(TEST_VAULT_ID, &TEST_VAULT_KEY, &NEW_KEY);
        setup.sign_in_with_the_new_password();

        setup.deliver().await;

        assert_eq!(setup.resolution(&given), OperationResolution::Applied);
        assert!(setup.stored(&items[0], &NEW_KEY).contains("Offline"));
    }
}

/// Takes files, and lets something happen on the Server while the first one arrives.
struct Storage {
    server: Arc<KeyServer>,
    meanwhile: fn(&mut ServerState, Holds),
    holds: Holds,
    files: Arc<Mutex<usize>>,
}

struct StoredFile;

#[async_trait]
impl AttachmentUploadTransferPort for Storage {
    async fn open(
        &self,
        _: &AccountId,
        _: &str,
        _: &str,
        _: u64,
        _: RequestCancellation,
    ) -> Result<Box<dyn AttachmentUploadBinary>, AttachmentTransferError> {
        *self.files.lock().unwrap() += 1;
        (self.meanwhile)(&mut self.server.0.lock().unwrap(), self.holds);
        Ok(Box::new(StoredFile))
    }
}

#[async_trait]
impl AttachmentUploadBinary for StoredFile {
    async fn write(
        &mut self,
        _: &[u8],
        _: RequestCancellation,
    ) -> Result<(), AttachmentTransferError> {
        Ok(())
    }
    async fn finish(
        &mut self,
        digest: &str,
        _: RequestCancellation,
    ) -> Result<AttachmentUploadBinaryOutcome, AttachmentTransferError> {
        Ok(AttachmentUploadBinaryOutcome::Uploaded {
            ciphertext_sha256: digest.into(),
        })
    }
    async fn abort(&mut self) -> Result<(), AttachmentTransferError> {
        Ok(())
    }
}

impl Setup {
    /// Answers how many times a file was sent to the storage.
    async fn upload(
        &self,
        meanwhile: fn(&mut ServerState, Holds),
    ) -> (Result<RuntimeResponse, RuntimeError>, usize) {
        let files = Arc::new(Mutex::new(0));
        self.runtime
            .install_attachment_upload(AttachmentUploadFacade::new(
                Arc::new(TestUploadSourcePort {
                    bytes: b"what the file says".to_vec(),
                    claims: Arc::default(),
                    closed: Arc::default(),
                }),
                Arc::new(Storage {
                    server: self.server.clone(),
                    meanwhile,
                    holds: self.holds,
                    files: files.clone(),
                }),
            ));
        let answer = self
            .request(RuntimeRequest::UploadAttachment {
                account_id: self.seed.account_id.clone(),
                item_id: "item-existing".into(),
                name: "report.txt".into(),
                content_type: "text/plain".into(),
                file_size: 18,
                source_capability_id: "source".into(),
            })
            .await;
        let sent = *files.lock().unwrap();
        (answer, sent)
    }

    async fn rename(&self) -> Result<RuntimeResponse, RuntimeError> {
        self.request(RuntimeRequest::RenameAttachment {
            account_id: self.seed.account_id.clone(),
            attachment_id: "file".into(),
            name: "renamed.txt".into(),
        })
        .await
    }

    fn file_names(&self) -> Vec<String> {
        let shown = self.shown("item-existing");
        shown
            .attachments
            .into_iter()
            .map(|file| file.name)
            .collect()
    }

    fn file_requests(&self) -> Vec<(&'static str, Value)> {
        self.state().file_requests.clone()
    }
}

#[tokio::test]
async fn a_file_goes_on_under_the_new_key_and_is_sent_once() {
    for holds in [Holds::AsOwner, Holds::AsMember] {
        let before = setup(holds).await;
        before.rotate(TEST_VAULT_ID, &TEST_VAULT_KEY, &NEW_KEY);
        let (answer, sent) = before.upload(|_, _| ()).await;
        answer.unwrap();
        assert_eq!(sent, 1);
        assert_eq!(before.file_names(), ["notes.txt", "report.txt"]);
        assert_eq!(
            before.file_requests(),
            [
                ("grant", json!(1)),
                ("grant", json!(2)),
                ("register", json!(2))
            ]
        );

        let during = setup(holds).await;
        let (answer, sent) = during
            .upload(|state, holds| state.rotate(holds, TEST_VAULT_ID, &TEST_VAULT_KEY, &NEW_KEY))
            .await;
        answer.unwrap();
        assert_eq!(sent, 1);
        assert_eq!(during.file_names(), ["notes.txt", "report.txt"]);
        assert_eq!(
            during.file_requests(),
            [
                ("grant", json!(1)),
                ("register", json!(1)),
                ("register", json!(2))
            ]
        );
    }
}

#[tokio::test]
async fn a_file_is_renamed_under_the_new_key() {
    for holds in [Holds::AsOwner, Holds::AsMember] {
        let setup = setup(holds).await;
        setup.rotate(TEST_VAULT_ID, &TEST_VAULT_KEY, &NEW_KEY);

        setup.rename().await.unwrap();

        assert_eq!(setup.file_names(), ["renamed.txt"]);
        assert_eq!(
            setup.file_requests(),
            [("rename", json!(1)), ("rename", json!(2))]
        );
    }
}

#[tokio::test]
async fn an_online_request_about_a_file_is_repeated_only_once() {
    for upload in [true, false] {
        let setup = setup(Holds::AsOwner).await;
        setup.state().refuses_files = true;

        let answer = if upload {
            setup.upload(|_, _| ()).await.0
        } else {
            setup.rename().await
        };

        assert_eq!(
            answer.unwrap_err().code,
            RuntimeErrorCode::VaultKeySuperseded
        );
        assert_eq!(setup.file_requests().len(), 2);
        assert_eq!(setup.file_names(), ["notes.txt"]);
    }
}

#[tokio::test]
async fn no_file_goes_on_under_a_key_the_server_chose() {
    for upload in [true, false] {
        let setup = setup(Holds::AsMember).await;
        let chosen =
            |state: &mut ServerState, holds| state.hand_out(holds, TEST_VAULT_ID, &NEW_KEY);

        let answer = if upload {
            setup.upload(chosen).await.0
        } else {
            chosen(&mut setup.state(), Holds::AsMember);
            setup.rename().await
        };

        assert_eq!(
            answer.unwrap_err().code,
            RuntimeErrorCode::VaultKeyUnconfirmed
        );
        let named: Vec<_> = setup
            .file_requests()
            .into_iter()
            .map(|(_, version)| version)
            .collect();
        assert!(
            named.iter().all(|version| *version == json!(1)),
            "{named:?}"
        );
    }
}
