//! The Travel policy: read it from the Server, and store it together with what it hides.
use super::changes::AccountScope;
use super::failure::{react, About, Reaction};
use super::password_here::no_connection;
use super::worker::Link;
use super::*;
use crate::{
    auth_http::Failure,
    device_timer::{within, REQUEST_MS},
    platform_storage::CurrentSessionDocument,
    replica::TravelPolicy,
};

/// Somebody holds the phone and waits.
pub(super) const PATIENCE_MS: u64 = 3_000;

impl Runtime {
    /// Fails without a readable answer. The previous policy stays in force then.
    pub(super) async fn read_travel_policy(
        &self,
        link: &Link<'_>,
    ) -> Result<TravelPolicy, Failure> {
        let token = self.token(link).await?;
        let answer = link.http.get_travel_mode(&token, link.cancellation.clone());
        Ok(answer.await?.into())
    }

    /// The same without a worker, with a Session that may be over.
    pub(super) async fn ask_for_travel_policy(
        &self,
        session: &CurrentSessionDocument,
    ) -> Result<TravelPolicy, Failure> {
        let metadata = self
            .platform_storage
            .load_account_metadata(&session.account_id, &session.incarnation)
            .await?
            .ok_or_else(super::local_access::sign_in_required)?;
        let http = self.sessionless_http(
            &metadata.whole_address(),
            metadata.insecure_transport_confirmed,
        )?;
        let answer = http.get_travel_mode(&session.token, RequestCancellation::new());
        Ok(answer.await?.into())
    }

    /// `None` when nobody answers within this time. Every other failure is the Server's last word.
    pub(super) async fn hear_travel_policy(
        &self,
        alive: &Alive,
        session: &CurrentSessionDocument,
        patience_ms: u64,
        cancellation: &RequestCancellation,
    ) -> Result<Option<TravelPolicy>, RuntimeError> {
        let account_id = &session.account_id;
        let asked = async {
            let asking = self.ask_for_travel_policy(session);
            let answer = within(self.http_transport.timer(), patience_ms, asking).await;
            Ok(answer.unwrap_or(Err(Failure::NoAnswer)))
        };
        match alive.run(cancellation, asked).await? {
            Ok(policy) => {
                self.note_contact(account_id, true);
                Ok(Some(policy))
            }
            Err(failure) if react(&failure, About::Everything) == Reaction::Retry => {
                self.note_silence(account_id);
                Ok(None)
            }
            Err(failure) => {
                if let Reaction::GiveUp(reason) = react(&failure, About::Everything) {
                    self.note_end_of_session(account_id, reason);
                }
                Err(failure.into())
            }
        }
    }

    /// Before an unlock without the password. It uses the Session that is here and never makes or renews
    /// one. Without an answer the last policy counts, and without one the Account stays closed. A Device
    /// that knows one does not wait long, and the answer still counts when it comes: the worker asks again
    /// once the Account is open, and a Core that only answers does it in `hear_late_policies`.
    ///
    /// Returns with the storage held, so that nothing changes until the Account is open.
    pub(super) async fn check_travel_policy(
        &self,
        alive: &Alive,
        scope: &AccountScope,
        session: &CurrentSessionDocument,
        cancellation: &RequestCancellation,
    ) -> Result<tokio::sync::OwnedMutexGuard<()>, RuntimeError> {
        let account_id = &scope.account_id;
        let is_known = self.require_snapshot(account_id)?.travel_policy.is_some();
        let patience_ms = if is_known { PATIENCE_MS } else { REQUEST_MS };
        let policy = self
            .hear_travel_policy(alive, session, patience_ms, cancellation)
            .await?;
        if policy.is_none() && self.require_snapshot(account_id)?.travel_policy.is_none() {
            return Err(no_connection());
        }
        let storage = self.storage_of(account_id).await?;
        if let Some(policy) = policy {
            // Also when the unlock is refused after this, because the next attempt may be offline.
            let applied = alive.run(cancellation, self.apply_travel_policy(scope, &policy));
            applied.await?;
        }
        Ok(storage)
    }

    /// Stores a policy that the Server just named to the person who asked for it. When this returns,
    /// nothing of another Vault is open any more. So the caller is no transfer itself.
    pub(super) async fn apply_travel_policy(
        &self,
        scope: &AccountScope,
        policy: &TravelPolicy,
    ) -> Result<Arc<AccountState>, RuntimeError> {
        let (stored, ended) = self
            .change_and_end(scope, |state| {
                state.apply_travel_policy(policy.clone());
                Ok(())
            })
            .await;
        stored?;
        ended.gone().await;
        self.wake_workers();
        self.require_snapshot(&scope.account_id)
    }
}
