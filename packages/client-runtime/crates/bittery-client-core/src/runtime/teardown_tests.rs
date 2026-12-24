//! Removing an Account and wiping the Device. Whatever happens in between, nothing is ever reported
//! as gone that is still there.
use super::test_runtime::*;
use super::test_server::*;
use super::*;

const HOME: &str = "vault-home";

async fn device() -> TestRuntime {
    let server = TestServer::new();
    server.add_vault(HOME, Holds::AsOwner);
    server.add_item(HOME, "mail", &login("Mail"));
    TestRuntime::start(&server).await
}

fn removal() -> RuntimeRequest {
    RuntimeRequest::RemoveAccount {
        account_id: account(),
    }
}

fn status(answer: RuntimeResponse) -> TeardownStatus {
    match answer {
        RuntimeResponse::Teardown { status, .. } => status,
        other => panic!("expected a Teardown, got {other:?}"),
    }
}

async fn assert_gone(device: &TestRuntime, when: &str) {
    let left = device.everything_stored().await;
    for name in [EMAIL, SECRET_KEY, "session-token", HOME] {
        assert!(!left.contains(name), "{when}: {name} is still in {left}");
    }
}

/// The power goes out at every write. The next start finishes the removal or shows the Account, and
/// then the person repeats it.
#[tokio::test]
async fn an_interrupted_removal_is_finished_or_can_be_repeated() {
    for ending in [removal(), RuntimeRequest::Wipe] {
        for writes in 0.. {
            let device = device().await;
            device.disk.stop_after(writes);
            let removing = device.begin(ending.clone(), None);
            device.settle().await;
            if removing.is_finished() {
                let answer = removing.await.unwrap().unwrap();
                assert_eq!(status(answer), TeardownStatus::Complete);
                assert_gone(&device, "after the removal").await;
                assert!(writes > 3, "only {writes} writes");
                break;
            }
            removing.abort();
            let when = format!("after {writes} writes");

            // A Device that was wiped halfway does not open as an empty one.
            let (device, opened) = device.crash_and_try_again().await;
            let is_listed = device.runtime.replica.snapshot(&account()).is_some();
            if opened.is_err() || is_listed {
                assert!(opened.is_ok() || ending == RuntimeRequest::Wipe, "{when}");
                let answer = device.request(ending.clone()).await.unwrap();
                assert_eq!(status(answer), TeardownStatus::Complete, "{when}");
            }
            assert_gone(&device, &when).await;
        }
    }
}

#[tokio::test]
async fn removing_one_account_leaves_the_other_one_alone() {
    let server = TestServer::new();
    server.add_vault(HOME, Holds::AsOwner);
    let other = TestServer::new();
    other.add_vault("other-vault", Holds::AsOwner);
    let device = TestRuntime::start_with_two_accounts(&server, &other).await;

    let answer = device.request(removal()).await.unwrap();

    assert_eq!(status(answer), TeardownStatus::Complete);
    assert_eq!(device.runtime.unlocked_accounts(), [other_account()]);
    let left = device.runtime.opened(&other_account()).unwrap();
    assert!(left
        .shown()
        .state
        .as_ref()
        .unwrap()
        .vault("other-vault")
        .is_some());
    drop(left);
    let missing = device.request(create(HOME, "Late")).await.unwrap_err();
    assert_eq!(missing.code, RuntimeErrorCode::AccountMissing);
}

/// Whatever observes the Account hears nothing more of it, and nobody starts to.
#[tokio::test]
async fn a_removed_account_can_be_signed_in_to_again_like_a_new_one() {
    let device = device().await;
    device.request(removal()).await.unwrap();
    let observed = device.runtime.observe(
        ObservationRequest::RuntimeStatus {
            account_id: Some(account()),
        },
        Arc::new(NoHostObserver),
    );
    assert_eq!(
        observed.err().unwrap().code,
        RuntimeErrorCode::AccountMissing
    );

    let RuntimeResponse::SignedIn { account_id, .. } =
        device.request(full_sign_in(PASSWORD)).await.unwrap()
    else {
        panic!("a sign-in names its Account")
    };
    assert_ne!(account_id, account());
    let session = device.runtime.opened(&account_id).unwrap();
    assert_eq!(session.shown().items.len(), 1);
}

struct NoHostObserver;

impl ObservationSink for NoHostObserver {
    fn publish(&self, _: RuntimeProjection) {}
    fn retract(&self) {}
}

#[tokio::test]
async fn a_removal_without_a_name_touches_nothing() {
    let device = device().await;
    let before = device.everything_stored().await;
    let nameless = RuntimeRequest::RemoveAccount {
        account_id: "".into(),
    };
    assert!(device.request(nameless).await.is_err());
    assert_eq!(device.everything_stored().await, before);
}
