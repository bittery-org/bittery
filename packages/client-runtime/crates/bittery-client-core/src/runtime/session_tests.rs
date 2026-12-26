//! What a Lock promises. When it returns, nothing of the Account is open any more, whatever was going
//! on at that moment, and nobody waited for the network.
use super::test_files::{chosen, Objects, Saved};
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::{
    server_contract::{ShareLinkAccessMode, TeamRole, VaultRole},
    AccountKeyKind, CredentialChange, ShareExpiration,
};
use std::time::Duration;

const HOME: &str = "vault-home";
const WORK: &str = "vault-work";
const TEN_MINUTES: u64 = 600_000;

/// Two Vaults of the person. `bank` has a file.
fn server() -> Arc<TestServer> {
    let server = TestServer::new();
    for (vault_id, item_id) in [(HOME, "bank"), (WORK, "wiki")] {
        server.add_vault(vault_id, Holds::AsOwner);
        server.add_item(vault_id, item_id, &login(item_id));
    }
    // Who could see the bank before.
    server.slip_in(HOME, "user-2");
    server.remove_member(HOME, "user-2");
    server.add_file("bank");
    server
}

async fn device() -> TestRuntime {
    let server = server();
    let device = TestRuntime::start(&server).await;
    let storage = Objects {
        steps: Some(server.steps.clone()),
        ..Objects::default()
    };
    device
        .runtime
        .install_object_storage(Arc::new(Arc::new(storage)));
    device
}

/// Everything that an unlock opened: the keys, the Items and what works with them.
type Opened = Weak<Session>;

fn opened(device: &TestRuntime) -> Opened {
    Arc::downgrade(&device.runtime.opened(&account()).unwrap())
}

async fn soon<T>(what: &str, future: impl std::future::Future<Output = T>) -> T {
    let limit = Duration::from_secs(20);
    let done = tokio::time::timeout(limit, future).await;
    done.unwrap_or_else(|_| panic!("{what} waits for something that never comes"))
}

fn lock() -> RuntimeRequest {
    RuntimeRequest::Lock {
        account_id: account(),
    }
}

fn sign_out() -> RuntimeRequest {
    RuntimeRequest::SignOut {
        account_id: account(),
    }
}

fn assert_closed(device: &TestRuntime, when: &str) {
    assert!(device.runtime.opened(&account()).is_none(), "{when}");
    assert_eq!(device.items().len(), 0, "{when}");
    let access = device.status().access;
    assert_ne!(access, AccountAccessState::Unlocked, "{when}");
}

