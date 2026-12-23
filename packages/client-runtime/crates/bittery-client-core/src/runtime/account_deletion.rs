//! Deleting an Account: at the Server first, then from this Device.
//!
//! A sign-in proves the master password, and the deletion uses the Session of that sign-in. The Server
//! keeps its answer for this Session and request, so repeating the request finds out what became of it.
//! Until there is an answer, the request is noted at the stored Session. A later sign-in that works
//! shows that the Account still exists, and ends that Session. After one that is refused, Core asks.

use super::account_setup::{not_applied, outcome_unknown, require_not_cancelled, MAX_SUBMISSIONS};
use super::credential_change::{needs_recent_sign_in, Installed};
use super::*;
use crate::{
    auth_http::{AuthenticatedOutcome, DeletionAnswer},
    authentication::credentials_rejected,
    protocol::AccountDeletionOutcome,
    SecretString,
};
use bittery_crypto_core::{generate_uuid, normalize_email};

impl Runtime {
    pub(super) async fn delete_account(
        &self,
        request: RuntimeRequest,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let account_id = {
            let _admission = self.teardown_admission.read().await;
            self.reject_request_during_pending_teardown(&request)?;
            let RuntimeRequest::DeleteAccount {
                account_id,
                master_password,
                confirm_email,
            } = request
            else {
                unreachable!("only a deletion enters this module")
            };
            let lock = self.account_execution_lock(&account_id)?;
            let _execution = lock.lock().await;
            let installed = self.installed_credentials(&account_id).await?;
            // Lock and removal cancel the requests instead of waiting for them.
            let lifetime = RequestCancellation::new();
            let _foreground = self.foreground_attachments.register(
                &account_id,
                &installed.snapshot.incarnation,
                lifetime.clone(),
            )?;
            require_not_cancelled(&cancellation)?;
            let refusal = self
                .delete_at_server(
                    &installed,
                    master_password,
                    &normalize_email(&confirm_email),
                    cancellation,
                    lifetime,
                )
                .await?;
            if let Some(outcome) = refusal {
                return Ok(RuntimeResponse::AccountDeletion { outcome });
            }
            account_id
        };
        Ok(RuntimeResponse::AccountDeletion {
            outcome: AccountDeletionOutcome::Deleted {
                failures: self.remove_deleted_account(account_id).await,
            },
        })
    }

    /// `None` means that the Account is gone.
    async fn delete_at_server(
        &self,
        installed: &Installed,
        master_password: SecretString,
        confirm_email: &str,
        cancellation: RequestCancellation,
        lifetime: RequestCancellation,
    ) -> Result<Option<AccountDeletionOutcome>, RuntimeError> {
        let snapshot = &installed.snapshot;
        let http = installed.http(self)?;
        let current = installed.credentials(master_password);
        let Some(proof) = self
            .prove_current_credentials(&http, installed, &current, &lifetime)
            .await?
        else {
            let was_deleted = self.was_deleted(&http, snapshot, &current.email, lifetime);
            return if was_deleted.await? {
                Ok(None)
            } else {
                Err(credentials_rejected())
            };
        };
        // From here on the caller cannot take the deletion back.
        require_not_cancelled(&cancellation)?;
        require_not_cancelled(&lifetime)?;
        let request_id = generate_uuid();
        self.note_deletion(snapshot, Some(&request_id)).await?;
        for _ in 0..MAX_SUBMISSIONS {
            let answer = http
                .delete_account(&proof.token, &request_id, confirm_email, lifetime.clone())
                .await?;
            let refused = match answer {
                DeletionAnswer::Unanswered if lifetime.is_cancelled() => break,
                DeletionAnswer::Unanswered => continue,
                DeletionAnswer::Deleted => return Ok(None),
                DeletionAnswer::ConfirmationEmailMismatch => {
                    Ok(Some(AccountDeletionOutcome::ConfirmationEmailMismatch))
                }
                DeletionAnswer::Blocked => Ok(Some(AccountDeletionOutcome::Blocked)),
                DeletionAnswer::Refused(error) if needs_recent_sign_in(&error) => {
                    Err(not_applied())
                }
                DeletionAnswer::Refused(error) => Err(error),
            };
            self.note_deletion(snapshot, None).await?;
            return refused;
        }
        Err(outcome_unknown())
    }

    /// Whether a deletion whose answer got lost is the reason why the Server refused a sign-in. This
    /// never deletes anything itself: it repeats the request only for a Session that has ended.
    pub(super) async fn was_deleted(
        &self,
        http: &AuthHttpClient<'_>,
        snapshot: &ReplicaSnapshot,
        email: &str,
        cancellation: RequestCancellation,
    ) -> Result<bool, RuntimeError> {
        let session = self
            .platform_storage
            .load_current_session(&snapshot.account_id, &snapshot.incarnation)
            .await?;
        let Some((session, request_id)) = session
            .as_ref()
            .and_then(|session| Some((session, session.deletion_request_id.as_deref()?)))
        else {
            return Ok(false);
        };
        let no_answer = || {
            RuntimeError::new(
                RuntimeErrorCode::ConnectionRequired,
                "the Server did not say whether it has deleted the Account",
            )
        };
        match http
            .account_identity(&session.token, cancellation.clone())
            .await?
        {
            AuthenticatedOutcome::Ok(_) => return Ok(false),
            AuthenticatedOutcome::Transient => return Err(no_answer()),
            AuthenticatedOutcome::ReauthenticationRequired => {}
        }
        match http
            .delete_account(&session.token, request_id, email, cancellation)
            .await?
        {
            DeletionAnswer::Deleted => Ok(true),
            DeletionAnswer::Unanswered => Err(no_answer()),
            _ => Ok(false),
        }
    }

    async fn note_deletion(
        &self,
        snapshot: &ReplicaSnapshot,
        request_id: Option<&str>,
    ) -> Result<(), RuntimeError> {
        let mut session = self
            .platform_storage
            .load_current_session(&snapshot.account_id, &snapshot.incarnation)
            .await?
            .ok_or_else(|| startup_invariant("the Session of the sign-in is not stored"))?;
        session.deletion_request_id = request_id.map(str::to_owned);
        self.platform_storage.store_current_session(&session).await
    }

    /// Names everything that may still be on this Device.
    pub(super) async fn remove_deleted_account(&self, account_id: AccountId) -> Vec<TeardownPhase> {
        match self.remove_account(account_id).await {
            Ok(RuntimeResponse::Teardown { failures, .. }) => failures,
            _ => vec![
                TeardownPhase::HostCleanup,
                TeardownPhase::PlatformStorage,
                TeardownPhase::Replica,
            ],
        }
    }
}

pub(super) fn account_deleted() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AccountDeleted,
        "the Account was deleted at the Server",
    )
}
