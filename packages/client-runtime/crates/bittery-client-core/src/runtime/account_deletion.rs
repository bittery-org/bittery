//! Deleting an Account: at the Server first, then from this Device.
//!
//! The deletion uses the Session of a sign-in before it, and proves the master password itself. The Server
//! keeps its answer for this Session and request, so repeating the request finds out what became of it.
//! Until there is an answer, the request is noted at the stored Session. A later sign-in that works
//! shows that the Account still exists, and ends that Session. After one that is refused, Core asks.

use super::account_setup::{outcome_unknown, require_not_cancelled, MAX_SUBMISSIONS};
use super::credential_change::Installed;
use super::*;
use crate::{
    auth_http::{DeletionAnswer, Failure},
    authentication::credentials_rejected,
    protocol::AccountDeletionOutcome,
    server_contract::ErrorCode,
    SecretString,
};
use bittery_crypto_core::{generate_uuid, normalize_email};

impl Runtime {
    pub(super) async fn delete_account(
        &self,
        request: RuntimeRequest,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let RuntimeRequest::DeleteAccount {
            account_id,
            master_password,
            confirm_email,
        } = request
        else {
            unreachable!("only a deletion enters this module")
        };
        let refusal = {
            let installed = self.installed_credentials(&account_id).await?;
            let signing_in = self.begin_signing_in(&account_id);
            let _signing_in = installed.alive.run(&cancellation, signing_in).await?;
            let confirm_email = normalize_email(&confirm_email);
            self.delete_at_server(&installed, master_password, &confirm_email, cancellation)
                .await?
        };
        if let Some(outcome) = refusal {
            return Ok(RuntimeResponse::AccountDeletion { outcome });
        }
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
    ) -> Result<Option<AccountDeletionOutcome>, RuntimeError> {
        let (state, alive) = (&installed.state, &installed.alive);
        let never = RequestCancellation::new();
        let http = installed.http(self)?;
        let current = installed.credentials(master_password);
        let Some(signed_in) = self
            .prove_current_credentials(&http, installed, &current)
            .await?
        else {
            let was_deleted = self.was_deleted(&http, state, &current.email, never.clone());
            return if alive.run(&never, was_deleted).await? {
                Ok(None)
            } else {
                Err(credentials_rejected())
            };
        };
        let mut proof = Some(signed_in.again(&http, alive).await?);
        // From here on the caller cannot take the deletion back.
        require_not_cancelled(&cancellation)?;
        let request_id = generate_uuid();
        self.note_deletion(state, Some(&request_id)).await?;
        for _ in 0..MAX_SUBMISSIONS {
            // The one before may be used up. Without another one the Server still says what it has decided.
            let password = match proof.take() {
                Some(first) => Some(first),
                None => signed_in.again(&http, alive).await.ok(),
            };
            let token = &signed_in.token;
            let deletion =
                http.delete_account(token, &request_id, confirm_email, password, never.clone());
            let answer = alive.run(&never, deletion).await?;
            let refused = match answer {
                DeletionAnswer::Unanswered => continue,
                DeletionAnswer::Deleted => return Ok(None),
                DeletionAnswer::ConfirmationEmailMismatch => {
                    Ok(Some(AccountDeletionOutcome::ConfirmationEmailMismatch))
                }
                DeletionAnswer::Blocked => Ok(Some(AccountDeletionOutcome::Blocked)),
                DeletionAnswer::Refused(error) => Err(error),
            };
            self.note_deletion(state, None).await?;
            return refused;
        }
        Err(outcome_unknown())
    }

    /// Whether the Server refused a sign-in because the Account is gone: deleted on another Device, or by
    /// a request from here whose answer got lost. This never deletes anything itself: it repeats that
    /// request without a proof, and only for a Session that has ended.
    pub(super) async fn was_deleted(
        &self,
        http: &AuthHttpClient<'_>,
        snapshot: &AccountState,
        email: &str,
        cancellation: RequestCancellation,
    ) -> Result<bool, RuntimeError> {
        let session = self
            .platform_storage
            .load_current_session(&snapshot.account_id, &snapshot.incarnation)
            .await?;
        let Some(session) = session else {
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
            .await
        {
            Ok(_) => return Ok(false),
            Err(Failure::Refused {
                code: ErrorCode::AccountDeleted,
                ..
            }) => return Ok(true),
            Err(Failure::Refused { status: 401, .. }) => {}
            // The refusal stands. Only an unanswered deletion makes it worth to find out more.
            Err(_) if session.deletion_request_id.is_none() => return Ok(false),
            Err(_) => return Err(no_answer()),
        }
        let Some(request_id) = session.deletion_request_id.as_deref() else {
            return Ok(false);
        };
        match http
            .delete_account(&session.token, request_id, email, None, cancellation)
            .await?
        {
            DeletionAnswer::Deleted => Ok(true),
            DeletionAnswer::Unanswered => Err(no_answer()),
            _ => Ok(false),
        }
    }

    async fn note_deletion(
        &self,
        snapshot: &AccountState,
        request_id: Option<&str>,
    ) -> Result<(), RuntimeError> {
        let _storage = self.storage_of(&snapshot.account_id).await?;
        let mut session = self
            .platform_storage
            .load_current_session(&snapshot.account_id, &snapshot.incarnation)
            .await?
            .ok_or_else(|| RuntimeError::invariant("the Session of the sign-in is not stored"))?;
        session.deletion_request_id = request_id.map(str::to_owned);
        self.platform_storage.store_current_session(&session).await
    }

    /// Names everything that may still be on this Device.
    pub(super) async fn remove_deleted_account(&self, account_id: AccountId) -> Vec<TeardownPhase> {
        match self.remove_account(account_id).await {
            Ok(RuntimeResponse::Teardown { failures, .. }) => failures,
            _ => vec![TeardownPhase::PlatformStorage, TeardownPhase::Replica],
        }
    }
}

pub(super) fn account_deleted() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AccountDeleted,
        "the Account was deleted at the Server",
    )
}
