//! The keys of other people that this Device has seen. The key pair of a User never changes, so the
//! first one counts and every other one is refused. See ADR 0017.
//!
//! They belong to the Account on this Device, not to one sign-in, and go when it is removed from here.
use crate::{
    replica::{AccountState, KnownKey},
    AccountId, RuntimeError, RuntimeErrorCode,
};
use bittery_crypto_core::public_key_fingerprint;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const MOST_PEOPLE: usize = 4096;

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct KnownKeys {
    version: u32,
    pub(crate) account_id: AccountId,
    server_url: String,
    user_id: String,
    /// The fingerprint of the key of each User.
    people: BTreeMap<String, String>,
}

/// What a Device knew when the Server said that the Account was deleted. That may be untrue, and whoever can
/// still sign in must not start from what the Server says then. It names neither the Account nor the Server.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct KnownBefore {
    version: u32,
    people: BTreeMap<String, String>,
    pub(crate) vault_keys: BTreeMap<String, KnownKey>,
    pub(crate) members: BTreeMap<String, BTreeSet<String>>,
}

impl KnownBefore {
    pub(crate) fn new(known: &KnownKeys, state: &AccountState) -> Self {
        Self {
            version: 1,
            people: known.people.clone(),
            vault_keys: state.known_keys.clone(),
            members: state.known_members.clone(),
        }
    }

    pub(crate) fn is_valid(&self) -> bool {
        self.version == 1 && are_people(&self.people)
    }
}

fn are_people(people: &BTreeMap<String, String>) -> bool {
    let mut each = people.iter();
    people.len() <= MOST_PEOPLE
        && each.all(|(user, fingerprint)| is_user(user) && number(fingerprint).is_some())
}

impl KnownKeys {
    pub(crate) fn new(account_id: AccountId, server_url: String, user_id: String) -> Self {
        Self {
            version: 1,
            account_id,
            server_url,
            user_id,
            people: BTreeMap::new(),
        }
    }

    pub(crate) fn validate(
        &self,
        account_id: &AccountId,
        server_url: &str,
        user_id: &str,
    ) -> Result<(), RuntimeError> {
        if self.version != 1
            || &self.account_id != account_id
            || self.server_url != server_url
            || self.user_id != user_id
            || !are_people(&self.people)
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
        let fingerprint = public_key_fingerprint(public_key);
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

    pub(crate) fn restore(&mut self, before: &KnownBefore) {
        self.people.clone_from(&before.people);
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
    let digits = fingerprint.strip_prefix("BVK2-")?;
    hex::decode(digits).ok()?.try_into().ok()
}

fn refused(message: &str) -> RuntimeError {
    RuntimeError::new(RuntimeErrorCode::AccessDenied, message)
}
