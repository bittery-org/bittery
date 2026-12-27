//! The desktop app opens an Account in the browser extension (ADR 0004). Core there seals for Core here,
//! and the hosts between them only pass on what they cannot read.
use super::changes::AccountScope;
use super::desktop_app::OpenedBy;
use super::inactivity::Moment;
use super::local_access::sign_in_required;
use super::session::ended_meanwhile;
use super::vault_key::VaultKeyMaterial;
use super::*;
use crate::{
    account_keys::open_private_key,
    platform_storage::CurrentSessionDocument,
    protocol::{SealedUnlockKey, UnlockKeyRequest},
};
use bittery_crypto_core::{generate_uuid, open_unlock_key, seal_unlock_key, Handover, HandoverKey};

const TIME_MS: u64 = 30_000;

/// Waits for the answer. A Lock drops it, and so does the next request.
pub(super) struct AskedUnlock {
    asker: String,
    request: UnlockKeyRequest,
    key: HandoverKey,
    at: Moment,
    scope: AccountScope,
    alive: Alive,
}

impl UnlockKeyRequest {
    fn handover<'a>(&'a self, asker: &'a str) -> Handover<'a> {
        Handover {
            asker,
            request_id: &self.request_id,
            server_url: &self.server_url,
            user_id: &self.user_id,
        }
    }
}

impl Runtime {
    /// After a click of the person.
    pub(super) async fn request_unlock_key(
        &self,
        account_id: &AccountId,
        asker: &str,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let request = self.ask_for_unlock_key(account_id, asker, true).await?;
        Ok(RuntimeResponse::UnlockKeysRequested {
            requests: vec![request],
        })
    }

    /// `asker` is what the desktop app sees of this program.
    pub(super) async fn ask_for_unlock_key(
        &self,
        account_id: &AccountId,
        asker: &str,
        is_by_hand: bool,
    ) -> Result<UnlockKeyRequest, RuntimeError> {
        let begun = self.until_lock(account_id)?.cancellation();
        self.until_locks_are_stored(account_id).await;
        let alive = self.until_lock(account_id)?;
        let state = self.require_snapshot(account_id)?;
        let at = self.moment()?;
        let key = HandoverKey::generate();
        let mut access = self.access();
        let account = access.account(account_id);
        let identity = account.identity.as_ref().ok_or_else(sign_in_required)?;
        let request = UnlockKeyRequest {
            request_id: generate_uuid(),
            server_url: identity.server_url.clone(),
            user_id: state.user_id.clone(),
            public_key: key.public_key(),
        };
        // Somebody may have locked it since the app said that it is open there.
        if begun.is_cancelled()
            || alive.is_over()
            || (account.desktop_app.is_locked_by_hand && !is_by_hand)
        {
            return Err(ended_meanwhile());
        }
        account.asked_unlock = Some(AskedUnlock {
            asker: asker.into(),
            request: request.clone(),
            key,
            at,
            scope: AccountScope::from(&state),
            alive,
        });
        Ok(request)
    }

    /// Seals the key of an open Account. Only the native part of a host calls this. It is no request of
    /// the protocol, because a window could open the answer with the Secret Key that it may show.
    ///
    /// `asker` is the program that the host has verified, and never what the message says about it.
    pub async fn seal_unlock_key(
        &self,
        asker: &str,
        request: &UnlockKeyRequest,
    ) -> Result<SealedUnlockKey, RuntimeError> {
        // The computer may have slept, and nobody has looked at the time since.
        self.evaluate_inactivity().await?;
        let session = self.session_at(&request.server_url, &request.user_id)?;
        let scope = &session.scope;
        let storage = &self.platform_storage;
        let quick_unlock = storage.load_quick_unlock(&scope.account_id, &scope.incarnation);
        let cancellation = RequestCancellation::new();
        let quick_unlock = session.alive.run(&cancellation, quick_unlock).await?;
        let quick_unlock = quick_unlock.ok_or_else(sign_in_required)?;
        let (public_key, sealed) = seal_unlock_key(
            &session.keys.master_unlock_key,
            &quick_unlock.secret_key,
            &request.public_key,
            request.handover(asker),
        )
        .map_err(|_| opens_nothing())?;
        let sealed = serde_json::to_string(&sealed).map_err(|_| opens_nothing())?;
        if session.alive.is_over() {
            return Err(ended_meanwhile());
        }
        Ok(SealedUnlockKey {
            request_id: request.request_id.clone(),
            public_key,
            sealed,
        })
    }

