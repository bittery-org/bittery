//! The browser extension follows the desktop app. Both are a whole Runtime here.
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::{DesktopAppAccount, UnlockKeyRequest};

const EXTENSION: &str = "extension-1";
const MINUTES: u64 = 60_000;
/// What somebody chose at first.
const TIMEOUT: u64 = 10 * MINUTES;

struct Both {
    app: TestRuntime,
    extension: TestRuntime,
}

/// Both are open, each by its own password, and do not know each other yet.
async fn both() -> Both {
    let server = TestServer::new();
    server.add_vault("vault-1", Holds::AsOwner);
    Both {
        app: TestRuntime::start(&server).await,
        extension: TestRuntime::start(&server).await,
    }
}

impl Both {
    async fn has_kept_session(&self) -> bool {
        let runtime = &self.extension.runtime;
        let state = runtime.require_snapshot(&account()).unwrap();
        let kept = runtime
            .platform_storage
            .load_kept_session(&state.account_id, &state.incarnation);
        kept.await.unwrap().is_some()
    }

    /// The browser ends and starts again.
    async fn after_a_new_start(self) -> Self {
        let (extension, opened) = self.extension.start_another_tab().await;
        opened.unwrap();
        assert!(!extension.has_session().await);
        extension.observe(ObservationRequest::RuntimeStatus {
            account_id: Some(account()),
        });
        Self { extension, ..self }
    }

    async fn follow(&self, said: Option<Vec<DesktopAppAccount>>) -> Vec<UnlockKeyRequest> {
        let request = RuntimeRequest::FollowDesktopApp {
            asker: EXTENSION.into(),
            accounts: said,
        };
        let answer = self.extension.request(request).await.unwrap();
        self.extension.settle().await;
        match answer {
            RuntimeResponse::UnlockKeysRequested { requests } => requests,
            other => panic!("expected requests, got {other:?}"),
        }
    }

    /// The app sends its state, and the host passes on what follows. Answers how many were asked for.
    async fn hear(&self) -> usize {
        let said = self.app.runtime.accounts_for_extension().unwrap();
        let requests = self.follow(Some(said)).await;
        for request in &requests {
            let _ = self.pass_on(request).await;
        }
        requests.len()
    }

    async fn pass_on(&self, request: &UnlockKeyRequest) -> Result<RuntimeResponse, RuntimeError> {
        let answer = self.app.runtime.seal_unlock_key(EXTENSION, request).await?;
        let request = RuntimeRequest::UnlockWithKey { answer };
        self.extension.request(request).await
    }

    async fn click(&self) {
        let request = RuntimeRequest::RequestUnlockKey {
            account_id: account(),
            asker: EXTENSION.into(),
        };
        let answer = self.extension.request(request).await.unwrap();
        let RuntimeResponse::UnlockKeysRequested { requests } = answer else {
            panic!("expected a request")
        };
        self.pass_on(&requests[0]).await.unwrap();
    }

    fn is_open(&self) -> bool {
        self.extension.status().access == AccountAccessState::Unlocked
    }
}

/// The browser has just started, and the extension knows its Account.
async fn after_the_start() -> Both {
    let both = both().await;
    let extension = both.extension.crash_and_restart().await;
    let both = Both { extension, ..both };
    assert!(!both.is_open());
    both
}

#[tokio::test]
async fn whoever_has_unlocked_the_app_has_unlocked_the_extension() {
    let both = after_the_start().await;
    both.hear().await;
    assert!(both.is_open());

    both.app.lock().await;
    both.hear().await;
    assert!(!both.is_open());
    let status = both.extension.status();
    assert_eq!(status.in_desktop_app, Some(AccountAccessState::Locked));

    both.app.unlock().await;
    both.hear().await;
    assert!(both.is_open());

    // The app starts anew.
    both.follow(None).await;
    assert!(!both.is_open());
    both.hear().await;
    assert!(both.is_open());
}

/// The browser ends, and with it everything that lives no longer than it does.
#[tokio::test]
async fn an_unlock_in_the_app_is_enough_after_a_new_start_of_the_browser() {
    for knew_the_app in [true, false] {
        let both = both().await;
        if knew_the_app {
            both.hear().await;
        }
        let (extension, opened) = both.extension.start_another_tab().await;
        opened.unwrap();
        assert!(!extension.has_session().await);
        let both = Both { extension, ..both };
        both.hear().await;
        let access = both.extension.runtime.access().accounts[&account()].state();
        let expected = match knew_the_app {
            true => AccountAccessState::Unlocked,
            false => AccountAccessState::Locked,
        };
        assert_eq!(access, expected);
        assert_eq!(both.extension.has_session().await, knew_the_app);
    }
}