/// Every request that waits for the Server.
fn online_requests() -> Vec<RuntimeRequest> {
    use RuntimeRequest as Request;
    let account_id = account();
    let account_id = || account_id.clone();
    let (item_id, vault_id) = ("bank".to_owned(), HOME.to_owned());
    let (team_id, user_id) = ("team-1".to_owned(), "user-2".to_owned());
    let current = crate::SecretString::from(PASSWORD);
    vec![
        members_page(),
        Request::HideFormerMember {
            account_id: account_id(),
            user_id: user_id.clone(),
        },
        Request::GiveAccess {
            account_id: account_id(),
            user_ids: vec![user_id.clone()],
            vaults: vec![crate::VaultAccess {
                vault_id: vault_id.clone(),
                role: VaultRole::Member,
            }],
        },
        Request::ReadKeyWords {
            account_id: account_id(),
            user_id: Some(user_id.clone()),
        },
        Request::RemoveVaultMember {
            account_id: account_id(),
            vault_id: vault_id.clone(),
            user_id: user_id.clone(),
        },
        Request::ReplaceVaultKey {
            account_id: account_id(),
            vault_id: vault_id.clone(),
            accepted_unreadable: 0,
        },
        Request::UnlockAccount {
            account_id: account_id(),
            team_id: team_id.clone(),
            user_id: user_id.clone(),
        },
        Request::RemoveTeamMember {
            account_id: account_id(),
            team_id: team_id.clone(),
            user_id,
            lock_account: false,
        },
        Request::LeaveTeam {
            account_id: account_id(),
            team_id: team_id.clone(),
        },
        Request::CreateTeamInvitation {
            account_id: account_id(),
            team_id,
            email: "somebody@example.test".into(),
            role: TeamRole::Member,
            vaults: Vec::new(),
        },
        Request::ReadTeamPage {
            account_id: account_id(),
        },
        Request::ReadCurrentUser {
            account_id: account_id(),
        },
        Request::ReadDeviceSessions {
            account_id: account_id(),
        },
        Request::CreateShare {
            account_id: account_id(),
            item_id: item_id.clone(),
            draft: crate::CreateShareDraft {
                access_mode: ShareLinkAccessMode::Anyone,
                expires_in: ShareExpiration::OneDay,
                is_one_time_use: true,
                allowed_email: None,
                show_sender_name: false,
                include_one_time_secret: false,
            },
        },
        Request::ListItemShareLinks {
            account_id: account_id(),
            item_id,
        },
        Request::RenameAttachment {
            account_id: account_id(),
            attachment_id: "file".into(),
            name: "renamed.txt".into(),
            vault_id: None,
        },
        Request::DeleteAttachment {
            account_id: account_id(),
            attachment_id: "file".into(),
            vault_id: None,
        },
        Request::DownloadAttachment {
            account_id: account_id(),
            attachment_id: "file".into(),
        },
        upload("bank", b"what the file says"),
        Request::EnableTravelMode {
            account_id: account_id(),
            staying_vault_ids: vec![vault_id],
        },
        Request::DisableTravelMode {
            account_id: account_id(),
            master_password: current.clone(),
        },
        Request::PrepareEmailChange {
            account_id: account_id(),
            current_master_password: current.clone(),
            new_email: "new@example.test".into(),
        },
        Request::ChangeCredentials {
            account_id: account_id(),
            current_master_password: current.clone(),
            change: CredentialChange::MasterPassword {
                new_master_password: "another password".into(),
            },
        },
        Request::DeleteAccount {
            account_id: account_id(),
            master_password: current,
            confirm_email: EMAIL.into(),
        },
    ]
}

#[tokio::test]
async fn nothing_stays_open_for_a_request_that_the_server_never_answers() {
    let device = device().await;
    for request in online_requests() {
        for ending in [lock(), sign_out()] {
            let label = crate::protocol::answers::type_of(&request);
            let saved = Saved::default();
            let file = match &request {
                RuntimeRequest::UploadAttachment { .. } => chosen(b"what the file says"),
                RuntimeRequest::DownloadAttachment { .. } => saved.target(),
                _ => None,
            };
            let opened = opened(&device);
            device.server.steps.stop_at_the_network();
            let hanging = device.begin(request.clone(), file);
            soon(&label, device.server.steps.reached()).await;

            soon(&label, device.request(ending)).await.unwrap();

            assert!(opened.upgrade().is_none(), "{label}");
            assert_closed(&device, &label);
            assert!(saved.is_discarded(), "{label}");
            let answer = soon(&label, hanging).await.unwrap();
            let code = answer.map_err(|error| error.code);
            assert_eq!(code, Err(RuntimeErrorCode::Cancelled), "{label}");
            device.server.steps.go_on();
            device.request(full_sign_in(PASSWORD)).await.unwrap();
            device.settle().await;
        }
    }
}

/// The Server has done nothing, so nobody has to look what became of it.
#[tokio::test]
async fn too_many_requests_say_when_it_works_again() {
    let device = device().await;
    let mut limited = problem(429, "RATE_LIMITED");
    let header = serde_json::json!({ "name": "Retry-After", "value": "5400" });
    limited["headers"].as_array_mut().unwrap().push(header);
    device.server.state().strange = Some(("/".into(), limited));
    for request in online_requests() {
        let label = crate::protocol::answers::type_of(&request);
        let file = match &request {
            RuntimeRequest::UploadAttachment { .. } => chosen(b"what the file says"),
            RuntimeRequest::DownloadAttachment { .. } => Saved::default().target(),
            _ => None,
        };
        let answer = soon(&label, device.request_with(request, file)).await;
        let Err(error) = answer else {
            panic!("{label}: {answer:?}")
        };
        assert_eq!(error.code, RuntimeErrorCode::RateLimited, "{label}");
        let problem = error.team_page_problem.expect(&label);
        assert_eq!(problem.retry_after_seconds, Some(5_400), "{label}");
    }
}

