//! Passkeys for whatever asks a phone: a browser, an app, or iOS. `passkeys.rs` makes them and signs.
//!
//! Whoever may choose what is signed can sign in anywhere. So Core learns the website only from something
//! that the caller cannot choose, and takes a ready hash only from a caller that has checked it.
use super::inactivity::Moment;
use super::passkeys::{bytes_of, party_of, user_of, ClientDataOf, Making};
use super::*;
use crate::{
    protocol::{NewPasskey, NewPhonePasskey, PasskeyCaller, PhoneApp, PhonePasskeyUse},
    websites::RelyingParty,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as BASE64URL, Engine as _};

/// Longer ago it says nothing about who holds the phone now.
const COUNTS_MS: u64 = 60_000;

/// Somebody has just unlocked with the master password or a finger.
pub(super) struct Person {
    at: Moment,
    account_ids: Vec<AccountId>,
}

fn denied(message: &str) -> RuntimeError {
    RuntimeError::new(RuntimeErrorCode::AccessDenied, message)
}

impl Runtime {
    pub(super) fn note_person(&self, account_ids: &[AccountId]) {
        let person = self.moment().ok().map(|at| Person {
            at,
            account_ids: account_ids.to_vec(),
        });
        if !account_ids.is_empty() {
            self.access().person = person;
        }
    }

    /// Whether the person was here within the last minute. Each unlock counts once.
    fn take_person(&self, account_id: &AccountId) -> bool {
        let Ok(now) = self.moment() else {
            return false;
        };
        let person = self.access().person.take();
        person.is_some_and(|person| {
            // A clock that was set back proves nothing.
            now.clock_ms >= person.at.clock_ms
                && person.at.until(now) < COUNTS_MS
                && person.account_ids.contains(account_id)
        })
    }

    pub(super) async fn party_for(
        &self,
        caller: &PasskeyCaller,
        rp_id: Option<&str>,
        cancellation: &RequestCancellation,
    ) -> Result<RelyingParty, RuntimeError> {
        let party = claimed_party(caller, rp_id)?;
        self.vouch_for(caller, &party, cancellation).await?;
        Ok(party)
    }

    /// Asks the website whether an app is its own. It is asked only when the answer can count, so that
    /// no app can send this Device to a host of its choice.
    async fn vouch_for(
        &self,
        caller: &PasskeyCaller,
        party: &RelyingParty,
        cancellation: &RequestCancellation,
    ) -> Result<(), RuntimeError> {
        let is_allowed = match caller {
            PasskeyCaller::App {
                package_name,
                certificates,
            } => {
                let app = PhoneApp {
                    package_name: package_name.clone(),
                    certificates: certificates.clone(),
                };
                self.is_app_of(&party.id, &app, cancellation).await
            }
            PasskeyCaller::Browser { .. } | PasskeyCaller::System => true,
        };
        is_allowed
            .then_some(())
            .ok_or_else(|| denied("the website does not name this app"))
    }

    pub(super) async fn find_phone_passkeys(
        &self,
        caller: &PasskeyCaller,
        rp_id: Option<&str>,
        allowed: &[String],
        cancellation: &RequestCancellation,
    ) -> Answer {
        let party = match claimed_party(caller, rp_id) {
            Ok(party) => party,
            Err(error) => return Answer::from(Err(error)),
        };
        // Whoever cannot get one hears the same, whether it is not here or the website does not name the app.
        let found = self.find_passkeys(&party.origin, Some(&party.id), allowed);
        let is_here = matches!(&found.outcome, Ok(RuntimeResponse::PasskeyChoices { choices }) if !choices.is_empty());
        if !is_here {
            return found;
        }
        match self.vouch_for(caller, &party, cancellation).await {
            Ok(()) => found,
            Err(error) => Answer::from(Err(error)),
        }
    }

    /// Nothing is asked while nobody could get an answer.
    pub(super) fn is_any_open(&self) -> bool {
        let access = self.access();
        let mut accounts = access.accounts.keys();
        accounts.any(|account_id| access.session(account_id).is_some())
    }

