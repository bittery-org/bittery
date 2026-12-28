//! Signing in, and unlocking with the master password: what is stored in which order, and what an
//! interruption leaves behind.
use super::test_runtime::*;
use super::test_server::*;
use super::*;

const HOME: &str = "vault-home";
const NEW_PASSWORD: &str = "another master password";

fn server() -> Arc<TestServer> {
    let server = TestServer::new();
    server.add_vault(HOME, Holds::AsOwner);
    server.add_item(HOME, "mail", &login("Mail"));
    server
}

async fn device() -> TestRuntime {
    TestRuntime::start(&server()).await
}

fn code<T: std::fmt::Debug>(result: Result<T, RuntimeError>) -> RuntimeErrorCode {
    result.unwrap_err().code
}

fn installed(device: &TestRuntime) -> Vec<(AccountId, AccountAccessState)> {
    let status = ObservationRequest::RuntimeStatus { account_id: None };
    let RuntimeProjection::RuntimeStatus(status) = device.runtime.shown(&status).unwrap() else {
        unreachable!()
    };
    let accounts = status.accounts.into_iter();
    accounts
        .map(|account| (account.account_id, account.access))
        .collect()
}

#[tokio::test]
async fn a_first_sign_in_opens_the_account_and_stores_nothing_in_the_clear() {
    let device = TestRuntime::empty(&server()).await;
    let RuntimeResponse::SignedIn { account_id, .. } =
        device.request(full_sign_in(PASSWORD)).await.unwrap()
    else {
        panic!("a sign-in names its Account")
    };

    assert_eq!(
        installed(&device),
        [(account_id.clone(), AccountAccessState::Unlocked)]
    );
    let session = device.runtime.opened(&account_id).unwrap();
    assert_eq!(session.shown().items.len(), 1);
    drop(session);
    let stored = device.everything_stored().await;
    assert!(!stored.contains(PASSWORD) && !stored.contains("\"Mail\""));

    let restarted = device.crash_and_restart().await;
    assert_eq!(
        installed(&restarted),
        [(account_id, AccountAccessState::Locked)]
    );
}

#[tokio::test]
async fn wrong_credentials_change_nothing() {
    let device = device().await;
    device.lock().await;
    let before = device.everything_stored().await;
    let malformed = RuntimeRequest::SignIn {
        server_url: HOME_SERVER.into(),
        email: EMAIL.into(),
        master_password: PASSWORD.into(),
        secret_key: "no secret key".into(),
        insecure_transport_confirmed: false,
    };
    for request in [
        quick_unlock(NEW_PASSWORD),
        full_sign_in(NEW_PASSWORD),
        malformed,
    ] {
        let refused = code(device.request(request).await);
        assert_eq!(refused, RuntimeErrorCode::CredentialsRejected);
    }
    assert_eq!(device.everything_stored().await, before);
    device.server.state().offline = true;
    let refused = code(device.enter_password(NEW_PASSWORD).await);
    assert_eq!(refused, RuntimeErrorCode::CredentialsRejected);
    // Without the Server this Device counts the tries, and stores nothing else.
    device.forget_wrong_passwords();
    assert_eq!(device.everything_stored().await, before);
    assert_eq!(device.status().access, AccountAccessState::Locked);
}

/// The power goes out at every write, one after the other. Afterwards the old sign-in or the new one
/// counts, the Account can be opened, and no unsent change is lost.
#[tokio::test]
async fn an_interrupted_sign_in_leaves_an_account_that_opens() {
    for writes in 0.. {
        let device = device().await;
        device.server.state().offline = true;
        device.accept(create(HOME, "Unsent")).await;
        device.server.change(|state| {
            state.offline = false;
            state.writes_fail = true;
        });
        device.lock().await;
        device.settle().await;
        device.disk.stop_after(writes);

        let signing_in = device.begin(full_sign_in(PASSWORD), None);
        device.settle().await;
        if signing_in.is_finished() {
            signing_in.await.unwrap().unwrap();
            assert!(writes > 6, "only {writes} writes");
            return;
        }
        signing_in.abort();

        let device = device.crash_and_restart().await;
        let accounts = installed(&device);
        assert_eq!(accounts.len(), 1, "after {writes} writes");
        if accounts[0].1 == AccountAccessState::Locked {
            device.enter_password(PASSWORD).await.unwrap();
        } else {
            device.request(full_sign_in(PASSWORD)).await.unwrap();
        }
        device.settle().await;
        let session = device.runtime.opened(&account()).unwrap();
        let shown = session.shown().items.len();
        assert_eq!(shown, 2, "after {writes} writes");
        drop(session);
        let incarnations = device.incarnations_stored().await;
        assert_eq!(
            incarnations, 1,
            "after {writes} writes: nothing is left over"
        );
    }
}

