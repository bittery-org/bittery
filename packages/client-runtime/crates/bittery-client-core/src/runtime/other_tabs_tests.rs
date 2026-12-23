//! Two tabs of one browser: two Runtimes over the same stored data, each with its own Session.
//! Nothing here sends a message between them, as if every one was missed.
use super::test_runtime::*;
use super::test_server::*;
use super::*;

const VAULT: &str = "vault-home";
const OTHER: &str = "vault-work";
const TEN_MINUTES: u64 = 600_000;

/// One Account that is unlocked in two tabs.
async fn two_tabs() -> (TestRuntime, TestRuntime) {
    let server = TestServer::new();
    for vault_id in [VAULT, OTHER] {
        server.add_vault(vault_id, Holds::AsOwner);
    }
    server.add_item(VAULT, "mail", &login("Mail"));
    let first = TestRuntime::start(&server).await;
    let second = first.another_tab().await;
    (first, second)
}

fn access(tab: &TestRuntime) -> AccountAccessState {
    tab.status().access
}

#[tokio::test]
async fn a_tab_that_slept_through_several_locks_locks_and_leaves_the_open_tab_alone() {
    let (first, second) = two_tabs().await;
    // The second tab sleeps: nothing wakes it while the first one works.
    first.server.state().offline = true;
    for _ in 0..2 {
        first.lock().await;
        first.unlock().await;
    }
    assert_eq!(access(&second), AccountAccessState::Unlocked);

    assert!(!second.recheck().await);
    assert_eq!(access(&second), AccountAccessState::Locked);
    let items = ObservationRequest::Items {
        account_id: account(),
    };
    assert!(second.runtime.projection(&items).is_err());
    assert!(!first.recheck().await);
    assert_eq!(access(&first), AccountAccessState::Unlocked);

    second.unlock().await;
    second.accept(create(VAULT, "New")).await;
    first.recheck().await;
    assert_eq!(first.items().len(), 2);
}

#[tokio::test]
async fn a_sign_out_a_removal_and_a_wipe_take_the_access_of_every_tab() {
    let account_id = account;
    for ending in [
        RuntimeRequest::SignOut {
            account_id: account_id(),
        },
        RuntimeRequest::RemoveAccount {
            account_id: account_id(),
        },
        RuntimeRequest::Wipe,
    ] {
        let (first, second) = two_tabs().await;
        first.request(ending).await.unwrap();

        assert!(
            second.recheck().await,
            "only a new start shows what is left"
        );
        assert_ne!(access(&second), AccountAccessState::Unlocked);
        let keys = second.runtime.live_master_unlock_keys.lock().unwrap().len();
        assert_eq!(keys, 0);
        assert!(!second.has_session().await);
    }
}

/// The change finds the lock number first. The look that follows still has to find the sign-out.
#[tokio::test]
async fn a_tab_that_finds_a_sign_out_with_a_change_starts_again() {
    let (first, second) = two_tabs().await;
    let account_id = account();
    first
        .request(RuntimeRequest::SignOut { account_id })
        .await
        .unwrap();

    assert!(second.request(create(VAULT, "Late")).await.is_err());
    assert_eq!(access(&second), AccountAccessState::Locked);
    assert!(second.recheck().await);
}

#[tokio::test]
async fn both_tabs_edit_and_every_change_is_sent_once() {
    let (first, second) = two_tabs().await;

    let (one, two) = tokio::join!(
        first.accept(create(VAULT, "One")),
        second.accept(create(VAULT, "Two"))
    );
    let three = first.accept(create(VAULT, "Three")).await;
    first.settle().await;

    let mut sent: Vec<_> = first
        .server
        .writes()
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    let mut accepted = [one, two, three].map(|accepted| accepted.operation_id);
    sent.sort();
    accepted.sort();
    assert_eq!(sent, accepted);
    for tab in [&first, &second] {
        tab.recheck().await;
        assert_eq!(tab.items().len(), 4);
        assert!(!tab.has_pending_work());
    }
}

/// An import into a new Vault relies on the Sync before it, also while another tab has the turn.
#[tokio::test]
async fn a_request_does_not_overtake_the_work_that_waits_for_its_turn() {
    let (first, _second) = two_tabs().await;
    let other_tab = Arc::clone(&first.disk.turn).lock_owned().await;
    first.accept(create(VAULT, "One")).await;
    first.settle().await;

    let mut request = Box::pin(first.accept(create(VAULT, "Two")));
    for _ in 0..50 {
        assert!(is_pending(&mut request).await);
    }
    drop(other_tab);
    request.await;
    first.settle().await;
    assert_eq!(first.server.writes().len(), 2);
}

