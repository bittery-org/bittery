//! Deleting an Account through `Runtime::request`, against the fake Server of the signup tests. It
//! decides a deletion once and repeats the answer to the Session that sent it.
use super::super::super::attachment_tests::SuccessfulHostTeardown;
use super::*;
use crate::AccountDeletionOutcome;

fn deleted() -> RuntimeResponse {
    RuntimeResponse::AccountDeletion {
        outcome: AccountDeletionOutcome::Deleted { failures: vec![] },
    }
}

async fn open_account() -> (Arc<SetupServer>, Device, AccountId) {
    let server = SetupServer::new();
    let (device, _, account_id) = Device::signed_up(&server).await;
    device
        .runtime
        .install_teardown_host_cleanup(Arc::new(SuccessfulHostTeardown));
    device
        .platform
        .allow_teardown_prefixes
        .store(true, Ordering::SeqCst);
    (server, device, account_id)
}

impl Device {
    async fn delete(
        &self,
        account_id: &AccountId,
        master_password: &str,
        confirm_email: &str,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.request(RuntimeRequest::DeleteAccount {
            account_id: account_id.clone(),
            master_password: master_password.into(),
            confirm_email: confirm_email.into(),
        })
        .await
    }

    async fn unlock(
        &self,
        account_id: &AccountId,
        master_password: &str,
    ) -> Option<RuntimeErrorCode> {
        self.request(RuntimeRequest::QuickUnlock {
            account_id: account_id.clone(),
            master_password: master_password.into(),
        })
        .await
        .err()
        .map(|error| error.code)
    }

    fn holds(&self, account_id: &AccountId) -> bool {
        let values = self.platform.values.lock().unwrap();
        self.runtime.replica.snapshot(account_id).is_some()
            || values
                .keys()
                .any(|(_, key)| key.contains(account_id.as_str()))
    }
}

#[tokio::test]
async fn a_deletion_proves_the_password_and_leaves_nothing_on_the_device() {
    let (server, device, account_id) = open_account().await;

    let wrong_password = device.delete(&account_id, NEW_PASSWORD, EMAIL).await;
    assert_eq!(
        wrong_password.unwrap_err().code,
        RuntimeErrorCode::CredentialsRejected
    );
    assert!(server.sent("DELETE users/me").is_empty());

    let wrong_email = device
        .delete(&account_id, PASSWORD, "bob@example.com")
        .await;
    assert_eq!(
        wrong_email.unwrap(),
        RuntimeResponse::AccountDeletion {
            outcome: AccountDeletionOutcome::ConfirmationEmailMismatch
        }
    );
    assert!(device.holds(&account_id));

    let answer = device
        .delete(&account_id, PASSWORD, "  ＡＬＩＣＥ＠example.com ")
        .await;

    assert_eq!(answer.unwrap(), deleted());
    assert_eq!(
        server.sent("DELETE users/me").last().unwrap(),
        &json!({ "confirmEmail": EMAIL })
    );
    assert!(!device.holds(&account_id));
}

#[tokio::test]
async fn a_lost_reply_is_settled_with_the_same_request() {
    for fate in [
        Fate::AppliedReplyLost,
        Fate::NeverArrived,
        Fate::DeliveredTwice,
    ] {
        let (server, device, account_id) = open_account().await;
        server.next_submission(fate);

        let answer = device.delete(&account_id, PASSWORD, EMAIL).await;

        assert_eq!(answer.unwrap(), deleted());
        assert_eq!(server.state.lock().unwrap().deletions.len(), 1);
        assert!(!device.holds(&account_id));
    }
}

/// The app was closed, or the Server has ended the Session, before the answer came.
#[tokio::test]
async fn a_later_unlock_finds_out_that_the_account_was_deleted() {
    for session_was_refused in [false, true] {
        let (server, device, account_id) = open_account().await;
        server.next_submission(Fate::AppliedThenOffline);
        let unknown = device.delete(&account_id, PASSWORD, EMAIL).await;
        assert_eq!(unknown.unwrap_err().code, RuntimeErrorCode::OutcomeUnknown);
        assert!(device.holds(&account_id));

        if session_was_refused {
            let snapshot = device.runtime.replica.snapshot(&account_id).unwrap();
            let session = device
                .runtime
                .platform_storage
                .load_current_session(&account_id, &snapshot.incarnation)
                .await;
            device
                .runtime
                .retire_refused_session(&session.unwrap().unwrap(), snapshot.lock_epoch)
                .await
                .unwrap();
        } else {
            device
                .request(RuntimeRequest::Lock {
                    account_id: account_id.clone(),
                })
                .await
                .unwrap();
        }
        // The first sign-in finds the Server away, so nobody can say anything yet.
        assert_eq!(
            device.unlock(&account_id, PASSWORD).await,
            Some(RuntimeErrorCode::ConnectionRequired)
        );
        assert!(device.holds(&account_id));

        server.set_offline(false);
        assert_eq!(
            device.unlock(&account_id, PASSWORD).await,
            Some(RuntimeErrorCode::AccountDeleted)
        );
        assert!(!device.holds(&account_id));
    }
}

