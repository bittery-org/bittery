//! Opening an installed Account with its master password, and what a new Device needs for that.
use super::changes::AccountScope;
use super::password_here::{is_silence, no_connection};
use super::session::ended_meanwhile;
use super::vault_key::VaultKeyMaterial;
use super::*;
use crate::{
    device_timer::within,
    server_address::{whole_address, ServerAddress},
};
use std::collections::HashSet;

/// The whole ceremony has several requests, and the keys take a moment as well.
const PATIENCE_MS: u64 = 10_000;

/// What the Server said about the master password.
enum Checked {
    Verified(Box<VerifiedAuthentication>),
    /// It is refused because the Account does not exist any more.
    Deleted,
}

impl Runtime {
    pub(super) async fn quick_unlock(
        &self,
        account_id: AccountId,
        master_password: &str,
        cancellation: &RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let begun = self.until_lock(&account_id)?.cancellation();
        self.unlock_with(account_id, begun, master_password, true, cancellation)
            .await
    }

    /// `begun` is from the moment when somebody asked for it, and a Lock since then wins. `is_asked` is false for an
    /// Account that only opens along with another one.
    async fn unlock_with(
        &self,
        account_id: AccountId,
        begun: RequestCancellation,
        master_password: &str,
        is_asked: bool,
        cancellation: &RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.ensure_open()?;
        self.until_locks_are_stored(&account_id).await;
        // This tab may have slept through a Lock. Only that one may come before the unlock.
        let slept_through = self.follow_other_tabs(&account_id).await?;
        let alive = self.until_lock(&account_id)?;
        if begun.is_cancelled() && slept_through.is_empty() {
            return Err(ended_meanwhile());
        }
        let signing_in = alive
            .run(cancellation, self.begin_signing_in(&account_id))
            .await?;
        let state = self.require_snapshot(&account_id)?;
        if state.is_signed_out {
            return Err(sign_in_required());
        }
        let scope = AccountScope::from(&state);
        let checked = async {
            // With bad reception nobody waits long for what is here anyway.
            let patience_ms = match self.can_open_here(&state).await? {
                true => PATIENCE_MS,
                false => u64::MAX,
            };
            self.check_password(&state, master_password, patience_ms, cancellation)
                .await
        };
        let opened = match alive.run(cancellation, checked).await {
            Ok(Checked::Verified(verified)) => self.open_verified(&alive, &scope, *verified).await,
            Err(silence)
                if is_silence(&silence) || silence.code == RuntimeErrorCode::ServerKeyMismatch =>
            {
                self.open_without_connection(&alive, &scope, master_password, silence)
                    .await
            }
            Err(locked) if locked.code == RuntimeErrorCode::AccountLocked => {
                // The Session here ended for another reason, so the Device has not heard of it yet.
                drop((signing_in, alive));
                let reason = AccountWaitingReason::RemovedFromTeam;
                self.give_up(&account_id, reason).await?;
                return Err(locked);
            }
            Err(error) => Err(error),
            Ok(Checked::Deleted) => {
                // The removal waits until nobody holds anything of the Account.
                drop((signing_in, alive));
                let state = self.require_snapshot(&account_id)?;
                self.keep_what_was_known(&state).await?;
                self.remove_deleted_account(account_id).await;
                return Err(account_deletion::account_deleted());
            }
        };
        opened?;
        // The worker goes on before anybody waits for it.
        drop(signing_in);
        #[cfg(feature = "mobile")]
        if is_asked {
            self.note_person(std::slice::from_ref(&account_id));
        }
        #[cfg(not(feature = "mobile"))]
        let _ = is_asked;
        self.after_unlock(&alive, &account_id, cancellation).await?;
        Ok(RuntimeResponse::SignedIn {
            account_id,
            user_id: state.user_id.clone(),
        })
    }

