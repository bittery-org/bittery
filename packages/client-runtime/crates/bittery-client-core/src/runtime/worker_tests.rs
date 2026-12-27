//! What happens between a Device and its Server, told as situations a person can be in: a lost
//! connection, a Server that hangs or answers strangely, a Session that comes to its end, and a second
//! tab that was faster.
use super::test_files::{chosen, Objects};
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

/// What another tab stores while this one is busy.
async fn store_in_another_tab(device: &TestRuntime, mut change: impl FnMut(&mut AccountState)) {
    let rows = crate::replica::SerializedReplicaPersistence::new(device.disk.clone());
    let other = Replica::new(Arc::new(rows));
    other
        .update(&account(), |state| {
            change(state);
            Ok(())
        })
        .await
        .unwrap();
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
    let page = device.request(members_page()).await.unwrap();
    assert!(matches!(page, RuntimeResponse::TeamPage { .. }));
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
    let page = in_background(&device, members_page());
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
    let page = in_background(&device, members_page());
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

/// Two changes at the Server got in the way of each other, and it asks for the same one again.
#[tokio::test]
async fn a_conflict_that_the_server_wants_to_try_again_refuses_nothing() {
    for retryable in [true, false] {
        let device = device().await;
        let conflict = serde_json::json!({
            "type": "about:blank", "title": "Conflict", "status": 409, "detail": "Conflict",
            "instance": "/", "requestId": "request-1", "code": "CONFLICT", "retryable": retryable
        });
        let in_home = format!("/vaults/{HOME}/items/");
        device.server.state().strange = Some((in_home, completed(409, &conflict)));
        let work = device.accept(create(HOME, "Mine")).await;
        device.settle().await;
        assert_eq!(refusal(&device, &work).is_none(), retryable);
        if retryable {
            device.server.state().strange = None;
            device.deliver().await;
            assert!(applied(&device, &work));
            assert_eq!(device.server.state().effects.len(), 1);
        }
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

/// The Server cannot name this one Item. What comes after it must not wait for that.
#[tokio::test]
async fn an_item_that_the_server_cannot_answer_for_does_not_hold_up_the_changes_after_it() {
    let device = device().await;
    let refreshes = device.server.state().refreshes;
    let answer = problem(500, "INTERNAL_ERROR");
    device.server.state().strange = Some(("/items/mail/authority".into(), answer));
    device.server.edit_item("mail", &login("Mail, changed"));
    device.server.edit_item("wiki", &login("Wiki, changed"));

    device.wait_a_while().await;

    let titles: Vec<_> = device
        .titles()
        .into_iter()
        .map(|(title, _)| title)
        .collect();
    assert_eq!(titles, ["Mail, changed", "Wiki, changed"]);
    assert_eq!(device.server.state().refreshes, refreshes + 1);
}

#[tokio::test]
async fn a_long_time_without_a_connection_is_no_reason_to_fetch_everything_again() {
    let device = device().await;
    let refreshes = device.server.state().refreshes;
    device.server.state().offline = true;
    device.wait_a_while().await;
    device.server.edit_item("mail", &login("Mail, changed"));
    device.server.change(|state| state.offline = false);
    device.wait_a_while().await;

    assert_eq!(device.titles()[0].0, "Mail, changed");
    assert_eq!(device.server.state().refreshes, refreshes);
}

/// Somebody else is busy, and the Server says so every second.
#[tokio::test]
async fn news_do_not_hurry_a_server_that_cannot_answer() {
    let device = device().await;
    let answer = problem(500, "INTERNAL_ERROR");
    device.server.state().strange = Some(("/sync/changes".into(), answer));
    let asked = || {
        let state = device.server.state();
        let received = state.received.iter();
        received
            .filter(|request| request.path == "/api/v1/sync/changes")
            .count()
    };
    let before = asked();

    for number in 0..60 {
        let title = format!("Mail {number}");
        device.server.edit_item("mail", &login(&title));
        device.advance(1_000).await;
    }

    assert!(
        (5..=8).contains(&(asked() - before)),
        "{}",
        asked() - before
    );
}

/// The Server cannot take one change, and meanwhile somebody corrects the clock of the Device.
#[tokio::test]
async fn a_clock_that_is_set_back_makes_no_wait_longer() {
    for correction in [HOUR / 15, 24 * HOUR] {
        let device = device().await;
        let in_home = format!("/vaults/{HOME}/items/");
        let answer = problem(500, "INTERNAL_ERROR");
        device.server.state().strange = Some((in_home, answer));
        let work = device.accept(create(HOME, "Offline")).await;
        device.wait_a_while().await;
        let attempts = device.server.writes().len();
        while device.server.writes().len() == attempts {
            device.use_the_page().await;
            device.advance(1_000).await;
        }

        // Five minutes at most lie between two attempts, and most of them are over.
        for second in 0..300 {
            if second == 270 {
                device.set_clock_back(correction);
                device.server.state().strange = None;
            }
            device.use_the_page().await;
            device.advance(1_000).await;
        }

        assert!(applied(&device, &work), "{correction}");
    }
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
            device.request(members_page()).await.unwrap();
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
    device.request(members_page()).await.unwrap();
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
    let page = in_background(&device, members_page());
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

/// A tab that is busy for long loses its turn, and nobody tells it. Then both send the same changes,
/// each at its own pace. One of them stops at every place where it waits, and the other one goes on.
#[tokio::test]
async fn two_tabs_that_send_the_same_changes_lose_and_double_nothing() {
    for step in 0.. {
        let (first, second) = two_tabs().await;
        first.disk.has_no_turns.store(true, Ordering::SeqCst);
        first.server.state().offline = true;
        let mut accepted = vec![first.accept(create(HOME, "New")).await];
        let new = accepted[0].item_ids[0].clone();
        accepted.push(first.accept(first.edit(&new, "New, changed")).await);
        accepted.push(first.accept(first.edit("mail", "First")).await);
        second.recheck().await;
        accepted.push(second.accept(second.edit("mail", "Second")).await);
        first.recheck().await;
        first.advance(300_000).await;

        let steps = Arc::clone(&first.server.steps);
        steps.hold_one_after(step);
        first.server.change(|state| state.offline = false);
        for tab in [&first, &second] {
            tab.runtime.note_network_returned();
        }
        first.settle().await;
        let is_over = tokio::time::timeout(std::time::Duration::ZERO, steps.reached());
        let is_over = is_over.await.is_err();
        // Whoever waits for the network may also give up and send it again.
        if step % 2 == 1 {
            first.advance(30_000).await;
        }
        steps.go_on();
        first.settle().await;
        first.wait_a_while().await;

        let mut effects = first.server.state().effects.clone();
        effects.sort();
        let mut expected: Vec<_> = accepted.iter().map(|it| it.operation_id.clone()).collect();
        expected.sort();
        assert_eq!(effects, expected, "step {step}");
        assert!(stored(&first, &new).contains("New, changed"));
        assert!(stored(&first, "mail").contains("Second"));
        for tab in [&first, &second] {
            tab.recheck().await;
            assert!(!tab.has_pending_work(), "step {step}");
            let titles = ["New, changed", "Second", "Wiki"];
            let titles = titles.map(|title| (title.into(), ItemProjectionStatus::Authoritative));
            assert_eq!(tab.titles(), titles, "step {step}");
        }
        if is_over {
            assert!(step > 20, "only {step} steps");
            return;
        }
    }
}

/// This Device waits for half a minute, but the request may still be on its way and arrive at any time.
#[tokio::test]
async fn a_request_that_arrives_late_has_no_effect_of_its_own() {
    for arrival in 0..4 {
        let device = device().await;
        stall(&device, "/items/");
        let made = device.accept(create(HOME, "New")).await;
        let made_id = made.item_ids[0].clone();
        device.advance(30_000).await;
        let is_write = |request: &&Received| request.header("idempotency-key").is_some();
        let received = device.server.state().received.clone();
        let late = received.iter().find(is_write).unwrap();
        let arrive = |now| {
            if now == arrival {
                device.server.change(|state| state.answer(late));
            }
        };

        arrive(0);
        go_on(&device).await;
        device.deliver().await;
        arrive(1);
        let edit = device.edit(&made_id, "New, changed");
        let changed = device.accept(edit).await;
        device.deliver().await;
        arrive(2);
        device.wait_a_while().await;
        assert!(stored(&device, &made_id).contains("New, changed"));
        let trashed = device.accept(trash(&made_id)).await;
        device.deliver().await;
        arrive(3);
        device.wait_a_while().await;

        let effects = [made, changed, trashed].map(|work| work.operation_id);
        assert_eq!(device.server.state().effects, effects, "{arrival}");
        let trashed = device.item(&made_id).unwrap();
        assert!(trashed.deleted_at.is_some(), "{arrival}");
    }
}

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

    let travel = RuntimeRequest::EnableTravelMode {
        account_id: account(),
        staying_vault_ids: vec![HOME.into()],
    };
    second.request(travel).await.unwrap();
    assert!(!second.disk.stored().await.contains("wiki"));
    // It goes on, but does not hear about the new policy yet.
    stall(&first, "/travel-mode");
    first.server.change(|_| {});
    first.settle().await;
    assert!(!first.disk.stored().await.contains("wiki"));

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
    stall(&first, "/sync/changes");
    first.server.state().on_the_way = Some("/items/mail/authority".into());
    // Both tabs know version 1. Version 2 is on its way to the second one.
    second.accept(second.edit("mail", "Version 2")).await;
    second.settle().await;
    // Then version 3 is on its way to the first one, together with the news about both.
    first.server.edit_item("mail", &login("Version 3"));
    go_on(&first).await;
    first.server.state().on_the_way = None;

    // Both arrive in this order, before either tab asks for news again.
    stall(&first, "/sync/changes");
    first.server.let_arrive();
    first.settle().await;
    first.server.let_arrive();
    first.settle().await;
    go_on(&first).await;
    first.wait_a_while().await;
    second.recheck().await;

    for tab in [&first, &second] {
        assert_eq!(tab.titles()[0].0, "Version 3");
    }
}

/// This tab asks for the Item after its own change. Before the answer is here, somebody deletes the
/// Item, and another tab has stored that already.
#[tokio::test]
async fn an_item_that_was_deleted_for_good_does_not_come_back_with_an_older_answer() {
    let device = device().await;
    device.server.state().on_the_way = Some("/items/mail/authority".into());
    device.accept(favorite("mail")).await;
    device.settle().await;
    let deleted = device.server.change(|state| {
        state.on_the_way = None;
        state.items.retain(|item| item.id != "mail");
        state.event("item_permanently_deleted", "item", "mail", Some(HOME));
        state.last_event()
    });
    store_in_another_tab(&device, |state| {
        state.items.remove("mail");
        let id = deleted.clone();
        state.cursor = crate::replica::SyncCursor::CapturedValue { id };
    })
    .await;

    device.server.let_arrive();
    device.settle().await;
    device.wait_a_while().await;

    assert!(!device.has_pending_work());
    assert!(device.item("mail").is_none());
}

/// The same with an answer about a file.
#[tokio::test]
async fn an_answer_about_a_file_does_not_bring_its_item_back() {
    let server = server();
    server.add_file("mail");
    let device = TestRuntime::start(&server).await;
    device.server.state().on_the_way = Some("/items/mail/attachments".into());
    let rename = RuntimeRequest::RenameAttachment {
        account_id: account(),
        attachment_id: "file".into(),
        name: "renamed.txt".into(),
        vault_id: None,
    };
    let rename = in_background(&device, rename);
    device.settle().await;
    device.server.change(|state| {
        state.on_the_way = None;
        state.items.retain(|item| item.id != "mail");
        state.event("item_permanently_deleted", "item", "mail", Some(HOME));
    });
    device.settle().await;
    assert!(device.item("mail").is_none());

    device.server.let_arrive();
    let _ = rename.await.unwrap();
    device.wait_a_while().await;

    assert!(device.item("mail").is_none());
}

/// Somebody else changes the files of the Item while an answer about one of them is on its way.
#[tokio::test]
async fn a_late_answer_about_a_file_does_not_undo_what_happened_since() {
    type Change = fn(&mut ServerState);
    let adds: Change = |state| {
        let mut other = state.items[0].attachments[0].clone();
        other.id = "of-somebody-else".into();
        state.items[0].attachments.push(other);
    };
    let removes: Change = |state| state.items[0].attachments.clear();
    // Also what does not open here.
    let stored = |device: &TestRuntime| {
        let state = device.runtime.replica.snapshot(&account()).unwrap();
        state.item("mail").unwrap().attachments.len()
    };
    for (change, files) in [(adds, 2), (removes, 0)] {
        let server = server();
        server.add_file("mail");
        let device = TestRuntime::start(&server).await;
        server.state().on_the_way = Some("/items/mail/attachments".into());
        let rename = RuntimeRequest::RenameAttachment {
            account_id: account(),
            attachment_id: "file".into(),
            name: "renamed.txt".into(),
            vault_id: None,
        };
        let rename = in_background(&device, rename);
        device.settle().await;
        server.change(|state| {
            state.on_the_way = None;
            change(state);
            state.event("item_updated", "item", "mail", Some(HOME));
        });
        device.settle().await;
        assert_eq!(stored(&device), files);

        server.let_arrive();
        rename.await.unwrap().unwrap();
        device.wait_a_while().await;

        assert_eq!(stored(&device), files);
    }
}

/// Both tabs wait for a refresh, and the other one is through first. It does not know what this one
/// has just sent.
#[tokio::test]
async fn an_import_ends_also_when_another_tab_did_the_refresh() {
    let (first, second) = two_tabs().await;
    first.disk.has_no_turns.store(true, Ordering::SeqCst);
    stall(&first, "/travel-mode");
    second
        .runtime
        .require_authority_refresh(&account())
        .await
        .unwrap();
    second.settle().await;
    let work = first.accept(import(HOME, &["One", "Two"])).await;
    first.settle().await;
    assert_eq!(first.server.state().effects.len(), 1);

    // The other tab stores what it fetched before the Import, and then it is closed.
    first.server.state().on_the_way = Some("/sync/changes".into());
    go_on(&first).await;
    first.server.let_arrive();
    first.settle().await;
    drop(second);
    first.server.state().on_the_way = None;
    first.server.let_arrive();
    first.deliver().await;

    assert!(applied(&first, &work));
    assert_eq!(first.items().len(), 4);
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

fn new_vault() -> RuntimeRequest {
    RuntimeRequest::CreateVault {
        account_id: account(),
        name: "Travel".into(),
        vault_type: crate::CreateVaultType::Personal,
        icon: "globe".into(),
        short_form: None,
        color: None,
    }
}

async fn make_vault(device: &TestRuntime) -> String {
    match device.request(new_vault()).await.unwrap() {
        RuntimeResponse::VaultCreationAccepted { vault_id, .. } => vault_id,
        other => panic!("expected a new Vault, got {other:?}"),
    }
}

/// Everything about it was made on this Device, so nobody creates it a second time.
#[tokio::test]
async fn a_vault_that_was_made_offline_is_there_and_takes_items_at_once() {
    let device = device().await;
    device.server.state().offline = true;
    let vault_id = make_vault(&device).await;
    let shown = device.shown_vault(&vault_id);
    assert!(shown.is_waiting && shown.unconfirmed_key_id.is_none());
    assert!(!device.shown_vault(HOME).is_waiting);
    let ticket = device.accept(create(&vault_id, "Ticket")).await;
    let imported = device.accept(import(&vault_id, &["One", "Two"])).await;
    let moved = device.accept(move_item("mail", &vault_id)).await;
    let waits = ("Ticket".to_owned(), ItemProjectionStatus::Pending);
    assert!(device.titles().contains(&waits));

    // It is still there after a night, and a refresh that does not know it takes nothing away.
    device.lock().await;
    device.enter_password(PASSWORD).await.unwrap();
    assert!(device.shown_vault(&vault_id).is_waiting);
    assert!(device.titles().contains(&waits));
    device.server.state().offline = false;
    stall(&device, &format!("/vaults/{vault_id}"));
    device.server.add_item(HOME, "new", &login("New"));
    device.wait_a_while().await;
    assert!(device.shown_vault(&vault_id).is_waiting);
    assert!(device.titles().contains(&waits));

    go_on(&device).await;
    device.deliver().await;
    assert!(!device.shown_vault(&vault_id).is_waiting);
    for work in [&ticket, &imported, &moved] {
        assert!(applied(&device, work));
    }
    let there = device.server.contents();
    assert!(there[&ticket.item_ids[0]].contains("Ticket"));
    assert!(device
        .items()
        .iter()
        .all(|item| item.status == ItemProjectionStatus::Authoritative));
}

/// What somebody has put into it is not lost with it.
#[tokio::test]
async fn a_vault_that_the_server_refuses_goes_and_its_items_can_be_saved_elsewhere() {
    let device = device().await;
    device.server.state().offline = true;
    let vault_id = make_vault(&device).await;
    device.accept(create(&vault_id, "Ticket")).await;
    device.server.state().refuses_new_vaults = true;
    device.server.state().offline = false;
    device.deliver().await;

    assert!(!device.vault_ids().contains(&vault_id));
    let unsaved = device.unsaved();
    assert_eq!(unsaved.len(), 2, "the Vault and the Item: {unsaved:?}");
    let is_ticket = |change: &&crate::UnsavedChange| change.has_content;
    let ticket = unsaved.iter().find(is_ticket).unwrap();
    assert_eq!(ticket.items[0].title.as_deref(), Some("Ticket"));
    let save = RuntimeRequest::SaveUnsavedChange {
        account_id: account(),
        operation_id: ticket.operation_id.clone(),
        vault_id: HOME.into(),
    };
    device.accept(save).await;
    device.deliver().await;
    let titles: Vec<_> = device.titles().into_iter().map(|it| it.0).collect();
    assert_eq!(titles, ["Mail", "Ticket", "Wiki"]);
}

/// Its key is wrapped for the master unlock key, and that is another one now. What is in it opens with the copy
/// for the own key pair, whatever becomes of the Vault.
#[tokio::test]
async fn a_new_vault_and_what_is_in_it_survive_a_new_master_password() {
    const NEW_PASSWORD: &str = "another master password";
    for is_refused in [false, true] {
        let device = device().await;
        device.server.state().offline = true;
        let vault_id = make_vault(&device).await;
        let ticket = device.accept(create(&vault_id, "Ticket")).await;
        device.accept(import(&vault_id, &["One", "Two"])).await;
        device.accept(move_item("mail", &vault_id)).await;
        // This one has left it again.
        let map = device.accept(create(&vault_id, "Map")).await;
        let mut to_home = device.edit(&map.item_ids[0], "City map");
        if let RuntimeRequest::UpdateItem {
            target_vault_id, ..
        } = &mut to_home
        {
            *target_vault_id = Some(HOME.into());
        }
        device.accept(to_home).await;
        device.lock().await;
        {
            let mut server = device.server.state();
            server.change_password(NEW_PASSWORD);
            server.refuses_new_vaults = is_refused;
            server.offline = false;
        }

        device.enter_password(NEW_PASSWORD).await.unwrap();
        device.wait_a_while().await;

        let there = device.server.contents();
        if !is_refused {
            assert!(device.unsaved().is_empty());
            assert!(!device.shown_vault(&vault_id).is_waiting);
            assert!(there[&ticket.item_ids[0]].contains("Ticket"));
            assert!(there[&map.item_ids[0]].contains("City map"));
            let titles: Vec<_> = device.titles().into_iter().map(|it| it.0).collect();
            assert_eq!(titles, ["City map", "Mail", "One", "Ticket", "Two", "Wiki"]);
            continue;
        }
        let unsaved = device.unsaved();
        let written = unsaved.iter().filter(|change| change.has_content);
        let titles = written.clone().flat_map(|change| &change.items);
        let titles: Vec<_> = titles.map(|item| item.title.as_deref().unwrap()).collect();
        assert_eq!(titles, ["Ticket", "One", "Two", "City map"]);
        for change in written {
            let save = RuntimeRequest::SaveUnsavedChange {
                account_id: account(),
                operation_id: change.operation_id.clone(),
                vault_id: HOME.into(),
            };
            device.accept(save).await;
        }
        device.deliver().await;
        let titles: Vec<_> = device.titles().into_iter().map(|it| it.0).collect();
        assert_eq!(titles, ["City map", "Mail", "One", "Ticket", "Two", "Wiki"]);
        assert_eq!(device.server.contents().len(), 6);
    }
}

#[tokio::test]
async fn a_new_vault_can_be_used_as_soon_as_its_creation_is_confirmed() {
    let device = device().await;
    let request = RuntimeRequest::CreateVault {
        account_id: account(),
        name: "Travel".into(),
        vault_type: crate::CreateVaultType::Personal,
        icon: "globe".into(),
        short_form: None,
        color: None,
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
    // The refresh with everything else still hangs.
    assert_eq!(
        device.resolution(&operation_id),
        OperationResolution::Applied
    );
    let import = device.accept(import(&vault_id, &["One", "Two"])).await;
    go_on(&device).await;
    device.deliver().await;
    assert!(applied(&device, &import));
    assert_eq!(device.items().len(), 4);
}

/// The Server says only that the Vault has changed.
#[tokio::test]
async fn what_somebody_imports_arrives_on_their_other_devices() {
    let one = device().await;
    let other = TestRuntime::start(&one.server).await;
    one.accept(import(HOME, &["One", "Two"])).await;
    one.deliver().await;
    other.wait_a_while().await;

    for device in [&one, &other] {
        assert_eq!(device.items().len(), 4);
    }
}

/// After a holiday. One request for each changed Item would take minutes.
#[tokio::test]
async fn many_changes_arrive_together_and_none_is_missing() {
    let device = device().await;
    let names: Vec<_> = (0..60).map(|number| format!("item-{number}")).collect();
    for name in &names {
        device.server.add_item(HOME, name, &login(name));
    }
    device.wait_a_while().await;
    assert_eq!(device.items().len(), 62);

    device.server.state().offline = true;
    device.accept(device.edit("mail", "Written here")).await;
    for name in &names {
        device.server.edit_item(name, &login("Changed"));
        device.server.edit_item(name, &login("Changed again"));
    }
    device.server.change(|state| {
        state.items.retain(|item| item.id != names[0]);
        state.event("item_permanently_deleted", "item", &names[0], Some(HOME));
        let moved = state.items.iter_mut().find(|item| item.id == names[1]);
        let moved = moved.unwrap();
        (moved.vault_id, moved.version) = (WORK.into(), moved.version + 1);
        moved.encryption_version = moved.version;
        seal_item(
            moved,
            &login("Moved"),
            &crate::test_fixtures::TEST_VAULT_KEY,
        );
        state.event("item_moved", "item", &names[1], Some(WORK));
        state.offline = false;
    });
    let before = device.server.state().received.len();
    device.wait_a_while().await;

    let state = device.server.state();
    let single = state.received[before..].iter();
    let single = single.filter(|it| it.method == "GET" && it.path.starts_with("/api/v1/items/"));
    assert!(single.count() < 10);
    drop(state);
    assert_eq!(device.items().len(), 61);
    assert!(device.item(&names[0]).is_none());
    assert_eq!(device.item(&names[1]).unwrap().vault_id, WORK);
    for name in &names[2..] {
        assert_eq!(title(&device.item(name).unwrap().data), "Changed again");
    }
    let mine = device.item("mail").unwrap();
    assert_eq!(title(&mine.data), "Written here");
    assert_eq!(mine.status, ItemProjectionStatus::Authoritative);
    assert!(device.server.contents()["mail"].contains("Written here"));
}

/// Whoever shows how far an Import is does not have to wait for the refresh behind it.
#[tokio::test]
async fn an_import_says_what_the_server_has_before_the_refresh_brings_it() {
    let device = device().await;
    device.server.state().offline = true;
    let first = device.accept(import(HOME, &["One", "Two"])).await;
    let second = device.accept(import(HOME, &["Three"])).await;
    let known = |work: &Accepted| {
        let operations = device.operations().into_iter();
        let mut known = operations.filter(|it| it.operation_id == work.operation_id);
        let known = known.next().unwrap();
        (known.resolution, known.imported_count)
    };
    assert_eq!(known(&first), (OperationResolution::Pending, None));

    stall(&device, "/sync/bootstrap");
    device.server.state().offline = false;
    device
        .request(RuntimeRequest::NetworkReturned)
        .await
        .unwrap();
    device.settle().await;
    assert_eq!(known(&first), (OperationResolution::Pending, Some(2)));
    assert_eq!(known(&second), (OperationResolution::Pending, Some(1)));

    go_on(&device).await;
    device.settle().await;
    assert_eq!(known(&first), (OperationResolution::Applied, Some(2)));
    assert_eq!(known(&second), (OperationResolution::Applied, Some(1)));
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
            icon: crate::VaultTextPatch::Unchanged,
            short_form: crate::VaultTextPatch::Unchanged,
            color: None,
        };
        device.request(rename).await.unwrap();
    }
    device.server.state().offline = false;
    device.deliver().await;

    assert_eq!(device.server.state().vaults[0].name, "Third");
    assert_eq!(device.server.state().effects.len(), 3);
}

/// The Move gets no answer at first. Deleting the Vault that the Item leaves must not overtake it.
#[tokio::test]
async fn an_item_that_moves_out_of_a_vault_survives_the_deletion_of_that_vault() {
    let device = device().await;
    device.server.state().strange = Some(("/moves".into(), problem(500, "INTERNAL_ERROR")));
    device.accept(move_item("mail", WORK)).await;
    let delete = RuntimeRequest::DeleteVault {
        account_id: account(),
        vault_id: HOME.into(),
        items: 9,
        trashed: 9,
    };
    device.request(delete).await.unwrap();
    device.settle().await;
    assert!(device.server.state().effects.is_empty());

    device.server.state().strange = None;
    device.deliver().await;

    assert_eq!(device.server.state().effects.len(), 2);
    assert!(stored(&device, "mail").contains("Mail"));
    assert_eq!(device.item("mail").unwrap().vault_id, WORK);
}

// ------------------------------------------------------------------ several changes of one Item

/// What the Server has for this Item now.
fn stored(device: &TestRuntime, item_id: &str) -> String {
    device.server.contents()[item_id].clone()
}

#[tokio::test]
async fn an_item_that_was_never_confirmed_can_be_edited_again_and_again() {
    let device = device().await;
    device.server.state().offline = true;
    let created = device.accept(create(HOME, "First")).await;
    let item_id = &created.item_ids[0];
    let mut work = vec![created.clone()];
    for title in ["Second", "Third"] {
        work.push(device.accept(device.edit(item_id, title)).await);
    }
    work.push(device.accept(favorite(item_id)).await);
    work.push(device.accept(move_item(item_id, WORK)).await);
    work.push(device.accept(device.edit(item_id, "Fourth")).await);
    let shown = device.item(item_id).unwrap();
    assert_eq!(title(&shown.data), "Fourth");
    assert_eq!((shown.vault_id.as_str(), shown.favorite), (WORK, true));
    assert_eq!(shown.status, ItemProjectionStatus::Pending);

    // It is the same after a restart.
    let device = device.crash_and_restart().await;
    device.unlock().await;
    work.push(device.accept(device.edit(item_id, "Fifth")).await);
    device.server.state().offline = false;
    device.deliver().await;

    assert!(work.iter().all(|work| applied(&device, work)));
    let sent: Vec<_> = work.iter().map(|work| work.operation_id.clone()).collect();
    assert_eq!(
        device.server.state().effects,
        sent,
        "one effect for each change, in order"
    );
    assert!(stored(&device, item_id).contains("Fifth"));
    let shown = device.item(item_id).unwrap();
    assert_eq!(shown.status, ItemProjectionStatus::Authoritative);
    assert_eq!((shown.vault_id.as_str(), shown.favorite), (WORK, true));
}

/// The first change is on its way, and nobody knows whether it arrived.
#[tokio::test]
async fn an_edit_during_a_lost_reply_has_its_own_effect() {
    let device = device().await;
    device.server.state().lose_replies = 1;
    let first = device.accept(device.edit("mail", "First")).await;
    device.settle().await;
    let second = device.accept(device.edit("mail", "Second")).await;
    device.deliver().await;

    let sent = [first.operation_id.clone(), second.operation_id.clone()];
    assert_eq!(device.server.state().effects, sent);
    assert!(stored(&device, "mail").contains("Second"));
}

/// Somebody who opened the form before the change was confirmed can still save it.
#[tokio::test]
async fn a_form_stays_valid_when_the_change_before_it_is_confirmed() {
    let device = device().await;
    device.server.state().offline = true;
    device.accept(device.edit("mail", "First")).await;
    let form = device.edit("mail", "Second");
    device.server.state().offline = false;
    device.deliver().await;

    let second = device.accept(form).await;
    device.deliver().await;
    assert!(applied(&device, &second));
}

#[tokio::test]
async fn passwords_that_were_replaced_offline_stay_in_the_history() {
    let device = device().await;
    device.server.state().offline = true;
    for password in ["second", "third"] {
        let RuntimeRequest::UpdateItem {
            account_id,
            item_id,
            guard,
            draft: crate::ItemDraft::Login(mut draft),
            ..
        } = device.edit("mail", "Mail")
        else {
            unreachable!("an edit of a Login");
        };
        draft.password = Some(password.into());
        let draft = crate::ItemDraft::Login(draft);
        let edit = RuntimeRequest::UpdateItem {
            account_id,
            item_id,
            guard,
            draft,
            removed_passkeys: Vec::new(),
            target_vault_id: None,
        };
        device.accept(edit).await;
    }
    device.server.state().offline = false;
    device.deliver().await;

    let content = stored(&device, "mail");
    let content: serde_json::Value = serde_json::from_str(&content).unwrap();
    let history = content["passwordHistory"].as_array().unwrap();
    let history: Vec<_> = history
        .iter()
        .map(|entry| entry["password"].as_str())
        .collect();
    assert_eq!(history, [Some("second"), Some("secret")]);
}

/// Two edits offline, and somebody else changed the Item. Nothing of theirs is overwritten, and what
/// this person wrote last is there once.
#[tokio::test]
async fn a_conflict_ends_every_later_change_of_the_item_and_keeps_the_last_content() {
    let device = device().await;
    device.server.state().offline = true;
    let first = device.accept(device.edit("mail", "Mine, first")).await;
    let second = device.accept(device.edit("mail", "Mine, second")).await;
    let third = device.accept(trash("mail")).await;
    device.server.edit_item("mail", &login("Theirs"));
    device.server.state().offline = false;
    device.wait_a_while().await;

    assert!(stored(&device, "mail").contains("Theirs"));
    assert!(device.server.state().effects.is_empty());
    assert_eq!(
        device
            .server
            .writes()
            .iter()
            .filter(|(id, _)| *id != first.operation_id)
            .count(),
        0
    );
    let conflict = spelled(RejectionCode::ItemVersionConflict);
    for work in [&first, &second, &third] {
        assert_eq!(refusal(&device, work), conflict);
    }
    let titles = device.titles();
    assert!(titles.contains(&("Theirs".into(), ItemProjectionStatus::Authoritative)));
    assert_eq!(titles.len(), 2);
    let own = device.item("mail").unwrap().own_version.unwrap();
    assert_eq!(title(&own.data), "Mine, second");
}

#[tokio::test]
async fn several_edits_survive_a_new_vault_key() {
    let device = device().await;
    device.server.state().offline = true;
    let first = device.accept(device.edit("mail", "First")).await;
    let second = device.accept(device.edit("mail", "Second")).await;
    let third = device.accept(favorite("mail")).await;
    device.server.replace_key(HOME, NEW_KEY);
    device.server.state().offline = false;
    device.deliver().await;

    assert!([&first, &second, &third]
        .iter()
        .all(|work| applied(&device, work)));
    assert_eq!(device.server.state().effects.len(), 3);
    assert!(stored(&device, "mail").contains("Second"));
    assert!(device.item("mail").unwrap().favorite);
}

/// My first change expects version 2. Somebody else's version 2 wins, and my form is still open. The
/// number is the same, the content is not.
#[tokio::test]
async fn a_form_does_not_overwrite_what_somebody_else_saved_meanwhile() {
    let device = device().await;
    device.server.state().offline = true;
    device.accept(device.edit("mail", "Mine, first")).await;
    let form = device.edit("mail", "Mine, second");
    device.server.edit_item("mail", &login("Theirs"));
    device.server.state().offline = false;
    device.wait_a_while().await;

    let answer = device.request(form).await.unwrap();
    let RuntimeResponse::ItemEditNotSaved { rejection_code, .. } = answer else {
        panic!("expected an edit that was not saved, got {answer:?}");
    };
    assert_eq!(rejection_code, "item_version_conflict");
    device.wait_a_while().await;

    assert!(stored(&device, "mail").contains("Theirs"));
    let titles = device.titles();
    assert!(titles.contains(&("Theirs".into(), ItemProjectionStatus::Authoritative)));
    let own = device.item("mail").unwrap().own_version.unwrap();
    assert_eq!(title(&own.data), "Mine, second");
}

/// The form is about an Item that is gone when the person saves it.
#[tokio::test]
async fn what_was_typed_for_an_item_that_is_gone_is_not_lost() {
    let device = device().await;
    let form = device.edit("mail", "Mine");
    device.server.change(|state| {
        state.items.retain(|item| item.id != "mail");
        state.event("item_permanently_deleted", "item", "mail", Some(HOME));
    });
    device.settle().await;
    assert!(device.item("mail").is_none());

    device.request(form).await.unwrap();

    let unsaved = device.unsaved();
    assert_eq!(unsaved.len(), 1);
    assert_eq!(unsaved[0].rejection_code, "item_not_found");
    let saved = save_as_new(&device, &unsaved[0].operation_id, WORK).await;
    device.deliver().await;
    assert!(stored(&device, &saved.item_ids[0]).contains("Mine"));
}

/// Neither changes what the Item says.
#[tokio::test]
async fn a_form_stays_valid_when_the_vault_gets_a_new_key_or_somebody_marks_the_item() {
    let device = device().await;
    let form = device.edit("mail", "Mine");
    device.server.change(|state| {
        let mail = state.items.iter_mut().find(|item| item.id == "mail");
        let mail = mail.unwrap();
        (mail.version, mail.favorite) = (mail.version + 1, true);
        state.event("item_updated", "item", "mail", Some(HOME));
    });
    device.server.replace_key(HOME, NEW_KEY);
    device.wait_a_while().await;

    let edit = device.accept(form).await;
    device.deliver().await;
    assert!(applied(&device, &edit));

    assert!(stored(&device, "mail").contains("Mine"));
    assert!(device.item("mail").unwrap().favorite);
}

#[tokio::test]
async fn an_item_can_be_edited_while_a_file_is_added_to_it() {
    let device = device().await;
    let transfer = Arc::new(tokio::sync::Semaphore::new(0));
    let storage = Objects::waiting(&transfer);
    device.runtime.install_object_storage(Arc::new(storage));
    let runtime = device.runtime.clone();
    let content = b"what the file says";
    let upload = tokio::spawn(async move {
        let (request, cancellation) = (upload("mail", content), RequestCancellation::new());
        runtime
            .answer(request, chosen(content), cancellation, |outcome| outcome)
            .await
    });
    device.settle().await;
    let edit = device.accept(device.edit("mail", "Edited meanwhile")).await;
    device.deliver().await;
    assert!(!upload.is_finished());
    transfer.add_permits(1);
    upload.await.unwrap().unwrap();
    device.settle().await;

    assert!(applied(&device, &edit));
    let mail = device.item("mail").unwrap();
    assert_eq!(title(&mail.data), "Edited meanwhile");
    assert_eq!(mail.attachments.len(), 1);
}

// ------------------------------------------------------------------ what could not be saved

async fn save_as_new(device: &TestRuntime, operation_id: &str, vault_id: &str) -> Accepted {
    let save = RuntimeRequest::SaveUnsavedChange {
        account_id: account(),
        operation_id: operation_id.into(),
        vault_id: vault_id.into(),
    };
    device.accept(save).await
}

#[tokio::test]
async fn a_change_that_could_not_be_saved_becomes_a_new_item() {
    let device = device().await;
    device.server.state().offline = true;
    let work = device.accept(device.edit("mail", "Mine")).await;
    device.server.edit_item("mail", &login("Theirs"));
    device.server.state().offline = false;
    device.wait_a_while().await;
    let change = device.unsaved().remove(0);
    assert_eq!(change.operation_id, work.operation_id);
    assert_eq!(change.rejection_code, "item_version_conflict");
    assert!(change.has_content && change.is_question);

    let saved = save_as_new(&device, &change.operation_id, WORK).await;
    device.deliver().await;

    assert!(applied(&device, &saved));
    assert!(stored(&device, &saved.item_ids[0]).contains("Mine"));
    assert!(stored(&device, "mail").contains("Theirs"));
    assert!(device.unsaved().is_empty());
    let confirmed = ItemProjectionStatus::Authoritative;
    assert!(device
        .titles()
        .iter()
        .all(|(_, status)| *status == confirmed));
}

#[tokio::test]
async fn an_import_that_could_not_be_saved_goes_into_another_vault() {
    let device = device().await;
    device.server.state().offline = true;
    let work = device.accept(import(HOME, &["One", "Two"])).await;
    device.server.revoke_access(HOME);
    device.server.state().offline = false;
    device.wait_a_while().await;
    assert_eq!(
        refusal(&device, &work),
        spelled(RejectionCode::VaultAccessDenied)
    );

    let saved = save_as_new(&device, &work.operation_id, WORK).await;
    device.deliver().await;

    assert_eq!(saved.item_ids.len(), 2);
    assert_eq!(device.server.contents().len(), 3);
    assert!(device.unsaved().is_empty());
}

/// Its Items are entries of their own in the list. A decision at one of them is about all.
#[tokio::test]
async fn an_item_of_a_refused_import_says_how_many_belong_to_it() {
    let device = device().await;
    let path = format!("/vaults/{HOME}/item-imports");
    device.server.state().strange = Some((path, problem(400, "BAD_REQUEST")));
    device.accept(import(HOME, &["One", "Two", "Three"])).await;
    device.settle().await;
    let in_home = format!("/vaults/{HOME}/items/");
    device.server.state().strange = Some((in_home, problem(400, "BAD_REQUEST")));
    device.accept(create(HOME, "Alone")).await;
    device.settle().await;

    let count = |wanted: &str| {
        let entry = device.items().into_iter();
        let mut entry = entry.filter(|item| title(&item.data) == wanted);
        entry.next().unwrap().unsaved.unwrap().item_count
    };
    assert_eq!([count("One"), count("Two"), count("Three")], [3; 3]);
    assert_eq!(count("Alone"), 1);
}

/// Saving it once more does not bring it back, whatever happens in between.
#[tokio::test]
async fn an_unsaved_change_is_saved_once() {
    let device = device().await;
    let in_home = format!("/vaults/{HOME}/items/");
    device.server.state().strange = Some((in_home, problem(400, "BAD_REQUEST")));
    let work = device.accept(create(HOME, "Mine")).await;
    device.settle().await;
    save_as_new(&device, &work.operation_id, WORK).await;

    let again = RuntimeRequest::SaveUnsavedChange {
        account_id: account(),
        operation_id: work.operation_id.clone(),
        vault_id: WORK.into(),
    };
    assert_eq!(
        device.request(again).await.unwrap_err().code,
        RuntimeErrorCode::AuthorityMissing
    );
    device.deliver().await;
    assert_eq!(device.server.state().effects.len(), 1);
}

/// The page still shows the entry when Travel mode hides its Vault.
#[tokio::test]
async fn a_change_in_a_hidden_vault_cannot_be_discarded() {
    let device = device().await;
    let in_work = format!("/vaults/{WORK}/items/");
    device.server.state().strange = Some((in_work, problem(400, "BAD_REQUEST")));
    let work = device.accept(create(WORK, "Mine")).await;
    device.settle().await;
    device.server.hide_vaults(&[WORK]);
    device.settle().await;

    let discard = RuntimeRequest::DismissUnsavedChange {
        account_id: account(),
        operation_id: work.operation_id.clone(),
    };
    let answer = device.request(discard).await.unwrap_err();
    assert_eq!(answer.code, RuntimeErrorCode::AuthorityMissing);

    device.server.hide_vaults(&[]);
    device.settle().await;
    assert_eq!(device.unsaved()[0].operation_id, work.operation_id);
}

/// Nothing tells the Device that the Server is there again. Only its own next look does.
#[tokio::test]
async fn after_an_outage_everything_is_here_within_a_minute_and_a_half() {
    for minutes in [2, 10, 30] {
        let device = device().await;
        device.server.state().offline = true;
        for _ in 0..minutes * 2 {
            device.use_the_page().await;
            device.advance(30_000).await;
        }
        device.server.edit_item("mail", &login("Mail, changed"));
        device.server.change(|state| state.offline = false);
        let mut seconds = 0;
        while device.titles()[0].0 != "Mail, changed" {
            device.use_the_page().await;
            device.advance(1_000).await;
            seconds += 1;
            assert!(seconds <= 90, "after {minutes} minutes");
        }
    }
}

// ------------------------------------------------------------------ how much is fetched

/// How often this Device asked for a page of the Items, and for the Vaults.
fn pages(device: &TestRuntime, phase: &str) -> usize {
    let phase = format!("phase={phase}");
    let state = device.server.state();
    let received = state.received.iter();
    received.filter(|it| it.query.contains(&phase)).count()
}

#[tokio::test]
async fn a_change_of_a_vault_that_leaves_its_items_alone_fetches_only_the_vaults() {
    let device = device().await;
    let before = pages(&device, "items");
    device
        .server
        .change(|state| state.rename_vault(WORK, "Renamed elsewhere"));
    device.settle().await;
    device.server.add_member(HOME, "user-kim", "Kim");
    device.settle().await;
    let rename = RuntimeRequest::UpdateVault {
        account_id: account(),
        vault_id: HOME.into(),
        name: Some("Renamed here".into()),
        icon: Default::default(),
        short_form: Default::default(),
        color: None,
    };
    let work = in_background(&device, rename).await.unwrap().unwrap();
    device.deliver().await;

    let names: Vec<_> = device.vaults().into_iter().map(|it| it.name).collect();
    assert_eq!(names, ["Renamed here", "Renamed elsewhere"], "{work:?}");
    assert_eq!(device.members(HOME), ["User One", "Kim"]);
    assert_eq!(pages(&device, "items"), before);
    assert!(!device.has_pending_work());

    // Another key or another Vault comes with other Items.
    device.server.replace_key(WORK, NEW_KEY);
    device.settle().await;
    assert_eq!(pages(&device, "items"), before + 1);
    device.server.add_vault("new", Holds::AsOwner);
    device.settle().await;
    assert_eq!(pages(&device, "items"), before + 2);
}

#[tokio::test]
async fn a_refresh_that_broke_off_goes_on_where_it_was() {
    let server = server();
    for number in 0..8 {
        server.add_item(HOME, &format!("item-{number}"), &login("One of many"));
    }
    server.state().page_size = 1;
    let device = TestRuntime::start(&server).await;
    let before = pages(&device, "items");
    assert_eq!(before, 10);
    server.state().on_the_way = Some("/sync/bootstrap".into());
    server.add_vault("new", Holds::AsOwner);
    device.settle().await;
    // Three pages of Vaults and four of Items arrive, and then the line breaks.
    for _ in 0..3 + 7 {
        server.let_arrive();
        device.settle().await;
    }
    server.state().offline = true;
    server.state().on_the_way = None;
    server.let_arrive();
    device.settle().await;
    let read = pages(&device, "items") - before;
    assert!((5..10).contains(&read), "{read}");

    server.state().offline = false;
    device
        .request(RuntimeRequest::NetworkReturned)
        .await
        .unwrap();
    device.wait_a_while().await;

    assert_eq!(device.vault_ids().len(), 3);
    assert_eq!(device.items().len(), 10);
    let again = pages(&device, "items") - before - read;
    assert!(again <= 10 - read + 2, "{again} more after {read}");
}

/// What the Server was asked for since then: pages of Items, single Items, and changes that were sent.
fn asked(device: &TestRuntime, since: usize) -> (usize, usize, usize) {
    let state = device.server.state();
    let received = &state.received[since..];
    let count = |is_it: &dyn Fn(&Received) -> bool| received.iter().filter(|it| is_it(it)).count();
    (
        count(&|it| it.query.contains("phase=items")),
        count(&|it| it.path.ends_with("/authority")),
        count(&|it| it.header("idempotency-key").is_some()),
    )
}

/// It counts requests and rows and never the time, so it says the same on every computer.
#[tokio::test]
async fn a_large_account_costs_no_more_than_it_has_to() {
    const ITEMS: usize = 1_000;
    let server = server();
    for number in 2..ITEMS {
        server.add_item(HOME, &format!("item-{number}"), &login("One of many"));
    }
    let device = TestRuntime::start(&server).await;
    let begin = || device.server.state().received.len();
    assert_eq!(asked(&device, 0), (2, 0, 0), "500 Items are one page");

    // One edit here, and one somewhere else.
    let since = begin();
    device.accept(device.edit("mail", "Mail, second")).await;
    device.settle().await;
    let (pages, items, sent) = asked(&device, since);
    assert_eq!((pages, sent), (0, 1));
    assert!(items <= 2, "{items}");
    let since = begin();
    device.server.edit_item("mail", &login("Mail, third"));
    device.settle().await;
    assert_eq!(asked(&device, since), (0, 1, 0));

    // A Vault with another name.
    let since = begin();
    device
        .server
        .change(|state| state.rename_vault(HOME, "Another name"));
    device.settle().await;
    assert_eq!(asked(&device, since), (0, 0, 0));

    // An Import of five batches that are handed over together.
    let titles: Vec<_> = (0..200).map(|number| format!("New {number}")).collect();
    let titles: Vec<_> = titles.iter().map(String::as_str).collect();
    device.server.state().offline = true;
    for _ in 0..5 {
        device.accept(import(HOME, &titles)).await;
    }
    device.settle().await;
    device.server.state().offline = false;
    let since = begin();
    let refreshes = device.server.state().refreshes;
    device
        .request(RuntimeRequest::NetworkReturned)
        .await
        .unwrap();
    device.settle().await;
    let (_, items, sent) = asked(&device, since);
    assert_eq!((items, sent), (0, 5));
    let refreshes = device.server.state().refreshes - refreshes;
    assert!(refreshes <= 2, "{refreshes}");
    assert_eq!(device.items().len(), ITEMS + 1_000);
    assert!(!device.has_pending_work());
}

// ------------------------------------------------------------------ changes that arrive while locked

/// A locked Device cannot store the new content, because nothing here can prove that it opens. Until it
/// can, the person sees what they saved, also without a network.
#[tokio::test]
async fn what_arrives_while_the_account_is_locked_stays_in_view() {
    let device = device().await;
    device.server.state().offline = true;
    let made = device.accept(create(HOME, "Made")).await;
    let edited = device.accept(device.edit("mail", "Mail, second")).await;
    device.settle().await;
    let again = device.accept(device.edit("mail", "Mail, third")).await;
    device.accept(favorite("wiki")).await;
    device.accept(trash("wiki")).await;
    device.settle().await;
    device.lock().await;

    device.server.state().offline = false;
    device.advance(60_000).await;
    device.advance(60_000).await;

    assert_eq!(device.server.state().effects.len(), 5);
    for work in [&made, &edited, &again] {
        assert!(applied(&device, work));
    }
    assert_eq!(device.status().unsent_changes, 0);

    device.server.state().offline = true;
    let device = device.crash_and_restart().await;
    device.unlock().await;
    let titles = |device: &TestRuntime| -> Vec<_> {
        let titles = device.titles().into_iter();
        titles.map(|(title, _)| title).collect()
    };
    assert_eq!(titles(&device), ["Made", "Mail, third", "Wiki"]);
    let wiki = device.item("wiki").unwrap();
    assert!(wiki.favorite && wiki.deleted_at.is_some());

    // The next change builds on what is shown.
    device.accept(device.edit("mail", "Mail, fourth")).await;
    device.server.state().offline = false;
    device
        .request(RuntimeRequest::NetworkReturned)
        .await
        .unwrap();
    device.wait_a_while().await;

    assert_eq!(titles(&device), ["Made", "Mail, fourth", "Wiki"]);
    let is_known = |(_, status): &(String, ItemProjectionStatus)| {
        *status == ItemProjectionStatus::Authoritative
    };
    assert!(device.titles().iter().all(is_known));
    assert_eq!(device.server.state().effects.len(), 6);
    assert!(device.unsaved().is_empty());
}

#[tokio::test]
async fn a_week_away_with_lost_replies_catches_up_each_accepted_change_once() {
    let server = server();
    server.state().session_ms = 30 * 24 * HOUR;
    let device = TestRuntime::on_a_phone(&server).await;
    server.state().offline = true;
    let mut changes = Vec::new();
    for day in 1..=7 {
        changes.push(device.accept(create(HOME, &format!("Day {day}"))).await);
        device.settle().await;
        device.advance(24 * HOUR).await;
        if device.status().access == AccountAccessState::Locked {
            device.unlock().await;
        }
    }
    assert_eq!(device.status().unsent_changes, 7);
    assert!(device
        .status()
        .offline
        .and_then(|status| status.complete_at)
        .is_some());
    server.change(|state| {
        state.offline = false;
        state.lose_replies = 2;
    });
    device
        .request(RuntimeRequest::NetworkReturned)
        .await
        .unwrap();
    device.deliver().await;
    assert!(changes.iter().all(|change| applied(&device, change)));
    assert_eq!(server.state().effects.len(), changes.len());
    assert_eq!(device.items().len(), 9);
    assert_eq!(device.status().unsent_changes, 0);
    assert!(device.status().offline.is_none());
}