#[tokio::test]
async fn a_kept_session_is_sealed_and_goes_with_the_sign_out() {
    let both = both().await;
    both.hear().await;
    let account_id = account();
    let runtime = &both.extension.runtime;
    let state = runtime.require_snapshot(&account_id).unwrap();
    let session = runtime.stored_session(&account_id, &state.incarnation);
    let session = session.await.unwrap().unwrap();
    let storage = &runtime.platform_storage;
    let kept = || storage.load_kept_session(&account_id, &state.incarnation);
    let sealed = kept().await.unwrap().unwrap().sealed.clone();
    assert!(!sealed.contains(&*session.token));

    let account_id = account();
    let sign_out = RuntimeRequest::SignOut { account_id };
    both.extension.request(sign_out).await.unwrap();
    assert!(kept().await.unwrap().is_none());
}

#[tokio::test]
async fn the_kept_session_goes_when_the_app_does_not_have_the_account_any_more() {
    let both = both().await;
    both.hear().await;
    assert!(both.has_kept_session().await);
    let request = RuntimeRequest::SignOut {
        account_id: account(),
    };
    both.app.request(request).await.unwrap();
    both.hear().await;
    assert!(!both.has_kept_session().await);
    // Nothing brings it back, and the password still opens the Account here.
    assert!(both.is_open());
    both.extension.runtime.keep_session(&account()).await;
    assert!(!both.has_kept_session().await);
}

/// The last thing an app says that somebody disconnects.
#[tokio::test]
async fn the_kept_session_goes_with_the_goodbye_of_the_app_also_while_it_is_locked() {
    let both = after_the_start().await;
    both.hear().await;
    both.extension.lock().await;
    assert!(both.has_kept_session().await);
    both.follow(Some(Vec::new())).await;
    both.follow(None).await;
    assert!(!both.has_kept_session().await);
}

#[tokio::test]
async fn the_kept_session_stays_when_the_connection_only_ends() {
    let both = both().await;
    both.hear().await;
    both.follow(None).await;
    assert!(both.has_kept_session().await);
    let both = both.after_a_new_start().await;
    both.hear().await;
    assert!(both.is_open());
}

#[tokio::test]
async fn a_new_master_password_from_elsewhere_ends_with_the_question_for_it() {
    for app_knows_it in [false, true] {
        let mut both = both().await;
        both.hear().await;
        let server = both.app.server.clone();
        server.state().change_password("another master password");
        server.end_sessions(None);
        if app_knows_it {
            let unlocked = both.app.enter_password("another master password").await;
            unlocked.unwrap();
        }
        both = both.after_a_new_start().await;
        // It asks once, gets no further and does not try again by itself.
        assert_eq!(both.hear().await, 1);
        both.extension.settle().await;
        assert!(!both.is_open());
        assert_eq!(both.hear().await, 0);

        let unlocked = both.extension.enter_password("another master password");
        unlocked.await.unwrap();
        assert!(both.is_open());
    }
}

#[tokio::test]
async fn an_extension_that_was_signed_out_from_elsewhere_keeps_nothing() {
    let both = both().await;
    both.hear().await;
    let both = both.after_a_new_start().await;
    both.app.server.end_sessions(Some("DEVICE_SIGNED_OUT"));
    both.hear().await;
    both.extension.settle().await;

    let status = both.extension.status();
    assert_eq!(status.access, AccountAccessState::SignedOut);
    let reason = Some(AccountWaitingReason::DeviceSignedOut);
    assert_eq!(status.waiting_reason, reason);
    assert!(!both.has_kept_session().await);
    assert!(!both.extension.has_unlock_material().await);
}

/// Somebody signs in to the extension again while the app is locked.
#[tokio::test]
async fn a_sign_in_while_the_app_has_locked_waits_for_the_app() {
    let both = both().await;
    let account_id = account();
    both.extension
        .request(RuntimeRequest::SignOut { account_id })
        .await
        .unwrap();
    both.app.lock().await;
    both.hear().await;

    let signed_in = both.extension.request(full_sign_in(PASSWORD)).await;
    assert!(matches!(signed_in, Ok(RuntimeResponse::SignedIn { .. })));
    let access = both.extension.status().access;
    assert_eq!(access, AccountAccessState::Locked);

    both.app.unlock().await;
    both.hear().await;
    assert!(both.is_open());
}

#[tokio::test]
async fn what_was_locked_here_by_hand_stays_locked_until_the_app_was_locked_too() {
    let both = after_the_start().await;
    both.hear().await;
    both.extension.lock().await;

    // The app does not react, and its connection comes and goes.
    assert_eq!(both.hear().await, 0);
    both.follow(None).await;
    assert_eq!(both.hear().await, 0);
    assert!(!both.is_open());

    both.app.lock().await;
    both.hear().await;
    both.app.unlock().await;
    both.hear().await;
    assert!(both.is_open());

    both.extension.lock().await;
    both.click().await;
    assert!(both.is_open());
}