    fn session_at(&self, server_url: &str, user_id: &str) -> Result<Arc<Session>, RuntimeError> {
        self.ensure_open()?;
        if server_url == crate::LOCAL_ORIGIN {
            return Err(opens_nothing());
        }
        let access = self.access();
        let is_it = |account_id: &AccountId, account: &super::session::AccountAccess| {
            let identity = account.identity.as_ref();
            let state = self.replica.snapshot(account_id);
            account.door.as_ref().is_none_or(|door| door.pin.is_none())
                && identity.is_some_and(|identity| identity.server_url == server_url)
                && state.is_some_and(|state| state.user_id == user_id)
        };
        let mut accounts = access.accounts.iter();
        let (account_id, _) = accounts
            .find(|(account_id, account)| is_it(account_id, account))
            .ok_or_else(|| {
                RuntimeError::new(RuntimeErrorCode::AccountMissing, "no such Account is here")
            })?;
        let session = access.session(account_id).cloned();
        session.ok_or_else(|| {
            RuntimeError::new(
                RuntimeErrorCode::AuthenticationRequired,
                "the Account is locked",
            )
        })
    }

    /// Opens the Account with its own Session, like Biometric unlock. Every request has one try.
    pub(super) async fn unlock_with_key(
        &self,
        answer: SealedUnlockKey,
        cancellation: &RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.ensure_open()?;
        let asked = {
            let mut access = self.access();
            let mut accounts = access.accounts.values_mut();
            accounts.find_map(|account| {
                let asked = &mut account.asked_unlock;
                asked.take_if(|asked| asked.request.request_id == answer.request_id)
            })
        };
        let asked = asked.ok_or_else(opens_nothing)?;
        if asked.at.until(self.moment()?) >= TIME_MS {
            return Err(opens_nothing());
        }
        let AskedUnlock {
            asker,
            request,
            key: own,
            alive,
            scope,
            ..
        } = asked;
        let account_id = scope.account_id.clone();
        if !self.is_unlocked(&account_id) {
            let storage = &self.platform_storage;
            let quick_unlock = storage.load_quick_unlock(&account_id, &scope.incarnation);
            let quick_unlock = alive.run(cancellation, quick_unlock).await?;
            let quick_unlock = quick_unlock.ok_or_else(sign_in_required)?;
            let sealed = serde_json::from_str(&answer.sealed).map_err(|_| opens_nothing())?;
            let handover = request.handover(&asker);
            let secret_key = &quick_unlock.secret_key;
            let key = open_unlock_key(own, secret_key, &answer.public_key, &sealed, handover);
            let key = key.map_err(|_| opens_nothing())?;

            let session = self.session_for_unlock(&scope, &key).await?;
            open_private_key(&session.encrypted_private_key, &key).map_err(|_| opens_nothing())?;
            let storage_held = self
                .check_travel_policy(&alive, &scope, &session, cancellation)
                .await?;
            let session = self.session_for_unlock(&scope, &key).await?;
            // It is the same one, unless the browser has ended since.
            let storage = &self.platform_storage;
            storage.store_current_session(&session).await?;
            let keys = VaultKeyMaterial::new(key, session.encrypted_private_key.clone());
            let state = self.require_snapshot(&account_id)?;
            self.open_session_by(OpenedBy::DesktopApp, alive.clone(), &state, keys)?;
            self.share_unlock().await;
            drop(storage_held);
            self.keep_session(&account_id).await;
        }
        if alive.is_over() {
            return Err(ended_meanwhile());
        }
        Ok(RuntimeResponse::AccessChanged {
            account_id,
            access: AccountAccessState::Unlocked,
        })
    }

    /// The stored Session, as long as the Account is the one from before and the Session is not over.
    async fn session_for_unlock(
        &self,
        scope: &AccountScope,
        master_unlock_key: &[u8; 32],
    ) -> Result<CurrentSessionDocument, RuntimeError> {
        let state = self.require_snapshot(&scope.account_id)?;
        scope.require(&state)?;
        let stored = self.stored_session(&scope.account_id, &scope.incarnation);
        let session = match stored.await? {
            Some(session) => session,
            None => self
                .kept_session(&state, master_unlock_key)
                .await?
                .ok_or_else(sign_in_required)?,
        };
        if session.is_over(self.clock.now_ms()?) {
            return Err(sign_in_required());
        }
        Ok(session)
    }
}

fn opens_nothing() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AccessDenied,
        "this answer opens no Account",
    )
}