/// The first one waits for work that still has to notice. The second one must not be faster.
#[tokio::test]
async fn whoever_locks_or_signs_out_a_second_time_waits_as_well() {
    for ending in [lock, sign_out] {
        let device = device().await;
        let session = device.runtime.opened(&account()).unwrap();
        let mut first = device.begin(ending(), None);
        for _ in 0..20 {
            tokio::task::yield_now().await;
        }
        let mut second = device.begin(ending(), None);
        for _ in 0..200 {
            tokio::task::yield_now().await;
        }
        assert!(!first.is_finished());
        assert!(!second.is_finished(), "{:?}", ending());

        drop(session);
        for ended in [&mut first, &mut second] {
            soon("ending", ended).await.unwrap().unwrap();
        }
    }
}

/// Locks at every place where the request waits, one after the other. Whatever only needs this Device
/// goes on then, and the network never answers.
async fn end_at_every_step(
    device: &TestRuntime,
    begin: impl Fn() -> (RuntimeRequest, Option<RequestFile>),
    ending: impl Fn() -> RuntimeRequest,
    mut check: impl AsyncFnMut(usize, Result<RuntimeResponse, RuntimeError>),
) -> usize {
    for step in 0.. {
        let steps = &device.server.steps;
        let label = format!("step {step}");
        steps.stop_after(step);
        let (request, file) = begin();
        let mut running = device.begin(request, file);
        let answer = tokio::select! {
            biased;
            answer = &mut running => Some(answer.unwrap()),
            () = steps.reached() => None,
        };
        if let Some(answer) = answer {
            steps.go_on();
            answer.expect("without a Lock it works");
            return step;
        }
        let ending = device.begin(ending(), None);
        for _ in 0..20 {
            tokio::task::yield_now().await;
        }
        steps.go_on();

        soon(&label, ending).await.unwrap().unwrap();
        assert_closed(device, &label);
        let answer = soon(&label, running).await.unwrap();
        check(step, answer).await;
    }
    unreachable!("a request ends after some steps")
}

#[tokio::test]
async fn an_unlock_that_overlaps_a_lock_loses_at_every_moment() {
    let device = device().await;
    for ending in [lock, sign_out] {
        device.lock().await;
        let number = || device.runtime.lock_epoch(&account()).unwrap();
        let mut before = number();
        let steps = end_at_every_step(
            &device,
            || (quick_unlock(PASSWORD), None),
            ending,
            async |step, answer| {
                answer.expect_err("the Lock came later");
                assert!(number() > before, "step {step}: the other tabs hear of it");
                before = number();
                device.settle().await;
                assert_closed(&device, &format!("after step {step}"));
                let is_signed_out = device.status().access == AccountAccessState::SignedOut;
                assert_eq!(is_signed_out, ending() == sign_out(), "step {step}");
                if is_signed_out {
                    assert!(!device.has_unlock_material().await, "step {step}");
                    device.request(full_sign_in(PASSWORD)).await.unwrap();
                    device.lock().await;
                    before = number();
                }
            },
        )
        .await;
        assert!(steps > 12, "only {steps}");
        assert_eq!(device.status().access, AccountAccessState::Unlocked);
    }
}

#[tokio::test]
async fn a_full_sign_in_that_overlaps_a_lock_loses_at_every_moment() {
    let device = device().await;
    let steps = end_at_every_step(
        &device,
        || (full_sign_in(PASSWORD), None),
        lock,
        async |step, answer| {
            answer.expect_err("the Lock came later");
            device.settle().await;
            assert_closed(&device, &format!("after step {step}"));
        },
    )
    .await;
    assert!(steps > 12, "only {steps}");
    assert_eq!(device.status().access, AccountAccessState::Unlocked);
    device.settle().await;
    assert_eq!(device.titles().len(), 2);
}

#[tokio::test]
async fn an_upload_ends_with_a_lock_at_every_moment() {
    let device = device().await;
    let content = b"what the file says";
    let steps = end_at_every_step(
        &device,
        || (upload("bank", content), chosen(content)),
        lock,
        async |step, answer| {
            assert!(answer.is_err(), "step {step}");
            device.settle().await;
            assert_closed(&device, &format!("after step {step}"));
            device.unlock().await;
        },
    );
    assert!(steps.await > 6);
}

