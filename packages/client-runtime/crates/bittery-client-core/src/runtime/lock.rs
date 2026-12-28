//! Lock and Sign out. Both take the Session away in one step and then wait until nothing of it is
//! left. They differ only in what the Device keeps.
//!
//! A Lock does not touch the accepted work: it is encrypted, still waits here, and is sent all the same.
//! After a Sign out nothing is left of it.
use super::session::{AccountAccess, Ended, Storing};
use super::*;

/// A Session that the Server has not been told about yet. It lives in memory for one attempt.
pub(super) struct SessionToEnd {
    /// With its secret part.
    server_url: String,
    insecure_transport_confirmed: bool,
    token: crate::SecretString,
    routes: crate::DirectRoutes,
}

impl Runtime {
    /// An Account that is not here is locked already, so asking twice does no harm.
    pub(crate) async fn lock(
        &self,
        account_id: &AccountId,
    ) -> Result<AccountAccessState, RuntimeError> {
        self.lock_all(&[account_id]).await?;
        let access = self.access();
        let account = access.accounts.get(account_id);
        Ok(account.map_or(AccountAccessState::SignedOut, AccountAccess::state))
    }

    /// Somebody who signs in at this moment does not get in either.
    pub(super) async fn lock_all(&self, account_ids: &[&AccountId]) -> Result<(), RuntimeError> {
        let end_sign_ins = Access::end_sign_ins;
        self.lock_each(account_ids, end_sign_ins).await
    }

    /// All of them close before anybody waits for one.
    pub(super) async fn lock_each(
        &self,
        account_ids: &[&AccountId],
        end_others: impl Fn(&mut Access) -> Ended,
    ) -> Result<(), RuntimeError> {
        let mut closed = Vec::new();
        for account_id in account_ids {
            let taken = self.take_session(account_id, None, &end_others)?;
            closed.extend(taken.map(|taken| (account_id, taken)));
        }
        let mut result = Ok(());
        for (account_id, (held_number, ended, _storing)) in closed {
            ended.gone().await;
            // What is open in the app beside this process has a time of its own.
            if self.only_answers() {
                continue;
            }
            let raised = async {
                let _storage = self.storage_of(account_id).await?;
                self.raise_lock_number(account_id, held_number, |_| {})
                    .await
            };
            result = result.and(raised.await);
        }
        result
    }

    /// Also forgets how the Account is opened with the password alone, its Vaults and Items, and what was
    /// not sent yet. `AccountStatus::unsent_changes` says before how much that is. The Session at the
    /// Server ends as well, if the Server can be reached now.
    pub(super) async fn sign_out(
        &self,
        account_id: &AccountId,
    ) -> Result<AccountAccessState, RuntimeError> {
        self.close_for_good(account_id, None).await?;
        Ok(AccountAccessState::SignedOut)
    }

    /// The same because the Server said that this Device must not keep anything of the Account. That needs
    /// no key, so it also works while the Account is locked.
    pub(super) async fn give_up(
        &self,
        account_id: &AccountId,
        reason: AccountWaitingReason,
    ) -> Result<(), RuntimeError> {
        self.close_for_good(account_id, Some(reason)).await
    }

    async fn close_for_good(
        &self,
        account_id: &AccountId,
        given_up: Option<AccountWaitingReason>,
    ) -> Result<(), RuntimeError> {
        // No key is left when this answers, and the request to the Server goes on without the host.
        let signed_out = AccountAccessState::SignedOut;
        let Some((held_number, ended, _storing)) =
            self.take_session(account_id, Some(signed_out), Access::end_sign_ins)?
        else {
            return Ok(());
        };
        ended.gone().await;
        let is_gone = given_up == Some(AccountWaitingReason::AccountDeleted);
        let _catalog = if is_gone {
            let catalog = self.catalog().await;
            // The worker can learn of deletion after the original answer was lost.
            self.withdraw_publication(&TeardownScope::Account {
                account_id: account_id.clone(),
            })
            .await;
            Some(catalog)
        } else {
            None
        };
        let _sign_in = self.sign_in_of(account_id).await?;
        let state = self.require_snapshot(account_id)?;
        // First, so that no other tab stays open when this one is interrupted. It leaves the mark that the next
        // start needs to delete what opens the Account.
        self.raise_lock_number(account_id, held_number, AccountState::forget_everything)
            .await?;
        if is_gone {
            self.keep_what_was_known(&state).await?;
            // The person can still read why. The next start deletes the rest, and nothing brings it back.
            self.note_removal(account_id).await?;
        }
        if given_up.is_none() {
            self.end_stored_session(account_id, &state.incarnation)
                .await;
        }
        self.remove_what_opens(account_id, &state.incarnation)
            .await?;
        {
            let mut access = self.access();
            let account = access.account(account_id);
            // A sign-in that was storing its result at that moment has called it locked.
            account.closed_as = signed_out;
            account.waiting_reason = given_up;
            account.contact = Default::default();
            // One that was being sealed when this began has come since.
            account.draft = None;
        }
        self.publish_change();
        Ok(())
    }

