//! The keys of other people that this Device has seen. The key pair of a User never changes, so the
//! first one counts and every other one is refused. See ADR 0017.
use crate::{AccountId, Incarnation, RuntimeError, RuntimeErrorCode};
use bittery_crypto_core::rsa::rsa_public_key_fingerprint;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const MOST_PEOPLE: usize = 4096;

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct KnownKeys {
    version: u32,
    pub(crate) account_id: AccountId,
    pub(crate) incarnation: Incarnation,
    server_url: String,
    user_id: String,
    /// The fingerprint of the key of each User.
    people: BTreeMap<String, String>,
}

impl KnownKeys {
    pub(crate) fn new(
        account_id: AccountId,
        incarnation: Incarnation,
        server_url: String,
        user_id: String,
    ) -> Self {
        Self {
            version: 1,
            account_id,
            incarnation,
            server_url,
            user_id,
            people: BTreeMap::new(),
        }
    }

    pub(crate) fn validate(
        &self,
        account_id: &AccountId,
        incarnation: &Incarnation,
        server_url: &str,
        user_id: &str,
    ) -> Result<(), RuntimeError> {
        let mut people = self.people.iter();
        if self.version != 1
            || &self.account_id != account_id
            || &self.incarnation != incarnation
            || self.server_url != server_url
            || self.user_id != user_id
            || self.people.len() > MOST_PEOPLE
            || people.any(|(user, fingerprint)| !is_user(user) || number(fingerprint).is_none())
        {
            return Err(RuntimeError::new(
                RuntimeErrorCode::StorageUnavailable,
                "the stored keys of other people are invalid",
            ));
        }
        Ok(())
    }

    /// Whether this key may be used for this User. The first one is remembered.
    pub(crate) fn accept(&mut self, user: &str, public_key: &str) -> Result<(), RuntimeError> {
        if !is_user(user) {
            return Err(refused("the User is invalid"));
        }
        let fingerprint = rsa_public_key_fingerprint(public_key);
        let fingerprint = fingerprint.map_err(|_| refused("the key of the User is invalid"))?;
        match self.people.get(user) {
            Some(known) if *known == fingerprint => Ok(()),
            Some(_) => Err(RuntimeError::new(
                RuntimeErrorCode::RecipientKeyChanged,
                "the User has another key than before",
            )),
            None if self.people.len() >= MOST_PEOPLE => Err(RuntimeError::new(
                RuntimeErrorCode::SizeRejected,
                "this Device knows too many people",
            )),
            None => {
                self.people.insert(user.to_owned(), fingerprint);
                Ok(())
            }
        }
    }

    pub(crate) fn fingerprint_of(&self, user: &str) -> Option<&str> {
        self.people.get(user).map(String::as_str)
    }
}

fn is_user(user: &str) -> bool {
    !user.is_empty() && user.len() <= 256 && !user.contains('\0')
}

/// The number in a fingerprint.
pub(crate) fn number(fingerprint: &str) -> Option<[u8; 32]> {
    let digits = fingerprint.strip_prefix("BVK1-")?;
    hex::decode(digits).ok()?.try_into().ok()
}

fn refused(message: &str) -> RuntimeError {
    RuntimeError::new(RuntimeErrorCode::AccessDenied, message)
}
