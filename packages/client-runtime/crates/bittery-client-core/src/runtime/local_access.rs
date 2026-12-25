//! Opening an installed Account with its master password, and what a new Device needs for that.
use super::changes::AccountScope;
use super::password_here::{is_silence, no_connection};
use super::session::{ended_meanwhile, Session};
use super::vault_key::VaultKeyMaterial;
use super::*;
use crate::{
    device_timer::within,
    platform_storage::AccountMetadataDocument,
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
        self.unlock_with(account_id, master_password, true, cancellation)
            .await
    }

    /// `is_asked` is false for an Account that only opens along with another one.
    async fn unlock_with(
        &self,
        account_id: AccountId,
        master_password: &str,
        is_asked: bool,
        cancellation: &RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.ensure_open()?;
        let begun = self.until_lock(&account_id)?.cancellation();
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
        let scope = AccountScope::from(&state);
        let checked = async {
            // With bad reception nobody waits long for what is here anyway.
            let patience_ms = match self.can_open_here(&state).await? {
                true => PATIENCE_MS,
                false => u64::MAX,
            };
            let checked = self.check_password(&state, master_password, cancellation);
            let checked = within(&*self.device_timer, patience_ms, checked).await;
            checked.unwrap_or_else(|| Err(no_connection()))
        };
        let opened = match alive.run(cancellation, checked).await {
            Ok(Checked::Verified(verified)) => self.open_verified(&alive, &scope, *verified).await,
            Err(silence) if is_silence(&silence) => {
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
                Ok(_) => match self.fits_here(&account_id, master_password).await {
                    Ok(()) => {
                        let unlock = self.unlock_with(
                            account_id.clone(),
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
        cancellation: &RequestCancellation,
    ) -> Result<Checked, RuntimeError> {
        let (account_id, incarnation) = (&state.account_id, &state.incarnation);
        let storage = &self.platform_storage;
        let metadata = storage.load_account_metadata_for_authentication(account_id, incarnation);
        let metadata = metadata.await?.ok_or_else(sign_in_required)?;
        let quick_unlock = storage.load_quick_unlock_for_authentication(account_id, incarnation);
        let quick_unlock = quick_unlock.await?.ok_or_else(sign_in_required)?;
        let http = self.sessionless_http(
            &metadata.whole_address(),
            metadata.insecure_transport_confirmed,
        )?;
        let email = bittery_crypto_core::normalize_email(&metadata.email);
        let input = AuthenticationInput {
            email: &email,
            master_password,
            secret_key: &quick_unlock.secret_key,
            pinned_kdf_profile: Some(&metadata.pinned_kdf_profile),
        };
        match authenticate(&http, input, cancellation.clone()).await {
            Err(error)
                if error.code == RuntimeErrorCode::CredentialsRejected
                    && self
                        .was_deleted(&http, state, &email, cancellation.clone())
                        .await? =>
            {
                Ok(Checked::Deleted)
            }
            verified => Ok(Checked::Verified(Box::new(verified?))),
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
        storage.store_quick_unlock(&prepared.quick_unlock).await?;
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
        self.access()
            .account(account_id)
            .describe(&prepared.metadata);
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

    /// The Server under the address that opened it here, which is not always the one it calls its own.
    /// Where a browser has a cookie, only the Server knows the secret part. It tells everybody who came in
    /// with it.
    pub(super) async fn address_to_pass_on(
        &self,
        metadata: &AccountMetadataDocument,
    ) -> Result<String, RuntimeError> {
        if metadata.door.is_some() {
            return Ok(metadata.whole_address());
        }
        let (server_url, confirmed) = (
            &metadata.normalized_server_url,
            metadata.insecure_transport_confirmed,
        );
        let http = self.sessionless_http(server_url, confirmed)?;
        let answer = http.server_address(RequestCancellation::new()).await?;
        let door = ServerAddress::parse(&answer.address, confirmed)?.door;
        Ok(whole_address(server_url, door.as_ref()))
    }

    /// What the person types on another Device to sign in there.
    pub(super) async fn device_setup(
        &self,
        session: &Session,
        account_id: AccountId,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let (storage, scope) = (&self.platform_storage, &session.scope);
        let metadata = storage.load_account_metadata(&account_id, &scope.incarnation);
        let metadata = metadata.await?.ok_or_else(sign_in_required)?;
        let quick_unlock = storage.load_quick_unlock(&account_id, &scope.incarnation);
        let quick_unlock = quick_unlock.await?.ok_or_else(sign_in_required)?;
        let name = Some(&metadata.name).filter(|name| !name.is_empty());
        Ok(RuntimeResponse::DeviceSetup {
            disclosure: crate::DeviceSetupDisclosure {
                account_id,
                email: metadata.email.clone(),
                server_url: self.address_to_pass_on(&metadata).await?,
                team_name: metadata.team_name.as_ref().or(name).cloned(),
                secret_key: quick_unlock.secret_key.clone(),
            },
        })
    }
}

/// This Device does not store what the master password alone would need.
pub(super) fn sign_in_required() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthenticationRequired,
        "this Device has to sign in to the Account again",
    )
}