    /// `None` when there is no such Account.
    fn take_session(
        &self,
        account_id: &AccountId,
        closed_as: Option<AccountAccessState>,
        end_others: impl Fn(&mut Access) -> Ended,
    ) -> Result<Option<(Option<u64>, Ended, Storing)>, RuntimeError> {
        self.ensure_open()?;
        let mut access = self.access();
        super::session::require_staying(&access, Some(account_id))?;
        let others = end_others(&mut access);
        if self.replica.snapshot(account_id).is_none() {
            return Ok(None);
        }
        let session = access.session(account_id);
        let held_number = session.map(|session| session.scope.lock_epoch);
        let ended = access.close(account_id, closed_as).and(others);
        if closed_as.is_some() {
            access.account(account_id).waiting_reason = None;
        }
        let storing = access.account(account_id).begin_storing();
        self.publish_in(&mut access);
        Ok(Some((held_number, ended, storing)))
    }

    /// Every other tab finds the Lock here with its next change, also when it missed the message. Two
    /// tabs that lock at the same moment store the same number.
    async fn raise_lock_number(
        &self,
        account_id: &AccountId,
        held_number: Option<u64>,
        forget: impl Fn(&mut AccountState),
    ) -> Result<(), RuntimeError> {
        let Some(stored) = self.replica.stored(account_id).await? else {
            return Ok(());
        };
        let number = held_number.unwrap_or(stored.lock_epoch).saturating_add(1);
        self.replica
            .update(account_id, |state| {
                if state.incarnation == stored.incarnation {
                    state.lock_epoch = state.lock_epoch.max(number);
                    forget(state);
                }
                Ok(())
            })
            .await?;
        self.wake_workers();
        Ok(())
    }

    /// Deletes what opens the Account without the Secret Key. Nobody has its Session any more.
    pub(super) async fn forget_sign_in(
        &self,
        account_id: &AccountId,
        incarnation: &crate::Incarnation,
    ) -> Result<(), RuntimeError> {
        self.end_stored_session(account_id, incarnation).await;
        self.remove_what_opens(account_id, incarnation).await
    }

    async fn remove_what_opens(
        &self,
        account_id: &AccountId,
        incarnation: &crate::Incarnation,
    ) -> Result<(), RuntimeError> {
        self.biometric_port().forget(account_id).await;
        self.platform_storage
            .remove_unlock_material(account_id, incarnation)
            .await
    }

    async fn end_stored_session(&self, account_id: &AccountId, incarnation: &crate::Incarnation) {
        let storage = &self.platform_storage;
        let session = storage.load_current_session(account_id, incarnation).await;
        let metadata = storage.load_account_metadata(account_id, incarnation).await;
        let server = match metadata {
            Ok(Some(it)) => self.account_http(&it).ok().map(|http| {
                (
                    it.whole_address(),
                    it.insecure_transport_confirmed,
                    http.routes,
                )
            }),
            // Another tab has removed the Account.
            _ => {
                let access = self.access();
                let account = access.accounts.get(account_id);
                account.and_then(|account| {
                    let identity = account.identity.as_ref()?;
                    let address = crate::server_address::whole_address(
                        &identity.server_url,
                        account.door.as_ref(),
                    );
                    Some((address, false, account.routes.clone()))
                })
            }
        };
        if let (Ok(Some(session)), Some((server_url, insecure_transport_confirmed, routes))) =
            (session, server)
        {
            self.work.end_at_server(SessionToEnd {
                server_url,
                insecure_transport_confirmed,
                token: session.token.clone(),
                routes,
            });
        }
    }

    /// Tells the Server which Sessions ended here. Each has one attempt, and nothing of it is stored.
    pub(super) async fn end_sessions_at_server(&self) {
        let mut attempts = super::worker::SideBySide::default();
        loop {
            let mut wake = std::pin::pin!(self.work.wake.notified());
            wake.as_mut().enable();
            if self.is_closed() {
                return;
            }
            for session in self.work.take_sessions_to_end() {
                attempts.push((), Box::pin(self.end_at_server(session)));
            }
            tokio::select! {
                () = wake => {}
                () = attempts.one_done() => {}
            }
        }
    }

    async fn end_at_server(&self, session: SessionToEnd) {
        let http = self.http_at(&session.server_url, session.insecure_transport_confirmed);
        if let Ok(mut http) = http {
            http.routes = session.routes;
            let _ = http
                .end_session(&session.token, RequestCancellation::new())
                .await;
        }
    }
}
