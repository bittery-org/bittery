//! Unlocking with a fingerprint or a face. The host only shows the prompt, and Core decides the rest.
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::{BiometricFailure, BiometricHardware};

const HOME: &str = "vault-home";
const DAY: u64 = 24 * 3_600_000;

/// A sensor, and a person who takes as long as the test says.
struct Sensor {
    prompts: AtomicU64,
    shown: Mutex<Option<RequestCancellation>>,
    person: tokio::sync::Semaphore,
}

#[async_trait::async_trait]
impl BiometricPort for Sensor {
    async fn hardware(&self) -> Result<BiometricHardware, RuntimeError> {
        Ok(BiometricHardware {
            has_hardware: true,
            is_enrolled: true,
            kind: None,
        })
    }

    async fn seal(&self, _: &AccountId, secret: &[u8]) -> Result<Vec<u8>, RuntimeError> {
        Ok(secret.to_vec())
    }

    async fn open(
        &self,
        _: &AccountId,
        sealed: &[u8],
        _: &str,
        cancellation: RequestCancellation,
    ) -> Result<Zeroizing<Vec<u8>>, BiometricPromptResult> {
        self.prompts.fetch_add(1, Ordering::SeqCst);
        *self.shown.lock().unwrap() = Some(cancellation);
        self.person.acquire().await.unwrap().forget();
        Ok(Zeroizing::new(sealed.to_vec()))
    }

    async fn forget(&self, _: &AccountId) {}
}

async fn device() -> (TestRuntime, Arc<Sensor>) {
    let server = TestServer::new();
    for vault_id in [HOME, "vault-work"] {
        server.add_vault(vault_id, Holds::AsOwner);
        server.add_item(vault_id, &format!("item-of-{vault_id}"), &login(vault_id));
    }
    let device = TestRuntime::start(&server).await;
    let sensor = Arc::new(Sensor {
        prompts: AtomicU64::new(0),
        shown: Mutex::default(),
        person: tokio::sync::Semaphore::new(1_000),
    });
    device.runtime.install_biometric_port(sensor.clone());
    assert!(turn(&device, true).await.unwrap());
    device.lock().await;
    (device, sensor)
}

async fn turn(device: &TestRuntime, enabled: bool) -> Result<bool, RuntimeError> {
    let request = RuntimeRequest::SetBiometricEnabled {
        account_id: account(),
        enabled,
    };
    let RuntimeResponse::BiometricEnabled { enabled, .. } = device.request(request).await? else {
        panic!("it says what is set now")
    };
    Ok(enabled)
}

fn unlock() -> RuntimeRequest {
    RuntimeRequest::BiometricUnlock {
        account_id: account(),
        prompt_message: "Unlock Bittery".into(),
    }
}

fn failure(answer: Result<RuntimeResponse, RuntimeError>) -> Option<BiometricFailure> {
    match answer.unwrap() {
        RuntimeResponse::BiometricUnlock { accounts } => accounts[0].failure,
        other => panic!("expected a biometric answer, got {other:?}"),
    }
}

fn access(device: &TestRuntime) -> AccountAccessState {
    device.status().access
}

