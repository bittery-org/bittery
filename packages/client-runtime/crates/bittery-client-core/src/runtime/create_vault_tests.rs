use super::*;
use crate::test_fixtures::TEST_MASTER_UNLOCK_KEY;
use crate::{
    http_transport::SerializedHttpExecutor, replica::CreateVaultOperationRejectionCode,
    CreateVaultType, Incarnation,
};
use async_trait::async_trait;
use serde_json::json;
use std::sync::Arc;

async fn unlocked_runtime() -> (Arc<Runtime>, AccountId, Incarnation) {
    let persistence = Arc::new(InMemoryReplica::default());
    let runtime = Runtime::with_persistence(
        persistence.clone(),
        Arc::new(PlatformStorage::new(
            operation_fixtures::MemoryPlatform::new(),
        )),
        Arc::new(HttpTransport::unavailable()),
        None,
        true,
        Arc::new(SystemClock),
        Arc::new(SystemDeviceTimer),
        Some(persistence),
    );
    let account_id = AccountId::from("account-1");
    let incarnation = Incarnation::from("incarnation-1");
    let installed = runtime
        .replica()
        .install_or_replace(account_id.clone(), "user-1".into(), incarnation.clone())
        .await
        .unwrap();
    runtime.replica().cache(installed);
    runtime.seed_live_master_unlock_key(&account_id, &incarnation);
    runtime.seed_unlocked_preparation_account(&account_id);
    (runtime, account_id, incarnation)
}

#[tokio::test]
async fn create_vault_coexists_with_an_active_item_operation_without_stealing_item_ownership() {
    let (runtime, account_id, incarnation) = unlocked_runtime().await;
    let item_operation = crate::test_fixtures::test_operation("operation-item", "item-existing");
    runtime
        .replica()
        .execute(GuardedCommitPlan::new(
            account_id.clone(),
            incarnation,
            0,
            0,
            vec![PlanMutation::AcceptOperation(item_operation.clone())],
        ))
        .await
        .unwrap();

    let response = runtime
        .request(
            RuntimeRequest::CreateVault {
                account_id: account_id.clone(),
                name: "Personal secrets".into(),
                vault_type: CreateVaultType::Personal,
                icon: "lock".into(),
            },
            RequestCancellation::new(),
        )
        .await
        .unwrap();

    assert!(matches!(
        response,
        RuntimeResponse::VaultCreationAccepted { .. }
    ));
    let snapshot = runtime.replica().snapshot(&account_id).unwrap();
    assert_eq!(snapshot.operations.len(), 2);
    assert!(snapshot.operations.iter().any(|operation| {
        operation.operation_id == item_operation.operation_id
            && operation.target == item_operation.target
    }));
    assert_eq!(
        snapshot
            .operations
            .iter()
            .filter(|operation| operation.target.item_id() == Some("item-existing"))
            .count(),
        1
    );
}

#[tokio::test]
async fn writable_vault_catalog_is_multi_account_authority_only_and_projects_no_keys_or_pending_intent(
) {
    let (runtime, first_account, _) = unlocked_runtime().await;
    runtime.seed_ready_personal_vault_in_memory(&first_account);
    let second_account = AccountId::from("account-2");
    let second_incarnation = Incarnation::from("incarnation-2");
    let installed = runtime
        .replica()
        .install_or_replace(
            second_account.clone(),
            "user-2".into(),
            second_incarnation.clone(),
        )
        .await
        .unwrap();
    runtime.replica().cache(installed);
    runtime.seed_live_master_unlock_key(&second_account, &second_incarnation);
    runtime.seed_unlocked_preparation_account(&second_account);
    runtime.seed_ready_personal_vault_in_memory(&second_account);

    runtime
        .request(
            RuntimeRequest::CreateVault {
                account_id: first_account.clone(),
                name: "Pending must stay hidden".into(),
                vault_type: CreateVaultType::Personal,
                icon: "lock".into(),
            },
            RequestCancellation::new(),
        )
        .await
        .unwrap();
    let projection = runtime
        .projection(&ObservationRequest::WritableVaultCatalog)
        .unwrap()
        .projection;
    let RuntimeProjection::WritableVaultCatalog(catalog) = projection else {
        panic!("expected writable Vault catalog")
    };
    assert_eq!(catalog.vaults.len(), 2);
    assert_eq!(catalog.vaults[0].account_id, first_account);
    assert_eq!(catalog.vaults[1].account_id, second_account);
    assert!(!catalog
        .vaults
        .iter()
        .any(|vault| vault.name == "Pending must stay hidden"));
    let json = serde_json::to_string(&catalog).unwrap();
    assert!(!json.contains("encryptedVaultKey"));
    assert!(!json.contains("PendingVaultCreation"));
}

