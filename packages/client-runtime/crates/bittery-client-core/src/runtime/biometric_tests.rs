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
    answer: Mutex<BiometricPromptResult>,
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

    async fn authenticate(
        &self,
        _: &str,
        cancellation: RequestCancellation,
    ) -> BiometricPromptResult {
        self.prompts.fetch_add(1, Ordering::SeqCst);
        *self.shown.lock().unwrap() = Some(cancellation);
        self.person.acquire().await.unwrap().forget();
        *self.answer.lock().unwrap()
    }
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
        answer: Mutex::new(BiometricPromptResult::Authenticated),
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
