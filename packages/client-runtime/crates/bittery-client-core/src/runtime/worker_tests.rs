//! What happens between a Device and its Server, told as situations a person can be in: a lost
//! connection, a Server that hangs or answers strangely, a Session that comes to its end, and a second
//! tab that was faster.
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::{replica::RejectionCode, ItemProjectionStatus, OperationResolution};

const HOME: &str = "vault-home";
const WORK: &str = "vault-work";
const NEW_KEY: [u8; 32] = [41; 32];
const HOUR: u64 = 3_600_000;

fn server() -> Arc<TestServer> {
    let server = TestServer::new();
    for vault_id in [HOME, WORK] {
        server.add_vault(vault_id, Holds::AsOwner);
    }
    server.add_item(HOME, "mail", &login("Mail"));
    server.add_item(WORK, "wiki", &login("Wiki"));
    server
}

async fn device() -> TestRuntime {
    TestRuntime::start(&server()).await
}

async fn two_tabs() -> (TestRuntime, TestRuntime) {
    let first = device().await;
    let second = first.another_tab().await;
    (first, second)
}

fn applied(device: &TestRuntime, work: &Accepted) -> bool {
    device.resolution(&work.operation_id) == OperationResolution::Applied
}

fn refusal(device: &TestRuntime, work: &Accepted) -> Option<String> {
    let operations = device.operations().into_iter();
    let mut known = operations.filter(|operation| operation.operation_id == work.operation_id);
    known.next().unwrap().rejection_code
}

fn spelled(code: RejectionCode) -> Option<String> {
    let code = serde_json::to_value(code).unwrap();
    code.as_str().map(str::to_owned)
}

fn waits_for_sign_in(device: &TestRuntime) -> bool {
    device.status().waiting_reason == Some(AccountWaitingReason::ReauthenticationRequired)
}

/// A request of the page while the rest of the test goes on.
fn in_background(
    device: &TestRuntime,
    request: RuntimeRequest,
) -> tokio::task::JoinHandle<Result<RuntimeResponse, RuntimeError>> {
    let runtime = Arc::clone(&device.runtime);
    tokio::spawn(async move { runtime.request(request, RequestCancellation::new()).await })
}

fn stall(device: &TestRuntime, path: &str) {
    device.server.state().stalled = Some(path.into());
}

async fn go_on(device: &TestRuntime) {
    device.server.change(|state| state.stalled = None);
    device.settle().await;
}

// ------------------------------------------------------------------ a Server that does not answer

#[tokio::test]
async fn a_save_a_page_and_a_lock_never_wait_for_a_request_that_hangs() {
    let device = device().await;
    stall(&device, "/vaults/vault-home/items/");
    device.accept(create(HOME, "One")).await;
    device.settle().await;
    assert_eq!(device.server.writes().len(), 1, "the first change hangs");

    device.accept(create(HOME, "Two")).await;
    let page = device.request(members_page(HOME)).await.unwrap();
    assert!(matches!(page, RuntimeResponse::VaultMembers { .. }));
    assert_eq!(device.items().len(), 4);
    device.lock().await;
    assert_eq!(device.status().access, AccountAccessState::Locked);

    go_on(&device).await;
    device.deliver().await;
    assert_eq!(device.server.state().effects.len(), 2);
}

#[tokio::test]
async fn a_lock_ends_a_page_that_hangs() {
    let device = device().await;
    stall(&device, "/members");
    let page = in_background(&device, members_page(HOME));
    device.settle().await;

    device.lock().await;

    let answer = page.await.unwrap().unwrap_err();
    assert_eq!(answer.code, RuntimeErrorCode::Cancelled);
}

#[tokio::test]
async fn a_request_that_never_answers_ends_after_half_a_minute() {
    let device = device().await;
    stall(&device, "/");
    let work = device.accept(create(HOME, "Offline")).await;
    let page = in_background(&device, members_page(HOME));
    device.settle().await;
    device.advance(29_000).await;
    assert!(!page.is_finished());
    device.advance(1_000).await;
    let answer = page.await.unwrap().unwrap_err();
    assert_eq!(answer.code, RuntimeErrorCode::RetryableTransport);

    go_on(&device).await;
    device.deliver().await;
    assert!(applied(&device, &work));
    assert_eq!(device.server.state().effects.len(), 1);
}

