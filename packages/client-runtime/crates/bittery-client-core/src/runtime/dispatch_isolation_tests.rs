//! A finite dispatch scan skips selectively parked work while preserving Account-wide fences.
use super::*;
use crate::Incarnation;

async fn add_account(harness: &Harness) -> AccountId {
    let account = AccountId::from("account-2");
    harness
        .replica
        .state
        .install(account.clone(), USER.into(), Incarnation::from(INCARNATION))
        .unwrap();
    harness.runtime.replica.load(&account).await.unwrap();
    harness.runtime.seed_personal_vault(&account);
    harness.runtime.unlock_account(&account).await.unwrap();
    store_session(&harness.runtime, &account, FIRST_TOKEN).await;
    account
}

async fn accept_item(runtime: &Runtime, account: &AccountId) -> String {
    match runtime
        .request(
            RuntimeRequest::CreateItem {
                account_id: account.clone(),
                vault_id: TEST_VAULT_ID.into(),
                draft: draft(),
            },
            RequestCancellation::new(),
        )
        .await
        .unwrap()
    {
        RuntimeResponse::Accepted { operation_id, .. } => operation_id,
        response => panic!("expected actual Item acceptance, got {response:?}"),
    }
}

fn two(state: &AccountState) -> [OperationRecord; 2] {
    crate::test_fixtures::rows(&state.operations)
        .try_into()
        .unwrap()
}

async fn account_wide_park(failure: bool) {
    let harness = seeded(false).await;
    accept_item(&harness.runtime, &harness.account_id).await;
    accept_item(&harness.runtime, &harness.account_id).await;
    let original = harness
        .runtime
        .replica
        .snapshot(&harness.account_id)
        .unwrap();
    let [first, blocked] = two(&original);
    let other_account = add_account(&harness).await;
    let other = accept_item(&harness.runtime, &other_account).await;
    if failure {
        // The existing Server fixture identifies reused identity from the exact request bytes.
        harness.server.outcomes.lock().unwrap().insert(
            first.operation_id.clone(),
            StoredOutcome {
                request: ("a different request".into(), Vec::new()),
                result: StoredResult::Applied {
                    item_id: "different-prior-item".into(),
                    version: 1,
                },
            },
        );
    } else {
        store_session(
            &harness.runtime,
            &harness.account_id,
            "refused-first-account-token",
        )
        .await;
    }
    assert!(matches!(
        harness.runtime.dispatch_eligible_operations().await,
        dispatch::DispatchPass::Progressed
    ));
    let after = harness
        .runtime
        .replica
        .snapshot(&harness.account_id)
        .unwrap();
    if failure {
        assert_eq!(after.failure, Some(RuntimeErrorCode::InvariantViolation));
    } else {
        assert_eq!(
            harness
                .runtime
                .waiting_reasons
                .lock()
                .unwrap()
                .get(&harness.account_id),
            Some(&AccountWaitingReason::ReauthenticationRequired)
        );
    }
    assert_eq!(after.operations.len(), 2);
    assert_eq!(after.operation(&blocked.operation_id), Some(&blocked));
    let completed = harness.runtime.replica.snapshot(&other_account).unwrap();
    assert!(completed.operations.is_empty());
    {
        let requests = harness.server.requests.lock().unwrap();
        assert!(requests
            .iter()
            .any(|request| request.header("idempotency-key") == Some(&first.operation_id)));
        assert!(!requests
            .iter()
            .any(|request| request.header("idempotency-key") == Some(&blocked.operation_id)));
        assert!(requests
            .iter()
            .any(|request| request.header("idempotency-key") == Some(&other)));
    }
    let requests = harness.server.requests.lock().unwrap().len();
    assert!(matches!(
        harness.runtime.dispatch_eligible_operations().await,
        dispatch::DispatchPass::Parked
    ));
    assert_eq!(harness.server.requests.lock().unwrap().len(), requests);
    assert!(harness.timer.requested().is_empty());
    harness.runtime.close().await;
}

#[tokio::test]
async fn new_reauthentication_stops_the_account_but_not_another_account() {
    account_wide_park(false).await;
}

#[tokio::test]
async fn new_account_failure_stops_the_account_but_not_another_account() {
    account_wide_park(true).await;
}
