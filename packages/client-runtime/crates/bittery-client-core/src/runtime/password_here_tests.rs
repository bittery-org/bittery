//! The master password without the Server, and what a page can say about the connection.
use super::test_runtime::*;
use super::test_server::*;
use super::*;

const HOME: &str = "vault-home";
const WORK: &str = "vault-work";

async fn device() -> TestRuntime {
    let server = TestServer::new();
    server.add_vault(HOME, Holds::AsOwner);
    server.add_vault(WORK, Holds::AsOwner);
    server.add_item(HOME, "bank", &login("Bank"));
    server.add_item(WORK, "wiki", &login("Wiki"));
    let device = TestRuntime::start(&server).await;
    // The sign-in stores what the next unlock needs.
    device.enter_password(PASSWORD).await.unwrap();
    device.settle().await;
    device
}

async fn on_the_train(device: &TestRuntime) {
    device.lock().await;
    device.server.state().offline = true;
}

fn wait_of(error: &RuntimeError) -> Option<u32> {
    error.team_page_problem.as_ref()?.retry_after_seconds
}

#[tokio::test]
async fn the_master_password_opens_an_account_without_a_connection() {
    let device = device().await;
    let sessions = device.server.state().open_sessions();
    on_the_train(&device).await;

    device.enter_password(PASSWORD).await.unwrap();
    device.settle().await;

    let status = device.status();
    assert_eq!(status.access, AccountAccessState::Unlocked);
    assert!(status.offline.unwrap().complete_at.is_some());
    device
        .accept(device.edit("bank", "Written on the train"))
        .await;

    device.server.state().offline = false;
    device.deliver().await;
    assert_eq!(device.status().offline, None);
    assert_eq!(device.server.state().open_sessions(), sessions);
    assert_eq!(device.status().waiting_reason, None);
}

/// The Session is over, and the page asks for the password while everything stays open.
#[tokio::test]
async fn a_new_session_needs_the_server() {
    let device = device().await;
    device.server.end_sessions(None);
    device.server.hint();
    device.settle().await;
    let reason = AccountWaitingReason::ReauthenticationRequired;
    assert_eq!(device.status().waiting_reason, Some(reason));

    device.server.state().offline = true;
    let silent = device.enter_password(PASSWORD).await.unwrap_err();
    assert_eq!(silent.code, RuntimeErrorCode::ConnectionRequired);
    assert_eq!(device.status().access, AccountAccessState::Unlocked);
    assert_eq!(device.status().waiting_reason, Some(reason));
}

/// Bad reception: the requests go out, and nothing comes back.
#[tokio::test]
async fn nobody_waits_long_for_a_server_that_only_seems_to_be_there() {
    let device = device().await;
    device.lock().await;
    device.server.state().stalled = Some("login-attempts".into());
    let unlock = device.begin(quick_unlock(PASSWORD), None);
    device.settle().await;
    assert_eq!(device.status().access, AccountAccessState::Locked);
    device.advance(10_000).await;
    assert_eq!(device.status().access, AccountAccessState::Unlocked);
    device.advance(60_000).await;
    unlock.await.unwrap().unwrap();
}

#[tokio::test]
async fn it_says_since_when_a_change_may_be_missing() {
    let device = device().await;
    assert_eq!(device.status().offline, None);
    let complete_at = super::create::rfc3339(device.runtime.now()).unwrap();
    device.server.state().offline = true;
    // Only somebody who asks finds out that nobody is there.
    device.server.hint();
    device.settle().await;
    device.advance(1_000).await;
    assert_eq!(device.status().offline, None, "one request may get lost");
    device.advance(60_000).await;
    let offline = device.status().offline.unwrap();
    assert_eq!(offline.complete_at, Some(complete_at.clone()));

    // A new start still knows it.
    let device = device.crash_and_restart().await;
    device.enter_password(PASSWORD).await.unwrap();
    let offline = device.status().offline.unwrap();
    assert_eq!(offline.complete_at, Some(complete_at));
}

