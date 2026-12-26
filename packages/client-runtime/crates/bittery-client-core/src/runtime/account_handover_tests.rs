//! The first start of the extension with the desktop app. Both are a whole Runtime here, and the test is
//! what stands in between.
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::{AccountsRequest, BiometricHardware, SealedAccounts};

const EXTENSION: &str = "extension-1";
const SECONDS: u64 = 1_000;

struct Both {
    app: TestRuntime,
    extension: TestRuntime,
}

/// The app is open, and nobody has used the extension yet.
async fn both() -> Both {
    let server = TestServer::new();
    server.add_vault("vault-1", Holds::AsOwner);
    server.add_item("vault-1", "bank", &login("Bank"));
    Both {
        app: TestRuntime::start(&server).await,
        extension: TestRuntime::empty(&server).await,
    }
}

fn password(password: &str) -> PersonProof {
    PersonProof::MasterPassword(password.into())
}

fn finger() -> PersonProof {
    PersonProof::Biometrics {
        prompt_message: "Connect Chrome".into(),
    }
}

impl Both {
    async fn ask(&self) -> AccountsRequest {
        let request = RuntimeRequest::RequestAccounts {
            asker: EXTENSION.into(),
            user_agent: "Chrome".into(),
        };
        match self.extension.request(request).await.unwrap() {
            RuntimeResponse::AccountsRequested { request } => request,
            other => panic!("expected a request, got {other:?}"),
        }
    }

    async fn hand_over(
        &self,
        request: &AccountsRequest,
        proof: PersonProof,
    ) -> Result<HandedAccounts, RuntimeError> {
        self.hand_over_these(&[account()], request, proof).await
    }

    async fn hand_over_these(
        &self,
        accounts: &[AccountId],
        request: &AccountsRequest,
        proof: PersonProof,
    ) -> Result<HandedAccounts, RuntimeError> {
        let app = &self.app.runtime;
        app.hand_over_accounts(EXTENSION, request, accounts, proof)
            .await
    }

    async fn take(&self, answer: SealedAccounts) -> Result<Vec<AccountId>, RuntimeErrorCode> {
        let request = RuntimeRequest::TakeAccounts { answer };
        match self.extension.request(request).await {
            Ok(RuntimeResponse::AccountsTaken { account_ids }) => Ok(account_ids),
            Ok(other) => panic!("expected Accounts, got {other:?}"),
            Err(error) => Err(error.code),
        }
    }

    /// The app says what it has. Answers how many keys the extension asks for.
    async fn follow(&self) -> usize {
        let follow = RuntimeRequest::FollowDesktopApp {
            asker: EXTENSION.into(),
            accounts: self.app.runtime.accounts_for_extension(),
        };
        match self.extension.request(follow).await.unwrap() {
            RuntimeResponse::UnlockKeysRequested { requests } => requests.len(),
            other => panic!("expected requests, got {other:?}"),
        }
    }

    fn sessions(&self) -> usize {
        self.app.server.state().open_sessions()
    }

    fn access(&self, account_id: &AccountId) -> AccountAccessState {
        let runtime = &self.extension.runtime;
        runtime.access().account(account_id).state()
    }
}

#[tokio::test]
async fn the_extension_gets_an_account_with_a_session_of_its_own_and_the_app_opens_it() {
    let both = both().await;
    let sessions = both.sessions();
    let request = both.ask().await;
    let handed = both.hand_over(&request, password(PASSWORD)).await.unwrap();
    assert_eq!(both.sessions(), sessions + 1);
    for secret in [SECRET_KEY, DOOR, "session-token", EMAIL] {
        assert!(!handed.answer.sealed.contains(secret));
    }

    let taken = both.take(handed.answer).await.unwrap();
    assert_eq!(taken.len(), 1);
    let account_id = &taken[0];
    // The key is not part of it, so it is only locked.
    assert_eq!(both.access(account_id), AccountAccessState::Locked);

    let follow = RuntimeRequest::FollowDesktopApp {
        asker: EXTENSION.into(),
        accounts: both.app.runtime.accounts_for_extension(),
    };
    let RuntimeResponse::UnlockKeysRequested { requests } =
        both.extension.request(follow).await.unwrap()
    else {
        panic!("expected requests")
    };
    let app = &both.app.runtime;
    let answer = app.seal_unlock_key(EXTENSION, &requests[0]).await.unwrap();
    let unlock = RuntimeRequest::UnlockWithKey { answer };
    both.extension.request(unlock).await.unwrap();
    both.extension.settle().await;
    let session = both.extension.runtime.opened(account_id).unwrap();
    assert_eq!(session.shown().items.len(), 1);
    drop(session);

    // It is there after the next start, and also opens with the password.
    let extension = both.extension.crash_and_restart().await;
    let unlock = RuntimeRequest::QuickUnlock {
        account_id: account_id.clone(),
        master_password: PASSWORD.into(),
    };
    extension.request(unlock).await.unwrap();
}

