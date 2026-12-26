//! Whether the Server answers, and since when what is here is complete.
use super::changes::AccountScope;
use super::session::Access;
use super::*;
use crate::{auth_http::Failure, replica::SyncCursor};

/// One request alone may get lost. The next one tells.
const SILENT_REQUESTS: u32 = 2;
/// After a new start nobody has to know it better than this.
const STORE_AFTER_MS: u64 = 5 * 60_000;

#[derive(Default)]
pub(super) struct Contact {
    /// Requests in a row that nobody answered.
    silent: u32,
    /// Attempts to fetch what the Server has, since everything was here for the last time.
    pub(super) failed_loads: u32,
    complete_at_ms: Option<u64>,
}

impl Contact {
    pub(super) fn is_offline(&self) -> bool {
        self.silent >= SILENT_REQUESTS
    }

    /// Whether a Device without anything of the Account has to say so. Until then it is loading.
    fn has_given_up(&self) -> bool {
        self.is_offline() || self.failed_loads >= SILENT_REQUESTS
    }

    /// What a host is told. While the Server answers, everything is as new as it can be. If this Device never
    /// had anything, it is also missing when the Server answers and cannot give it.
    pub(super) fn offline(&self, state: &AccountState) -> Option<OfflineStatus> {
        let is_missing = self.is_offline() || has_nothing(state) && self.has_given_up();
        is_missing.then(|| {
            let at = self.complete_at_ms.or(state.complete_at_ms);
            OfflineStatus {
                complete_at: at.and_then(|at| super::create::rfc3339(at).ok()),
            }
        })
    }
}

/// A new Vault that waits for the Server does not count: beside it, the Account would look empty.
fn has_nothing(state: &AccountState) -> bool {
    state.cursor == SyncCursor::Cold && state.vaults.is_empty() && state.items.is_empty()
}

impl Runtime {
    /// Whether this Device has never had anything of the Account and is fetching it now. An empty list
    /// would say that the Account is empty. What somebody has made here meanwhile is shown at once.
    pub(super) fn is_first_load(&self, access: &Access, account_id: &AccountId) -> bool {
        let state = self.replica.snapshot(account_id);
        let account = access.accounts.get(account_id);
        let goes_on = account.is_some_and(|account| {
            account.waiting_reason.is_none() && !account.contact.has_given_up()
        });
        state.is_some_and(|state| has_nothing(&state))
            && goes_on
            && self.work.is_running.load(Ordering::SeqCst)
    }

    /// Without an answer the next attempt may still bring it.
    pub(super) fn note_failed_load(&self, account_id: &AccountId, failure: &Failure) {
        let mut access = self.access();
        let contact = &mut access.account(account_id).contact;
        let had_given_up = contact.has_given_up();
        contact.failed_loads = contact.failed_loads.saturating_add(match failure {
            Failure::NoAnswer => 1,
            _ => SILENT_REQUESTS,
        });
        if contact.has_given_up() != had_given_up {
            access.touch();
            self.publish_in(&mut access);
        }
    }

    /// Whatever the Server says, it is there.
    pub(super) fn note_contact(&self, account_id: &AccountId, has_answered: bool) {
        self.change_contact(account_id, |contact| {
            contact.silent = match has_answered {
                true => 0,
                false => contact.silent.saturating_add(1),
            }
        });
    }

    pub(super) fn note_silence(&self, account_id: &AccountId) {
        self.change_contact(account_id, |contact| contact.silent = SILENT_REQUESTS);
    }

    fn change_contact(&self, account_id: &AccountId, change: impl FnOnce(&mut Contact)) {
        let mut access = self.access();
        let contact = &mut access.account(account_id).contact;
        let was_offline = contact.is_offline();
        change(contact);
        if contact.is_offline() != was_offline {
            access.touch();
            self.publish_in(&mut access);
        }
    }

    /// Nothing is missing here at this moment.
    pub(super) async fn note_complete(&self, scope: &AccountScope) {
        let now_ms = self.now();
        let contact = |access: &mut Access| {
            let contact = &mut access.account(&scope.account_id).contact;
            (contact.complete_at_ms, contact.failed_loads) = (Some(now_ms), 0);
        };
        contact(&mut self.access());
        let state = self.replica.snapshot(&scope.account_id);
        let known = state.and_then(|state| state.complete_at_ms).unwrap_or(0);
        // Somebody may have set the clock back since.
        if now_ms.abs_diff(known) >= STORE_AFTER_MS {
            let stored = self.change_account(scope, |state| {
                state.complete_at_ms = Some(now_ms);
                Ok(())
            });
            // The next time brings another chance.
            let _ = stored.await;
        }
    }
}