#[tokio::test]
async fn a_change_at_the_moment_of_a_lock_is_kept_or_refused() {
    let device = device().await;
    device.server.state().offline = true;
    let mut titles = 2;
    let steps = end_at_every_step(
        &device,
        || (create(HOME, "New"), None),
        lock,
        async |step, answer| {
            titles += usize::from(answer.is_ok());
            device.unlock().await;
            assert_eq!(device.titles().len(), titles, "step {step}");
        },
    );
    assert!(steps.await >= 1);
    assert_eq!(device.titles().len(), titles + 1);
}

#[tokio::test]
async fn a_renewal_never_brings_a_session_back_after_a_sign_out() {
    let device = device().await;
    let never = RuntimeRequest::SetInactivityTimeout {
        account_id: account(),
        timeout_ms: -1,
    };
    device.request(never).await.unwrap();
    device.server.state().on_the_way = Some("/refresh".into());
    device.advance(SESSION_MS / 2).await;
    assert_eq!(
        device.server.state().renewals,
        1,
        "the answer is on its way"
    );

    device.request(sign_out()).await.unwrap();
    device.server.let_arrive();
    device.settle().await;

    assert!(!device.has_session().await);
}

#[tokio::test]
async fn closing_waits_for_nothing_but_this_device() {
    let device = device().await;
    let opened = opened(&device);
    device.server.steps.stop_at_the_network();
    let hanging = device.begin(members_page(), None);
    device.server.steps.reached().await;

    soon("closing", device.runtime.close()).await;

    assert!(opened.upgrade().is_none());
    assert!(hanging.await.unwrap().is_err());
    let late = device.request(create(HOME, "Late")).await.unwrap_err();
    assert_eq!(late.code, RuntimeErrorCode::RuntimeClosed);
}

/// The answers that show something secret at once.
#[tokio::test]
async fn an_answer_that_was_not_handed_over_before_the_lock_never_is() {
    let device = device().await;
    let secret_answers = [
        RuntimeRequest::ExportVaults {
            account_id: account(),
            master_password: PASSWORD.into(),
            vault_ids: vec![HOME.into()],
        },
        RuntimeRequest::PrepareAccountKey {
            account_id: account(),
            current_master_password: PASSWORD.into(),
            kind: AccountKeyKind::SecretKey,
        },
    ];
    for request in secret_answers {
        let (mut no_file, never) = (None, RequestCancellation::new());
        let handling = device.runtime.handle(request.clone(), &mut no_file, &never);
        let answer = handling.await;
        assert!(answer.outcome.is_ok(), "without a Lock it works");
        // The Lock has begun, and the host has not got the answer yet.
        let locking = device.begin(lock(), None);
        while device.runtime.is_unlocked(&account()) {
            tokio::task::yield_now().await;
        }
        assert!(!locking.is_finished());
        let handed_over = device.runtime.hand_over(answer, None, |outcome| outcome);
        assert_eq!(handed_over.unwrap_err().code, RuntimeErrorCode::Cancelled);
        soon("the Lock", locking).await.unwrap().unwrap();

        let refused = device.request(request).await.unwrap_err();
        assert_eq!(refused.code, RuntimeErrorCode::AuthenticationRequired);
        device.unlock().await;
    }
}

// ------------------------------------------------------------------ the Server hears of it

#[tokio::test]
async fn signing_out_ends_the_session_at_the_server() {
    for ending in [
        sign_out(),
        RuntimeRequest::RemoveAccount {
            account_id: account(),
        },
        RuntimeRequest::Wipe,
    ] {
        let device = device().await;
        assert_eq!(device.server.state().open_sessions(), 1);

        device.request(ending).await.unwrap();
        device.settle().await;

        assert_eq!(device.server.state().open_sessions(), 0);
        assert_eq!(device.server.state().signed_out.len(), 1);
        assert!(!device.has_session().await);
    }
}

