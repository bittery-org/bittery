//! Ending a membership and replacing a Vault key through `Runtime::request`, against a Server that
//! keeps one Vault and answers from it.
use super::operation_fixtures::*;
use super::*;
use crate::{
    http_transport::SerializedHttpExecutor,
    replica::AuthorityVaultRecord,
    test_fixtures::{
        other_rsa_identity, rsa_identity, TEST_MASTER_UNLOCK_KEY, TEST_VAULT_ID, TEST_VAULT_KEY,
    },
};
use async_trait::async_trait;
use bittery_crypto_core::{
    decrypt_rsa_wrapped_key, decrypt_vault_key_with_muk, decrypt_with_aad, encrypt,
    encrypt_vault_key_for_member, encrypt_with_aad, rsa::rsa_public_key_fingerprint, AadContext,
    EncryptedData, RsaKeyPair, VaultKeyWrapContext,
};
use serde_json::{json, Value};

const TEAM_MEMBER: &str = "DELETE /api/v1/teams/team-1/members/member-2";
const FILE_KEY: [u8; 32] = [23; 32];

#[derive(Clone)]
struct Record {
    id: String,
    version: i32,
    input: Value,
}

struct Plan {
    expected_version: i32,
    outputs: HashMap<(String, String), Value>,
}

struct State {
    vault: AuthorityVaultRecord,
    item: Value,
    /// Everybody else in the Vault, with their public keys.
    members: Vec<(&'static str, String)>,
    wrapped: HashMap<String, String>,
    items: Vec<Record>,
    attachments: Vec<Record>,
    plans: HashMap<String, Plan>,
    changed: bool,
}

#[derive(Default)]
struct Behaviour {
    /// How many finalizations find a stale plan.
    stale: usize,
    lose_finalize_replies: usize,
    plans_unreachable: bool,
    member_is_gone: bool,
    leave_unreachable: bool,
    omit_caller: bool,
    hold_stage: bool,
    /// The Server still lists the person who was just removed.
    lists_removed_member: bool,
}

struct VaultServer {
    state: Mutex<State>,
    behaviour: Mutex<Behaviour>,
    calls: Mutex<Vec<String>>,
    entered: tokio::sync::Semaphore,
}

impl VaultServer {
    fn calls(&self, prefix: &str) -> usize {
        let calls = self.calls.lock().unwrap();
        calls.iter().filter(|call| call.starts_with(prefix)).count()
    }

    fn records(&self, kind: &str) -> Vec<Record> {
        let state = self.state.lock().unwrap();
        match kind {
            "item" => state.items.clone(),
            "attachment" => state.attachments.clone(),
            _ => {
                let own = (!self.behaviour.lock().unwrap().omit_caller)
                    .then(|| (USER, rsa_identity().public_key.clone()));
                let removed = (self.behaviour.lock().unwrap().lists_removed_member)
                    .then(|| ("member-2", other_rsa_identity().public_key.clone()));
                let mut members: Vec<Record> = own
                    .into_iter()
                    .chain(removed)
                    .chain(state.members.iter().cloned())
                    .map(|(id, public_key)| Record {
                        id: id.into(),
                        version: state.vault.key_version,
                        input: json!({ "userId": id, "publicKey": public_key, "role": "admin" }),
                    })
                    .collect();
                members.sort_by(|a, b| a.id.cmp(&b.id));
                members
            }
        }
    }