#[tokio::test]
async fn a_lock_by_hand_also_wins_over_a_request_that_is_on_its_way() {
    let both = after_the_start().await;
    let said = both.app.runtime.accounts_for_extension().unwrap();
    let requests = both.follow(Some(said)).await;
    both.extension.lock().await;
    both.pass_on(&requests[0]).await.unwrap_err();
    assert!(!both.is_open());
}

#[tokio::test]
async fn the_app_is_asked_once_for_as_long_as_it_is_open() {
    let both = after_the_start().await;
    let said = both.app.runtime.accounts_for_extension().unwrap();
    // Nobody answers.
    assert_eq!(both.follow(Some(said.clone())).await.len(), 1);
    for _ in 0..3 {
        assert!(both.follow(Some(said.clone())).await.is_empty());
    }
    both.follow(None).await;
    assert_eq!(both.follow(Some(said)).await.len(), 1);
}

#[tokio::test]
async fn nothing_opens_it_while_the_app_is_locked() {
    let both = both().await;
    both.app.lock().await;
    both.hear().await;
    let refused = both.extension.request(quick_unlock(PASSWORD)).await;
    assert_eq!(refused.unwrap_err().code, RuntimeErrorCode::AccessDenied);
    assert!(!both.is_open());

    both.follow(None).await;
    both.extension.unlock().await;
    assert!(both.is_open());
}

#[tokio::test]
async fn an_answer_that_comes_after_the_end_of_the_connection_opens_nothing() {
    let both = after_the_start().await;
    let said = both.app.runtime.accounts_for_extension().unwrap();
    let requests = both.follow(Some(said)).await;
    both.follow(None).await;
    both.pass_on(&requests[0]).await.unwrap_err();
    assert!(!both.is_open());
}

#[tokio::test]
async fn the_end_of_the_connection_leaves_open_what_the_password_has_opened_here() {
    let both = both().await;
    assert_eq!(both.hear().await, 0);
    both.follow(None).await;
    assert!(both.is_open());
    assert_eq!(both.extension.status().in_desktop_app, None);
}

#[tokio::test]
async fn an_account_that_the_app_does_not_have_is_left_alone() {
    let both = both().await;
    let elsewhere = DesktopAppAccount {
        server_url: "https://other.example.test".into(),
        is_open: false,
        ..both.app.runtime.accounts_for_extension().unwrap().remove(0)
    };
    both.follow(Some(vec![elsewhere])).await;
    assert!(both.is_open());
    assert_eq!(both.extension.status().in_desktop_app, None);

    let request = RuntimeRequest::SignOut {
        account_id: account(),
    };
    both.app.request(request).await.unwrap();
    assert!(both
        .app
        .runtime
        .accounts_for_extension()
        .unwrap()
        .is_empty());
}

#[tokio::test]
async fn only_the_clock_of_the_app_counts_while_it_has_the_account_open() {
    let both = both().await;
    both.hear().await;
    both.extension.advance(3 * TIMEOUT).await;
    assert!(both.is_open());

    // From here on nobody else looks at the time.
    both.follow(None).await;
    assert!(!both.is_open());
}

#[tokio::test]
async fn use_in_the_browser_keeps_the_app_open() {
    let both = both().await;
    for _ in 0..4 {
        both.app.advance(TIMEOUT / 2).await;
        both.app.runtime.note_use_in_extension().await.unwrap();
    }
    assert_eq!(both.app.status().access, AccountAccessState::Unlocked);

    // It comes too late once the time is over, also when the computer slept.
    both.app.sleep(TIMEOUT);
    both.app.runtime.note_use_in_extension().await.unwrap();
    assert_eq!(both.app.status().access, AccountAccessState::Locked);
}

#[tokio::test]
async fn the_lock_of_the_extension_locks_the_app() {
    let both = both().await;
    both.app.runtime.lock_everything().await.unwrap();
    assert_eq!(both.app.status().access, AccountAccessState::Locked);
}

#[tokio::test]
async fn closing_desktop_forgets_a_kit_even_before_the_first_account() {
    let device = TestRuntime::empty(&TestServer::new()).await;
    device.request(RuntimeRequest::PrepareSignup).await.unwrap();
    assert!(device.runtime.holds_account_setup());
    device.runtime.lock_everything().await.unwrap();
    assert!(!device.runtime.holds_account_setup());
}

#[tokio::test]
async fn closing_desktop_cancels_an_unlock_already_under_way() {
    let device = TestRuntime::start(&TestServer::new()).await;
    device.lock().await;
    let steps = &device.server.steps;
    steps.stop_after(0);
    let unlock = device.begin(quick_unlock(PASSWORD), None);
    steps.reached().await;
    let runtime = device.runtime.clone();
    let closing = tokio::spawn(async move { runtime.lock_everything().await });
    for _ in 0..20 {
        tokio::task::yield_now().await;
    }
    steps.go_on();
    closing.await.unwrap().unwrap();
    assert!(unlock.await.unwrap().is_err());
    assert_eq!(device.status().access, AccountAccessState::Locked);
}