#[tokio::test]
async fn signing_out_offline_works_at_once_and_keeps_no_token() {
    let device = device().await;
    device.server.state().offline = true;

    soon("signing out", device.request(sign_out()))
        .await
        .unwrap();
    assert_eq!(device.status().access, AccountAccessState::SignedOut);
    device.settle().await;
    assert!(!device.everything_stored().await.contains("session-token"));

    device.server.change(|state| state.offline = false);
    device
        .request(RuntimeRequest::NetworkReturned)
        .await
        .unwrap();
    device.advance(TEN_MINUTES).await;
    assert!(device.server.state().signed_out.is_empty());
}

#[tokio::test]
async fn a_tab_that_finds_a_sign_out_ends_its_own_session_as_well() {
    let first = device().await;
    let second = first.another_tab().await;
    assert_eq!(first.server.state().open_sessions(), 2);

    first.request(sign_out()).await.unwrap();
    first.settle().await;
    assert_eq!(first.server.state().open_sessions(), 1);

    assert!(second.recheck().await);
    assert_eq!(first.server.state().open_sessions(), 0);
}

// ------------------------------------------------------------------ locking by itself

#[tokio::test]
async fn everything_locks_after_ten_minutes_without_input() {
    let other = server();
    let device = TestRuntime::start_with_two_accounts(&server(), &other).await;
    device.advance(TEN_MINUTES - 1).await;
    assert_eq!(device.runtime.unlocked_accounts().len(), 2);

    device.advance(1).await;
    assert!(device.runtime.unlocked_accounts().is_empty());
    assert_closed(&device, "after the time is over");
}

/// No timer runs while a computer sleeps, and its clock does.
#[tokio::test]
async fn nothing_stays_visible_after_the_computer_slept() {
    let device = device().await;
    let opened = opened(&device);
    device.sleep(TEN_MINUTES);
    assert!(!device.items().is_empty(), "nobody has noticed yet");

    device.advance(1_000).await;

    assert!(opened.upgrade().is_none());
    assert_closed(&device, "after the time is over");
}

/// Nobody opens it again by setting the clock back to when the computer fell asleep.
#[tokio::test]
async fn the_time_that_a_computer_slept_counts_also_when_its_clock_is_set_back() {
    let device = device().await;
    device.sleep(TEN_MINUTES);
    device.set_clock_back(TEN_MINUTES);
    device.advance(1_000).await;
    assert_closed(&device, "after the time is over");
}

/// Somebody corrects the clock, and the ten minutes stay ten minutes.
#[tokio::test]
async fn the_time_runs_on_when_the_clock_is_set_back() {
    let device = device().await;
    device.advance(TEN_MINUTES / 2).await;
    device.set_clock_back(6 * TEN_MINUTES);
    device.advance(TEN_MINUTES / 2 - 1).await;
    assert_eq!(device.runtime.unlocked_accounts().len(), 1);

    device.advance(1).await;
    assert_closed(&device, "after the time is over");
}

fn timeout(account_id: AccountId, timeout_ms: i64) -> RuntimeRequest {
    RuntimeRequest::SetInactivityTimeout {
        account_id,
        timeout_ms,
    }
}

/// The Account that somebody used last decides for all of them.
#[tokio::test]
async fn the_time_follows_the_setting_of_the_account_in_use() {
    let other = server();
    let device = TestRuntime::start_with_two_accounts(&server(), &other).await;
    let never = timeout(account(), -1);
    device.request(never).await.unwrap();
    let soon = timeout(other_account(), 60_000);
    device.request(soon).await.unwrap();
    device.use_the_page().await;
    device.advance(3 * TEN_MINUTES).await;
    assert_eq!(device.runtime.unlocked_accounts().len(), 2);

    let elsewhere = RuntimeRequest::RecordActivity {
        account_id: other_account(),
    };
    device.request(elsewhere).await.unwrap();
    device.advance(60_000).await;
    assert!(device.runtime.unlocked_accounts().is_empty());
}

#[cfg(feature = "mobile")]
async fn leave(device: &TestRuntime, awaits_answer: bool) -> Option<u32> {
    let request = RuntimeRequest::AppLeft { awaits_answer };
    match device.request(request).await.unwrap() {
        RuntimeResponse::AppLeft { locks_in_ms } => locks_in_ms,
        other => panic!("expected when it locks, got {other:?}"),
    }
}