#[tokio::test]
async fn without_the_person_nothing_is_handed_over() {
    let both = both().await;
    let sessions = both.sessions();
    let request = both.ask().await;
    let refused = both.hand_over(&request, password("not the password")).await;
    let refused = refused.err().unwrap();
    assert_eq!(refused.code, RuntimeErrorCode::CredentialsRejected);
    // Nobody has turned biometrics on.
    assert!(both.hand_over(&request, finger()).await.is_err());
    both.app.lock().await;
    assert!(both.hand_over(&request, password(PASSWORD)).await.is_err());
    assert_eq!(both.sessions(), sessions);
}

/// A finger that the test puts there or takes away.
struct Sensor(BiometricPromptResult);

#[async_trait::async_trait]
impl BiometricPort for Sensor {
    async fn hardware(&self) -> Result<BiometricHardware, RuntimeError> {
        Ok(BiometricHardware {
            has_hardware: true,
            is_enrolled: true,
            kind: None,
        })
    }

    async fn authenticate(&self, _: &str, _: RequestCancellation) -> BiometricPromptResult {
        self.0
    }
}

#[tokio::test]
async fn a_finger_is_enough_where_the_person_uses_it_to_unlock() {
    for (result, is_enough) in [
        (BiometricPromptResult::Authenticated, true),
        (BiometricPromptResult::Cancelled, false),
        (BiometricPromptResult::Failed, false),
    ] {
        let both = both().await;
        let sensor = Arc::new(Sensor(result));
        both.app.runtime.install_biometric_port(sensor);
        let enable = RuntimeRequest::SetBiometricEnabled {
            account_id: account(),
            enabled: true,
        };
        both.app.request(enable).await.unwrap();
        let sessions = both.sessions();
        let request = both.ask().await;
        let handed = both.hand_over(&request, finger()).await;
        assert_eq!(handed.is_ok(), is_enough, "{result:?}");
        assert_eq!(both.sessions(), sessions + usize::from(is_enough));
    }
}

#[tokio::test]
async fn an_answer_counts_once_for_the_last_request_and_for_a_short_time() {
    let both = both().await;
    let before = both.extension.everything_stored().await;
    let refused = Err(RuntimeErrorCode::AccessDenied);
    let answer = async |request: &AccountsRequest| {
        let handed = both.hand_over(request, password(PASSWORD)).await;
        handed.unwrap().answer
    };

    let first = answer(&both.ask().await).await;
    let request = both.ask().await;
    assert_eq!(both.take(first.clone()).await, refused);
    // An old answer under the new number is the one try of the new request.
    let renamed = SealedAccounts {
        request_id: request.request_id.clone(),
        ..first
    };
    assert_eq!(both.take(renamed).await, refused);
    assert_eq!(both.take(answer(&request).await).await, refused);

    let late = answer(&both.ask().await).await;
    both.extension.sleep(90 * SECONDS);
    assert_eq!(both.take(late).await, refused);

    // Somebody in between puts a public key of their own into the request.
    let request = AccountsRequest {
        public_key: bittery_crypto_core::HandoverKey::generate().public_key(),
        ..both.ask().await
    };
    assert_eq!(both.take(answer(&request).await).await, refused);

    // Sealed for another program.
    let request = both.ask().await;
    let accounts = [account()];
    let app = &both.app.runtime;
    let handed = app.hand_over_accounts("other", &request, &accounts, password(PASSWORD));
    let handed = handed.await.unwrap();
    assert_eq!(both.take(handed.answer).await, refused);
    assert_eq!(both.extension.everything_stored().await, before);
}