#[tokio::test]
async fn accepted_create_vault_restarts_with_identical_bytes_and_outlives_lock_and_sign_out() {
    let executor = super::create_tests::create_vault_restart_executor();
    let account_id = AccountId::from("account-1");
    let first = Runtime::with_serialized_executors(
        executor.clone(),
        operation_fixtures::MemoryPlatform::new(),
        Arc::new(super::create_tests::UnusedHttp),
    );
    first.open().await.unwrap();
    first.replica().load(&account_id).await.unwrap().unwrap();
    first.unlock_account(&account_id).await.unwrap();
    first
        .request(
            RuntimeRequest::CreateVault {
                account_id: account_id.clone(),
                name: "Restart Vault".into(),
                vault_type: CreateVaultType::Personal,
                icon: "lock".into(),
            },
            RequestCancellation::new(),
        )
        .await
        .unwrap();
    let accepted = first.replica().snapshot(&account_id).unwrap().operations[0].clone();
    first
        .request(
            RuntimeRequest::Lock {
                account_id: account_id.clone(),
            },
            RequestCancellation::new(),
        )
        .await
        .unwrap();
    first
        .request(
            RuntimeRequest::SignOut {
                account_id: account_id.clone(),
            },
            RequestCancellation::new(),
        )
        .await
        .unwrap();
    assert_eq!(
        first.replica().snapshot(&account_id).unwrap().operations[0],
        accepted
    );
    drop(first);

    let restarted = Runtime::with_serialized_executors(
        executor,
        operation_fixtures::MemoryPlatform::new(),
        Arc::new(super::create_tests::UnusedHttp),
    );
    restarted.open().await.unwrap();
    restarted
        .replica()
        .load(&account_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        restarted
            .replica()
            .snapshot(&account_id)
            .unwrap()
            .operations[0],
        accepted
    );
}

#[tokio::test]
async fn cancellation_after_the_guarded_acceptance_never_discards_create_vault_work() {
    let (runtime, account_id, _) = unlocked_runtime().await;
    let cancellation = RequestCancellation::new();
    let cancel_after_commit = cancellation.clone();
    let error = runtime
        .accept_create_vault(
            account_id.clone(),
            "Cancelled caller Vault".into(),
            CreateVaultType::Personal,
            "lock".into(),
            cancellation,
            move || cancel_after_commit.cancel(),
        )
        .await
        .unwrap_err();
    assert_eq!(error.code, RuntimeErrorCode::Cancelled);
    assert_eq!(
        runtime
            .replica()
            .snapshot(&account_id)
            .unwrap()
            .operations
            .len(),
        1
    );
}

#[tokio::test]
async fn a_lock_epoch_fence_at_create_vault_commit_accepts_no_work() {
    let runtime = Runtime::with_serialized_executors(
        super::create_tests::create_vault_fenced_executor(),
        operation_fixtures::MemoryPlatform::new(),
        Arc::new(super::create_tests::UnusedHttp),
    );
    runtime.open().await.unwrap();
    let account_id = AccountId::from("account-1");
    runtime.replica().load(&account_id).await.unwrap().unwrap();
    runtime.unlock_account(&account_id).await.unwrap();
    let error = runtime
        .request(
            RuntimeRequest::CreateVault {
                account_id: account_id.clone(),
                name: "Fenced Vault".into(),
                vault_type: CreateVaultType::Personal,
                icon: "lock".into(),
            },
            RequestCancellation::new(),
        )
        .await
        .unwrap_err();
    assert_eq!(error.code, RuntimeErrorCode::AuthenticationRequired);
    assert!(runtime
        .replica()
        .snapshot(&account_id)
        .unwrap()
        .operations
        .is_empty());
}

#[tokio::test]
async fn a_vault_that_a_new_password_would_lose_is_not_accepted() {
    let (runtime, account_id, incarnation) = unlocked_runtime().await;
    runtime.live_master_unlock_keys.lock().unwrap().insert(
        (account_id.clone(), incarnation),
        LiveMasterUnlockKey::with_private_key(Zeroizing::new(TEST_MASTER_UNLOCK_KEY), None),
    );

    let error = runtime
        .request(create_vault(&account_id), RequestCancellation::new())
        .await
        .unwrap_err();

    assert_eq!(error.code, RuntimeErrorCode::AuthenticationRequired);
    let snapshot = runtime.replica.snapshot(&account_id).unwrap();
    assert!(snapshot.operations.is_empty());
}

