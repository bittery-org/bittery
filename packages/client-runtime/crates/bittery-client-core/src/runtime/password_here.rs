//! The master password without the Server: to open an Account while there is no connection, and before an
//! export. It is right if it opens the private key that this Device stores for Biometric unlock as well.
//!
//! Nothing here is a new secret. Somebody with a copy of the Device can try passwords on this key anyway,
//! and still needs the Secret Key that lies beside it.
use super::changes::AccountScope;
use super::local_access::sign_in_required;
use super::session::{ended_meanwhile, Session};
use super::vault_key::VaultKeyMaterial;
use super::*;
use crate::{
    account_keys::{open_private_key, MasterUnlockKey},
    authentication::credentials_rejected,
    platform_storage::{AccountMetadataDocument, QuickUnlockDocument},
    protocol::TeamPageProblem,
    server_contract::ErrorCode,
};
use bittery_crypto_core::{derive_keys, normalize_email};
use sha2::{Digest, Sha256};

const TRIES: u32 = 5;
const PAUSE_MS: u64 = 30_000;

/// Wrong passwords in a row. It slows somebody down who sits at the keyboard and nothing more, so a new
/// start of the app forgets it.
#[derive(Default)]
pub(super) struct WrongPasswords {
    count: u32,
    pause_ends_at_ms: u64,
}

/// Whether nobody answered at all, also not whether this is the password. What the Server refuses, or cannot decide, stays undecided here too.
pub(super) fn is_silence(error: &RuntimeError) -> bool {
    error.team_page_problem.is_none()
        && matches!(
            error.code,
            RuntimeErrorCode::ConnectionRequired
                | RuntimeErrorCode::RetryableTransport
                | RuntimeErrorCode::ServerClosed
        )
}

pub(super) fn no_connection() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::ConnectionRequired,
        "the Server does not answer",
    )
}

impl Runtime {
    /// Whether this Device has everything that opens the Account without the Server. Somebody who enters
    /// the password while it is open wants a new Session, and only the Server has one.
    pub(super) async fn can_open_here(&self, state: &AccountState) -> Result<bool, RuntimeError> {
        Ok(!self.is_unlocked(&state.account_id)
            && state.travel_policy.is_some()
            && self.private_key_here(state).await?.is_some())
    }

    async fn private_key_here(&self, state: &AccountState) -> Result<Option<String>, RuntimeError> {
        let session = self
            .stored_session(&state.account_id, &state.incarnation)
            .await?;
        let private_key = session.map(|session| session.encrypted_private_key.clone());
        // Another tab may have signed in with new credentials. This key belongs to the old ones then.
        Ok(private_key.filter(|key| {
            let opened_with = hex::encode(Sha256::digest(key));
            let expected = state.opened_with.as_ref();
            expected.is_none_or(|expected| *expected == opened_with)
        }))
    }

    /// Opens the Account as it was left, with the last known Travel policy and without a new Session.
    /// `silence` is why the Server could not be asked, for a Device that needs it.
    pub(super) async fn open_without_connection(
        &self,
        alive: &Alive,
        scope: &AccountScope,
        master_password: &str,
        silence: RuntimeError,
    ) -> Result<(), RuntimeError> {
        let (account_id, incarnation) = (&scope.account_id, &scope.incarnation);
        let _sign_in = self.sign_in_of(account_id).await?;
        if alive.is_over() {
            return Err(ended_meanwhile());
        }
        let stored = self.replica.stored(account_id).await?;
        let stored = stored.ok_or_else(sign_in_required)?;
        scope.require(&stored)?;
        if !self.can_open_here(&stored).await? {
            return Err(silence);
        }
        let private_key = self.private_key_here(&stored).await?;
        let private_key = private_key.ok_or_else(sign_in_required)?;
        let (metadata, quick_unlock) = self.stored_credentials(account_id, incarnation).await?;
        // A page can say that this Device only knows the password from before.
        self.note_silence(account_id);
        let credentials = (&metadata, &quick_unlock);
        let key = self.check_password_here(credentials, &private_key, master_password)?;
        let entered = quick_unlock.record_master_password_entry(self.clock.now_ms()?)?;
        self.platform_storage.store_quick_unlock(&entered).await?;
        let keys = VaultKeyMaterial::new(key, private_key);
        self.open_session(alive.clone(), &self.require_snapshot(account_id)?, keys)
    }

