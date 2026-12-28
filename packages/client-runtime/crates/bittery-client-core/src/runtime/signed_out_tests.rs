//! What a Device keeps when its Session is over.
use super::test_runtime::*;
use super::test_server::*;
use super::*;

const HOME: &str = "vault-home";

async fn device() -> TestRuntime {
    let server = TestServer::new();
    server.add_vault(HOME, Holds::AsOwner);
    server.add_item(HOME, "bank", &login("Bank"));
    TestRuntime::start(&server).await
}

fn titles(device: &TestRuntime) -> Vec<String> {
    let titles = device.titles().into_iter();
    titles.map(|(title, _)| title).collect()
}

/// Nothing readable, nothing encrypted, and no way in without the Secret Key.
async fn assert_nothing_is_left(device: &TestRuntime, reason: AccountWaitingReason) {
    let status = device.status();
    assert_eq!(status.access, AccountAccessState::SignedOut);
    assert_eq!(status.waiting_reason, Some(reason));
    let email = status.display_identity.unwrap().email;
    assert_eq!(email, EMAIL, "the Account stays in the list");
    let stored = device.disk.stored().await;
    for left in ["bank", "encryptedData", "encryptedVaultKey", "operationId"] {
        assert!(!stored.contains(left), "{left} is left: {stored}");
    }
    let unlock = device.enter_password(PASSWORD).await.unwrap_err();
    assert_eq!(unlock.code, RuntimeErrorCode::AuthenticationRequired);
}

#[tokio::test]
async fn a_device_that_was_signed_out_while_it_was_locked_and_offline_keeps_nothing() {
    let device = device().await;
    device.server.state().offline = true;
    device.accept(device.edit("bank", "Never sent")).await;
    device.lock().await;
    device.settle().await;
    let device = device.crash_and_restart().await;
    device.server.end_sessions(Some("DEVICE_SIGNED_OUT"));
    device.advance(60_000).await;
    assert!(device.disk.stored().await.contains("bank"));

    device.server.state().offline = false;
    device.advance(5 * 60_000).await;

    assert_nothing_is_left(&device, AccountWaitingReason::DeviceSignedOut).await;
    // It is no secret how to come back.
    device.request(full_sign_in(PASSWORD)).await.unwrap();
    device.settle().await;
    assert_eq!(device.status().waiting_reason, None);
    let state = device.runtime.require_snapshot(&account()).unwrap();
    assert!(state.item("bank").is_some() && state.operations.is_empty());
}

#[tokio::test]
async fn an_open_device_closes_at_once() {
    #[derive(Default)]
    struct Publication {
        resumed: Mutex<Vec<AccountId>>,
        withdrawn: Mutex<Vec<Option<AccountId>>>,
    }

    #[async_trait::async_trait]
    impl DesktopPublication for Publication {
        async fn resume(&self, accounts: &[AccountId]) {
            *self.resumed.lock().unwrap() = accounts.to_vec();
        }
        async fn withdraw(&self, removed: Option<&AccountId>) {
            self.withdrawn.lock().unwrap().push(removed.cloned());
        }
    }

    for (code, reason) in [
        ("DEVICE_SIGNED_OUT", AccountWaitingReason::DeviceSignedOut),
        ("REMOVED_FROM_TEAM", AccountWaitingReason::RemovedFromTeam),
        ("ACCOUNT_DELETED", AccountWaitingReason::AccountDeleted),
    ] {
        let device = device().await;
        {
            let mut access = device.runtime.access();
            let identity = access.account(&account()).identity.as_mut().unwrap();
            identity.server_url = crate::LOCAL_ORIGIN.into();
        }
        let publication = Arc::new(Publication::default());
        device
            .runtime
            .install_desktop_publication(publication.clone())
            .await
            .unwrap();
        assert_eq!(*publication.resumed.lock().unwrap(), [account()]);
        device.server.end_sessions(Some(code));
        device.server.hint();
        device.settle().await;
        // The Server restarts in the same process, before Core finishes removal on next launch.
        device
            .runtime
            .install_desktop_publication(publication.clone())
            .await
            .unwrap();
        let withdrawn = publication.withdrawn.lock().unwrap().clone();
        let resumed = publication.resumed.lock().unwrap().clone();
        if reason == AccountWaitingReason::AccountDeleted {
            assert_eq!(withdrawn, [Some(account())]);
            assert!(resumed.is_empty());
        } else {
            assert!(withdrawn.is_empty());
            assert_eq!(resumed, [account()]);
        }
        assert_nothing_is_left(&device, reason).await;
    }
}