#[tokio::test]
async fn one_hanging_server_does_not_hold_up_another_account() {
    let (server, other) = (server(), server());
    let device = TestRuntime::start_with_two_accounts(&server, &other).await;
    stall(&device, "/");
    device.accept(create(HOME, "Hangs")).await;
    let request = RuntimeRequest::CreateItem {
        account_id: other_account(),
        vault_id: HOME.into(),
        draft: login("Goes through"),
    };

    device.accept(request).await;
    device.settle().await;

    assert_eq!(other.state().effects.len(), 1);
    assert!(server.state().effects.is_empty());
}

#[tokio::test]
async fn a_lost_connection_is_tried_less_and_less_often_and_a_new_change_at_once() {
    let device = device().await;
    device.server.state().offline = true;
    device.accept(create(HOME, "One")).await;
    device.settle().await;

    let mut attempts = Vec::new();
    for _ in 0..7 {
        let before = device.server.writes().len();
        let mut waited = 0;
        while device.server.writes().len() == before {
            device.advance(1_000).await;
            waited += 1;
        }
        attempts.push(waited);
    }
    assert_eq!(attempts, [1, 2, 4, 8, 16, 32, 64]);
    // Five minutes at most lie between two attempts, however long it takes.
    for _ in 0..3 {
        let before = device.server.writes().len();
        device.wait_a_while().await;
        assert!((1..=4).contains(&(device.server.writes().len() - before)));
    }

    // The network is back, and the next change shows it.
    device.server.state().offline = false;
    device.accept(create(HOME, "Two")).await;
    device.settle().await;
    assert!(!device.has_pending_work());
    assert_eq!(device.server.state().effects.len(), 2);
}

#[tokio::test]
async fn everything_goes_on_at_once_when_the_network_is_back() {
    let device = device().await;
    device.server.state().offline = true;
    device.accept(create(HOME, "Offline")).await;
    device.wait_a_while().await;
    device.wait_a_while().await;
    device.server.edit_item("mail", &login("Mail, changed"));
    device.server.change(|state| state.offline = false);
    assert!(device.has_pending_work());

    device
        .request(RuntimeRequest::NetworkReturned)
        .await
        .unwrap();
    device.settle().await;

    assert!(!device.has_pending_work());
    assert_eq!(device.titles()[0].0, "Mail, changed");
}

/// The Server takes the change, and the Device cannot store that. Only memory holds the next attempt
/// back.
#[tokio::test]
async fn a_full_disk_does_not_make_the_device_send_the_same_change_every_second() {
    let device = device().await;
    stall(&device, "/vaults/vault-home/items/");
    let work = device.accept(create(HOME, "Offline")).await;
    device.disk.is_full.store(true, Ordering::SeqCst);
    go_on(&device).await;

    for _ in 0..60 {
        device.advance(1_000).await;
    }

    assert!((5..=8).contains(&device.server.writes().len()));
    device.disk.is_full.store(false, Ordering::SeqCst);
    device.deliver().await;
    assert!(applied(&device, &work));
    assert_eq!(device.server.state().effects.len(), 1);
}

// ------------------------------------------------------------------ a Server that answers strangely

#[tokio::test]
async fn the_page_of_a_captive_portal_refuses_and_removes_nothing() {
    for status in [200, 401, 403, 404] {
        let device = device().await;
        device.server.edit_item("mail", &login("Mail, changed"));
        device.server.state().strange = Some(("/".into(), portal(status)));
        let work = device.accept(create(HOME, "Offline")).await;
        device.wait_a_while().await;

        assert!(device.has_pending_work(), "{status}");
        assert_eq!(device.items().len(), 3, "{status}");
        assert!(!waits_for_sign_in(&device), "{status}");

        device.server.state().strange = None;
        device.wait_a_while().await;
        assert!(applied(&device, &work), "{status}");
        assert_eq!(device.titles()[0].0, "Mail, changed");
    }
}

#[tokio::test]
async fn a_portal_that_answers_for_one_item_does_not_take_it_away() {
    let device = device().await;
    device.server.state().strange = Some(("/items/mail/authority".into(), portal(403)));
    device.server.edit_item("mail", &login("Mail, changed"));
    device.wait_a_while().await;
    assert!(device.item("mail").is_some());

    device.server.state().strange = None;
    device.wait_a_while().await;
    assert_eq!(device.titles()[0].0, "Mail, changed");
}