/// A full disk answers. Then the Runtime goes on, and the same sign-in works afterwards.
#[tokio::test]
async fn a_sign_in_that_could_not_be_stored_can_be_repeated() {
    for request in [quick_unlock(PASSWORD), full_sign_in(PASSWORD)] {
        let device = device().await;
        device.lock().await;
        device.disk.is_full.store(true, Ordering::SeqCst);
        let failed = code(device.request(request.clone()).await);
        assert_eq!(failed, RuntimeErrorCode::StorageUnavailable);
        assert!(device.runtime.opened(&account()).is_none());

        device.disk.is_full.store(false, Ordering::SeqCst);
        device.request(request).await.unwrap();
        device.settle().await;
        assert_eq!(device.status().access, AccountAccessState::Unlocked);
    }
}

/// The same at every write of the sign-in.
#[tokio::test]
async fn a_sign_in_that_failed_halfway_can_be_repeated_without_a_new_start() {
    for writes in 0.. {
        let device = device().await;
        device.lock().await;
        device.disk.fail_after(writes);
        let answer = device.request(full_sign_in(PASSWORD)).await;
        device.disk.fail_after(None);
        if answer.is_ok() {
            assert!(writes > 5, "only {writes} writes");
            return;
        }
        assert!(device.runtime.opened(&account()).is_none());

        device.request(full_sign_in(PASSWORD)).await.unwrap();
        device.settle().await;

        assert_eq!(device.titles().len(), 1, "after {writes} writes");
        assert_eq!(device.incarnations_stored().await, 1);
    }
}

/// Another User on the same Server is another Account, and the same one never appears twice.
#[tokio::test]
async fn signing_in_again_keeps_the_account_and_what_waits() {
    let device = device().await;
    device.server.state().writes_fail = true;
    device.accept(create(HOME, "Unsent")).await;

    device.request(full_sign_in(PASSWORD)).await.unwrap();
    device.settle().await;

    assert_eq!(
        installed(&device),
        [(account(), AccountAccessState::Unlocked)]
    );
    assert_eq!(device.titles().len(), 2);
    device.server.state().writes_fail = false;
    device.deliver().await;
    assert_eq!(device.server.contents().len(), 2);
}

/// Without a Vault there is no key that would not open any more.
#[tokio::test]
async fn new_credentials_lock_every_other_tab_also_without_a_vault() {
    let server = TestServer::new();
    let first = TestRuntime::start(&server).await;
    let second = first.another_tab().await;
    for tab in [&first, &second] {
        tab.lock().await;
        tab.enter_password(PASSWORD).await.unwrap();
        tab.settle().await;
    }
    second.recheck().await;
    second.unlock().await;
    server.state().change_password(NEW_PASSWORD);

    first.enter_password(NEW_PASSWORD).await.unwrap();
    first.settle().await;

    assert_eq!(first.status().access, AccountAccessState::Unlocked);
    second.recheck().await;
    assert_eq!(second.status().access, AccountAccessState::Locked);
    second.enter_password(NEW_PASSWORD).await.unwrap();
    first.recheck().await;
    assert_eq!(first.status().access, AccountAccessState::Unlocked);
}

/// Somebody whose Session at the Server ended enters the same password while the Account is open.
#[tokio::test]
async fn entering_the_password_again_closes_nothing() {
    let device = device().await;
    device.enter_password(PASSWORD).await.unwrap();
    let opened = Arc::downgrade(&device.runtime.opened(&account()).unwrap());
    device.server.state().end_sessions();
    device.request(members_page()).await.unwrap_err();
    assert!(device.status().waiting_reason.is_some());

    device.enter_password(PASSWORD).await.unwrap();
    device.settle().await;

    assert!(opened.upgrade().is_some());
    assert_eq!(device.status().waiting_reason, None);
    assert_eq!(device.titles().len(), 1);
    device.request(members_page()).await.unwrap();
}