/// Only the tab that sent the deletion can learn what became of it.
#[tokio::test]
async fn another_tab_leaves_the_session_of_an_unanswered_deletion_alone() {
    for arrived in [true, false] {
        let server = SetupServer::new();
        let (_, kit, _) = Device::signed_up(&server).await;
        let replica = Arc::new(InstallationReplica::new(Arc::default()));
        let browser = Arc::new(InstallationPlatform::default());
        let first = Device::tab(&server, &replica, &browser).await;
        let signed_in = first.sign_in(PASSWORD, &kit.secret_key).await.unwrap();
        let RuntimeResponse::SignedIn { account_id, .. } = signed_in else {
            panic!("a sign-in must answer with the Account")
        };
        let second = Device::tab(&server, &replica, &browser).await;
        for tab in [&first, &second] {
            tab.runtime
                .install_teardown_host_cleanup(Arc::new(SuccessfulHostTeardown));
            for storage in [&tab.platform, &browser] {
                storage
                    .allow_teardown_prefixes
                    .store(true, Ordering::SeqCst);
            }
        }
        assert_eq!(second.unlock(&account_id, PASSWORD).await, None);
        server.next_submission(if arrived {
            Fate::AppliedThenOffline
        } else {
            Fate::NeverArrivedThenOffline
        });
        let unknown = first.delete(&account_id, PASSWORD, EMAIL).await;
        assert_eq!(unknown.unwrap_err().code, RuntimeErrorCode::OutcomeUnknown);
        server.set_offline(false);
        let noted = first.platform.values.lock().unwrap().clone();
        let sent = server.sent("DELETE users/me").len();

        second.lock(&account_id).await;
        first.recheck().await;
        assert_eq!(
            second.unlock(&account_id, PASSWORD).await,
            arrived.then_some(RuntimeErrorCode::CredentialsRejected)
        );
        second.recheck().await;
        assert_eq!(*first.platform.values.lock().unwrap(), noted);
        assert_eq!(server.sent("DELETE users/me").len(), sent);

        assert_eq!(
            first.unlock(&account_id, PASSWORD).await,
            arrived.then_some(RuntimeErrorCode::AccountDeleted)
        );
        second.recheck().await;
        let left = if arrived {
            AccountAccessState::Locked
        } else {
            AccountAccessState::Unlocked
        };
        assert_eq!(second.access(), [left]);
        assert_eq!(first.holds(&account_id), !arrived);
    }
}

#[tokio::test]
async fn deleting_again_finds_out_that_the_account_was_deleted() {
    let (server, device, account_id) = open_account().await;
    server.next_submission(Fate::AppliedThenOffline);
    device
        .delete(&account_id, PASSWORD, EMAIL)
        .await
        .unwrap_err();
    server.set_offline(false);

    let answer = device.delete(&account_id, PASSWORD, EMAIL).await;

    assert_eq!(answer.unwrap(), deleted());
    assert!(!device.holds(&account_id));
}

/// Whoever goes on using the Account keeps it, also after a typing error.
#[tokio::test]
async fn a_deletion_that_never_arrived_is_not_sent_again_by_an_unlock() {
    let (server, device, account_id) = open_account().await;
    server.next_submission(Fate::NeverArrivedThenOffline);
    let unknown = device.delete(&account_id, PASSWORD, EMAIL).await;
    assert_eq!(unknown.unwrap_err().code, RuntimeErrorCode::OutcomeUnknown);
    server.set_offline(false);
    let sent = server.sent("DELETE users/me").len();
    device
        .request(RuntimeRequest::Lock {
            account_id: account_id.clone(),
        })
        .await
        .unwrap();

    assert_eq!(
        device.unlock(&account_id, NEW_PASSWORD).await,
        Some(RuntimeErrorCode::CredentialsRejected)
    );
    assert_eq!(device.unlock(&account_id, PASSWORD).await, None);

    assert_eq!(server.sent("DELETE users/me").len(), sent);
    assert_eq!(server.user().name, "Alice");
    let again = device.delete(&account_id, PASSWORD, EMAIL).await;
    assert_eq!(again.unwrap(), deleted());
}

#[tokio::test]
async fn a_deletion_names_what_this_device_could_not_delete() {
    let (server, device, account_id) = open_account().await;
    device
        .runtime
        .install_teardown_host_cleanup(Arc::new(teardown::UnavailableTeardownHostCleanup));

    let answer = device.delete(&account_id, PASSWORD, EMAIL).await;

    assert_eq!(
        answer.unwrap(),
        RuntimeResponse::AccountDeletion {
            outcome: AccountDeletionOutcome::Deleted {
                failures: vec![TeardownPhase::HostCleanup]
            }
        }
    );
    assert!(server.state.lock().unwrap().users.is_empty());
    device
        .runtime
        .install_teardown_host_cleanup(Arc::new(SuccessfulHostTeardown));
    device
        .request(RuntimeRequest::RemoveAccount {
            account_id: account_id.clone(),
        })
        .await
        .unwrap();
    assert!(!device.holds(&account_id));
}