/// The page still says why, also after somebody was in another tab. The next start has nothing to show.
#[tokio::test]
async fn nothing_of_a_deleted_account_is_left_after_the_next_start() {
    let device = device().await;
    device.server.end_sessions(Some("ACCOUNT_DELETED"));
    device.server.hint();
    device.settle().await;
    let recheck = device.request(RuntimeRequest::RecheckDevice).await.unwrap();
    let nothing_to_do = RuntimeResponse::DeviceRechecked {
        restart_required: false,
    };
    assert_eq!(recheck, nothing_to_do);
    assert_nothing_is_left(&device, AccountWaitingReason::AccountDeleted).await;

    let device = device.crash_and_restart().await;

    assert!(device.runtime.replica.snapshot(&account()).is_none());
    let left = device.disk.documents.values.lock().unwrap();
    let left: Vec<_> = left.iter().map(|((_, key), value)| (key, value)).collect();
    let names_it = |text: &str| text.contains(EMAIL) || text.contains(account().as_str());
    let of_it = left
        .iter()
        .filter(|(key, value)| names_it(key) || names_it(value));
    assert_eq!(of_it.count(), 0, "{left:?}");
}

/// The Server refuses every sign-in to it, which alone looks like a wrong password.
#[tokio::test]
async fn an_unlock_says_that_the_account_was_deleted_on_another_device() {
    let device = device().await;
    device.lock().await;
    device.server.end_sessions(Some("ACCOUNT_DELETED"));
    device.server.state().change_password("nobody knows it");

    let refused = device.enter_password(PASSWORD).await.unwrap_err();

    assert_eq!(refused.code, RuntimeErrorCode::AccountDeleted);
    assert!(device.runtime.replica.snapshot(&account()).is_none());
    assert!(!device.disk.stored().await.contains("bank"));
}

/// The page hears only that the Session is over. Core asks why.
#[tokio::test]
async fn it_does_not_matter_which_request_hears_it_first() {
    let device = device().await;
    device.server.state().stalled = Some("/teams".into());
    let page = RuntimeRequest::ReadTeamPage {
        account_id: account(),
    };
    let hanging = device.begin(page, None);
    device.settle().await;
    device.server.end_sessions(Some("DEVICE_SIGNED_OUT"));
    device.server.change(|state| state.stalled = None);
    device.settle().await;
    assert!(hanging.await.unwrap().is_err());
    assert_nothing_is_left(&device, AccountWaitingReason::DeviceSignedOut).await;
}

#[tokio::test]
async fn every_other_end_of_a_session_keeps_everything() {
    let device = device().await;
    device.server.state().offline = true;
    device.accept(device.edit("bank", "Not sent yet")).await;
    device.server.end_sessions(None);
    device.server.state().offline = false;
    device.advance(5 * 60_000).await;

    let status = device.status();
    assert_eq!(status.access, AccountAccessState::Unlocked);
    let reason = AccountWaitingReason::ReauthenticationRequired;
    assert_eq!(status.waiting_reason, Some(reason));
    assert_eq!(titles(&device), ["Not sent yet"]);

    device.lock().await;
    device.advance(60 * 60_000).await;
    assert_eq!(device.status().access, AccountAccessState::Locked);
    assert!(device.disk.stored().await.contains("bank"));
    device.enter_password(PASSWORD).await.unwrap();
    device.deliver().await;
    assert_eq!(device.server.contents().len(), 1);
    assert_eq!(titles(&device), ["Not sent yet"]);
}

