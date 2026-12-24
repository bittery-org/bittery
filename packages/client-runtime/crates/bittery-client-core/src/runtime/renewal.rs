//! Renewing the Session. Only the worker does it, and long before the Session ends, so ordinary use
//! never meets an ended one. A Session that the Server refuses cannot be renewed any more.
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
        let renewal = self.work.renewal(account_id);
        let _renewal = renewal.lock().await;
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

        // A sign-in may have stored its own Session meanwhile, and that one counts.
        let execution = self.account_execution_lock(account_id)?;
        let _execution = execution.lock().await;
        let storage = &self.platform_storage;
        let current = storage
            .load_current_session(account_id, incarnation)
            .await?;
        self.ensure_not_closed()?;
        if current.as_ref() != Some(&session) {
            return Ok(now_ms);
        }
        storage.store_current_session(&renewed).await?;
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
        let renewal = self.work.renewal(account_id);
        let _renewal = tokio::select! {
            biased;
            () = cancellation.cancelled() => return Err(Failure::Cancelled.into()),
            guard = renewal.lock() => guard,
        };
        let current = self.stored_session(account_id, incarnation).await?;
        if let Some(current) = current.filter(|current| &*current.token != refused_token) {
            return Ok(current);
        }
        let installed = self.replica.snapshot(account_id);
        if installed.is_some_and(|state| state.incarnation == *incarnation) {
            self.mark_reauthentication_required(account_id);
        }
        Err(session_required())
    }
}