#[tokio::test]
async fn a_refused_change_ends_alone_and_keeps_its_content() {
    for (status, code, reason) in [
        (400, "BAD_REQUEST", RejectionCode::Refused),
        (403, "FORBIDDEN", RejectionCode::VaultAccessDenied),
        (404, "NOT_FOUND", RejectionCode::ItemNotFound),
        (413, "PAYLOAD_TOO_LARGE", RejectionCode::Refused),
        // The Server knows this Operation ID for something else.
        (422, "OPERATION_ID_REUSED", RejectionCode::Refused),
    ] {
        let device = device().await;
        let in_home = format!("/vaults/{HOME}/items/");
        device.server.state().strange = Some((in_home, problem(status, code)));

        let refused = device.accept(create(HOME, "Refused")).await;
        let other = device.accept(create(WORK, "Fine")).await;
        device.wait_a_while().await;

        assert_eq!(refusal(&device, &refused), spelled(reason), "{status}");
        assert!(applied(&device, &other), "{status}");
        let shown = device.titles();
        assert!(shown.contains(&("Refused".into(), ItemProjectionStatus::Failed)));
        let device = device.crash_and_restart().await;
        device.unlock().await;
        assert_eq!(device.titles(), shown, "it stays through a restart");
    }
}

/// The access was taken away after the change arrived, and only its reply got lost.
#[tokio::test]
async fn a_change_that_arrived_before_the_access_was_lost_is_not_shown_as_unsaved() {
    let device = device().await;
    device.server.state().lose_replies = 1;
    let work = device.accept(create(HOME, "Arrived")).await;
    device.settle().await;
    let in_home = format!("/vaults/{HOME}/items/");
    device.server.state().strange = Some((in_home, problem(403, "FORBIDDEN")));

    device.deliver().await;

    assert!(applied(&device, &work));
    assert_eq!(device.server.state().effects.len(), 1);
}

/// The Server cannot take one change now, or something on the way swallows it.
#[tokio::test]
async fn trouble_with_one_change_stops_neither_the_others_nor_what_others_change() {
    for trouble in [problem(500, "INTERNAL_ERROR"), portal(502)] {
        let device = device().await;
        let in_home = format!("/vaults/{HOME}/items/");
        device.server.state().strange = Some((in_home, trouble));
        let stuck = device.accept(create(HOME, "Stuck")).await;
        let other = device.accept(create(WORK, "Fine")).await;
        device.server.edit_item("mail", &login("Mail, changed"));
        device.settle().await;
        assert!(applied(&device, &other));
        assert!(device
            .titles()
            .iter()
            .any(|(title, _)| title == "Mail, changed"));
        assert!(device.has_pending_work());

        device.server.state().strange = None;
        device.deliver().await;
        assert!(applied(&device, &stuck));
    }
}

#[tokio::test]
async fn a_cursor_that_the_server_forgot_leads_to_a_new_start() {
    let device = device().await;
    let refreshes = device.server.state().refreshes;
    {
        let mut state = device.server.state();
        let cursor = state.last_event();
        state.forgotten_cursors.push(cursor);
    }
    device.server.edit_item("mail", &login("Mail, changed"));

    device.wait_a_while().await;

    assert_eq!(device.titles()[0].0, "Mail, changed");
    assert_eq!(device.server.state().refreshes, refreshes + 1);
}

#[tokio::test]
async fn a_server_that_always_has_more_changes_does_not_keep_the_device_busy() {
    let device = device().await;
    device.server.change(|state| state.never_ends = true);
    device.server.edit_item("mail", &login("Mail, changed"));
    device.settle().await;
    let requests = device.server.calls();
    assert!(requests < 300, "{requests}");

    let work = device.accept(create(HOME, "Saved")).await;
    device.deliver().await;
    assert!(applied(&device, &work));
}

/// The Server refuses the key of the Vault as replaced and never names a newer one.
#[tokio::test]
async fn a_server_that_contradicts_itself_is_asked_less_and_less_often() {
    let device = device().await;
    device.server.state().always_superseded = true;
    device.accept(create(HOME, "Offline")).await;
    let refreshes = device.server.state().refreshes;

    device.wait_a_while().await;

    assert_eq!(device.server.writes().len(), 1);
    assert!(device.server.state().refreshes - refreshes <= 12);
    assert!(device.has_pending_work());
}

#[tokio::test]
async fn an_item_that_no_key_opens_is_named_and_stops_nothing_else() {
    let device = device().await;
    device.server.change(|state| state.spoil_item("mail"));
    device.server.edit_item("wiki", &login("Wiki, changed"));
    device.wait_a_while().await;

    assert_eq!(device.unreadable(), ["mail"]);
    assert_eq!(
        device.titles(),
        [("Wiki, changed".into(), ItemProjectionStatus::Authoritative)]
    );
    let refreshes = device.server.state().refreshes;
    device.wait_a_while().await;
    assert_eq!(
        device.server.state().refreshes,
        refreshes,
        "nobody asks again"
    );
}