    /// The other Accounts that may have the same password, one after the other. A Lock counts from the
    /// start, also for one that is not its turn yet.
    ///
    /// Nobody is opening these, so the password goes only to the Server of an Account that it opens here
    /// already. Another one would count there as a failed sign-in. After a change of the password elsewhere
    /// the person opens the Account itself, with `quick_unlock`.
    pub(super) async fn quick_unlock_accounts(
        &self,
        account_ids: Vec<AccountId>,
        master_password: &str,
        cancellation: &RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.ensure_open()?;
        let mut seen = HashSet::new();
        let targets = account_ids
            .into_iter()
            .filter(|account_id| seen.insert(account_id.clone()));
        let targets: Vec<_> = targets
            .map(|account_id| {
                let begun = self.until_lock(&account_id);
                (account_id, begun.map(|alive| alive.cancellation()))
            })
            .collect();
        let mut accounts = Vec::with_capacity(targets.len());
        for (account_id, begun) in targets {
            let unlocked = match begun {
                Ok(begun) if begun.is_cancelled() => Err(ended_meanwhile()),
                // They only come along. If the first one is locked again, somebody has left meanwhile.
                Ok(_) if self.unlocked_accounts().is_empty() => Err(ended_meanwhile()),
                Ok(begun) => match self.fits_here(&account_id, master_password).await {
                    Ok(()) => {
                        let unlock = self.unlock_with(
                            account_id.clone(),
                            begun,
                            master_password,
                            false,
                            cancellation,
                        );
                        let unlocked = Box::pin(unlock).await.map(|_| ());
                        let is_outdated = unlocked.as_ref().is_err_and(|error| {
                            error.code == RuntimeErrorCode::CredentialsRejected
                        });
                        self.access().account(&account_id).has_other_password = is_outdated;
                        unlocked
                    }
                    Err(error) => Err(error),
                },
                Err(error) => Err(error),
            };
            accounts.push(crate::AccountUnlockResult {
                account_id,
                failure: unlocked.err().map(|error| error.code),
            });
        }
        Ok(RuntimeResponse::AccountsUnlocked { accounts })
    }

    async fn check_password(
        &self,
        state: &AccountState,
        master_password: &str,
        patience_ms: u64,
        cancellation: &RequestCancellation,
    ) -> Result<Checked, RuntimeError> {
        let (account_id, incarnation) = (&state.account_id, &state.incarnation);
        let storage = &self.platform_storage;
        let metadata = storage.load_account_metadata_for_authentication(account_id, incarnation);
        let metadata = metadata.await?.ok_or_else(sign_in_required)?;
        let quick_unlock = storage.load_quick_unlock_for_authentication(account_id, incarnation);
        let quick_unlock = quick_unlock.await?.ok_or_else(sign_in_required)?;
        let http = self.account_http(&metadata)?;
        let email = bittery_crypto_core::normalize_email(&metadata.email);
        let session = self.stored_session(account_id, incarnation).await?;
        let input = AuthenticationInput {
            email: &email,
            master_password,
            secret_key: &quick_unlock.secret_key,
            pinned_kdf_profile: Some(&metadata.pinned_kdf_profile),
            session: session.as_ref().map(|session| &*session.token),
        };
        let timer = &*self.device_timer;
        let signed_in = authenticate(&http, input, cancellation.clone());
        let signed_in = within(timer, patience_ms, signed_in).await;
        match signed_in.unwrap_or_else(|| Err(no_connection())) {
            Err(refused) if refused.code == RuntimeErrorCode::CredentialsRejected => {
                // The refusal is final. Whether the Account is gone is another question, and silence answers only that one.
                let was_deleted = self.was_deleted(&http, state, &email, cancellation.clone());
                match within(timer, patience_ms, was_deleted).await {
                    Some(Ok(true)) => Ok(Checked::Deleted),
                    _ => Err(refused),
                }
            }
            verified => {
                let mut verified = verified?;
                http.stable_picture(&mut verified.user.team_avatar_url);
                Ok(Checked::Verified(Box::new(verified)))
            }
        }
    }