fn create_vault(account_id: &AccountId) -> RuntimeRequest {
    RuntimeRequest::CreateVault {
        account_id: account_id.clone(),
        name: "  Personal secrets  ".into(),
        vault_type: CreateVaultType::Personal,
        icon: "lock".into(),
    }
}

#[tokio::test]
async fn an_accepted_vault_is_one_exact_request_with_a_key_for_this_user_only() {
    let (runtime, account_id, _) = unlocked_runtime().await;
    let RuntimeResponse::VaultCreationAccepted {
        operation_id,
        vault_id,
        replica_revision,
    } = runtime
        .request(create_vault(&account_id), RequestCancellation::new())
        .await
        .unwrap()
    else {
        panic!("expected durable Vault acceptance");
    };

    let snapshot = runtime.replica().snapshot(&account_id).unwrap();
    assert_eq!(snapshot.revision, replica_revision);
    let [operation] = snapshot.operations.as_slice() else {
        panic!("one Operation");
    };
    assert_eq!(operation.operation_id, operation_id);
    assert_eq!(operation.vault_id(), vault_id);
    assert_eq!(operation.request.path, format!("/api/v1/vaults/{vault_id}"));
    let body: serde_json::Value = serde_json::from_slice(&operation.request.body).unwrap();
    let wrapped = body["encryptedVaultKey"].as_str().unwrap();
    assert_eq!(
        body,
        json!({
            "name": "Personal secrets", "vaultType": "personal", "icon": "lock",
            "encryptedVaultKey": wrapped
        })
    );
    let unwrap = |vault: &str, user: &str| {
        bittery_crypto_core::decrypt_vault_key_with_muk(
            wrapped,
            &crate::test_fixtures::TEST_MASTER_UNLOCK_KEY,
            &bittery_crypto_core::VaultKeyWrapContext::new(vault, user, 1),
        )
    };
    assert_eq!(unwrap(&vault_id, "user-1").unwrap().len(), 32);
    assert!(unwrap("wrong-vault", "user-1").is_err());
    assert!(unwrap(&vault_id, "wrong-user").is_err());
    assert!(
        snapshot.bootstrap.vaults.is_empty(),
        "not a Vault before the Server says so"
    );
}

/// Answers a create-Vault Operation the way the Server does.
#[derive(Default)]
struct VaultServer {
    requests: Mutex<Vec<serde_json::Value>>,
    rejection: Option<&'static str>,
    /// The Server applied the first PUT, but its answer was lost.
    lose_first_reply: bool,
    /// Every lookup and PUT is refused with 401.
    unauthorized: bool,
    /// Replaces the answer, given the Operation ID and the Vault ID.
    wrong_answer: Option<fn(&str, &str) -> serde_json::Value>,
}

impl VaultServer {
    fn calls(&self) -> Vec<String> {
        let requests = self.requests.lock().unwrap();
        let line = |request: &serde_json::Value| {
            let url = url::Url::parse(request["url"].as_str().unwrap()).unwrap();
            let route = url.path().split('/').nth(3).unwrap().to_owned();
            format!("{} {route}", request["method"].as_str().unwrap())
        };
        requests.iter().map(line).collect()
    }
}

