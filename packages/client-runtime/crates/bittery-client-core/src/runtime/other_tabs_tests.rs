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
    assert!(second.runtime.shown(&items).is_err());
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
        assert!(second.runtime.opened(&account()).is_none());
        assert!(!second.has_session().await);
    }
}

/// The power goes out between any two writes of a sign-out.
#[tokio::test]
async fn an_interrupted_sign_out_leaves_no_other_tab_open() {
    for writes in 0.. {
        let (first, second) = two_tabs().await;
        first.disk.stop_after(writes);
        let account_id = account();
        let request = first.begin(RuntimeRequest::SignOut { account_id }, None);
        first.settle().await;
        if request.is_finished() {
            assert!(writes > 1, "only {writes}");
            return;
        }
        request.abort();
        first.disk.stop_after(None);

        second.recheck().await;
        let is_begun = writes > 0;
        assert_eq!(
            access(&second) != AccountAccessState::Unlocked,
            is_begun,
            "after {writes} writes"
        );
        assert_eq!(second.runtime.opened(&account()).is_none(), is_begun);
    }
}

/// Nothing is left that opens the Account, and the number of the Lock says nothing about it.
#[tokio::test]
async fn a_tab_that_finds_no_unlock_material_closes() {
    let (first, second) = two_tabs().await;
    let (storage, account_id) = (&first.runtime.platform_storage, account());
    let state = first.runtime.require_snapshot(&account_id).unwrap();
    let removed = storage.remove_unlock_material(&account_id, &state.incarnation);
    removed.await.unwrap();

    assert!(second.recheck().await);
    assert!(second.runtime.opened(&account()).is_none());
    assert!(!second.has_session().await);
}

/// Holds one tab at every place where its request waits, lets another one do something meanwhile, and
/// looks at what both left. Answers how many places there were.
async fn at_every_step(
    begin: impl AsyncFn() -> (TestRuntime, RuntimeRequest),
    meanwhile: impl AsyncFn(&TestRuntime),
    check: impl AsyncFn(TestRuntime, Result<RuntimeResponse, RuntimeError>, &str),
) -> usize {
    for step in 0.. {
        let (tab, request) = begin().await;
        let steps = Arc::clone(&tab.server.steps);
        steps.hold_one_after(step);
        let mut running = tab.begin(request, None);
        let answer = tokio::select! {
            biased;
            answer = &mut running => Some(answer.unwrap()),
            () = steps.reached() => None,
        };
        if let Some(answer) = answer {
            steps.go_on();
            answer.expect("alone it works");
            return step;
        }
        let going_on = async {
            for _ in 0..500 {
                tokio::task::yield_now().await;
            }
            steps.go_on();
            running.await.unwrap()
        };
        let ((), answer) = tokio::join!(meanwhile(&tab), going_on);
        tab.settle().await;
        check(tab, answer, &format!("step {step}")).await;
    }
    unreachable!("a request ends after some steps")
}

/// Another tab signs out while this one is busy with the request.
async fn assert_a_sign_out_wins(request: RuntimeRequest, is_open: bool) {
    let steps = at_every_step(
        async || {
            let (tab, _) = two_tabs().await;
            if !is_open {
                tab.lock().await;
            }
            (tab, request.clone())
        },
        async |tab| {
            let (other, opened) = tab.start_another_tab().await;
            opened.unwrap();
            let account_id = account();
            let sign_out = RuntimeRequest::SignOut { account_id };
            other.request(sign_out).await.unwrap();
        },
        async |tab, _, step| {
            tab.recheck().await;
            assert!(tab.runtime.opened(&account()).is_none(), "{step}");
            assert!(!tab.has_unlock_material().await, "{step}");
        },
    );
    assert!(steps.await > 12);
}

#[tokio::test]
async fn a_sign_out_wins_against_an_unlock_in_another_tab() {
    assert_a_sign_out_wins(quick_unlock(PASSWORD), false).await;
}

#[tokio::test]
async fn a_sign_out_wins_against_new_credentials_in_another_tab() {
    let change = RuntimeRequest::ChangeCredentials {
        account_id: account(),
        current_master_password: PASSWORD.into(),
        change: crate::CredentialChange::MasterPassword {
            new_master_password: "another password".into(),
        },
    };
    assert_a_sign_out_wins(change, true).await;
}