#[tokio::test]
async fn a_finger_opens_the_account_with_the_session_that_is_here() {
    let (device, sensor) = device().await;
    let sign_ins = device.server.state().open_sessions();

    assert_eq!(failure(device.request(unlock()).await), None);
    device.settle().await;

    assert_eq!(access(&device), AccountAccessState::Unlocked);
    assert_eq!(device.titles().len(), 2);
    assert_eq!(sensor.prompts.load(Ordering::SeqCst), 1);
    assert_eq!(device.server.state().open_sessions(), sign_ins);
    // Another one asks again, however short the time in between was.
    device.lock().await;
    assert_eq!(failure(device.request(unlock()).await), None);
    assert_eq!(sensor.prompts.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn only_an_unlocked_account_turns_it_on_and_nothing_stays_after_it_is_off() {
    let (device, _) = device().await;
    let refused = turn(&device, true).await.unwrap_err();
    assert_eq!(refused.code, RuntimeErrorCode::AuthenticationRequired);
    assert!(device
        .everything_stored()
        .await
        .contains("biometric-unlock"));

    assert!(!turn(&device, false).await.unwrap());

    assert!(!device
        .everything_stored()
        .await
        .contains("biometric-unlock"));
    let failed = failure(device.request(unlock()).await);
    assert_eq!(failed, Some(BiometricFailure::NotEnabled));
}

#[tokio::test]
async fn the_password_is_asked_for_when_it_was_not_entered_for_long() {
    for (period_ms, passed_ms) in [(0, 0), (2 * DAY as i64, 2 * DAY), (-1, 15 * DAY)] {
        let (device, sensor) = device().await;
        let period = RuntimeRequest::SetMasterPasswordReentryPeriod { period_ms };
        device.request(period).await.unwrap();
        device.advance(passed_ms).await;

        let failed = failure(device.request(unlock()).await);

        assert_eq!(failed, Some(BiometricFailure::PasswordRequired));
        assert_eq!(sensor.prompts.load(Ordering::SeqCst), 0);
    }
}

/// The Server gives the apps thirty days, and renews them after half of that.
#[tokio::test]
async fn whoever_comes_every_day_is_asked_for_the_password_only_when_they_want_it() {
    let (device, _) = device().await;
    let never = RuntimeRequest::SetMasterPasswordReentryPeriod { period_ms: -1 };
    device.request(never).await.unwrap();
    device.server.state().session_ms = 30 * DAY;
    device.enter_password(PASSWORD).await.unwrap();
    for day in 1..=40 {
        device.lock().await;
        device.advance(DAY).await;
        assert_eq!(failure(device.request(unlock()).await), None, "day {day}");
        device.settle().await;
    }
}

#[tokio::test]
async fn a_password_that_was_entered_in_the_future_does_not_count() {
    let (device, sensor) = device().await;
    device.set_clock_back(DAY / 24);

    let failed = failure(device.request(unlock()).await);

    assert_eq!(failed, Some(BiometricFailure::PasswordRequired));
    assert_eq!(sensor.prompts.load(Ordering::SeqCst), 0);
}

/// The Device has seen a later time already. Only the master password says that the clock is right now.
#[tokio::test]
async fn a_clock_that_was_set_back_does_not_put_the_password_off() {
    for restarts in [false, true] {
        let (mut device, sensor) = device().await;
        let period = RuntimeRequest::SetMasterPasswordReentryPeriod {
            period_ms: 7 * DAY as i64,
        };
        device.request(period).await.unwrap();
        device.server.state().session_ms = 30 * DAY;
        device.enter_password(PASSWORD).await.unwrap();
        device.lock().await;
        device.advance(6 * DAY).await;
        assert_eq!(failure(device.request(unlock()).await), None);
        device.lock().await;
        device.advance(2 * DAY).await;
        let due = Some(BiometricFailure::PasswordRequired);
        assert_eq!(failure(device.request(unlock()).await), due);

        device.set_clock_back(5 * DAY);
        if restarts {
            device = device.crash_and_restart().await;
            device.runtime.install_biometric_port(sensor.clone());
        }
        assert_eq!(failure(device.request(unlock()).await), due, "{restarts}");

        // Somebody has corrected the clock, and it stays like that.
        device.enter_password(PASSWORD).await.unwrap();
        device.lock().await;
        assert_eq!(failure(device.request(unlock()).await), None);
        // Every clock is a little wrong.
        device.lock().await;
        device.set_clock_back(60_000);
        assert_eq!(failure(device.request(unlock()).await), None);
    }
}

#[tokio::test]
async fn whoever_takes_too_long_at_the_prompt_enters_the_password() {
    let (device, sensor) = device().await;
    let period = RuntimeRequest::SetMasterPasswordReentryPeriod {
        period_ms: DAY as i64,
    };
    device.request(period).await.unwrap();
    sensor.person.forget_permits(1_000);
    let unlocking = device.begin(unlock(), None);
    device.settle().await;
    device.advance(DAY).await;
    sensor.person.add_permits(1);

    let failed = failure(unlocking.await.unwrap());
    assert_eq!(failed, Some(BiometricFailure::PasswordRequired));
}

#[tokio::test]
async fn a_lock_takes_the_prompt_away_and_a_late_finger_opens_nothing() {
    for ending in [
        RuntimeRequest::Lock {
            account_id: account(),
        },
        RuntimeRequest::SignOut {
            account_id: account(),
        },
        RuntimeRequest::RemoveAccount {
            account_id: account(),
        },
    ] {
        let (device, sensor) = device().await;
        sensor.person.forget_permits(1_000);
        let unlocking = device.begin(unlock(), None);
        device.settle().await;
        assert_eq!(sensor.prompts.load(Ordering::SeqCst), 1);

        device.request(ending).await.unwrap();
        device.settle().await;

        assert!(unlocking.is_finished(), "nobody waits for the person");
        let failed = failure(unlocking.await.unwrap());
        assert_eq!(failed, Some(BiometricFailure::AccountChanged));
        let shown = sensor.shown.lock().unwrap().take();
        assert!(shown.unwrap().is_cancelled(), "the prompt goes away");
        sensor.person.add_permits(1);
        device.settle().await;
        assert!(device.runtime.opened(&account()).is_none());
    }
}

#[tokio::test]
async fn a_lock_wins_at_every_moment_after_the_prompt() {
    let (device, _) = device().await;
    for step in 0.. {
        let steps = &device.server.steps;
        steps.stop_after(step);
        let mut unlocking = device.begin(unlock(), None);
        tokio::select! {
            biased;
            answer = &mut unlocking => {
                assert_eq!(failure(answer.unwrap()), None);
                assert!(step > 10, "only {step} steps");
                steps.go_on();
                return;
            }
            () = steps.reached() => {}
        }
        let locking = device.begin(
            RuntimeRequest::Lock {
                account_id: account(),
            },
            None,
        );
        for _ in 0..20 {
            tokio::task::yield_now().await;
        }
        steps.go_on();
        locking.await.unwrap().unwrap();

        assert!(device.runtime.opened(&account()).is_none(), "step {step}");
        assert!(failure(unlocking.await.unwrap()).is_some(), "step {step}");
        device.settle().await;
        assert_eq!(access(&device), AccountAccessState::Locked, "step {step}");
    }
}

#[tokio::test]
async fn turning_it_off_during_the_prompt_counts() {
    let (device, sensor) = device().await;
    sensor.person.forget_permits(1_000);
    let unlocking = device.begin(unlock(), None);
    device.settle().await;
    turn(&device, false).await.unwrap();
    sensor.person.add_permits(1);

    let failed = failure(unlocking.await.unwrap());

    assert_eq!(failed, Some(BiometricFailure::NotEnabled));
    assert_eq!(access(&device), AccountAccessState::Locked);
}

/// Travel mode may have been turned on elsewhere since the last time.
#[tokio::test]
async fn a_newly_hidden_vault_is_gone_after_the_unlock_and_stays_hidden_offline() {
    let (device, _) = device().await;
    device.server.hide_vaults(&[HOME]);
    for is_offline in [false, true] {
        device.server.state().offline = is_offline;
        assert_eq!(failure(device.request(unlock()).await), None);
        let titles = device.titles();
        assert_eq!(titles.len(), 1);
        assert_eq!(titles[0].0, "vault-work");
        device.lock().await;
    }
}

#[tokio::test]
async fn a_session_that_the_server_ended_asks_for_the_password() {
    let (device, _) = device().await;
    device.server.state().end_sessions();
    let failed = failure(device.request(unlock()).await);
    assert_eq!(failed, Some(BiometricFailure::PasswordRequired));
}

#[tokio::test]
async fn a_host_without_a_sensor_says_so() {
    let server = TestServer::new();
    let device = TestRuntime::start(&server).await;
    let available = RuntimeRequest::BiometricAvailability {
        account_ids: vec![account()],
    };
    let RuntimeResponse::BiometricAvailability {
        hardware, accounts, ..
    } = device.request(available).await.unwrap()
    else {
        panic!("it says what is there")
    };
    assert!(!hardware.has_hardware);
    assert_eq!(accounts[0].failure, Some(BiometricFailure::Unavailable));
    assert!(!turn(&device, true).await.unwrap());
}

/// A system that keeps the key itself and releases a secret only at its own prompt, like the Android
/// Keystore, the Secure Enclave and Windows Hello.
#[derive(Default)]
struct Enclave {
    /// By Account: the number of its key. A sealed secret names the key it needs.
    keys: Mutex<HashMap<String, u8>>,
    made: AtomicU64,
    prompts: AtomicU64,
    refuses: Mutex<Option<BiometricPromptResult>>,
    /// It has a sensor and cannot bind a key to it.
    has_no_keys: std::sync::atomic::AtomicBool,
    /// It asks the person before it makes a key, and they do not answer.
    asks_for_a_new_key: std::sync::atomic::AtomicBool,
}

#[async_trait::async_trait]
impl BiometricPort for Enclave {
    async fn hardware(&self) -> Result<BiometricHardware, RuntimeError> {
        Ok(BiometricHardware {
            has_hardware: true,
            is_enrolled: true,
            kind: None,
        })
    }

    async fn seal(&self, account_id: &AccountId, secret: &[u8]) -> Result<Vec<u8>, RuntimeError> {
        if self.has_no_keys.load(Ordering::SeqCst) {
            return Err(RuntimeError::invariant("no key"));
        }
        if self.asks_for_a_new_key.load(Ordering::SeqCst) {
            std::future::pending::<()>().await;
        }
        let mut keys = self.keys.lock().unwrap();
        let make = || u8::try_from(self.made.fetch_add(1, Ordering::SeqCst)).unwrap();
        let key = *keys.entry(account_id.as_str().into()).or_insert_with(make);
        let sealed = secret.iter().map(|byte| byte ^ 0x5a);
        Ok([key].into_iter().chain(sealed).collect())
    }

    async fn open(
        &self,
        account_id: &AccountId,
        sealed: &[u8],
        _: &str,
        _: RequestCancellation,
    ) -> Result<Zeroizing<Vec<u8>>, BiometricPromptResult> {
        self.prompts.fetch_add(1, Ordering::SeqCst);
        if let Some(refused) = *self.refuses.lock().unwrap() {
            return Err(refused);
        }
        if self.keys.lock().unwrap().get(account_id.as_str()) != sealed.first() {
            return Err(BiometricPromptResult::Invalidated);
        }
        let opened = sealed[1..].iter().map(|byte| byte ^ 0x5a);
        Ok(Zeroizing::new(opened.collect()))
    }

    async fn forget(&self, account_id: &AccountId) {
        self.keys.lock().unwrap().remove(account_id.as_str());
    }
}

async fn device_with_enclave() -> (TestRuntime, Arc<Enclave>) {
    let server = TestServer::new();
    server.add_vault(HOME, Holds::AsOwner);
    server.add_item(HOME, "bank", &login("Bank"));
    let device = TestRuntime::start(&server).await;
    let enclave = Arc::new(Enclave::default());
    device.runtime.install_biometric_port(enclave.clone());
    assert!(turn(&device, true).await.unwrap());
    device.lock().await;
    (device, enclave)
}

#[tokio::test]
async fn a_bound_key_is_stored_only_sealed_and_opens_with_a_finger() {
    let (device, enclave) = device_with_enclave().await;
    let stored = device.everything_stored().await;
    assert!(stored.contains("sealedDeviceKey") && !stored.contains("\"deviceKey"));

    assert_eq!(failure(device.request(unlock()).await), None);
    assert_eq!(access(&device), AccountAccessState::Unlocked);
    assert_eq!(enclave.prompts.load(Ordering::SeqCst), 1);

    device.lock().await;
    *enclave.refuses.lock().unwrap() = Some(BiometricPromptResult::Cancelled);
    let failed = failure(device.request(unlock()).await);
    assert_eq!(failed, Some(BiometricFailure::Cancelled));
    assert_eq!(access(&device), AccountAccessState::Locked);
}

#[tokio::test]
async fn without_a_key_that_is_bound_to_it_biometric_unlock_stays_off() {
    let (device, enclave) = device_with_enclave().await;
    device.unlock().await;
    enclave.has_no_keys.store(true, Ordering::SeqCst);

    assert!(!turn(&device, true).await.unwrap());

    let stored = device.everything_stored().await;
    assert!(!stored.contains("biometric-unlock"));
    device.lock().await;
    let failed = failure(device.request(unlock()).await);
    assert_eq!(failed, Some(BiometricFailure::NotEnabled));
}

#[tokio::test]
async fn a_lock_does_not_wait_for_a_system_that_asks_before_it_makes_a_key() {
    let (device, enclave) = device_with_enclave().await;
    device.unlock().await;
    enclave.asks_for_a_new_key.store(true, Ordering::SeqCst);
    let enabling = device.begin(
        RuntimeRequest::SetBiometricEnabled {
            account_id: account(),
            enabled: true,
        },
        None,
    );
    device.settle().await;
    assert!(!enabling.is_finished());

    let locking = device.begin(
        RuntimeRequest::Lock {
            account_id: account(),
        },
        None,
    );
    device.settle().await;

    assert!(locking.is_finished(), "nobody waits for the person");
    assert_eq!(access(&device), AccountAccessState::Locked);
    assert!(enabling.await.unwrap().is_err());
}

/// The same key as for an unlock, so a mere yes of the system proves nothing here either.
#[tokio::test]
async fn a_browser_is_approved_only_if_the_finger_opens_the_key() {
    let (device, enclave) = device_with_enclave().await;
    device.unlock().await;
    let approve = || {
        let prompt_message = "Connect the browser".into();
        let proof = PersonProof::Biometrics { prompt_message };
        let accounts = [account()];
        let runtime = device.runtime.clone();
        async move { runtime.approve_browser(&accounts, proof).await.map(|_| ()) }
    };
    approve().await.unwrap();
    assert_eq!(enclave.prompts.load(Ordering::SeqCst), 1);

    enclave.keys.lock().unwrap().clear();
    let refused = approve().await.unwrap_err();
    assert_eq!(refused.code, RuntimeErrorCode::AccessDenied);
}

#[tokio::test]
async fn typing_the_password_seals_again_without_a_prompt() {
    let (device, enclave) = device_with_enclave().await;
    device.unlock().await;
    device.lock().await;
    assert_eq!(enclave.prompts.load(Ordering::SeqCst), 0);
    assert_eq!(failure(device.request(unlock()).await), None);
}

#[tokio::test]
async fn another_finger_turns_it_off_until_somebody_turns_it_on_again() {
    let (device, enclave) = device_with_enclave().await;
    *enclave.refuses.lock().unwrap() = Some(BiometricPromptResult::Invalidated);
    let failed = failure(device.request(unlock()).await);
    assert_eq!(failed, Some(BiometricFailure::EnrollmentChanged));
    let failed = failure(device.request(unlock()).await);
    assert_eq!(failed, Some(BiometricFailure::NotEnabled));
    assert!(enclave.keys.lock().unwrap().is_empty());

    *enclave.refuses.lock().unwrap() = None;
    device.unlock().await;
    assert!(turn(&device, true).await.unwrap());
    device.lock().await;
    assert_eq!(failure(device.request(unlock()).await), None);
}

#[tokio::test]
async fn the_system_keeps_no_key_of_an_account_that_left() {
    for leaving in [
        RuntimeRequest::SignOut {
            account_id: account(),
        },
        RuntimeRequest::RemoveAccount {
            account_id: account(),
        },
        RuntimeRequest::Wipe,
    ] {
        let (device, enclave) = device_with_enclave().await;
        device.request(leaving).await.unwrap();
        assert!(enclave.keys.lock().unwrap().is_empty());
    }

    // Somebody signed this Device out on another one.
    let (device, enclave) = device_with_enclave().await;
    device.unlock().await;
    device.server.end_sessions(Some("DEVICE_SIGNED_OUT"));
    device.server.hint();
    device.settle().await;
    assert_eq!(access(&device), AccountAccessState::SignedOut);
    assert!(enclave.keys.lock().unwrap().is_empty());
}

/// The finger was right, and the Server has not said yet what may be here.
#[cfg(feature = "mobile")]
#[tokio::test]
async fn a_finger_opens_nothing_after_somebody_has_left_who_wants_it_locked_then() {
    let (device, _) = device().await;
    let on_leaving = RuntimeRequest::SetInactivityTimeout {
        account_id: account(),
        timeout_ms: 0,
    };
    device.request(on_leaving).await.unwrap();
    device.server.state().stalled = Some("/travel-mode".into());
    let unlocking = device.begin(unlock(), None);
    device.settle().await;
    let left = RuntimeRequest::AppLeft {
        awaits_answer: false,
    };
    device.request(left).await.unwrap();

    device.server.change(|state| state.stalled = None);
    device.wait_a_while().await;

    let failed = failure(unlocking.await.unwrap());
    assert_eq!(failed, Some(BiometricFailure::AccountChanged));
    assert_eq!(access(&device), AccountAccessState::Locked);
}

/// Bad reception: the request goes out, and nothing comes back.
#[tokio::test]
async fn a_finger_waits_three_seconds_at_most_for_the_travel_policy() {
    let (device, _) = device().await;
    let sent = |device: &TestRuntime| {
        let state = device.server.state();
        let received = state.received.iter();
        let asked = received.filter(|it| it.path.ends_with("/travel-mode"));
        asked.count()
    };
    let before = sent(&device);
    device.server.state().stalled = Some("/".into());
    // Somebody begins a journey on another device, and this one does not hear of it yet.
    device.server.hide_vaults(&["vault-work"]);
    let unlocking = device.begin(unlock(), None);
    device.settle().await;
    assert_eq!(sent(&device), before + 1);
    device.advance(2_999).await;
    assert_eq!(access(&device), AccountAccessState::Locked);

    device.advance(1).await;
    assert!(unlocking.is_finished());
    assert_eq!(failure(unlocking.await.unwrap()), None);
    assert_eq!(access(&device), AccountAccessState::Unlocked);
    assert!(device.vault_ids().contains(&"vault-work".to_string()));

    // The answer still counts when it comes.
    device.server.change(|state| state.stalled = None);
    device.wait_a_while().await;
    assert!(!device.vault_ids().contains(&"vault-work".to_string()));
}

/// Then nobody knows what may be here.
#[tokio::test]
async fn a_device_that_never_heard_a_travel_policy_waits_for_one() {
    let (device, _) = device().await;
    device
        .runtime
        .edit_account(&account(), |state| state.travel_policy = None);
    device.server.state().stalled = Some("/".into());
    let unlocking = device.begin(unlock(), None);
    device.settle().await;
    device.advance(29_000).await;
    assert!(!unlocking.is_finished());
    device.server.change(|state| state.stalled = None);
    device.settle().await;
    assert_eq!(failure(unlocking.await.unwrap()), None);
}