#[async_trait]
impl SerializedHttpExecutor for VaultServer {
    async fn invoke(&self, request: zeroize::Zeroizing<String>) -> Result<String, RuntimeError> {
        let request: serde_json::Value = serde_json::from_str(&request).unwrap();
        let method = request["method"].as_str().unwrap().to_owned();
        let path = url::Url::parse(request["url"].as_str().unwrap()).unwrap();
        let last = path.path().rsplit('/').next().unwrap().to_owned();
        let headers = request["headers"].as_array().unwrap();
        let operation_id = headers
            .iter()
            .find(|header| {
                header["name"]
                    .as_str()
                    .unwrap()
                    .eq_ignore_ascii_case("idempotency-key")
            })
            .map_or_else(
                || last.clone(),
                |header| header["value"].as_str().unwrap().to_owned(),
            );
        self.requests.lock().unwrap().push(request.clone());
        let puts = self
            .calls()
            .iter()
            .filter(|call| *call == "PUT vaults")
            .count();
        let answer = |status: u16, body: serde_json::Value| {
            Ok(
                operation_fixtures::completed(status, serde_json::to_vec(&body).unwrap())
                    .to_string(),
            )
        };
        if path.path().ends_with("/refresh") {
            return answer(
                200,
                json!({"token": "session-token-2", "sessionId": "session-1", "expiresAt": "2099-01-01T00:00:00Z"}),
            );
        }
        if self.unauthorized {
            return answer(401, json!({}));
        }
        if method == "PUT" && self.lose_first_reply && puts == 1 {
            return Ok(json!({"type": "networkFailure"}).to_string());
        }
        let vault_id = {
            let requests = self.requests.lock().unwrap();
            let put = requests
                .iter()
                .find(|request| request["method"] == "PUT")
                .expect("only sent work is looked up");
            put["url"]
                .as_str()
                .unwrap()
                .rsplit('/')
                .next()
                .unwrap()
                .to_owned()
        };
        if let Some(wrong) = self.wrong_answer {
            return answer(200, wrong(&operation_id, &vault_id));
        }
        let result = match self.rejection {
            Some(code) => json!({"status": "rejected", "code": code}),
            None => json!({"status": "applied", "vaultId": vault_id}),
        };
        answer(
            200,
            json!({"kind": "create_vault", "operationId": operation_id, "result": result}),
        )
    }
    fn cancel(&self, _: &str) {}
}

async fn accepted_with(
    server: VaultServer,
) -> (
    operation_fixtures::Harness,
    Arc<Runtime>,
    Arc<VaultServer>,
    String,
) {
    let harness = operation_fixtures::seeded(true).await;
    let RuntimeResponse::VaultCreationAccepted { operation_id, .. } = harness
        .runtime
        .request(
            create_vault(&harness.account_id),
            RequestCancellation::new(),
        )
        .await
        .unwrap()
    else {
        panic!("expected durable Vault acceptance");
    };
    let server = Arc::new(server);
    let runtime = Runtime::with_test_dispatch_environment(
        harness.replica.clone(),
        harness.platform.clone(),
        server.clone(),
        operation_fixtures::auth_config(),
        harness.clock.clone(),
        harness.timer.clone(),
    );
    runtime.replica.load(&harness.account_id).await.unwrap();
    (harness, runtime, server, operation_id)
}

#[tokio::test]
async fn a_lost_reply_is_looked_up_and_proved_with_the_identical_request() {
    let (harness, runtime, server, operation_id) = accepted_with(VaultServer {
        lose_first_reply: true,
        ..VaultServer::default()
    })
    .await;
    let before = runtime.replica.snapshot(&harness.account_id).unwrap();

    runtime
        .dispatch_once_ignoring_lease(&harness.account_id, &operation_id)
        .await;
    let waiting = runtime.replica.snapshot(&harness.account_id).unwrap();
    assert_eq!(waiting.operations[0].request, before.operations[0].request);
    assert!(waiting.operations[0].scheduling.not_before_ms > 0);
    harness.clock.advance(60_000);
    runtime
        .dispatch_once_ignoring_lease(&harness.account_id, &operation_id)
        .await;

    assert_eq!(
        server.calls(),
        ["PUT vaults", "GET operations", "PUT vaults"]
    );
    let requests = server.requests.lock().unwrap().clone();
    assert_eq!(requests[0]["body"], requests[2]["body"]);
    let after = runtime.replica.snapshot(&harness.account_id).unwrap();
    assert!(after.operations.is_empty());
    assert_eq!(after.receipts[0].operation_id, operation_id);
    assert_eq!(after.bootstrap.vaults, before.bootstrap.vaults);
    assert_eq!(
        after.bootstrap.state,
        crate::replica::ReplicaState::RefreshRequired
    );
    runtime.close().await;
}

#[tokio::test]
async fn every_rejection_ends_the_operation_and_never_shows_a_vault() {
    use CreateVaultOperationRejectionCode as Code;
    for (code, expected) in [
        ("vault_id_conflict", Code::VaultIdConflict),
        ("team_membership_required", Code::TeamMembershipRequired),
        (
            "vault_sharing_entitlement_denied",
            Code::VaultSharingEntitlementDenied,
        ),
        ("shared_vault_limit_reached", Code::SharedVaultLimitReached),
    ] {
        let (harness, runtime, _, operation_id) = accepted_with(VaultServer {
            rejection: Some(code),
            ..VaultServer::default()
        })
        .await;
        let before = runtime.replica.snapshot(&harness.account_id).unwrap();

        runtime
            .dispatch_once_ignoring_lease(&harness.account_id, &operation_id)
            .await;

        let after = runtime.replica.snapshot(&harness.account_id).unwrap();
        assert!(after.operations.is_empty());
        assert_eq!(after.bootstrap, before.bootstrap);
        assert_eq!(
            after.receipts[0].result,
            crate::replica::OperationOutcomeResult::VaultRejected { code: expected }
        );
        runtime.close().await;
    }
}