#[cfg(feature = "mobile")]
#[tokio::test]
async fn whoever_wants_it_finds_every_account_locked_after_leaving_the_app() {
    let other = server();
    let device = TestRuntime::start_with_two_accounts(&server(), &other).await;
    device.request(timeout(account(), 0)).await.unwrap();
    device.use_the_page().await;
    assert_eq!(
        device.runtime.unlocked_accounts().len(),
        2,
        "still in the app"
    );

    // A page of the system to choose a file. Nobody has left, and still it does not stay open for ever.
    const FIVE_MINUTES: u64 = TEN_MINUTES / 2;
    assert_eq!(leave(&device, true).await, Some(FIVE_MINUTES as u32));
    device.advance(FIVE_MINUTES - 1).await;
    assert_eq!(device.runtime.unlocked_accounts().len(), 2);
    device.advance(1).await;
    assert!(device.runtime.unlocked_accounts().is_empty());

    device.unlock().await;
    assert_eq!(leave(&device, false).await, None);
    assert_closed(&device, "after leaving");
}

#[cfg(feature = "mobile")]
#[tokio::test]
async fn leaving_the_app_changes_nothing_for_everybody_else() {
    let device = device().await;
    device.advance(TEN_MINUTES / 2).await;
    let left = Some((TEN_MINUTES / 2) as u32);
    assert_eq!(
        leave(&device, false).await,
        left,
        "ten minutes since the last use"
    );
    assert_eq!(device.runtime.unlocked_accounts().len(), 1);

    device.request(timeout(account(), -1)).await.unwrap();
    leave(&device, false).await;
    device.advance(3 * TEN_MINUTES).await;
    assert_eq!(device.runtime.unlocked_accounts().len(), 1);

    device.disk.spoil("local-security");
    let _ = device
        .request(RuntimeRequest::AppLeft {
            awaits_answer: false,
        })
        .await;
    assert_closed(&device, "without a readable setting");
}

/// The keys take a moment, and nobody has used an Account since the start of the app.
#[cfg(feature = "mobile")]
#[tokio::test]
async fn an_unlock_that_was_still_running_opens_nothing_after_leaving_the_app() {
    let ways = [
        RuntimeRequest::QuickUnlock {
            account_id: account(),
            master_password: PASSWORD.into(),
        },
        full_sign_in(PASSWORD),
    ];
    for (label, way) in ["the password", "a new sign-in"].into_iter().zip(ways) {
        let device = device().await;
        device.request(timeout(account(), 0)).await.unwrap();
        let device = device.crash_and_restart().await;
        device.server.state().stalled = Some("/api/".into());
        let unlocking = device.begin(way, None);
        device.settle().await;
        assert!(!unlocking.is_finished(), "{label}");

        assert_eq!(leave(&device, false).await, None);
        device.server.change(|state| state.stalled = None);
        device.wait_a_while().await;

        let _ = soon(label, unlocking).await;
        assert!(device.runtime.unlocked_accounts().is_empty(), "{label}");
        assert_eq!(
            device.status().access,
            AccountAccessState::Locked,
            "{label}"
        );
        device.enter_password(PASSWORD).await.unwrap();
        assert_eq!(device.runtime.unlocked_accounts().len(), 1, "{label}");
    }
}

/// The app opens the others after the first one, and somebody may have locked it or left just then.
#[tokio::test]
async fn the_other_accounts_only_open_along_with_one_that_is_open() {
    let other = server();
    let device = TestRuntime::start_with_two_accounts(&server(), &other).await;
    for account_id in [account(), other_account()] {
        let locked = RuntimeRequest::Lock { account_id };
        device.request(locked).await.unwrap();
    }
    let along = async || {
        let along = RuntimeRequest::QuickUnlockAccounts {
            account_ids: vec![other_account()],
            master_password: PASSWORD.into(),
        };
        match device.request(along).await.unwrap() {
            RuntimeResponse::AccountsUnlocked { accounts } => accounts[0].failure,
            other => panic!("it answers for every Account, got {other:?}"),
        }
    };
    assert_eq!(along().await, Some(RuntimeErrorCode::Cancelled));
    assert!(device.runtime.unlocked_accounts().is_empty());

    device.enter_password(PASSWORD).await.unwrap();
    assert_eq!(along().await, None);
    assert_eq!(device.runtime.unlocked_accounts().len(), 2);
}