/// Another tab starts while this one signs in.
async fn assert_a_start_breaks_nothing(begin: impl AsyncFn() -> TestRuntime) {
    let steps = at_every_step(
        async || (begin().await, full_sign_in(PASSWORD)),
        async |tab| {
            let (_, opened) = tab.start_another_tab().await;
            opened.unwrap();
        },
        async |tab, answer, step| {
            answer.unwrap_or_else(|error| panic!("{step}: {error:?}"));
            let (next, opened) = tab.start_another_tab().await;
            opened.unwrap_or_else(|error| panic!("{step}: {error:?}"));
            let accounts = next.runtime.replica.snapshots();
            assert_eq!(accounts.len(), 1, "{step}");
            let state = next.runtime.account_access_state(&accounts[0].account_id);
            assert_eq!(state, Some(AccountAccessState::Locked), "{step}");
        },
    );
    assert!(steps.await > 12);
}

#[tokio::test]
async fn a_tab_that_starts_during_the_first_sign_in_breaks_nothing() {
    assert_a_start_breaks_nothing(async || TestRuntime::empty(&TestServer::new()).await).await;
}

#[tokio::test]
async fn a_tab_that_starts_while_somebody_signs_in_again_breaks_nothing() {
    assert_a_start_breaks_nothing(async || two_tabs().await.0).await;
}

/// The other tab waited for its turn as long as it may, and then went on without it.
#[tokio::test]
async fn a_start_that_did_not_wait_for_the_first_sign_in_breaks_nothing_either() {
    let mut steps = 0;
    loop {
        let server = TestServer::new();
        let first = TestRuntime::empty(&server).await;
        first.disk.has_no_turns.store(true, Ordering::SeqCst);
        server.steps.hold_one_after(steps);
        let mut signing_in = first.begin(full_sign_in(PASSWORD), None);
        let is_over = tokio::select! {
            biased;
            _ = &mut signing_in => true,
            () = server.steps.reached() => false,
        };
        if is_over {
            break;
        }
        let _other = first.start_another_tab().await;
        server.steps.go_on();
        let signed_in = signing_in.await.unwrap();

        let (next, opened) = first.start_another_tab().await;
        opened.unwrap_or_else(|error| panic!("{steps}: {error:?}"));
        let accounts = next.runtime.replica.snapshots().len();
        assert_eq!(accounts, usize::from(signed_in.is_ok()), "{steps}");
        steps += 1;
    }
    assert!(steps > 12);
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

#[tokio::test]
async fn a_save_never_waits_for_the_turn_of_another_tab() {
    let (first, _second) = two_tabs().await;
    let other_tab = first.disk.turn_at_the_server().await;

    first.accept(create(VAULT, "One")).await;
    first.accept(create(VAULT, "Two")).await;
    assert_eq!(first.items().len(), 3);
    assert!(first.server.writes().is_empty());

    drop(other_tab);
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
    let turn = first.disk.turn_at_the_server().await;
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

/// Otherwise every copied password would send all Items to every other tab again.
#[tokio::test]
async fn nobody_gets_the_items_again_while_they_are_the_same() {
    let (first, second) = two_tabs().await;
    let item_id = first.items()[0].item_id.clone();
    let frames = (first.item_frames(), second.item_frames());
    let used = RuntimeRequest::NoteItemUsed {
        account_id: account(),
        item_id: item_id.clone(),
    };
    first.request(used).await.unwrap();
    second.recheck().await;
    // The Server names a change that this Device knows already.
    first.server.change(|state| {
        let vault_id = state.items[0].vault_id.clone();
        state.event("item_updated", "item", &item_id, Some(&vault_id));
    });
    first.settle().await;
    second.recheck().await;
    assert_eq!((first.item_frames(), second.item_frames()), frames);

    first.server.edit_item(&item_id, &login("Changed"));
    first.settle().await;
    second.recheck().await;
    assert!(first.item_frames() > frames.0 && second.item_frames() > frames.1);
}

/// The Server takes along what is created during a journey, so a new Vault has to be there before it.
#[tokio::test]
async fn a_journey_sees_the_new_vault_of_another_tab() {
    let (first, second) = two_tabs().await;
    first.server.state().offline = true;
    let new_vault = RuntimeRequest::CreateVault {
        account_id: account(),
        name: "Diary".into(),
        vault_type: crate::CreateVaultType::Personal,
        icon: "lock".into(),
        short_form: None,
        color: None,
    };
    first.request(new_vault).await.unwrap();
    first.server.state().offline = false;

    let enable = RuntimeRequest::EnableTravelMode {
        account_id: account(),
        staying_vault_ids: vec![VAULT.into()],
    };
    second.request(enable).await.unwrap();

    first.wait_a_while().await;
    second.wait_a_while().await;
    for tab in [&first, &second] {
        assert_eq!(tab.vault_ids(), [VAULT]);
    }
}