    /// Whatever asks for the master password of an open Account without the Server asks here, so that
    /// all of it shares one pause.
    pub(super) async fn require_password(
        &self,
        session: &Session,
        master_password: &str,
    ) -> Result<(), RuntimeError> {
        let scope = &session.scope;
        let (metadata, quick_unlock) = self
            .stored_credentials(&scope.account_id, &scope.incarnation)
            .await?;
        let private_key = &session.keys.encrypted_private_key;
        self.check_password_here((&metadata, &quick_unlock), private_key, master_password)?;
        Ok(())
    }

    /// For an Account that nobody is opening. It is no try, so it neither counts nor waits.
    pub(super) async fn fits_here(
        &self,
        account_id: &AccountId,
        master_password: &str,
    ) -> Result<(), RuntimeError> {
        let state = self.require_snapshot(account_id)?;
        if self.access().account(account_id).has_other_password {
            return Err(credentials_rejected());
        }
        let private_key = self.private_key_here(&state).await?;
        let private_key = private_key.ok_or_else(sign_in_required)?;
        let (metadata, quick_unlock) = self
            .stored_credentials(account_id, &state.incarnation)
            .await?;
        let key = derive_here(&metadata, &quick_unlock, master_password)?;
        match open_private_key(&private_key, &key) {
            Ok(_) => Ok(()),
            Err(_) => Err(credentials_rejected()),
        }
    }

    async fn stored_credentials(
        &self,
        account_id: &AccountId,
        incarnation: &crate::Incarnation,
    ) -> Result<(AccountMetadataDocument, QuickUnlockDocument), RuntimeError> {
        let storage = &self.platform_storage;
        let metadata = storage.load_account_metadata(account_id, incarnation);
        let metadata = metadata.await?.ok_or_else(sign_in_required)?;
        let quick_unlock = storage.load_quick_unlock(account_id, incarnation);
        let quick_unlock = quick_unlock.await?.ok_or_else(sign_in_required)?;
        Ok((metadata, quick_unlock))
    }

    fn check_password_here(
        &self,
        (metadata, quick_unlock): (&AccountMetadataDocument, &QuickUnlockDocument),
        encrypted_private_key: &str,
        master_password: &str,
    ) -> Result<MasterUnlockKey, RuntimeError> {
        let account_id = &metadata.account_id;
        let now_ms = self.elapsed();
        let pause = self
            .access()
            .account(account_id)
            .wrong_passwords
            .pause_ends_at_ms;
        if pause > now_ms {
            return Err(too_many_tries(pause - now_ms));
        }
        let key = derive_here(metadata, quick_unlock, master_password)?;
        let is_right = open_private_key(encrypted_private_key, &key).is_ok();
        let mut access = self.access();
        let wrong = &mut access.account(account_id).wrong_passwords;
        if is_right {
            *wrong = WrongPasswords::default();
            return Ok(key);
        }
        wrong.count += 1;
        if wrong.count == TRIES {
            *wrong = WrongPasswords {
                count: 0,
                pause_ends_at_ms: now_ms.saturating_add(PAUSE_MS),
            };
        }
        Err(credentials_rejected())
    }
}

fn derive_here(
    metadata: &AccountMetadataDocument,
    quick_unlock: &QuickUnlockDocument,
    master_password: &str,
) -> Result<MasterUnlockKey, RuntimeError> {
    let derived = derive_keys(
        master_password,
        &quick_unlock.secret_key,
        &normalize_email(&metadata.email),
        &metadata.pinned_kdf_profile,
    );
    let derived = derived.map_err(|_| credentials_rejected())?;
    Ok(Zeroizing::new(derived.master_unlock_key))
}

/// The same answer as that of a Server that limits the tries, so a page counts down in the same way.
fn too_many_tries(left_ms: u64) -> RuntimeError {
    let mut error = RuntimeError::new(RuntimeErrorCode::RateLimited, "too many wrong passwords");
    error.team_page_problem = Some(Box::new(TeamPageProblem {
        status: 429,
        code: ErrorCode::RateLimited,
        message: "Too many wrong passwords on this Device".into(),
        request_id: String::new(),
        retryable: true,
        retry_after_seconds: u32::try_from(left_ms.div_ceil(1_000)).ok(),
        field_errors: Vec::new(),
    }));
    error
}
