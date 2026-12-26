//! Renewing the Session. Only the worker does it, and long before the Session ends, so ordinary use
//! never meets an ended one. A Session that the Server refuses cannot be renewed any more.
use super::failure::end_of_session;
use super::worker::{session_required, Link};
use super::*;
use crate::{
    auth_http::Failure, authentication_installation::parse_session_expiry_ms,
    platform_storage::CurrentSessionDocument,
};

/// There is no Session that this Device would renew.
const NEVER: u64 = u64::MAX;

impl Runtime {
    pub(super) async fn stored_session(
        &self,
        account_id: &AccountId,
        incarnation: &crate::Incarnation,
    ) -> Result<Option<CurrentSessionDocument>, RuntimeError> {
        self.ensure_open()?;
        self.platform_storage
            .load_current_session(account_id, incarnation)
            .await
    }

    /// Renews the Session when half of its time is over, and answers when to look again.
    pub(super) async fn renew_session(&self, link: &Link<'_>) -> Result<u64, Failure> {
        let (account_id, incarnation) = (&link.scope.account_id, &link.scope.incarnation);
        let Some(session) = self.stored_session(account_id, incarnation).await? else {
            return Ok(NEVER);
        };
        // The answer to a deletion belongs to the Session that asked for it.
        if session.deletion_request_id.is_some() {
            return Ok(NEVER);
        }
        let now_ms = self.now();
        if session.renew_at_ms > now_ms {
            return Ok(session.renew_at_ms);
        }
        let _renewal = self.work.renewals.lock(account_id).await;
        let answer = link
            .http
            .refresh_session(&session.token, link.cancellation.clone())
            .await?;
        let expires_at_ms = parse_session_expiry_ms(&answer.expires_at)?;
        let mut renewed = session.clone();
        renewed.token = answer.token.into();
        renewed.session_id = Some(answer.session_id);
        renewed.expires_at_ms = expires_at_ms;
        renewed.server_expires_at_ms = Some(expires_at_ms);
        renewed.renew_halfway(now_ms);

        // A sign-in may have stored its own Session meanwhile, and that one counts. After a Lock the
        // Server still takes the old token for a while, and after a Sign out nothing may come back.
        let storage_held = self.storage_of(account_id).await?;
        let storage = &self.platform_storage;
        let current = storage
            .load_current_session(account_id, incarnation)
            .await?;
        if current.as_ref() != Some(&session) || link.alive.is_over() {
            return Ok(now_ms);
        }
        storage.store_current_session(&renewed).await?;
        drop(storage_held);
        self.keep_session(account_id).await;
        Ok(renewed.renew_at_ms)
    }

    /// After the Server refused a request because of its Session. The worker may have renewed it while
    /// the request was on its way, and then the request goes again. Otherwise the Session is over.
    pub(super) async fn newer_session(
        &self,
        account_id: &AccountId,
        incarnation: &crate::Incarnation,
        refused_token: &str,
        cancellation: &RequestCancellation,
    ) -> Result<CurrentSessionDocument, RuntimeError> {
        let _renewal = tokio::select! {
            biased;
            () = cancellation.cancelled() => return Err(Failure::Cancelled.into()),
            guard = self.work.renewals.lock(account_id) => guard,
        };
        let mut current = self.stored_session(account_id, incarnation).await?;
        if let Some(newer) = current.take_if(|current| &*current.token != refused_token) {
            return Ok(newer);
        }
        let installed = self.replica.snapshot(account_id);
        if installed.is_some_and(|state| state.incarnation == *incarnation) {
            let reason = match &current {
                Some(refused) => self.why_it_ended(refused).await,
                None => Some(AccountWaitingReason::ReauthenticationRequired),
            };
            if let Some(reason) = reason {
                self.note_end_of_session(account_id, reason);
            }
        }
        Err(session_required())
    }

    /// The answers of the pages do not say it, so this asks once more. `None` when nobody answers. Then
    /// the worker finds out.
    async fn why_it_ended(&self, refused: &CurrentSessionDocument) -> Option<AccountWaitingReason> {
        match self.ask_for_travel_policy(refused).await {
            Err(Failure::NoAnswer) => None,
            answer => {
                let reason = answer.err().and_then(|failure| end_of_session(&failure));
                Some(reason.unwrap_or(AccountWaitingReason::ReauthenticationRequired))
            }
        }
    }
}