/// The clock of this Device was a day ahead, and now it is right.
#[tokio::test]
async fn it_never_says_that_what_is_here_is_from_tomorrow() {
    const DAY: u64 = 24 * 3_600_000;
    let device = device().await;
    device.server.state().session_ms = 30 * DAY;
    device.set_clock_ahead(DAY);
    device.enter_password(PASSWORD).await.unwrap();
    device.server.add_item(HOME, "new", &login("New"));
    device.wait_a_while().await;
    device.set_clock_back(DAY);
    device.wait_a_while().await;
    device.server.change(|state| state.offline = true);
    device.wait_a_while().await;

    let complete_at = device.status().offline.unwrap().complete_at.unwrap();
    let now = super::create::rfc3339(device.runtime.now()).unwrap();
    assert!(complete_at <= now, "{complete_at}, and now it is {now}");
}

#[tokio::test]
async fn a_wrong_password_opens_nothing_and_five_of_them_bring_a_pause() {
    let device = device().await;
    on_the_train(&device).await;
    for _ in 0..5 {
        let refused = device.enter_password("wrong").await.unwrap_err();
        assert_eq!(refused.code, RuntimeErrorCode::CredentialsRejected);
    }
    // The right one waits as well.
    let paused = device.enter_password(PASSWORD).await.unwrap_err();
    assert_eq!(paused.code, RuntimeErrorCode::RateLimited);
    assert_eq!(wait_of(&paused), Some(30));
    assert_eq!(device.status().access, AccountAccessState::Locked);

    device.advance(12_000).await;
    let paused = device.enter_password(PASSWORD).await.unwrap_err();
    assert_eq!(wait_of(&paused), Some(18));
    device.advance(18_000).await;
    device.enter_password(PASSWORD).await.unwrap();
    assert_eq!(device.status().access, AccountAccessState::Unlocked);
}

/// Somebody has changed the password on another device, or the Server wants a pause.
#[tokio::test]
async fn what_the_server_refuses_is_not_opened_here() {
    let device = device().await;
    device.lock().await;
    device.server.state().change_password("a new password");
    let refused = device.enter_password(PASSWORD).await.unwrap_err();
    assert_eq!(refused.code, RuntimeErrorCode::CredentialsRejected);

    for (status, code) in [(429, "RATE_LIMITED"), (503, "INTERNAL_ERROR")] {
        device.server.state().strange = Some(("login-attempts".into(), problem(status, code)));
        let refused = device.enter_password(PASSWORD).await;
        assert!(refused.is_err(), "{status}");
        assert_eq!(device.status().access, AccountAccessState::Locked);
    }
    // Without a connection the old password still opens the old state.
    device.server.state().strange = None;
    device.server.state().offline = true;
    device.enter_password(PASSWORD).await.unwrap();
}

/// The Server has refused the password, and the connection is gone before it says anything else.
#[tokio::test]
async fn a_refusal_stands_when_nobody_answers_the_next_question() {
    let device = device().await;
    device.lock().await;
    device.server.state().change_password("a new password");
    device.server.state().stalled = Some("users/me".into());
    let unlock = device.begin(quick_unlock(PASSWORD), None);
    device.settle().await;
    device.advance(10_000).await;
    assert_eq!(device.status().access, AccountAccessState::Locked);
    device.advance(60_000).await;
    let refused = unlock.await.unwrap().unwrap_err();
    assert_eq!(refused.code, RuntimeErrorCode::CredentialsRejected);
    assert_eq!(device.status().access, AccountAccessState::Locked);
}

#[tokio::test]
async fn a_hidden_vault_stays_hidden_without_a_connection() {
    let device = device().await;
    device.server.hide_vaults(&[WORK]);
    device.settle().await;
    on_the_train(&device).await;
    let device = device.crash_and_restart().await;

    device.enter_password(PASSWORD).await.unwrap();
    device.settle().await;
    let state = device.runtime.require_snapshot(&account()).unwrap();
    assert!(state.is_travelling());
    assert_eq!(state.vaults.keys().collect::<Vec<_>>(), [HOME]);
}