#[tokio::test]
async fn an_answer_about_something_else_changes_nothing_and_is_not_repeated_at_once() {
    let wrong_answers: [fn(&str, &str) -> serde_json::Value; 6] = [
        |operation, _| {
            json!({"kind": "create_vault", "operationId": operation,
                "result": {"status": "applied", "vaultId": "foreign-vault"}})
        },
        |_, vault| {
            json!({"kind": "create_vault", "operationId": "foreign-operation",
                "result": {"status": "applied", "vaultId": vault}})
        },
        |operation, vault| {
            json!({"kind": "delete_vault", "operationId": operation,
                "result": {"status": "applied", "vaultId": vault}})
        },
        |operation, _| {
            json!({"kind": "create_item", "operationId": operation,
                "result": {"status": "applied", "itemId": "foreign-item", "version": 1}})
        },
        |operation, _| {
            json!({"kind": "create_vault", "operationId": operation,
                "result": {"status": "rejected", "code": "item_not_found"}})
        },
        |_, _| json!({"unexpected": true}),
    ];
    for (case, wrong_answer) in wrong_answers.into_iter().enumerate() {
        let (harness, runtime, server, operation_id) = accepted_with(VaultServer {
            wrong_answer: Some(wrong_answer),
            ..VaultServer::default()
        })
        .await;
        let before = runtime.replica.snapshot(&harness.account_id).unwrap();

        let _ = runtime.dispatch_eligible_operations().await;

        let after = runtime.replica.snapshot(&harness.account_id).unwrap();
        assert_eq!(after.bootstrap.vaults, before.bootstrap.vaults, "{case}");
        assert!(after.receipts.is_empty(), "{case}");
        assert_eq!(after.operations[0].operation_id, operation_id, "{case}");
        assert_eq!(after.operations[0].request, before.operations[0].request);
        let sent = server.calls().len();
        let _ = runtime.dispatch_eligible_operations().await;
        assert_eq!(server.calls().len(), sent, "{case}");
        runtime.close().await;
    }
}

#[tokio::test]
async fn one_attempt_renews_the_session_once_and_then_waits_for_a_sign_in() {
    let (harness, runtime, server, operation_id) = accepted_with(VaultServer {
        unauthorized: true,
        ..VaultServer::default()
    })
    .await;

    runtime
        .dispatch_once_ignoring_lease(&harness.account_id, &operation_id)
        .await;

    assert_eq!(
        server.calls(),
        ["PUT vaults", "POST sessions", "PUT vaults"]
    );
    let after = runtime.replica.snapshot(&harness.account_id).unwrap();
    assert_eq!(after.operations[0].operation_id, operation_id);
    assert_eq!(
        runtime
            .waiting_reasons
            .lock()
            .unwrap()
            .get(&harness.account_id),
        Some(&AccountWaitingReason::ReauthenticationRequired)
    );
    runtime.close().await;
}

/// The Device can neither send nor store the next retry time. Only memory holds the loop back.
#[tokio::test]
async fn failing_storage_leaves_a_bounded_wait_instead_of_a_busy_loop() {
    let (harness, runtime, server, _) = accepted_with(VaultServer {
        lose_first_reply: true,
        ..VaultServer::default()
    })
    .await;
    let before = runtime.replica.snapshot(&harness.account_id).unwrap();
    harness.replica.fail_next_commits(1);

    for _ in 0..2 {
        assert!(matches!(
            runtime.dispatch_eligible_operations().await,
            dispatch::DispatchPass::WaitFor { milliseconds: 1000 }
        ));
    }

    assert_eq!(server.calls(), ["PUT vaults"]);
    assert_eq!(
        runtime.replica.snapshot(&harness.account_id).unwrap(),
        before
    );
    harness.clock.advance(1000);
    assert!(matches!(
        runtime.dispatch_eligible_operations().await,
        dispatch::DispatchPass::Progressed
    ));
    runtime.close().await;
}