/// The Vaults are read before the Items, and the new key comes in between.
#[tokio::test]
async fn an_item_is_not_called_unreadable_while_its_vault_gets_a_new_key() {
    let device = device().await;
    device.server.state().page_size = 1;
    stall(&device, "/travel-mode");
    device
        .server
        .change(|state| state.rename_vault(HOME, "Renamed"));
    device.settle().await;
    device.server.replace_key(HOME, NEW_KEY);
    go_on(&device).await;

    assert!(device.unreadable().is_empty());
    assert_eq!(device.items().len(), 2);
}

// ------------------------------------------------------------------ the Session

/// A Web Session ends after a day. Somebody who uses the app for two weeks never signs in again.
#[tokio::test]
async fn a_session_is_renewed_long_before_it_ends() {
    let device = device().await;
    for hour in 0..14 * 24 {
        // The page is used all the time, so it never locks.
        for _ in 0..12 {
            device.use_the_page().await;
            device.advance(HOUR / 12).await;
        }
        if hour % 24 == 0 {
            device.accept(create(HOME, "Daily")).await;
            device.request(members_page(HOME)).await.unwrap();
        }
    }
    device.deliver().await;

    let state = device.server.state();
    assert_eq!(
        state.refused_sessions, 0,
        "ordinary use never meets an ended Session"
    );
    assert!((26..=30).contains(&state.renewals), "{}", state.renewals);
    drop(state);
    assert!(!waits_for_sign_in(&device));
}

/// Until half of the time of the Session is over, less one second.
async fn until_the_renewal(device: &TestRuntime) {
    for _ in 0..12 * 12 - 1 {
        device.use_the_page().await;
        device.advance(HOUR / 12).await;
    }
    device.use_the_page().await;
    device.advance(HOUR / 12 - 1_000).await;
    assert_eq!(device.server.state().renewals, 0);
}

#[tokio::test]
async fn a_lost_reply_to_a_renewal_costs_nobody_the_session() {
    let device = device().await;
    until_the_renewal(&device).await;
    device.server.state().lose_replies = 1;

    for _ in 0..10 {
        device.advance(1_000).await;
    }

    assert_eq!(device.server.state().renewals, 2);
    device.request(members_page(HOME)).await.unwrap();
    device.wait_a_while().await;
    assert!(!waits_for_sign_in(&device));
    assert_eq!(device.server.state().refused_sessions, 0);
}

/// The page asks at the moment in which the Session is replaced.
#[tokio::test]
async fn a_request_that_meets_a_renewal_goes_on_with_the_new_session() {
    let device = device().await;
    until_the_renewal(&device).await;
    stall(&device, "/members");
    let page = in_background(&device, members_page(HOME));
    device.settle().await;
    device.advance(1_000).await;
    assert_eq!(device.server.state().renewals, 1);
    device.server.state().forget_replaced_tokens();

    go_on(&device).await;

    page.await.unwrap().unwrap();
    assert_eq!(device.server.state().refused_sessions, 1);
    assert!(!waits_for_sign_in(&device));
}

#[tokio::test]
async fn an_ended_session_stops_only_the_server_work() {
    let device = device().await;
    device.server.state().end_sessions();
    let work = device.accept(create(HOME, "Saved here")).await;
    device.wait_a_while().await;

    assert!(waits_for_sign_in(&device));
    assert_eq!(device.status().access, AccountAccessState::Unlocked);
    assert_eq!(device.items().len(), 3);
    device.accept(create(HOME, "Also here")).await;
    let requests = device.server.calls();
    device.wait_a_while().await;
    assert_eq!(
        device.server.calls(),
        requests,
        "nobody asks with an ended Session"
    );

    device.sign_in_again().await;
    device.deliver().await;
    assert!(applied(&device, &work));
    assert!(!waits_for_sign_in(&device));
    assert_eq!(device.server.state().effects.len(), 2);
}

// ------------------------------------------------------------------ another tab was faster

/// This tab has every page and is about to store them when the other one turns Travel mode on.
#[tokio::test]
async fn an_older_refresh_does_not_bring_hidden_vaults_back() {
    let (first, second) = two_tabs().await;
    second.disk.has_no_turns.store(true, Ordering::SeqCst);
    stall(&first, "/sync/changes");
    first
        .runtime
        .require_authority_refresh(&account())
        .await
        .unwrap();
    first.settle().await;

    first.server.state().hidden_vaults = vec![WORK.into()];
    let refresh = RuntimeRequest::RefreshTravelMode {
        account_id: account(),
    };
    second.request(refresh).await.unwrap();
    assert!(!second.disk.stored().await.contains("wiki"));
    go_on(&first).await;
    first.recheck().await;

    assert!(!first.disk.stored().await.contains("wiki"));
    assert_eq!(first.vault_ids(), [HOME]);
}