async fn is_pending<F: std::future::Future + Unpin>(future: &mut F) -> bool {
    std::future::poll_fn(|context| {
        std::task::Poll::Ready(std::pin::Pin::new(&mut *future).poll(context).is_pending())
    })
    .await
}

#[tokio::test]
async fn a_change_is_sent_by_another_tab_when_the_first_one_is_gone() {
    let (first, second) = two_tabs().await;
    first.server.state().offline = true;
    first.accept(create(VAULT, "One")).await;
    let server = first.server.clone();
    drop(first);

    server.change(|state| state.offline = false);
    second.recheck().await;
    second.wait_a_while().await;

    assert_eq!(server.contents().len(), 2);
    assert_eq!(server.state().effects.len(), 1);
}

#[tokio::test]
async fn activity_in_one_tab_keeps_every_tab_open_until_nobody_uses_any() {
    let (first, second) = two_tabs().await;
    for _ in 0..3 {
        first.advance(400_000).await;
        first.use_the_page().await;
    }
    second.recheck().await;
    assert_eq!(access(&second), AccountAccessState::Unlocked);

    first.advance(TEN_MINUTES).await;
    for tab in [&second, &first] {
        tab.recheck().await;
        assert_eq!(access(tab), AccountAccessState::Locked);
    }
}

/// A Sync, an import or a transfer may take longer than the time after which the Account locks.
#[tokio::test]
async fn activity_counts_while_a_tab_works_or_waits_for_its_turn() {
    let (first, second) = two_tabs().await;
    let turn = Arc::clone(&first.disk.turn).lock_owned().await;
    second.accept(create(VAULT, "One")).await;
    second.settle().await;

    first.advance(400_000).await;
    let mut used = Box::pin(second.use_the_page());
    assert!(!is_pending(&mut used).await);
    first.advance(400_000).await;

    for tab in [&first, &second] {
        tab.runtime.evaluate_inactivity().await.unwrap();
        assert_eq!(access(tab), AccountAccessState::Unlocked);
    }
    drop(turn);
}

/// A transfer may end after new credentials raised the lock number for the other tabs.
#[tokio::test]
async fn a_tab_does_not_take_its_own_lock_number_for_a_lock_of_another_tab() {
    let (first, _second) = two_tabs().await;
    let before = first.runtime.require_snapshot(&account()).unwrap();
    let material = super::vault_key::VaultKeyMaterial {
        master_unlock_key: zeroize::Zeroizing::new([9; 32]),
        encrypted_private_key: None,
    };
    first
        .runtime
        .lock_other_tabs_for_a_new_key(before.clone(), &material, &HashMap::new())
        .await
        .unwrap();

    let late = first
        .runtime
        .change_account(&before.as_ref().into(), |_| Ok(()))
        .await;

    assert!(late.is_err());
    assert_eq!(access(&first), AccountAccessState::Unlocked);
}

#[tokio::test]
async fn input_after_the_time_was_over_locks_instead_of_extending_it() {
    let (first, _second) = two_tabs().await;
    first.advance(TEN_MINUTES).await;
    first.use_the_page().await;
    first.settle().await;
    assert_eq!(access(&first), AccountAccessState::Locked);
}

/// Every tab learns that everything has to be fetched again. The first one does it for all.
#[tokio::test]
async fn a_refresh_that_one_tab_stored_is_taken_over_by_the_others() {
    let (first, second) = two_tabs().await;
    let before = first.server.state().refreshes;

    first.server.replace_key(VAULT, [41; 32]);
    first.settle().await;

    assert_eq!(first.server.state().refreshes, before + 1);
    for tab in [&first, &second] {
        let state = tab.runtime.require_snapshot(&account()).unwrap();
        assert_eq!(state.vault(VAULT).unwrap().key_version, 2);
        assert_eq!(tab.items().len(), 1);
    }
}

#[tokio::test]
async fn a_tab_reads_the_rows_only_when_something_changed() {
    let (first, second) = two_tabs().await;
    second.recheck().await;
    let before = first.disk.full_reads();

    second.recheck().await;
    assert_eq!(first.disk.full_reads(), before);

    first.server.state().offline = true;
    first.accept(create(VAULT, "One")).await;
    second.recheck().await;
    assert_eq!(second.items().len(), 2);
    assert!(first.disk.full_reads() > before);
}