    fn finalize(&self, plan_id: &str) -> Value {
        let mut behaviour = self.behaviour.lock().unwrap();
        let mut state = self.state.lock().unwrap();
        let plan = state.plans.get(plan_id).expect("the plan exists");
        let result = json!({ "vaultId": TEST_VAULT_ID, "keyVersion": plan.expected_version + 1 });
        if state.vault.key_version == plan.expected_version {
            if behaviour.stale > 0 {
                behaviour.stale -= 1;
                state.plans.remove(plan_id);
                return completed(409, b"{}".to_vec());
            }
            let outputs = plan.outputs.clone();
            state.vault.key_version += 1;
            state.vault.key_rotation_due = false;
            state.changed = true;
            for ((kind, id), output) in outputs {
                match kind.as_str() {
                    "member" => {
                        let key = output["encryptedVaultKey"].as_str().unwrap().to_owned();
                        if id == USER {
                            state.vault.encrypted_vault_key = key.clone();
                        }
                        state.wrapped.insert(id, key);
                    }
                    "item" => {
                        if id == "item-existing" {
                            for field in ["encryptedData", "encryptionIv"] {
                                state.item[field] = output[field].clone();
                            }
                        }
                        let item = state.items.iter_mut().find(|item| item.id == id).unwrap();
                        merge(&mut item.input, &output);
                    }
                    _ => {
                        let file = &mut state.attachments[0];
                        merge(&mut file.input, &output);
                    }
                }
            }
        }
        if behaviour.lose_finalize_replies > 0 {
            behaviour.lose_finalize_replies -= 1;
            return json!({ "type": "networkFailure" });
        }
        answer(&result)
    }
}

fn merge(input: &mut Value, output: &Value) {
    for (field, value) in output.as_object().unwrap() {
        input[field] = value.clone();
    }
}

fn answer(body: &Value) -> Value {
    completed(200, serde_json::to_vec(body).unwrap())
}

#[async_trait]
impl SerializedHttpExecutor for VaultServer {
    async fn invoke(&self, request: zeroize::Zeroizing<String>) -> Result<String, RuntimeError> {
        let request: Value = serde_json::from_str(&request).unwrap();
        let url = url::Url::parse(request["url"].as_str().unwrap()).unwrap();
        let path = url.path().to_owned();
        let call = format!("{} {path}", request["method"].as_str().unwrap());
        self.calls.lock().unwrap().push(call.clone());
        let steps: Vec<&str> = path.split('/').skip(4).collect();
        let response = if call.starts_with("DELETE /api/v1/teams/") {
            let behaviour = self.behaviour.lock().unwrap();
            if behaviour.leave_unreachable {
                json!({ "type": "networkFailure" })
            } else if behaviour.member_is_gone {
                completed(404, b"{}".to_vec())
            } else {
                self.state.lock().unwrap().changed = true;
                answer(&json!({ "sharedVaultIds": [TEST_VAULT_ID, "vault-of-others"] }))
            }
        } else if call.starts_with("DELETE /api/v1/vaults/") {
            answer(&json!({ "success": true }))
        } else if path.ends_with("/key-rotation-plans") {
            if self.behaviour.lock().unwrap().plans_unreachable {
                json!({ "type": "networkFailure" })
            } else {
                let mut state = self.state.lock().unwrap();
                let id = format!("plan-{}", state.plans.len() + self.calls("POST"));
                let expected_version = state.vault.key_version;
                let outputs = HashMap::new();
                state.plans.insert(
                    id.clone(),
                    Plan {
                        expected_version,
                        outputs,
                    },
                );
                answer(&json!({
                    "id": id, "expectedKeyVersion": expected_version,
                    "encryptedVaultKey": state.vault.encrypted_vault_key
                }))
            }
        } else if path.contains("/preparation/") {
            // One record on each page, so that every read has to follow the cursor.
            let cursor = url.query_pairs().find(|(name, _)| name == "cursor");
            let after = cursor.map(|(_, value)| value.into_owned());
            let mut rest: Vec<Record> = self
                .records(steps[2])
                .into_iter()
                .filter(|record| after.as_ref().is_none_or(|after| &record.id > after))
                .collect();
            let more = rest.len() > 1;
            rest.truncate(1);
            let next = more.then(|| rest[0].id.clone());
            let records: Vec<Value> = rest
                .into_iter()
                .map(|record| {
                    json!({ "id": record.id, "expectedVersion": record.version,
                        "payload": record.input.to_string() })
                })
                .collect();
            answer(&json!({ "records": records, "nextCursor": next }))
        } else if path.contains("/staged/") {
            if self.behaviour.lock().unwrap().hold_stage {
                self.entered.add_permits(1);
                std::future::pending::<()>().await;
            }
            let body: Vec<u8> = serde_json::from_value(request["body"].clone()).unwrap();
            let body: Value = serde_json::from_slice(&body).unwrap();
            let mut state = self.state.lock().unwrap();
            let plan = state.plans.get_mut(steps[0]).unwrap();
            for output in body["outputs"].as_array().unwrap() {
                plan.outputs.insert(
                    (steps[2].into(), output["id"].as_str().unwrap().into()),
                    serde_json::from_str(output["payload"].as_str().unwrap()).unwrap(),
                );
            }
            completed(204, Vec::new())
        } else if path.ends_with("/finalize") {
            self.finalize(steps[0])
        } else if path.ends_with("/travel-mode") {
            answer(
                &json!({ "enabled": false, "hiddenVaultIds": [], "enabledAt": null,
                "updatedAt": "2023-11-14T22:13:20Z" }),
            )
        } else if path.ends_with("/sync/changes") {
            let changed = std::mem::take(&mut self.state.lock().unwrap().changed);
            let events: Vec<Value> = changed
                .then(|| {
                    json!({ "id": "event", "type": "vault_key_rotated", "entityType": "vault_key",
                        "entityId": TEST_VAULT_ID, "vaultId": TEST_VAULT_ID, "userId": USER,
                        "version": 2, "timestamp": "1700000000000", "clientId": null, "metadata": null })
                })
                .into_iter()
                .collect();
            answer(&json!({ "events": events, "cursor": null, "hasMore": false,
                "requiresFullRefresh": false }))
        } else if path.ends_with("/sync/bootstrap") {
            let state = self.state.lock().unwrap();
            let mut page = json!({ "nextCursor": null, "syncCursor": null, "hasMore": false });
            if url.query().unwrap().contains("phase=vaults") {
                page["phase"] = json!("vaults");
                page["vaults"] = crate::test_fixtures::as_sent([&state.vault]);
            } else {
                page["phase"] = json!("items");
                page["items"] = json!([state.item]);
            }
            answer(&page)
        } else {
            panic!("unexpected request {call}");
        };
        Ok(response.to_string())
    }
    fn cancel(&self, _: &str) {}
}

struct Setup {
    runtime: Arc<Runtime>,
    account_id: AccountId,
    server: Arc<VaultServer>,
}

fn context(entity_id: &str, entity_type: &str, version: u64) -> AadContext {
    AadContext {
        vault_id: TEST_VAULT_ID.into(),
        entity_id: entity_id.into(),
        entity_type: entity_type.into(),
        version,
        user_id: USER.into(),
    }
}

fn item_record(id: &str, sealed: &EncryptedData) -> Record {
    Record {
        id: id.into(),
        version: 1,
        input: json!({ "id": id, "vaultId": TEST_VAULT_ID, "encryptedData": sealed.ciphertext,
            "encryptionIv": sealed.iv, "encryptionAlgorithm": sealed.algorithm,
            "encryptionVersion": 1, "encryptedByUserId": USER }),
    }
}

async fn setup(behaviour: Behaviour) -> Setup {
    let seed = seeded_with_share_item(true).await;
    let snapshot = seed
        .runtime
        .replica
        .load(&seed.account_id)
        .await
        .unwrap()
        .unwrap();
    let mut vault = snapshot.vaults.values().next().unwrap().as_ref().clone();
    vault.key_rotation_due = true;
    let item = snapshot.items.values().next().unwrap();
    let sealed = EncryptedData {
        ciphertext: item.encrypted_data.clone(),
        iv: item.encryption_iv.clone(),
        algorithm: item.encryption_algorithm.clone(),
    };
    let second =
        encrypt_with_aad("second", &TEST_VAULT_KEY, &context("second", "item", 1)).unwrap();
    use base64::Engine as _;
    let file_key = base64::engine::general_purpose::STANDARD.encode(FILE_KEY);
    let file = encrypt_with_aad(
        &file_key,
        &TEST_VAULT_KEY,
        &context("file", "attachment_key", 3),
    )
    .unwrap();
    let server = Arc::new(VaultServer {
        state: Mutex::new(State {
            item: crate::test_fixtures::item_as_sent(item.as_ref()),
            vault,
            members: vec![("member-3", other_rsa_identity().public_key.clone())],
            wrapped: HashMap::new(),
            items: vec![
                item_record("item-existing", &sealed),
                item_record("second", &second),
            ],
            attachments: vec![Record {
                id: "file".into(),
                version: 3,
                input: json!({ "attachmentId": "file", "vaultId": TEST_VAULT_ID, "uploadedBy": USER,
                    "encryptedAttachmentKey": file.ciphertext, "attachmentKeyIv": file.iv,
                    "attachmentKeyAlgorithm": file.algorithm, "envelopeVersion": 3 }),
            }],
            plans: HashMap::new(),
            changed: false,
        }),
        behaviour: Mutex::new(behaviour),
        calls: Mutex::new(Vec::new()),
        entered: tokio::sync::Semaphore::new(0),
    });
    let runtime = Runtime::with_test_dispatch_environment(
        seed.replica,
        seed.platform,
        server.clone(),
        auth_config(),
        seed.clock,
        seed.timer,
    );
    runtime
        .replica
        .load(&seed.account_id)
        .await
        .unwrap()
        .unwrap();
    runtime.unlock_account(&seed.account_id).await.unwrap();
    Setup {
        runtime,
        account_id: seed.account_id,
        server,
    }
}

impl Setup {
    async fn request(&self, request: RuntimeRequest) -> Result<RuntimeResponse, RuntimeError> {
        self.runtime
            .request(request, RequestCancellation::new())
            .await
    }