/// The other tab stores an older version from its own answer after this one fetched a newer one.
#[tokio::test]
async fn a_change_is_not_skipped_because_another_tab_stored_an_older_one() {
    let (first, second) = two_tabs().await;
    second.disk.has_no_turns.store(true, Ordering::SeqCst);
    // Both tabs know version 1. The second one stores version 2 while the first one is about to
    // store version 3.
    stall(&second, "/items/mail/authority");
    second.accept(favorite("mail")).await;
    second.settle().await;
    first.server.edit_item("mail", &login("Version 3"));
    go_on(&first).await;
    first.wait_a_while().await;
    second.recheck().await;

    for tab in [&first, &second] {
        assert_eq!(tab.titles()[0].0, "Version 3");
    }
}

#[tokio::test]
async fn a_change_that_another_tab_let_go_was_never_applied() {
    let (first, second) = two_tabs().await;
    second.disk.has_no_turns.store(true, Ordering::SeqCst);
    let in_home = format!("/vaults/{HOME}/items/");
    first.server.state().strange = Some((in_home, problem(400, "BAD_REQUEST")));
    let work = first.accept(create(HOME, "Refused")).await;
    first.settle().await;
    assert_eq!(refusal(&first, &work), spelled(RejectionCode::Refused));
    let dismiss = RuntimeRequest::DismissUnsavedChange {
        account_id: account(),
        operation_id: work.operation_id.clone(),
    };
    second.recheck().await;
    first.request(dismiss).await.unwrap();
    second.recheck().await;

    for tab in [&first, &second] {
        let known = tab.operations().into_iter();
        let mut known = known.filter(|operation| operation.operation_id == work.operation_id);
        assert!(!known.any(|operation| operation.resolution == OperationResolution::Applied));
    }
}

#[tokio::test]
async fn a_tab_that_locks_at_the_same_moment_as_another_one_opens_again() {
    let (first, second) = two_tabs().await;
    first.lock().await;
    // The second tab finds the Lock and locks itself in the same moment.
    let lock = RuntimeRequest::Lock {
        account_id: account(),
    };
    let own = in_background(&second, lock);
    second.recheck().await;
    own.await.unwrap().unwrap();
    second.settle().await;

    second.unlock().await;

    assert_eq!(second.status().access, AccountAccessState::Unlocked);
    assert_eq!(second.items().len(), 2);
}

// ------------------------------------------------------------------ Vaults

#[tokio::test]
async fn a_new_vault_is_there_when_its_creation_is_confirmed() {
    let device = device().await;
    let request = RuntimeRequest::CreateVault {
        account_id: account(),
        name: "Travel".into(),
        vault_type: crate::CreateVaultType::Personal,
        icon: "globe".into(),
    };
    let RuntimeResponse::VaultCreationAccepted {
        operation_id,
        vault_id,
        ..
    } = device.request(request).await.unwrap()
    else {
        panic!("expected a new Vault");
    };
    stall(&device, "/sync/bootstrap");
    device.settle().await;
    assert_eq!(
        device.resolution(&operation_id),
        OperationResolution::Pending
    );

    go_on(&device).await;
    assert_eq!(
        device.resolution(&operation_id),
        OperationResolution::Applied
    );
    let import = device.accept(import(&vault_id, &["One", "Two"])).await;
    device.deliver().await;
    assert!(applied(&device, &import));
    assert_eq!(device.items().len(), 4);
}

/// Two names for the same Vault while the Device was offline. The last one counts.
#[tokio::test]
async fn changes_of_a_vault_arrive_in_their_order() {
    let device = device().await;
    device.server.state().offline = true;
    for name in ["First", "Second", "Third"] {
        let rename = RuntimeRequest::UpdateVault {
            account_id: account(),
            vault_id: HOME.into(),
            name: Some(name.into()),
            icon: crate::VaultIconPatch::Unchanged,
        };
        device.request(rename).await.unwrap();
    }
    device.server.state().offline = false;
    device.deliver().await;

    assert_eq!(device.server.state().vaults[0].name, "Third");
    assert_eq!(device.server.state().effects.len(), 3);
}