/// The person clicks once more, the app stays silent, and they go on without it.
#[tokio::test]
async fn a_request_that_nobody_answers_holds_up_nothing() {
    type Ending = fn(AccountId) -> RuntimeRequest;
    let lock: Ending = |account_id| RuntimeRequest::Lock { account_id };
    let sign_out: Ending = |account_id| RuntimeRequest::SignOut { account_id };
    let wipe: Ending = |_| RuntimeRequest::Wipe;
    for (ending, keeps_secret_key) in [(lock, true), (sign_out, false), (wipe, false)] {
        let both = both().await;
        let request = both.ask().await;
        let handed = both.hand_over(&request, password(PASSWORD)).await.unwrap();
        let taken = both.take(handed.answer).await.unwrap();
        both.ask().await;

        let ending = ending(taken[0].clone());
        let label = crate::protocol::answers::type_of(&ending);
        let limit = std::time::Duration::from_secs(20);
        let ended = tokio::time::timeout(limit, both.extension.request(ending)).await;
        ended.expect(&label).expect(&label);

        let stored = both.extension.everything_stored().await;
        assert_eq!(stored.contains(SECRET_KEY), keeps_secret_key, "{label}");
    }
}

#[tokio::test]
async fn a_session_that_nobody_took_ends_again_also_after_a_lock() {
    let both = both().await;
    let sessions = both.sessions();
    let request = both.ask().await;
    let handed = both.hand_over(&request, password(PASSWORD)).await.unwrap();
    assert_eq!(both.sessions(), sessions + 1);
    both.app.lock().await;
    both.app.runtime.take_back_accounts(handed).await;
    assert_eq!(both.sessions(), sessions);
}

#[tokio::test]
async fn an_account_that_is_here_stays_as_it_is_unless_somebody_has_signed_out() {
    let both = both().await;
    let hand_over = async || {
        let request = both.ask().await;
        let handed = both.hand_over(&request, password(PASSWORD)).await.unwrap();
        both.take(handed.answer).await.unwrap()
    };
    let first = hand_over().await;
    let stored = both.extension.everything_stored().await;
    assert!(hand_over().await.is_empty());
    assert_eq!(both.extension.everything_stored().await, stored);

    assert_eq!(both.follow().await, 1);
    assert_eq!(both.follow().await, 0, "one request is enough");

    let sign_out = RuntimeRequest::SignOut {
        account_id: first[0].clone(),
    };
    both.extension.request(sign_out).await.unwrap();
    let again = hand_over().await;
    assert_eq!(again.len(), 1);
    assert_eq!(both.access(&again[0]), AccountAccessState::Locked);
    // The app has had it open all the time, and still this is a new beginning.
    assert_eq!(both.follow().await, 1);
}

/// The same at every write.
#[tokio::test]
async fn several_accounts_come_together_or_not_at_all() {
    for writes in 0.. {
        let (server, other) = (TestServer::new(), TestServer::new());
        let both = Both {
            app: TestRuntime::start_with_two_accounts(&server, &other).await,
            extension: TestRuntime::empty(&server).await,
        };
        let accounts = [account(), other_account()];
        let take = async || {
            let request = both.ask().await;
            let handed = both.hand_over_these(&accounts, &request, password(PASSWORD));
            both.take(handed.await.unwrap().answer).await
        };
        let listed = async || {
            let catalog = both.extension.runtime.installed_accounts().await.unwrap();
            catalog.map_or(0, |catalog| catalog.accounts.len())
        };
        both.extension.disk.fail_once_after(writes);
        let taken = take().await;
        both.extension.disk.fail_after(None);
        if let Ok(taken) = taken {
            // The first Account needs about half of them.
            assert!(writes > 7, "only {writes} writes");
            assert_eq!((taken.len(), listed().await), (2, 2));
            return;
        }
        assert_eq!(listed().await, 0, "after {writes} writes");
        assert!(both.extension.runtime.replica().snapshots().is_empty());
        assert_eq!(take().await.unwrap().len(), 2, "after {writes} writes");
        assert_eq!(listed().await, 2);
    }
}