    pub(super) async fn use_phone_passkey(
        &self,
        session: &Session,
        account_id: AccountId,
        asked: PhonePasskeyUse,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let party = claimed_party(&asked.caller, asked.rp_id.as_deref())?;
        let wanted = std::slice::from_ref(&asked.credential_id);
        if !self.knows_one_of(&party, wanted)? {
            return Err(denied("there is no such passkey"));
        }
        self.vouch_for(&asked.caller, &party, &cancellation).await?;
        let (challenge, hash) = (&asked.challenge, asked.client_data_hash.as_deref());
        let client_data = client_data_of(&asked.caller, false, challenge, hash)?;
        let is_verified = self.take_person(&account_id);
        if asked.needs_person && !is_verified {
            return Ok(RuntimeResponse::PersonRequired);
        }
        let which = (&*asked.item_id, &*asked.credential_id);
        self.sign_in_with_passkey(session, account_id, &party, which, client_data, is_verified)
            .await
    }

    pub(super) async fn create_phone_passkey(
        &self,
        account_id: AccountId,
        asked: NewPhonePasskey,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let rp_id = asked.rp_id.as_deref();
        let party = self.party_for(&asked.caller, rp_id, &cancellation).await?;
        let (challenge, hash) = (&asked.challenge, asked.client_data_hash.as_deref());
        let client_data = client_data_of(&asked.caller, true, challenge, hash)?;
        let new = NewPasskey {
            origin: party.origin.clone(),
            rp_id: Some(party.id.clone()),
            rp_name: asked.rp_name,
            user_id: asked.user_id,
            user_name: asked.user_name,
            user_display_name: asked.user_display_name,
            challenge: asked.challenge,
            excluded: asked.excluded,
            place: asked.place,
            master_password: None,
        };
        let user_id = user_of(&new)?;
        if self.knows_one_of(&party, &new.excluded)? {
            return Ok(RuntimeResponse::PasskeyExists);
        }
        let is_verified = self.take_person(&account_id);
        if asked.needs_person && !is_verified {
            return Ok(RuntimeResponse::PersonRequired);
        }
        let making = Making {
            party: &party,
            user_id: &user_id,
            client_data,
            is_verified,
        };
        self.store_new_passkey(account_id, making, new, cancellation, None)
            .await
    }
}

/// The website that the caller names. For a browser its origin has to allow it, and for everybody else
/// `vouch_for` still has to.
fn claimed_party(
    caller: &PasskeyCaller,
    rp_id: Option<&str>,
) -> Result<RelyingParty, RuntimeError> {
    if let PasskeyCaller::Browser { origin } = caller {
        return party_of(origin, rp_id);
    }
    let rp_id = rp_id.ok_or_else(|| denied("nobody says which website this is"))?;
    party_of(&format!("https://{rp_id}"), Some(rp_id))
}

fn client_data_of(
    caller: &PasskeyCaller,
    is_new: bool,
    challenge: &str,
    hash: Option<&str>,
) -> Result<ClientDataOf, RuntimeError> {
    match (caller, hash) {
        (PasskeyCaller::Browser { .. } | PasskeyCaller::System, Some(hash)) => {
            let hash = bytes_of(hash).and_then(|hash| <[u8; 32]>::try_from(hash).ok());
            hash.map(ClientDataOf::Caller)
                .ok_or_else(|| denied("this is no hash"))
        }
        (PasskeyCaller::App { certificates, .. }, None) => {
            let certificate = certificates.first().and_then(|it| hex_bytes(it));
            let certificate = certificate.ok_or_else(|| denied("the app is not signed"))?;
            let origin = format!("android:apk-key-hash:{}", BASE64URL.encode(certificate));
            ClientDataOf::core(is_new, challenge, &origin)
        }
        (PasskeyCaller::App { .. }, Some(_)) => Err(denied("an app cannot choose what is signed")),
        (PasskeyCaller::Browser { .. } | PasskeyCaller::System, None) => {
            Err(denied("the caller writes the client data itself"))
        }
    }
}

fn hex_bytes(text: &str) -> Option<Vec<u8>> {
    let digits = text.as_bytes().chunks(2);
    let digits = digits.map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok());
    digits.collect()
}
