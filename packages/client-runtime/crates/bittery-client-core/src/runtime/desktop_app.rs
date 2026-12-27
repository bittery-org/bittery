//! What the desktop app and the browser extension have in common while they can reach each other
//! (ADR 0004). The app says which of its Accounts are open. Core in the extension follows it.
use super::*;
use crate::{
    platform_storage::{CurrentSessionDocument, KeptSessionDocument},
    DesktopAppAccount,
};
use bittery_crypto_core::AadContext;

fn sealed_as(state: &AccountState) -> AadContext {
    AadContext {
        vault_id: String::new(),
        entity_id: state.incarnation.as_str().into(),
        entity_type: "kept_session".into(),
        version: 1,
        user_id: state.user_id.clone(),
    }
}

/// In the app. Only its native part calls these.
impl Runtime {
    /// Opening a setup page is not a lasting choice. Only an Account here needs a Server at startup.
    pub fn has_local_account(&self) -> bool {
        self.access().accounts.values().any(|account| {
            account
                .identity
                .as_ref()
                .is_some_and(|identity| identity.server_url == crate::LOCAL_ORIGIN)
        })
    }

    /// The whole state for the extension. An Account that is signed out here is no business of the app.
    /// `None` when the Runtime ends: then it has no Accounts any more, but the computer still does.
    pub fn accounts_for_extension(&self) -> Option<Vec<DesktopAppAccount>> {
        Some(
            self.extension_accounts()?
                .into_iter()
                .map(|(_, account)| account)
                .collect(),
        )
    }

    /// The browser's biometric prompt must only open Accounts that the browser can use.
    pub fn locked_accounts_for_extension(&self) -> Vec<AccountId> {
        self.extension_accounts()
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(id, account)| (!account.is_open).then_some(id))
            .collect()
    }

    fn extension_accounts(&self) -> Option<Vec<(AccountId, DesktopAppAccount)>> {
        let access = self.access();
        if self.is_closed() {
            return None;
        }
        let account = |state: Arc<AccountState>| {
            let account = access.accounts.get(&state.account_id)?;
            let access = account.state();
            (access != AccountAccessState::SignedOut).then_some(())?;
            let server_url = &account.identity.as_ref()?.server_url;
            // Browser fetch can neither reach the in-process Server nor verify a scanned key.
            (server_url != crate::LOCAL_ORIGIN
                && account.door.as_ref().is_none_or(|door| door.pin.is_none()))
            .then(|| {
                (
                    state.account_id.clone(),
                    DesktopAppAccount {
                        server_url: server_url.clone(),
                        user_id: state.user_id.clone(),
                        is_open: access == AccountAccessState::Unlocked,
                    },
                )
            })
        };
        let states = self.replica.snapshots().into_iter();
        Some(states.filter_map(account).collect())
    }

    /// The window closed or the person locked the Extension. A pending unlock loses too.
    /// A first signup can already hold keys before there is an Account to lock.
    pub async fn lock_everything(&self) -> Result<(), RuntimeError> {
        let (accounts, signing_in) = {
            let mut access = self.access();
            let ended = access.end_sign_ins();
            let accounts: Vec<_> = access.accounts.keys().cloned().collect();
            (accounts, ended)
        };
        let result = self.lock_all(&accounts.iter().collect::<Vec<_>>()).await;
        signing_in.gone().await;
        result
    }
}

/// Who opened an Account in the extension.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum OpenedBy {
    ThisDevice,
    DesktopApp,
}

/// What the extension knows of the app about one Account.
#[derive(Default)]
pub(super) struct InDesktopApp {
    /// See `AccountStatus::in_desktop_app`.
    pub(super) access: Option<AccountAccessState>,
    /// The key came from the app, so the Account closes together with it.
    pub(super) has_opened: bool,
    /// The person locked it here. Until the app has locked as well, its "open" means nothing.
    pub(super) is_locked_by_hand: bool,
    /// One request is enough for as long as it is open there. The next would fail in the same way.
    was_asked: bool,
}

impl InDesktopApp {
    pub(super) fn allow(&self, opened_by: OpenedBy) -> Result<(), RuntimeError> {
        let is_allowed = match self.access {
            Some(AccountAccessState::Unlocked) => true,
            None => opened_by == OpenedBy::ThisDevice,
            Some(_) => false,
        };
        is_allowed.then_some(()).ok_or_else(|| {
            RuntimeError::new(
                RuntimeErrorCode::AccessDenied,
                "the desktop app does not have the Account open",
            )
        })
    }

    /// Somebody has signed out here and comes back. What was asked before counts no more.
    pub(super) fn begin_anew(&mut self) {
        self.is_locked_by_hand = false;
        self.was_asked = false;
    }

    pub(super) fn note_opened(&mut self, opened_by: OpenedBy, was_open: bool) {
        self.is_locked_by_hand = false;
        self.has_opened = match opened_by {
            OpenedBy::ThisDevice => false,
            OpenedBy::DesktopApp => self.has_opened || !was_open,
        };
    }

    /// Answers whether to ask for the key.
    fn hear(&mut self, access: Option<AccountAccessState>, is_open: bool) -> bool {
        self.access = access;
        if access != Some(AccountAccessState::Unlocked) {
            self.was_asked = false;
            self.is_locked_by_hand &= access.is_none();
            return false;
        }
        let asks = !is_open && !self.is_locked_by_hand && !self.was_asked;
        self.was_asked |= asks;
        asks
    }
}