#[tokio::test]
async fn several_accounts_open_with_one_password_and_say_what_failed() {
    let (server, other) = (server(), server());
    other.state().change_password(NEW_PASSWORD);
    let device = TestRuntime::start_with_two_accounts(&server, &other).await;
    let locked = RuntimeRequest::Lock {
        account_id: other_account(),
    };
    device.request(locked).await.unwrap();
    let request = RuntimeRequest::QuickUnlockAccounts {
        account_ids: vec![account(), other_account(), account(), "unknown".into()],
        master_password: PASSWORD.into(),
    };
    let RuntimeResponse::AccountsUnlocked { accounts } = device.request(request).await.unwrap()
    else {
        panic!("it answers for every Account")
    };
    let failures: Vec<_> = accounts.iter().map(|account| account.failure).collect();
    assert_eq!(
        failures,
        [
            None,
            Some(RuntimeErrorCode::CredentialsRejected),
            Some(RuntimeErrorCode::AccountMissing)
        ]
    );
    assert_eq!(device.runtime.unlocked_accounts(), [account()]);
}

/// The old password still fits here, so only the Server can say that it was changed. It is asked once.
#[tokio::test]
async fn an_account_with_a_new_password_elsewhere_is_tried_once() {
    let (server, other) = (server(), server());
    let device = TestRuntime::start_with_two_accounts(&server, &other).await;
    let account_id = other_account();
    device
        .request(RuntimeRequest::Lock { account_id })
        .await
        .unwrap();
    other.state().change_password(NEW_PASSWORD);
    let attempts = || {
        let state = other.state();
        let asked = state.received.iter();
        asked.filter(|it| it.path.ends_with("/finish")).count()
    };
    let before = attempts();
    for _ in 0..2 {
        let request = RuntimeRequest::QuickUnlockAccounts {
            account_ids: vec![other_account()],
            master_password: PASSWORD.into(),
        };
        let answer = device.request(request).await.unwrap();
        let RuntimeResponse::AccountsUnlocked { accounts } = answer else {
            panic!("it answers for every Account")
        };
        let failure = accounts[0].failure;
        assert_eq!(failure, Some(RuntimeErrorCode::CredentialsRejected));
    }
    assert_eq!(attempts(), before + 1);
}

/// Whoever opens one Account does not try its password at the Servers of all others.
#[tokio::test]
async fn a_password_that_does_not_fit_here_is_not_tried_at_another_server() {
    let (server, other) = (server(), server());
    let device = TestRuntime::start_with_two_accounts(&server, &other).await;
    device
        .request(RuntimeRequest::Lock {
            account_id: other_account(),
        })
        .await
        .unwrap();
    let before = other.state().received.len();
    let request = RuntimeRequest::QuickUnlockAccounts {
        account_ids: vec![other_account()],
        master_password: NEW_PASSWORD.into(),
    };
    let RuntimeResponse::AccountsUnlocked { accounts } = device.request(request).await.unwrap()
    else {
        panic!("it answers for every Account")
    };
    let failure = accounts[0].failure;
    assert_eq!(failure, Some(RuntimeErrorCode::CredentialsRejected));
    assert_eq!(other.state().received.len(), before);
}

/// The Lock of the second Account comes while the first one is still asked for.
#[tokio::test]
async fn a_lock_counts_for_an_account_whose_turn_has_not_come() {
    let (server, other) = (server(), server());
    let device = TestRuntime::start_with_two_accounts(&server, &other).await;
    let lock = |account_id| device.request(RuntimeRequest::Lock { account_id });
    server.state().stalled = Some("login-attempts".into());
    let request = RuntimeRequest::QuickUnlockAccounts {
        account_ids: vec![account(), other_account()],
        master_password: PASSWORD.into(),
    };
    let unlocking = device.begin(request, None);
    device.settle().await;

    lock(other_account()).await.unwrap();
    server.change(|state| state.stalled = None);

    let RuntimeResponse::AccountsUnlocked { accounts } = unlocking.await.unwrap().unwrap() else {
        panic!("it answers for every Account")
    };
    assert_eq!(accounts[1].failure, Some(RuntimeErrorCode::Cancelled));
    assert_eq!(device.runtime.unlocked_accounts(), [account()]);
}

