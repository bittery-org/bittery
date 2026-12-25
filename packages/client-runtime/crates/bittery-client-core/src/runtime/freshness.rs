//! Whether the Server answers, and since when what is here is complete.
use super::changes::AccountScope;
use super::*;

/// One request alone may get lost. The next one tells.
const SILENT_REQUESTS: u32 = 2;
/// After a new start nobody has to know it better than this.
const STORE_AFTER_MS: u64 = 5 * 60_000;

#[derive(Default)]
pub(super) struct Contact {
    /// Requests in a row that nobody answered.
    silent: u32,
    complete_at_ms: Option<u64>,
}

impl Contact {
    pub(super) fn is_offline(&self) -> bool {
        self.silent >= SILENT_REQUESTS
    }

    /// What a host is told. While the Server answers, everything is as new as it can be.
    pub(super) fn offline(&self, state: &AccountState) -> Option<OfflineStatus> {
        self.is_offline().then(|| {
            let at = self.complete_at_ms.max(state.complete_at_ms);
            OfflineStatus {
                complete_at: at.and_then(|at| super::create::rfc3339(at).ok()),
            }
        })
    }
}

impl Runtime {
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
            access.account(&scope.account_id).contact.complete_at_ms = Some(now_ms);
        };
        contact(&mut self.access());
        let state = self.replica.snapshot(&scope.account_id);
        let known = state.and_then(|state| state.complete_at_ms).unwrap_or(0);
        if now_ms.saturating_sub(known) >= STORE_AFTER_MS {
            let stored = self.change_account(scope, |state| {
                state.complete_at_ms = Some(now_ms);
                Ok(())
            });
            // The next time brings another chance.
            let _ = stored.await;
        }
    }
}