    /// Opens an Account with what the Server just confirmed. `scope` is the Account as it was before
    /// the Server was asked, so an unlock that overlaps a Lock of another tab loses as well.
    ///
    /// Everything about the sign-in is stored first. The last change stores what follows for the
    /// Vaults, and only then the Account opens.
    pub(super) async fn open_verified(
        &self,
        alive: &Alive,
        scope: &AccountScope,
        verified: VerifiedAuthentication,
    ) -> Result<(), RuntimeError> {
        let (account_id, incarnation) = (&scope.account_id, &scope.incarnation);
        let _sign_in = self.sign_in_of(account_id).await?;
        if alive.is_over() {
            return Err(ended_meanwhile());
        }
        let stored = self.replica.stored(account_id).await?;
        let stored = stored.ok_or_else(sign_in_required)?;
        scope.require(&stored)?;
        let storage = &self.platform_storage;
        let metadata = storage
            .load_account_metadata(account_id, incarnation)
            .await?;
        let quick_unlock = storage.load_quick_unlock(account_id, incarnation).await?;
        // A copy that cannot be read counts as off. The password is enough without it.
        let biometric_unlock = storage.load_biometric_unlock(account_id, incarnation).await;
        let prepared = prepare_quick_unlock(
            verified,
            metadata.ok_or_else(sign_in_required)?,
            quick_unlock.ok_or_else(sign_in_required)?,
            matches!(biometric_unlock, Ok(Some(_))),
            &*self.clock,
        )?;
        storage.store_account_metadata(&prepared.metadata).await?;
        self.store_password_entry(&prepared.quick_unlock).await?;
        if let Some(biometric_unlock) = &prepared.biometric_unlock {
            self.keep_biometric_unlock(biometric_unlock).await?;
        }
        storage
            .store_current_session(&prepared.current_session)
            .await?;
        let keys = VaultKeyMaterial::new(
            prepared.master_unlock_key,
            prepared.current_session.encrypted_private_key.clone(),
        );
        let (on_server, policy) = (&prepared.keys_on_server, &prepared.travel_policy);
        self.adopt_sign_in(scope, &keys, on_server, policy).await?;
        {
            let mut access = self.access();
            let account = access.account(account_id);
            account.describe(&prepared.metadata);
            account.waiting_reason = None;
        }
        self.open_session(alive.clone(), &self.require_snapshot(account_id)?, keys)
    }

    /// Whoever unlocks sees what the Server has now, if it can be reached.
    pub(super) async fn after_unlock(
        &self,
        alive: &Alive,
        account_id: &AccountId,
        cancellation: &RequestCancellation,
    ) -> Result<(), RuntimeError> {
        self.share_unlock().await;
        let _ = alive
            .run(cancellation, self.fetch_now(account_id, cancellation))
            .await;
        if alive.is_over() {
            return Err(ended_meanwhile());
        }
        Ok(())
    }
}

impl AuthHttpClient<'_> {
    /// The Server under the address that opened it here, which is not always the one it calls its own.
    /// Where a browser has a cookie, only the Server knows the secret part. It tells everybody who came in
    /// with it. Without that part nobody gets in, so there is no address then.
    pub(super) async fn address_to_pass_on(
        &self,
        insecure_transport_confirmed: bool,
    ) -> Result<String, RuntimeError> {
        if self.door().is_some() {
            return Ok(self.whole_address());
        }
        let answer = self.server_address(RequestCancellation::new()).await?;
        let door = ServerAddress::parse(&answer.address, insecure_transport_confirmed)?.door;
        let mut door = door.ok_or_else(|| {
            RuntimeError::new(
                RuntimeErrorCode::AuthenticationUnavailable,
                "the Server does not say what opens it",
            )
        })?;
        // A reply may supply a door secret, never a new trust decision for the address we used.
        door.pin = None;
        Ok(whole_address(&self.normalized_server_url(), Some(&door)))
    }
}

/// This Device does not store what the master password alone would need.
pub(super) fn sign_in_required() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthenticationRequired,
        "this Device has to sign in to the Account again",
    )
}