/// A Server that asks for a weaker derivation than before gets no proof.
#[tokio::test]
async fn a_weaker_key_derivation_than_before_is_refused() {
    let device = device().await;
    device.lock().await;
    device.server.state().kdf_iterations = Some(1_000);
    for request in [quick_unlock(PASSWORD), full_sign_in(PASSWORD)] {
        let refused = code(device.request(request).await);
        assert_eq!(refused, RuntimeErrorCode::AuthenticationUnavailable);
    }
    let paths = device.server.last_requests();
    assert!(!paths.iter().any(|path| path.ends_with("/finish")));
}

/// Another device made it stronger. This one goes on with that, also without the Server.
#[tokio::test]
async fn a_stronger_key_derivation_than_before_is_kept() {
    let device = device().await;
    device.lock().await;
    device.server.change(|state| {
        state.kdf_iterations = Some(700_000);
        state.change_password(PASSWORD);
    });
    device.enter_password(PASSWORD).await.unwrap();
    device.settle().await;
    assert_eq!(device.titles().len(), 1);

    device.lock().await;
    device.server.state().offline = true;
    device.enter_password(PASSWORD).await.unwrap();
    assert_eq!(device.status().access, AccountAccessState::Unlocked);
}

/// A Recovery Key opens the key that the Server's number of iterations gives.
#[tokio::test]
async fn a_new_recovery_key_fits_a_stronger_key_derivation() {
    let device = device().await;
    device.server.change(|state| {
        state.kdf_iterations = Some(700_000);
        state.change_password(PASSWORD);
    });
    let prepare = RuntimeRequest::PrepareAccountKey {
        account_id: account(),
        current_master_password: PASSWORD.into(),
        kind: crate::AccountKeyKind::RecoveryKey,
    };
    let RuntimeResponse::AccountKeyPrepared { key, .. } = device.request(prepare).await.unwrap()
    else {
        panic!("the key must be answered")
    };
    let change = RuntimeRequest::ChangeCredentials {
        account_id: account(),
        current_master_password: PASSWORD.into(),
        change: crate::CredentialChange::RecoveryKey,
    };
    device.request(change).await.unwrap();

    let state = device.server.state();
    let mut sent = state.received.iter();
    let sent = sent.rfind(|request| request.path.ends_with("/recovery-key"));
    let sealed = sent.unwrap().json()["encryptedMasterKey"].clone();
    let sealed = serde_json::from_str(sealed.as_str().unwrap()).unwrap();
    let master_key = bittery_crypto_core::decrypt_master_key(&sealed, &key, EMAIL).unwrap();
    let opened = bittery_crypto_core::derive_keys_from_master_key(&master_key, EMAIL).unwrap();
    assert_eq!(
        opened.master_unlock_key,
        state.credentials.master_unlock_key
    );
}

#[tokio::test]
async fn travel_mode_goes_off_only_with_the_password_and_without_a_new_session() {
    let device = device().await;
    device.server.hide_vaults(&["another-vault"]);
    device.settle().await;
    let sessions = device.server.state().open_sessions();
    let turn_off = |password: &str| RuntimeRequest::DisableTravelMode {
        account_id: account(),
        master_password: password.into(),
    };

    let refused = device.request(turn_off(NEW_PASSWORD)).await;
    assert!(!matches!(
        refused,
        Ok(RuntimeResponse::TravelMode {
            result: crate::TravelModeCommandResult::Confirmed,
            ..
        })
    ));
    assert!(device.server.state().staying.is_some());

    let confirmed = device.request(turn_off(PASSWORD)).await.unwrap();
    assert!(matches!(
        confirmed,
        RuntimeResponse::TravelMode {
            result: crate::TravelModeCommandResult::Confirmed,
            ..
        }
    ));
    assert!(device.server.state().staying.is_none());
    assert_eq!(device.server.state().open_sessions(), sessions);
}

/// The next sign-in derives the keys with the email address that is stored here.
#[tokio::test]
async fn a_server_that_names_another_email_address_is_refused() {
    let server = server();
    server.state().names_email = "somebody@example.com".into();
    let device = TestRuntime::empty(&server).await;
    let refused = device.request(full_sign_in(PASSWORD)).await;
    assert_eq!(code(refused), RuntimeErrorCode::AuthenticationUnavailable);
    assert!(installed(&device).is_empty());

    // Another spelling is the same address.
    server.state().names_email = "User-1@Example.com".into();
    device.request(full_sign_in(PASSWORD)).await.unwrap();
}