/// Each of its steps takes a moment, and somebody can leave at any of them.
#[cfg(feature = "mobile")]
#[tokio::test]
async fn no_other_account_opens_after_leaving_the_app_whenever_that_was() {
    let mut is_over = false;
    for step in 0.. {
        let other = server();
        let device = TestRuntime::start_with_two_accounts(&server(), &other).await;
        device.request(timeout(account(), 0)).await.unwrap();
        device.use_the_page().await;
        let locked = RuntimeRequest::Lock {
            account_id: other_account(),
        };
        device.request(locked).await.unwrap();
        device.settle().await;
        let steps = &device.server.steps;
        steps.hold_one_after(step);
        let along = RuntimeRequest::QuickUnlockAccounts {
            account_ids: vec![other_account()],
            master_password: PASSWORD.into(),
        };
        let mut opening = device.begin(along, None);
        tokio::select! {
            _ = &mut opening => is_over = true,
            () = steps.reached() => {}
        }
        if is_over {
            assert!(step > 3, "it was stopped nowhere");
            break;
        }
        let left = RuntimeRequest::AppLeft {
            awaits_answer: false,
        };
        let leaving = device.begin(left, None);
        for _ in 0..20 {
            tokio::task::yield_now().await;
        }
        steps.go_on();
        soon("leaving", leaving).await.unwrap().unwrap();
        let _ = soon("the other Account", opening).await;
        assert!(
            device.runtime.unlocked_accounts().is_empty(),
            "left at step {step}"
        );
    }
}

#[cfg(feature = "mobile")]
#[tokio::test]
async fn whoever_chose_minutes_finds_open_what_they_were_opening_when_they_left() {
    let device = device().await.crash_and_restart().await;
    device.server.state().stalled = Some("/api/".into());
    let password = RuntimeRequest::QuickUnlock {
        account_id: account(),
        master_password: PASSWORD.into(),
    };
    let unlocking = device.begin(password, None);
    device.settle().await;
    leave(&device, false).await;
    device.server.change(|state| state.stalled = None);
    soon("the unlock", unlocking).await.unwrap().unwrap();
    assert_eq!(device.runtime.unlocked_accounts(), [account()]);
}

#[tokio::test]
async fn a_renewal_or_a_sync_is_no_input() {
    let device = device().await;
    device.advance(TEN_MINUTES - 90_000).await;
    device.server.add_item(HOME, "new", &login("New"));
    device.advance(30_000).await;
    assert_eq!(device.items().len(), 3);
    device.advance(60_000).await;
    assert_closed(&device, "ten minutes after the last input");
}

/// Nobody can tell how long the time still is, so it is over.
#[tokio::test]
async fn a_setting_that_cannot_be_read_never_counts_as_never() {
    let device = device().await;
    device.disk.spoil("local-security");
    device.advance(5_000).await;
    assert_closed(&device, "without a readable setting");
}

// ------------------------------------------------------------------ Travel mode

#[tokio::test]
async fn a_hidden_vault_goes_in_the_same_step_that_stores_the_policy() {
    let device = device().await;
    let session = device.runtime.opened(&account()).unwrap();
    assert!(session.keys.holds(HOME) && session.keys.holds(WORK));
    let hanging = {
        device.server.state().stalled = Some("/attachment".into());
        let hanging = device.begin(upload("bank", b"text"), chosen(b"text"));
        device.settle().await;
        hanging
    };

    device.server.hide_vaults(&[HOME]);
    while !device
        .runtime
        .require_snapshot(&account())
        .unwrap()
        .is_travelling()
    {
        tokio::task::yield_now().await;
    }

    assert!(!session.keys.holds(HOME) && session.keys.holds(WORK));
    let shown = |session: &Session| {
        let shown = session.shown();
        let items = shown.items.iter().map(|item| item.item_id.clone());
        items.collect::<Vec<_>>()
    };
    assert_eq!(shown(&session), ["wiki"]);
    assert_eq!(device.titles().len(), 1);
    drop(session);
    let ended = soon("the upload", hanging).await.unwrap().unwrap_err();
    assert_eq!(ended.code, RuntimeErrorCode::Cancelled);
}