    async fn replace(&self) -> Result<RuntimeResponse, RuntimeError> {
        self.replace_accepting(0).await
    }

    async fn replace_accepting(&self, unreadable: u32) -> Result<RuntimeResponse, RuntimeError> {
        self.request(RuntimeRequest::ReplaceVaultKey {
            account_id: self.account_id.clone(),
            vault_id: TEST_VAULT_ID.into(),
            accepted_unreadable: unreadable,
        })
        .await
    }

    async fn remove_from_team(&self) -> Result<RuntimeResponse, RuntimeError> {
        self.request(RuntimeRequest::RemoveTeamMember {
            account_id: self.account_id.clone(),
            team_id: "team-1".into(),
            user_id: "member-2".into(),
        })
        .await
    }

    /// The person compared the fingerprint with the other one, outside of Bittery.
    async fn verify(&self, user_id: &str, identity: &RsaKeyPair) {
        let account_id = self.account_id.clone();
        let scope = self
            .request(RuntimeRequest::RecipientKeyScope {
                account_id: account_id.clone(),
            })
            .await
            .unwrap();
        let RuntimeResponse::RecipientKeyScope { scope } = scope else {
            panic!("expected a scope")
        };
        self.request(RuntimeRequest::VerifyRecipientKey {
            account_id,
            scope,
            recipient_user_id: user_id.into(),
            public_key: identity.public_key.clone(),
            expected_fingerprint: rsa_public_key_fingerprint(&identity.public_key).unwrap(),
        })
        .await
        .unwrap();
    }