/// In the extension.
impl Runtime {
    /// Takes over what the app says, or `None` when it cannot be reached any more. Whoever unlocks one of
    /// them has unlocked both, so this asks for the key of whatever is open there.
    pub(super) async fn follow_desktop_app(
        &self,
        asker: &str,
        said: Option<Vec<DesktopAppAccount>>,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.ensure_open()?;
        let mut to_lock = Vec::new();
        let mut to_ask = Vec::new();
        let mut to_forget = Vec::new();
        // Somebody who only starts the app or the browser again still has the Account in both.
        let is_there = said.is_some();
        {
            let mut access = self.access();
            for state in self.replica.snapshots() {
                let account = access.account(&state.account_id);
                let server_url = account.identity.as_ref().map(|it| it.server_url.as_str());
                let mut said = said.iter().flatten();
                let said = said.find(|said| {
                    said.user_id == state.user_id && Some(said.server_url.as_str()) == server_url
                });
                let said = said.map(|said| match said.is_open {
                    true => AccountAccessState::Unlocked,
                    false => AccountAccessState::Locked,
                });
                let is_open = account.state() == AccountAccessState::Unlocked;
                let may_ask = account.state() != AccountAccessState::SignedOut;
                if account.desktop_app.hear(said, is_open) && may_ask {
                    to_ask.push(state.account_id.clone());
                }
                let is_over = said == Some(AccountAccessState::Locked)
                    || (said.is_none() && account.desktop_app.has_opened);
                if is_open && is_over {
                    to_lock.push(state.account_id.clone());
                }
                if is_there && said.is_none() {
                    to_forget.push(state.account_id.clone());
                }
            }
            access.touch();
        }
        let locked = self.lock_all(&to_lock.iter().collect::<Vec<_>>()).await;
        self.publish_all();
        // The clock of the app has counted for these, or it does from now on.
        self.inactivity.wake.notify_waiters();
        let mut forgotten = Ok(());
        for account_id in &to_forget {
            forgotten = forgotten.and(self.forget_kept_session(account_id).await);
        }
        locked.and(forgotten)?;
        for account_id in self.unlocked_accounts() {
            self.keep_session(&account_id).await;
        }
        let mut requests = Vec::new();
        for account_id in &to_ask {
            let asked = self.ask_for_unlock_key(account_id, asker, false);
            requests.extend(asked.await.ok());
        }
        Ok(RuntimeResponse::UnlockKeysRequested { requests })
    }

    /// A browser forgets the Session at its end, and then the key from the app would open an Account that
    /// nobody is signed in to. So as long as the app has the Account, its Session also stays here, sealed
    /// under that key. Without it the person types the password once more, so a failure is none.
    pub(super) async fn keep_session(&self, account_id: &AccountId) {
        let Some(open) = self.opened(account_id) else {
            return;
        };
        let keep = async {
            let _storage = self.storage_of(account_id).await?;
            let is_in_app = {
                let access = self.access();
                let account = access.accounts.get(account_id);
                account.is_some_and(|account| account.desktop_app.access.is_some())
            };
            if !is_in_app {
                return Ok(());
            }
            let state = self.require_snapshot(account_id)?;
            let incarnation = &open.scope.incarnation;
            let Some(session) = self.stored_session(account_id, incarnation).await? else {
                return Ok(());
            };
            let key = &open.keys.master_unlock_key;
            let sealed = sealed_notes::seal_as(&sealed_as(&state), key, &session)?;
            let kept = KeptSessionDocument::new(account_id.clone(), incarnation.clone(), sealed);
            self.platform_storage.store_kept_session(&kept).await
        };
        let _ = open.alive.run(&RequestCancellation::new(), keep).await;
    }

    /// The app does not have the Account any more, or it says goodbye.
    async fn forget_kept_session(&self, account_id: &AccountId) -> Result<(), RuntimeError> {
        let _storage = self.storage_of(account_id).await?;
        let incarnation = self.require_snapshot(account_id)?.incarnation.clone();
        let storage = &self.platform_storage;
        storage.remove_kept_session(account_id, &incarnation).await
    }

    pub(super) async fn kept_session(
        &self,
        state: &AccountState,
        master_unlock_key: &[u8; 32],
    ) -> Result<Option<CurrentSessionDocument>, RuntimeError> {
        let storage = &self.platform_storage;
        let kept = storage.load_kept_session(&state.account_id, &state.incarnation);
        Ok(kept.await?.and_then(|kept| {
            sealed_notes::open_as(&sealed_as(state), master_unlock_key, &kept.sealed)
        }))
    }

    pub(super) fn note_locked_by_hand(&self, account_id: &AccountId) {
        if let Some(account) = self.access().accounts.get_mut(account_id) {
            account.desktop_app.is_locked_by_hand = true;
        }
    }

    /// Only the clock of the app counts for what is open there.
    pub(super) fn counts_in_desktop_app(&self, account_id: &AccountId) -> bool {
        let access = self.access();
        let account = access.accounts.get(account_id);
        account
            .is_some_and(|account| account.desktop_app.access == Some(AccountAccessState::Unlocked))
    }
}
