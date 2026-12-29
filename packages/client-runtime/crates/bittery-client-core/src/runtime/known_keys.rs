//! Which key of another person this Device uses, and the eight words that show it.
//!
//! The Server is trusted for the first key of a User (ADR 0017). Nobody has to compare anything. Whoever
//! wants to compares the words, which are only shown.
use super::foreground_server::ForegroundServerFlow;
use super::team_admin::require_identifier;
use super::*;
use crate::{
    account_keys::open_private_key,
    known_keys::{number, KnownBefore},
    platform_storage::AccountMetadataDocument,
    words::{eight_words, WordLanguage},
    KeyWords,
};
use bittery_crypto_core::{public_key_fingerprint, public_key_from_private};

const UNREACHABLE: RuntimeErrorCode = RuntimeErrorCode::ConnectionRequired;

/// A key for each User, or why this Device does not use what the Server said.
pub(super) type KeysToUse = HashMap<String, Result<String, RuntimeError>>;

impl Runtime {
    /// The one place that decides about the key of another person, for everything that is shared.
    pub(super) async fn keys_to_use(
        &self,
        metadata: &AccountMetadataDocument,
        offered: impl IntoIterator<Item = (String, String)>,
    ) -> Result<KeysToUse, RuntimeError> {
        let (account_id, incarnation) = (&metadata.account_id, &metadata.incarnation);
        let storage = &self.platform_storage;
        let _sign_in = self.sign_in_of(account_id).await?;
        // Another tab may have removed the Account or signed in again. Nothing of it comes back.
        let current = storage.load_account_metadata(account_id, incarnation);
        current.await?.ok_or_else(super::session::ended_meanwhile)?;
        let known = storage.load_known_keys(metadata).await?;
        let mut now_known = known.clone();
        let offered = offered.into_iter().map(|(user_id, public_key)| {
            let accepted = now_known.accept(&user_id, &public_key);
            (user_id, accepted.map(|()| public_key))
        });
        let keys = offered.collect();
        if now_known != known {
            storage.store_known_keys(&now_known).await?;
        }
        Ok(keys)
    }

    /// Only for an Account that goes because the Server says so. What the person removes is gone.
    pub(super) async fn keep_what_was_known(
        &self,
        state: &AccountState,
    ) -> Result<(), RuntimeError> {
        let storage = &self.platform_storage;
        let metadata = storage.load_account_metadata(&state.account_id, &state.incarnation);
        let Some(metadata) = metadata.await? else {
            return Ok(());
        };
        let known = storage.load_known_keys(&metadata).await?;
        let before = KnownBefore::new(&known, state);
        storage.store_known_before(&metadata, &before).await
    }

    /// Without a User these are the own words, made from the private key. For somebody else they stand
    /// for the key that this Device uses. If it knows none yet, it remembers what it shows.
    pub(super) async fn read_key_words(
        &self,
        account_id: AccountId,
        user_id: Option<String>,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let flow =
            ForegroundServerFlow::open(self, &account_id, &cancellation, UNREACHABLE).await?;
        let other = user_id.filter(|user_id| *user_id != flow.expected.user_id);
        let fingerprint = match other {
            Some(user_id) => self.fingerprint_of(&flow, &user_id).await?,
            None => {
                let keys = &flow.session.keys;
                let private =
                    open_private_key(&keys.encrypted_private_key, &keys.master_unlock_key)?;
                let public = public_key_from_private(&private);
                public_key_fingerprint(&public.map_err(|_| no_key())?).map_err(|_| no_key())?
            }
        };
        let number = number(&fingerprint).ok_or_else(no_key)?;
        let words = KeyWords {
            en: eight_words(number, WordLanguage::En),
            de: eight_words(number, WordLanguage::De),
        };
        Ok(RuntimeResponse::KeyWordsRead { words })
    }

    async fn fingerprint_of(
        &self,
        flow: &ForegroundServerFlow<'_>,
        user_id: &str,
    ) -> Result<String, RuntimeError> {
        require_identifier(user_id)?;
        let known = self
            .platform_storage
            .load_known_keys(&flow.metadata)
            .await?;
        if let Some(fingerprint) = known.fingerprint_of(user_id) {
            return Ok(fingerprint.to_owned());
        }
        let people = flow.team_members().await?;
        let person = people.into_iter().find(|person| person.user_id == user_id);
        let person = person.ok_or_else(no_key)?;
        let offered = [(person.user_id, person.public_key)];
        let keys = self.keys_to_use(&flow.metadata, offered).await?;
        let key = keys.into_values().next().ok_or_else(no_key)??;
        public_key_fingerprint(&key).map_err(|_| no_key())
    }
}

fn no_key() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthorityMissing,
        "there is no key of this User",
    )
}
