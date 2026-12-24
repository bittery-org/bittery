//! The desktop app hands an unlock to the browser extension. Both are a whole Runtime here, and the test
//! is what stands in between.
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::{platform_storage::QuickUnlockDocument, SealedUnlockKey, UnlockKeyRequest};

const EXTENSION: &str = "extension-1";
const SECONDS: u64 = 1_000;

struct Both {
    app: TestRuntime,
    extension: TestRuntime,
}

/// The app is open and the extension is locked.
async fn both() -> Both {
    let server = TestServer::new();
    server.add_vault("vault-1", Holds::AsOwner);
    server.add_item("vault-1", "bank", &login("Bank"));
    let app = TestRuntime::start(&server).await;
    let extension = TestRuntime::start(&server).await;
    extension.lock().await;
    let request = RuntimeRequest::FollowDesktopApp {
        asker: EXTENSION.into(),
        accounts: Some(app.runtime.accounts_for_extension()),
    };
    extension.request(request).await.unwrap();
    Both { app, extension }
}

fn lock() -> RuntimeRequest {
    RuntimeRequest::Lock {
        account_id: account(),
    }
}

fn unlock_with(answer: SealedUnlockKey) -> RuntimeRequest {
    RuntimeRequest::UnlockWithKey { answer }
}

impl Both {
    async fn ask(&self) -> UnlockKeyRequest {
        let request = RuntimeRequest::RequestUnlockKey {
            account_id: account(),
            asker: EXTENSION.into(),
        };
        match self.extension.request(request).await.unwrap() {
            RuntimeResponse::UnlockKeysRequested { mut requests } => requests.remove(0),
            other => panic!("expected a request, got {other:?}"),
        }
    }

    async fn seal(&self, request: &UnlockKeyRequest) -> Result<SealedUnlockKey, RuntimeError> {
        self.app.runtime.seal_unlock_key(EXTENSION, request).await
    }

    async fn open(&self, answer: SealedUnlockKey) -> Result<RuntimeResponse, RuntimeError> {
        self.extension.request(unlock_with(answer)).await
    }

    async fn refuses(&self, answer: SealedUnlockKey) {
        let refused = self.open(answer).await.unwrap_err();
        assert_eq!(refused.code, RuntimeErrorCode::AccessDenied);
        assert!(!self.is_open());
    }

    fn is_open(&self) -> bool {
        self.extension.status().access == AccountAccessState::Unlocked
    }
}

#[tokio::test]
async fn the_app_opens_the_extension_which_keeps_its_own_session() {
    let both = both().await;
    let sessions = both.app.server.state().open_sessions();

    let answer = both.seal(&both.ask().await).await.unwrap();
    both.open(answer).await.unwrap();
    both.extension.settle().await;

    assert!(both.is_open());
    assert_eq!(both.extension.titles().len(), 1);
    assert_eq!(both.app.server.state().open_sessions(), sessions);
}

#[tokio::test]
async fn an_answer_opens_once_and_only_for_half_a_minute() {
    let both = both().await;
    let answer = both.seal(&both.ask().await).await.unwrap();
    both.open(answer.clone()).await.unwrap();
    both.extension.lock().await;
    both.refuses(answer).await;

    let answer = both.seal(&both.ask().await).await.unwrap();
    both.extension.advance(30 * SECONDS).await;
    both.refuses(answer).await;

    // The computer slept, and no timer has counted that.
    let answer = both.seal(&both.ask().await).await.unwrap();
    both.extension.sleep(30 * SECONDS);
    both.refuses(answer).await;
}

#[tokio::test]
async fn an_answer_counts_only_for_the_last_request() {
    let both = both().await;
    let first = both.seal(&both.ask().await).await.unwrap();
    let request = both.ask().await;
    both.refuses(first.clone()).await;

    // An old answer under the new number is the one try of the new request.
    let renamed = SealedUnlockKey {
        request_id: request.request_id.clone(),
        ..first
    };
    both.refuses(renamed).await;
    both.refuses(both.seal(&request).await.unwrap()).await;
}

#[tokio::test]
async fn a_lock_after_the_question_makes_the_answer_worthless() {
    let both = both().await;
    let answer = both.seal(&both.ask().await).await.unwrap();
    both.extension.lock().await;
    both.refuses(answer).await;
}

#[tokio::test]
async fn the_app_seals_only_what_is_open_there() {
    let both = both().await;
    let request = both.ask().await;
    let stranger = UnlockKeyRequest {
        user_id: "somebody".into(),
        ..request.clone()
    };
    let refused = both.seal(&stranger).await.unwrap_err();
    assert_eq!(refused.code, RuntimeErrorCode::AccountMissing);

    // Its time was over while the computer slept.
    both.app.sleep(24 * 3_600 * SECONDS);
    let refused = both.seal(&request).await.unwrap_err();
    assert_eq!(refused.code, RuntimeErrorCode::AuthenticationRequired);
    assert_eq!(both.app.status().access, AccountAccessState::Locked);
}

#[tokio::test]
async fn an_answer_for_another_program_stays_closed() {
    let both = both().await;
    let request = both.ask().await;
    let runtime = &both.app.runtime;
    let answer = runtime.seal_unlock_key("extension-2", &request).await;
    both.refuses(answer.unwrap()).await;
}

#[tokio::test]
async fn an_answer_that_was_made_with_another_secret_key_stays_closed() {
    let both = both().await;
    let runtime = &both.app.runtime;
    let incarnation = runtime
        .require_snapshot(&account())
        .unwrap()
        .incarnation
        .clone();
    let other = "A3-AAAAAA-AAAAAA-AAAAA-AAAAA-AAAAA".into();
    let other = QuickUnlockDocument::new(account(), incarnation, other, START_MS, None);
    let storage = &runtime.platform_storage;
    storage.store_quick_unlock(&other.unwrap()).await.unwrap();

    both.refuses(both.seal(&both.ask().await).await.unwrap())
        .await;
}

#[tokio::test]
async fn an_extension_without_a_session_asks_for_the_password() {
    let both = both().await;
    both.app.server.state().end_sessions();
    let answer = both.seal(&both.ask().await).await.unwrap();
    let refused = both.open(answer).await.unwrap_err();
    assert_eq!(refused.code, RuntimeErrorCode::AuthenticationRequired);
    assert!(!both.is_open());
}

#[tokio::test]
async fn it_also_works_without_a_connection() {
    let both = both().await;
    both.app.server.state().offline = true;
    let answer = both.seal(&both.ask().await).await.unwrap();
    both.open(answer).await.unwrap();
    assert!(both.is_open());
}

#[tokio::test]
async fn a_lock_wins_at_every_moment_of_the_unlock() {
    let both = both().await;
    for step in 0.. {
        let answer = both.seal(&both.ask().await).await.unwrap();
        let steps = &both.extension.server.steps;
        steps.stop_after(step);
        let mut unlocking = both.extension.begin(unlock_with(answer), None);
        tokio::select! {
            biased;
            answer = &mut unlocking => {
                answer.unwrap().unwrap();
                assert!(step > 5, "only {step} steps");
                steps.go_on();
                return;
            }
            () = steps.reached() => {}
        }
        let locking = both.extension.begin(lock(), None);
        for _ in 0..20 {
            tokio::task::yield_now().await;
        }
        steps.go_on();
        locking.await.unwrap().unwrap();

        assert!(
            both.extension.runtime.opened(&account()).is_none(),
            "step {step}"
        );
        assert!(unlocking.await.unwrap().is_err(), "step {step}");
        both.extension.settle().await;
        assert!(!both.is_open(), "step {step}");
    }
}
