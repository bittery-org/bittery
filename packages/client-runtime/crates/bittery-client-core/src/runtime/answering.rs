//! A Core that only answers. The AutoFill extension of iOS is a process of its own that opens the databases of
//! the app for one password, code or passkey. It always begins locked, and the app hears nothing of it.
//!
//! It uses the Session that is stored and never makes, renews or ends one. So the app stays signed in beside
//! it, and nothing of it is left at the Server.
use super::changes::AccountScope;
use super::local_access::sign_in_required;
use super::travel_policy::PATIENCE_MS;
use super::vault_key::VaultKeyMaterial;
use super::worker::SideBySide;
use super::*;
use crate::device_timer::REQUEST_MS;

/// What somebody can want from it. Everything else belongs to the app.
fn may_ask(request: &RuntimeRequest) -> bool {
    use RuntimeRequest as Request;
    matches!(
        request,
        Request::QuickUnlock { .. }
            | Request::BiometricAvailability { .. }
            | Request::BiometricUnlock { .. }
            | Request::BiometricUnlockAccounts { .. }
            | Request::SetBiometricEnabled { .. }
            | Request::SetLanguage { .. }
            | Request::RecheckDevice
            | Request::SearchItems { .. }
            | Request::FindLogins { .. }
            | Request::FillIn { .. }
            | Request::SetLoginAddress { .. }
            | Request::NoteItemUsed { .. }
            | Request::ReadLoginSuggestions { .. }
            | Request::FindPhonePasskeys { .. }
            | Request::FindPhonePasskeyPlaces { .. }
            | Request::UsePhonePasskey { .. }
            | Request::CreatePhonePasskey { .. }
    )
}

impl Runtime {
    pub(super) fn only_answers(&self) -> bool {
        let config = self.auth_client_config.as_ref();
        config.is_some_and(|config| config.only_answers)
    }

    /// The app may have signed out, removed the Account or hidden a Vault since the last question. From then on
    /// nothing of it goes out.
    pub(super) async fn before_an_answer(
        &self,
        request: &RuntimeRequest,
    ) -> Result<(), RuntimeError> {
        if !may_ask(request) {
            return Err(RuntimeError::new(
                RuntimeErrorCode::AccessDenied,
                "this Runtime only answers, and the app does everything else",
            ));
        }
        if !matches!(request, RuntimeRequest::SetLanguage { .. }) {
            self.recheck_device().await?;
        }
        Ok(())
    }

    /// Somebody has typed the master password, so a face or a finger is enough again for as long as in the app.
    /// The app may have stored something new while the password was checked. Then its word counts.
    async fn note_password_entry(
        &self,
        account_id: &AccountId,
        incarnation: &crate::Incarnation,
        checked: &crate::platform_storage::QuickUnlockDocument,
    ) -> Result<(), RuntimeError> {
        let (_, stored) = self.stored_credentials(account_id, incarnation).await?;
        if stored.secret_key != checked.secret_key {
            return Ok(());
        }
        let entered = stored.record_master_password_entry(self.clock.now_ms()?)?;
        self.platform_storage.store_quick_unlock(&entered).await
    }

    /// Opens an Account with the master password, which is checked here and never sent. Then the Server says
    /// whether this Device may still open it, and what Travel mode hides. Without a connection the last answer
    /// counts, as in the app.
    pub(super) async fn open_to_answer(
        &self,
        account_id: AccountId,
        master_password: &str,
        cancellation: &RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.ensure_open()?;
        let alive = self.until_lock(&account_id)?;
        let before = self.require_snapshot(&account_id)?;
        let (scope, incarnation) = (AccountScope::from(&before), &before.incarnation);
        let session = self.stored_session(&account_id, incarnation).await?;
        let session = session.ok_or_else(sign_in_required)?;
        let private_key = self.private_key_here(&before).await?;
        let private_key = private_key.ok_or_else(sign_in_required)?;
        let (metadata, quick_unlock) = self.stored_credentials(&account_id, incarnation).await?;
        let credentials = (&metadata, &quick_unlock);
        let key = self
            .check_password_here(credentials, &private_key, master_password)
            .await?;
        self.note_password_entry(&account_id, incarnation, &quick_unlock)
            .await?;
        let _storage = self
            .check_travel_policy(&alive, &scope, &session, cancellation)
            .await?;
        let state = self.require_snapshot(&account_id)?;
        scope.require(&state)?;
        let user_id = state.user_id.clone();
        self.open_session(alive, &state, VaultKeyMaterial::new(key, private_key))?;
        self.note_person(std::slice::from_ref(&account_id));
        Ok(RuntimeResponse::SignedIn {
            account_id,
            user_id,
        })
    }

    /// Everything that happens here without a question. Where the Server was silent during the unlock, its
    /// answer still counts for as long as the Account is open.
    pub(super) async fn hear_late_policies(&self) {
        let mut asking = SideBySide::default();
        loop {
            let mut wake = std::pin::pin!(self.work.wake.notified());
            wake.as_mut().enable();
            if self.is_closed() {
                return;
            }
            for account_id in self.unlocked_accounts() {
                let is_late = self.access().account(&account_id).contact.is_offline();
                if is_late && !asking.contains(&account_id) {
                    asking.push(
                        account_id.clone(),
                        Box::pin(self.hear_late_policy(account_id)),
                    );
                }
            }
            tokio::select! {
                () = wake => {}
                () = asking.one_done() => {}
            }
        }
    }

    async fn hear_late_policy(&self, account_id: AccountId) {
        let Ok(alive) = self.until_lock(&account_id) else {
            return;
        };
        let refused = loop {
            match self.apply_late_policy(&alive, &account_id).await {
                Ok(true) => return,
                Ok(false) => {}
                Err(_) => break !alive.is_over(),
            }
            let pause = async {
                self.rest(PATIENCE_MS).await;
                Ok(())
            };
            if alive.run(&RequestCancellation::new(), pause).await.is_err() {
                return;
            }
        };
        // Its end waits for this task too.
        drop(alive);
        if refused {
            // As if the Server had said so before the unlock.
            let mut access = self.access();
            let _ = access.close(&account_id, None);
            self.publish_in(&mut access);
        }
    }

    /// Whether the Server has answered.
    async fn apply_late_policy(
        &self,
        alive: &Alive,
        account_id: &AccountId,
    ) -> Result<bool, RuntimeError> {
        let never = RequestCancellation::new();
        let state = self.require_snapshot(account_id)?;
        let session = self.stored_session(account_id, &state.incarnation).await?;
        let session = session.ok_or_else(sign_in_required)?;
        let heard = self.hear_travel_policy(alive, &session, REQUEST_MS, &never);
        let Some(policy) = heard.await? else {
            return Ok(false);
        };
        let _storage = self.storage_of(account_id).await?;
        let scope = AccountScope::from(&state);
        let applied = alive.run(&never, self.apply_travel_policy(&scope, &policy));
        applied.await?;
        Ok(true)
    }
}