    fn vault(&self) -> AuthorityVaultRecord {
        let snapshot = self.runtime.replica.snapshot(&self.account_id).unwrap();
        crate::test_fixtures::rows(&snapshot.vaults).remove(0)
    }

    fn server_version(&self) -> i32 {
        self.server.state.lock().unwrap().vault.key_version
    }
}

fn open_with_private_key(wrapped: &str, identity: &RsaKeyPair) -> Vec<u8> {
    let private_key = encrypt(&identity.private_key, &TEST_MASTER_UNLOCK_KEY).unwrap();
    decrypt_rsa_wrapped_key(wrapped, &private_key, &TEST_MASTER_UNLOCK_KEY, None).unwrap()
}

fn open(record: &Record, fields: [&str; 3], key: &[u8], context: &AadContext) -> Option<String> {
    let text = |field: &str| record.input[field].as_str().unwrap().to_owned();
    let sealed = EncryptedData {
        ciphertext: text(fields[0]),
        iv: text(fields[1]),
        algorithm: text(fields[2]),
    };
    decrypt_with_aad(&sealed, key, context).ok()
}
const ITEM: [&str; 3] = ["encryptedData", "encryptionIv", "encryptionAlgorithm"];
const FILE: [&str; 3] = [
    "encryptedAttachmentKey",
    "attachmentKeyIv",
    "attachmentKeyAlgorithm",
];

#[tokio::test]
async fn replacing_the_key_seals_the_whole_vault_for_exactly_its_members() {
    let setup = setup(Behaviour::default()).await;
    setup.verify("member-3", other_rsa_identity()).await;

    let answer = setup.replace().await.unwrap();

    assert!(
        matches!(answer, RuntimeResponse::VaultKeyReplaced { vault_id } if vault_id == TEST_VAULT_ID)
    );
    let vault = setup.vault();
    assert_eq!((vault.key_version, vault.key_rotation_due), (2, false));
    let new_key = decrypt_vault_key_with_muk(
        &vault.encrypted_vault_key,
        &TEST_MASTER_UNLOCK_KEY,
        &VaultKeyWrapContext::new(TEST_VAULT_ID, USER, 2),
    )
    .unwrap();
    assert_ne!(new_key, TEST_VAULT_KEY);
    {
        let state = setup.server.state.lock().unwrap();
        assert_eq!(state.wrapped.len(), 2);
        assert_eq!(
            open_with_private_key(&state.wrapped["member-3"], other_rsa_identity()),
            new_key
        );
        let second = context("second", "item", 1);
        assert_eq!(
            open(&state.items[1], ITEM, &new_key, &second).unwrap(),
            "second"
        );
        assert!(open(&state.items[1], ITEM, &TEST_VAULT_KEY, &second).is_none());
        // The envelope keeps its version, and with it the context it was wrapped under.
        let file = context("file", "attachment_key", 3);
        assert_eq!(state.attachments[0].input["envelopeVersion"], 3);
        assert!(open(&state.attachments[0], FILE, &new_key, &file).is_some());
    }
    // What the Account already held opens under the new key without another sign-in.
    let items = setup.runtime.unlocked_items.lock().unwrap()[&setup.account_id].clone();
    assert_eq!(items.items.len(), 1);
    setup.runtime.close().await;
}

#[tokio::test]
async fn an_unverified_or_changed_member_key_is_returned_before_anything_is_wrapped() {
    let setup = setup(Behaviour::default()).await;
    // The second round verified another key for the same person.
    for verified in [None, Some(rsa_identity())] {
        if let Some(identity) = verified {
            setup.verify("member-3", identity).await;
        }

        let answer = setup.replace().await.unwrap();

        let RuntimeResponse::VaultKeyNeedsVerification { members, .. } = answer else {
            panic!("expected members to verify, got {answer:?}")
        };
        assert_eq!(members.len(), 1);
        assert_eq!(members[0].user_id, "member-3");
        assert_eq!(members[0].public_key, other_rsa_identity().public_key);
    }
    assert_eq!(setup.server.calls("PUT"), 0);
    assert_eq!(setup.server_version(), 1);
    setup.verify("member-3", other_rsa_identity()).await;
    assert!(matches!(
        setup.replace().await.unwrap(),
        RuntimeResponse::VaultKeyReplaced { .. }
    ));
    setup.runtime.close().await;
}

#[tokio::test]
async fn a_stale_plan_starts_over_at_most_three_times() {
    for (stale, replaced) in [(2, true), (3, false)] {
        let setup = setup(Behaviour {
            stale,
            ..Behaviour::default()
        })
        .await;
        setup.verify("member-3", other_rsa_identity()).await;

        let answer = setup.replace().await;

        assert_eq!(setup.server.calls("POST /api/v1/vaults/"), 3);
        assert_eq!(setup.server_version(), if replaced { 2 } else { 1 });
        match answer {
            Ok(RuntimeResponse::VaultKeyReplaced { .. }) => assert!(replaced),
            Err(error) => {
                assert!(!replaced);
                assert_eq!(error.code, RuntimeErrorCode::RetryableTransport);
            }
            other => panic!("unexpected answer {other:?}"),
        }
        setup.runtime.close().await;
    }
}

#[tokio::test]
async fn a_lost_finalize_reply_is_asked_for_again() {
    let setup = setup(Behaviour {
        lose_finalize_replies: 1,
        ..Behaviour::default()
    })
    .await;
    setup.verify("member-3", other_rsa_identity()).await;

    setup.replace().await.unwrap();

    assert_eq!(setup.server.calls("POST /api/v1/vaults/"), 1);
    assert_eq!(setup.server_version(), 2);
    assert_eq!(setup.vault().key_version, 2);
    setup.runtime.close().await;
}

#[tokio::test]
async fn a_removal_replaces_the_keys_of_managed_vaults_and_never_fails_because_of_them() {
    // Nothing in the way; keys that nobody verified; plans that cannot be reached.
    for (verified, unreachable, due) in [
        (true, false, false),
        (false, false, true),
        (true, true, true),
    ] {
        let setup = setup(Behaviour {
            plans_unreachable: unreachable,
            ..Behaviour::default()
        })
        .await;
        if verified {
            setup.verify("member-3", other_rsa_identity()).await;
        }

        let answer = setup.remove_from_team().await.unwrap();

        let RuntimeResponse::MemberRemoved {
            vault_ids_due,
            vaults_due_for_others,
        } = answer
        else {
            panic!("expected a removal")
        };
        assert_eq!(vaults_due_for_others, 1);
        let expected: &[&str] = if due { &[TEST_VAULT_ID] } else { &[] };
        assert_eq!(vault_ids_due, expected);
        assert_eq!(setup.server_version(), if due { 1 } else { 2 });
        assert_eq!(setup.vault().key_rotation_due, due);
        // This Account is not in the other Vault, so it does not even ask for a plan.
        assert_eq!(setup.server.calls("POST /api/v1/vaults/vault-of-others"), 0);
        setup.runtime.close().await;
    }
}

#[tokio::test]
async fn removing_somebody_who_is_already_gone_succeeds() {
    let setup = setup(Behaviour {
        member_is_gone: true,
        ..Behaviour::default()
    })
    .await;

    let answer = setup.remove_from_team().await.unwrap();

    assert!(
        matches!(answer, RuntimeResponse::MemberRemoved { vault_ids_due, vaults_due_for_others: 0 } if vault_ids_due.is_empty())
    );
    assert_eq!(setup.server.calls(TEAM_MEMBER), 1);
    setup.runtime.close().await;
}

#[tokio::test]
async fn a_removal_from_a_vault_replaces_its_key() {
    let setup = setup(Behaviour::default()).await;
    setup.verify("member-3", other_rsa_identity()).await;

    let answer = setup
        .request(RuntimeRequest::RemoveVaultMember {
            account_id: setup.account_id.clone(),
            vault_id: TEST_VAULT_ID.into(),
            user_id: "member-2".into(),
        })
        .await
        .unwrap();

    assert!(
        matches!(answer, RuntimeResponse::MemberRemoved { vault_ids_due, vaults_due_for_others: 0 } if vault_ids_due.is_empty())
    );
    assert_eq!(setup.server_version(), 2);
    setup.runtime.close().await;
}

#[tokio::test]
async fn leaving_names_only_the_team_and_is_sent_once() {
    for unreachable in [false, true] {
        let setup = setup(Behaviour {
            leave_unreachable: unreachable,
            ..Behaviour::default()
        })
        .await;

        let answer = setup
            .request(RuntimeRequest::LeaveTeam {
                account_id: setup.account_id.clone(),
                team_id: "team-1".into(),
            })
            .await;

        let own = format!("DELETE /api/v1/teams/team-1/members/{USER}");
        assert_eq!(setup.server.calls(&own), 1);
        assert_eq!(setup.server.calls(""), 1, "leaving needs no keys");
        match answer {
            Ok(RuntimeResponse::TeamLeft { team_id }) => {
                assert!(!unreachable);
                assert_eq!(team_id, "team-1");
                // The Session ended with the membership, so the keys are gone as well.
                let access = setup.runtime.account_access.lock().unwrap();
                assert_eq!(access[&setup.account_id], AccountAccessState::Locked);
                drop(access);
            }
            Err(error) => {
                assert!(unreachable);
                assert_eq!(error.code, RuntimeErrorCode::ConnectionRequired);
            }
            other => panic!("unexpected answer {other:?}"),
        }
        setup.runtime.close().await;
    }
}

/// Work that waits for the Server keeps its own key, so it neither blocks a new one nor gets lost.
#[tokio::test]
async fn work_that_waits_does_not_hold_up_a_new_key() {
    let setup = setup(Behaviour::default()).await;
    setup.verify("member-3", other_rsa_identity()).await;
    let accepted = setup
        .request(RuntimeRequest::CreateItem {
            account_id: setup.account_id.clone(),
            vault_id: TEST_VAULT_ID.into(),
            draft: draft(),
        })
        .await
        .unwrap();
    let RuntimeResponse::Accepted { item_id, .. } = accepted else {
        panic!("expected acceptance, got {accepted:?}")
    };

    let answer = setup.replace().await.unwrap();

    assert!(matches!(answer, RuntimeResponse::VaultKeyReplaced { .. }));
    assert_eq!(setup.server_version(), 2);
    let request = ObservationRequest::Items {
        account_id: setup.account_id.clone(),
    };
    let RuntimeProjection::Items(shown) = setup.runtime.projection(&request).unwrap().projection
    else {
        panic!("expected Items")
    };
    let waiting = shown.items.iter().find(|item| item.item_id == item_id);
    assert_eq!(
        waiting.map(|item| item.status),
        Some(crate::ItemProjectionStatus::Pending)
    );
    setup.runtime.close().await;
}

/// Another Member may still open what this Account cannot, so the person has to agree first.
#[tokio::test]
async fn content_that_does_not_open_is_named_before_anything_is_replaced() {
    let setup = setup(Behaviour::default()).await;
    setup.verify("member-3", other_rsa_identity()).await;
    {
        let mut state = setup.server.state.lock().unwrap();
        state.items[1].input["encryptedData"] = json!("ZGFtYWdlZA==");
        state.attachments[0].input["encryptedAttachmentKey"] = json!("ZGFtYWdlZA==");
    }
    for accepted in [0, 1] {
        let answer = setup.replace_accepting(accepted).await.unwrap();

        let RuntimeResponse::VaultKeyLeavesUnreadable { vault_id, count } = answer else {
            panic!("expected a question, got {answer:?}")
        };
        assert_eq!((vault_id.as_str(), count), (TEST_VAULT_ID, 2));
        assert_eq!(setup.server_version(), 1);
    }

    let answer = setup.replace_accepting(2).await.unwrap();

    assert!(matches!(answer, RuntimeResponse::VaultKeyReplaced { .. }));
    assert_eq!(setup.server_version(), 2);
    {
        let state = setup.server.state.lock().unwrap();
        assert_eq!(state.items[1].input["encryptedData"], "ZGFtYWdlZA==");
    }
    setup.runtime.close().await;
}

#[tokio::test]
async fn a_key_that_opens_nothing_is_never_replaced() {
    let setup = setup(Behaviour::default()).await;
    setup.verify("member-3", other_rsa_identity()).await;
    {
        let mut state = setup.server.state.lock().unwrap();
        for item in &mut state.items {
            item.input["encryptedData"] = json!("ZGFtYWdlZA==");
        }
        state.attachments[0].input["encryptedAttachmentKey"] = json!("ZGFtYWdlZA==");
    }

    assert!(setup.replace_accepting(99).await.is_err());

    assert_eq!(setup.server_version(), 1);
    setup.runtime.close().await;
}

#[tokio::test]
async fn a_plan_that_leaves_this_user_out_is_refused() {
    let setup = setup(Behaviour {
        omit_caller: true,
        ..Behaviour::default()
    })
    .await;
    setup.verify("member-3", other_rsa_identity()).await;

    assert!(setup.replace().await.is_err());

    assert_eq!(setup.server.calls("PUT"), 0);
    setup.runtime.close().await;
}

#[tokio::test]
async fn locking_ends_a_rotation_before_it_is_applied() {
    let setup = Arc::new(
        setup(Behaviour {
            hold_stage: true,
            ..Behaviour::default()
        })
        .await,
    );
    setup.verify("member-3", other_rsa_identity()).await;
    let rotating = setup.clone();
    let rotation = tokio::spawn(async move { rotating.replace().await });
    setup.server.entered.acquire().await.unwrap().forget();
    let account_id = setup.account_id.clone();
    let lock = setup.request(RuntimeRequest::Lock { account_id });
    let (rotation, lock) = tokio::time::timeout(std::time::Duration::from_secs(10), async {
        tokio::join!(rotation, lock)
    })
    .await
    .expect("Lock does not wait for the network");

    lock.unwrap();
    assert_eq!(
        rotation.unwrap().unwrap_err().code,
        RuntimeErrorCode::Cancelled
    );
    assert_eq!(
        setup.server.calls("POST /api/v1/vault-key-rotation-plans"),
        0
    );
    assert_eq!(setup.server_version(), 1);
    setup.runtime.close().await;
}

/// Olga's wrapped key is one version behind the Vault. It opens what she saved with it since then,
/// and nothing of what everybody else can still open.
#[tokio::test]
async fn an_outdated_wrapped_key_replaces_nothing() {
    let setup = setup(Behaviour::default()).await;
    setup.verify("member-3", other_rsa_identity()).await;
    {
        let mut state = setup.server.state.lock().unwrap();
        state.vault.key_version = 2;
        let current = [77; 32];
        let sealed = encrypt_with_aad("second", &current, &context("second", "item", 1)).unwrap();
        state.items[1] = item_record("second", &sealed);
    }

    assert!(setup.replace().await.is_err());

    assert_eq!(setup.server_version(), 2);
    assert_eq!(setup.server.calls("PUT"), 0);
    setup.runtime.close().await;
}

#[tokio::test]
async fn a_removal_leaves_the_vault_due_when_something_did_not_open() {
    let setup = setup(Behaviour::default()).await;
    setup.verify("member-3", other_rsa_identity()).await;
    setup.server.state.lock().unwrap().items[1].input["encryptedData"] = json!("ZGFtYWdlZA==");

    let answer = setup.remove_from_team().await.unwrap();

    let RuntimeResponse::MemberRemoved { vault_ids_due, .. } = answer else {
        panic!("expected a removal")
    };
    assert_eq!(vault_ids_due, [TEST_VAULT_ID]);
    assert_eq!(setup.server_version(), 1);
    setup.runtime.close().await;
}

#[tokio::test]
async fn the_removed_person_never_gets_the_new_key() {
    let setup = setup(Behaviour {
        lists_removed_member: true,
        ..Behaviour::default()
    })
    .await;
    setup.verify("member-2", other_rsa_identity()).await;
    setup.verify("member-3", other_rsa_identity()).await;

    let answer = setup.remove_from_team().await.unwrap();

    let RuntimeResponse::MemberRemoved { vault_ids_due, .. } = answer else {
        panic!("expected a removal")
    };
    assert_eq!(vault_ids_due, [TEST_VAULT_ID]);
    assert_eq!(setup.server.calls("PUT"), 0);
    assert_eq!(setup.server_version(), 1);
    setup.runtime.close().await;
}

/// The Server has confirmed the removal. Locking the app does not undo it.
#[tokio::test]
async fn a_confirmed_removal_is_reported_although_the_app_locks_afterwards() {
    let setup = Arc::new(
        setup(Behaviour {
            hold_stage: true,
            ..Behaviour::default()
        })
        .await,
    );
    setup.verify("member-3", other_rsa_identity()).await;
    let removing = setup.clone();
    let removal = tokio::spawn(async move { removing.remove_from_team().await });
    setup.server.entered.acquire().await.unwrap().forget();
    let account_id = setup.account_id.clone();
    let lock = setup.request(RuntimeRequest::Lock { account_id });
    let (removal, lock) = tokio::time::timeout(std::time::Duration::from_secs(10), async {
        tokio::join!(removal, lock)
    })
    .await
    .expect("Lock does not wait for the network");

    lock.unwrap();
    let RuntimeResponse::MemberRemoved { vault_ids_due, .. } = removal.unwrap().unwrap() else {
        panic!("expected a removal")
    };
    assert_eq!(vault_ids_due, [TEST_VAULT_ID]);
    setup.runtime.close().await;
}

/// Another manager was faster, and this Device has nothing to compare the new key with.
#[tokio::test]
async fn a_key_is_replaced_again_only_after_the_last_new_one_is_confirmed() {
    const FASTER: [u8; 32] = [88; 32];
    let setup = setup(Behaviour::default()).await;
    setup.verify("member-3", other_rsa_identity()).await;
    {
        let mut state = setup.server.state.lock().unwrap();
        state.vault.key_version = 2;
        state.vault.encrypted_vault_key =
            encrypt_vault_key_for_member(&FASTER, &rsa_identity().public_key).unwrap();
        for item in &mut state.items {
            let sealed = encrypt_with_aad("content", &FASTER, &context(&item.id, "item", 1));
            *item = item_record(&item.id, &sealed.unwrap());
        }
        state.attachments.clear();
    }

    let refused = setup.replace().await.unwrap_err();

    assert_eq!(refused.code, RuntimeErrorCode::VaultKeyUnconfirmed);
    assert_eq!(setup.server_version(), 2);
    assert_eq!(setup.server.calls("PUT"), 0);

    let confirm = RuntimeRequest::ConfirmVaultKey {
        account_id: setup.account_id.clone(),
        vault_id: TEST_VAULT_ID.into(),
        key_id: setup.vault().key_id(),
    };
    setup.request(confirm).await.unwrap();
    let answer = setup.replace().await.unwrap();

    assert!(matches!(answer, RuntimeResponse::VaultKeyReplaced { .. }));
    assert_eq!(setup.server_version(), 3);
    setup.runtime.close().await;
}