#[tokio::test]
async fn a_sign_out_says_before_what_is_lost_and_leaves_nothing() {
    let device = device().await;
    assert_eq!(device.status().unsent_changes, 0);
    device.server.state().offline = true;
    device.accept(device.edit("bank", "Never sent")).await;
    device.accept(create(HOME, "Shop")).await;
    assert_eq!(device.status().unsent_changes, 2);
    device.lock().await;
    assert_eq!(device.status().unsent_changes, 2);

    let sign_out = RuntimeRequest::SignOut {
        account_id: account(),
    };
    device.request(sign_out).await.unwrap();

    assert_eq!(device.status().unsent_changes, 0);
    let stored = device.disk.stored().await;
    assert!(!stored.contains("bank") && !stored.contains("encryptedData"));
}

/// Its Session ended long before, so the Server cannot tell it at the next request.
#[tokio::test]
async fn a_locked_account_leaves_nothing_on_a_device_that_did_not_hear_of_the_removal() {
    let device = device().await;
    device.server.end_sessions(None);
    device.server.state().team.locked.push(USER.into());
    device.lock().await;

    let refused = device.enter_password("not the password").await.unwrap_err();
    assert_eq!(refused.code, RuntimeErrorCode::CredentialsRejected);
    assert_eq!(device.status().access, AccountAccessState::Locked);
    let refused = device.enter_password(PASSWORD).await.unwrap_err();
    assert_eq!(refused.code, RuntimeErrorCode::AccountLocked);

    assert_nothing_is_left(&device, AccountWaitingReason::RemovedFromTeam).await;
    let refused = device.request(full_sign_in(PASSWORD)).await.unwrap_err();
    assert_eq!(refused.code, RuntimeErrorCode::AccountLocked);
    device.server.state().team.locked.clear();
    device.request(full_sign_in(PASSWORD)).await.unwrap();
    device.settle().await;
    assert_eq!(titles(&device), ["Bank"]);
}

/// The process ends at every write of a sign-out. After the next start the Account is as it was, or nothing of it is
/// left, neither its Items nor what opens it.
#[tokio::test]
async fn an_interrupted_sign_out_is_finished_by_the_next_start() {
    let mut was_interrupted = false;
    for writes in 0.. {
        let device = device().await;
        device.disk.stop_after(writes);
        let sign_out = RuntimeRequest::SignOut {
            account_id: account(),
        };
        let signing_out = device.begin(sign_out, None);
        device.settle().await;
        let is_finished = signing_out.is_finished();
        signing_out.abort();

        let device = device.crash_and_restart().await;
        let stored = device.everything_stored().await;
        let when = format!("after {writes} writes");
        if device.status().access == AccountAccessState::Locked {
            assert!(!is_finished && stored.contains("encryptedData"), "{when}");
            continue;
        }
        assert_eq!(device.status().access, AccountAccessState::SignedOut);
        for left in [SECRET_KEY, "session-token", "encryptedData"] {
            assert!(!stored.contains(left), "{when}: {left} is still there");
        }
        let refused = device.enter_password(PASSWORD).await.unwrap_err();
        assert_eq!(refused.code, RuntimeErrorCode::AuthenticationRequired);
        was_interrupted |= !is_finished;
        if is_finished {
            break;
        }
    }
    assert!(was_interrupted);

    // Whoever signs in again is not signed out by the next start.
    let device = device().await;
    let account_id = account();
    device
        .request(RuntimeRequest::SignOut { account_id })
        .await
        .unwrap();
    device.request(full_sign_in(PASSWORD)).await.unwrap();
    let device = device.crash_and_restart().await;
    assert_eq!(device.status().access, AccountAccessState::Locked);
}