#[tokio::test]
async fn turning_travel_mode_on_answers_when_nothing_of_the_vault_is_left() {
    let device = device().await;
    device.server.state().stalled = Some("/attachment".into());
    let transfers = {
        let session = device.runtime.session(&account()).unwrap();
        session.transfers().cancellation()
    };
    let hanging = device.begin(upload("bank", b"text"), chosen(b"text"));
    device.settle().await;

    let enabled = device.request(RuntimeRequest::EnableTravelMode {
        account_id: account(),
        staying_vault_ids: vec![WORK.into()],
    });
    soon("Travel mode", enabled).await.unwrap();

    assert!(transfers.is_cancelled());
    assert!(hanging.is_finished());
    assert_eq!(device.titles().len(), 1);
    assert_eq!(device.status().access, AccountAccessState::Unlocked);
}

// ------------------------------------------------------------------ removing

#[tokio::test]
async fn a_removal_is_never_reported_as_done_while_data_is_left() {
    let removals = [
        RuntimeRequest::RemoveAccount {
            account_id: account(),
        },
        RuntimeRequest::Wipe,
    ];
    for removal in removals {
        for writes in 0.. {
            let device = device().await;
            let opened = opened(&device);
            device.server.steps.stop_at_the_network();
            let hanging = device.begin(members_page(), None);
            device.server.steps.reached().await;
            let remove = || soon("the removal", device.request(removal.clone()));

            device.disk.fail_after(writes);
            let answer = remove().await.unwrap();
            device.disk.fail_after(None);

            let RuntimeResponse::Teardown {
                status, failures, ..
            } = answer
            else {
                panic!("a removal says what is left")
            };
            assert!(opened.upgrade().is_none());
            assert!(hanging.await.unwrap().is_err());
            if status == TeardownStatus::Complete {
                assert!(writes > 3, "the disk was full at every step before");
                assert!(failures.is_empty());
                assert_nothing_is_left(&device).await;
                break;
            }
            assert_eq!(failures.len(), 1, "after {writes} writes");
            // It is on its way out, so nobody is asked for a password to open it.
            let shown = ObservationRequest::RuntimeStatus { account_id: None };
            let RuntimeProjection::RuntimeStatus(status) = device.runtime.shown(&shown).unwrap()
            else {
                panic!("the status of this Device")
            };
            for account in &status.accounts {
                assert_eq!(account.access, AccountAccessState::SignedOut);
            }
            let refused = device.request(create(HOME, "Late")).await.unwrap_err();
            assert_eq!(refused.code, RuntimeErrorCode::AccountMissing);
            assert!(device.enter_password(PASSWORD).await.is_err());
            let RuntimeResponse::Teardown { status, .. } = remove().await.unwrap() else {
                panic!("a removal says what is left")
            };
            assert_eq!(status, TeardownStatus::Complete);
            assert_nothing_is_left(&device).await;
        }
    }
}

async fn assert_nothing_is_left(device: &TestRuntime) {
    let left = device.everything_stored().await;
    for secret in ["session-token", SECRET_KEY, EMAIL, HOME] {
        assert!(!left.contains(secret), "{secret} in {left}");
    }
}

/// Somebody closes Bittery and types the password at once. The Lock is still being stored then.
#[tokio::test]
async fn an_unlock_right_after_a_lock_waits_for_it() {
    let device = TestRuntime::start(&TestServer::new()).await;
    for step in 0..6 {
        let steps = &device.server.steps;
        steps.hold_one_after(step);
        let locking = device.begin(
            RuntimeRequest::Lock {
                account_id: account(),
            },
            None,
        );
        for _ in 0..20 {
            tokio::task::yield_now().await;
        }
        assert_eq!(device.status().access, AccountAccessState::Locked);
        let unlocking = device.begin(quick_unlock(PASSWORD), None);
        for _ in 0..20 {
            tokio::task::yield_now().await;
        }
        steps.go_on();
        locking.await.unwrap().unwrap();
        unlocking.await.unwrap().unwrap();
        device.settle().await;
        assert_eq!(
            device.status().access,
            AccountAccessState::Unlocked,
            "step {step}"
        );
    }
}