#[tokio::test]
async fn an_export_needs_the_right_password() {
    let device = device().await;
    let export = |password: &str| RuntimeRequest::ExportVaults {
        account_id: account(),
        master_password: password.into(),
        vault_ids: vec![HOME.into()],
    };
    // It is checked here, so the connection does not matter.
    device.server.state().offline = true;
    for _ in 0..5 {
        let refused = device.request(export("wrong")).await.unwrap_err();
        assert_eq!(refused.code, RuntimeErrorCode::CredentialsRejected);
    }
    let paused = device.request(export(PASSWORD)).await.unwrap_err();
    assert_eq!(paused.code, RuntimeErrorCode::RateLimited);
    device.advance(30_000).await;
    let exported = device.request(export(PASSWORD)).await.unwrap();
    assert!(
        matches!(exported, RuntimeResponse::VaultsExported { export } if export.items.len() == 1)
    );
}

/// Somebody at a Device that is open tries passwords wherever it asks for one.
#[tokio::test]
async fn everything_that_asks_for_the_password_shares_one_pause() {
    let device = device().await;
    let export = |password: &str| RuntimeRequest::ExportVaults {
        account_id: account(),
        master_password: password.into(),
        vault_ids: vec![HOME.into()],
    };
    let new_key = |password: &str| RuntimeRequest::PrepareAccountKey {
        account_id: account(),
        current_master_password: password.into(),
        kind: crate::protocol::AccountKeyKind::RecoveryKey,
    };
    let passkey = |password: &str| RuntimeRequest::UsePasskey {
        account_id: account(),
        passkey: crate::protocol::PasskeyUse {
            origin: "https://shop.example".into(),
            rp_id: None,
            challenge: "Y2hhbGxlbmdl".into(),
            item_id: "bank".into(),
            credential_id: "none".into(),
            master_password: Some(password.into()),
        },
    };
    for wrong in [
        passkey("1"),
        new_key("2"),
        export("3"),
        passkey("4"),
        new_key("5"),
    ] {
        let refused = device.request(wrong).await.unwrap_err();
        assert_eq!(refused.code, RuntimeErrorCode::CredentialsRejected);
    }
    for right in [passkey(PASSWORD), new_key(PASSWORD), export(PASSWORD)] {
        let paused = device.request(right).await.unwrap_err();
        assert_eq!(paused.code, RuntimeErrorCode::RateLimited);
        assert_eq!(wait_of(&paused), Some(30));
    }
    device.advance(30_000).await;
    device.request(new_key(PASSWORD)).await.unwrap();
}

/// The connection stays open, and nobody answers any more. Nobody touches the page either.
#[tokio::test]
async fn a_server_that_hangs_shows_as_offline_after_about_a_minute() {
    let server = TestServer::new();
    server.add_vault("vault-home", Holds::AsOwner);
    let device = TestRuntime::start(&server).await;
    device.settle().await;
    server.state().stalled = Some("/".into());
    let mut seconds = 0;
    while device.status().offline.is_none() && seconds < 300 {
        device.advance(1_000).await;
        seconds += 1;
    }
    assert!((45..=80).contains(&seconds), "{seconds}");
    server.change(|state| state.stalled = None);
    device.wait_a_while().await;
    assert_eq!(device.status().offline, None);
}

/// A proxy may swallow the stream, or a slow line its heartbeats. The Server still answers.
#[tokio::test]
async fn a_server_that_only_sends_no_heartbeats_is_not_offline() {
    let server = TestServer::new();
    server.add_vault("vault-home", Holds::AsOwner);
    let device = TestRuntime::start(&server).await;
    for _ in 0..600 {
        device.advance(1_000).await;
        assert_eq!(device.status().offline, None);
    }
}
