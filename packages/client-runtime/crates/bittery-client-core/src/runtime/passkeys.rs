//! Passkeys: finding, creating and using them. The private key is opened here and never leaves.
//!
//! The host says where a request comes from, and shows the choice. Core decides which relying party
//! that place may speak for, and writes itself what is signed. The counter is always 0, because several
//! Devices and people use one passkey.
use super::create::{rfc3339, ItemChange};
use super::export::open_whole;
use super::*;
use crate::{
    protocol::{
        CreatedPasskey, NewPasskey, PasskeyAssertion, PasskeyChoice, PasskeyPlace, PasskeyUse,
        PublicItemDraft, PublicLoginItemData,
    },
    websites::{is_same_site, relying_party, RelyingParty},
    ItemDraft, LoginItemData, Passkey, PasskeyStatus, SecretString, VaultProjectionType,
};
use base64::{
    engine::general_purpose::{STANDARD as BASE64, URL_SAFE_NO_PAD as BASE64URL},
    Engine as _,
};
use bittery_crypto_core as crypto;
use serde::Serialize;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

const ES256: i32 = -7;
const TRANSPORTS: [&str; 2] = ["internal", "hybrid"];
/// WebAuthn allows no longer one.
const MAX_USER_ID_BYTES: usize = 64;
/// A website chooses these names, and they end up in the Item.
const MAX_NAME_BYTES: usize = 512;

/// The spelling and the order are those of WebAuthn, because some websites compare the text.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ClientData<'a> {
    r#type: &'a str,
    challenge: &'a str,
    origin: &'a str,
    cross_origin: bool,
}

fn client_data(kind: &str, challenge: &str, origin: &str) -> Result<Vec<u8>, RuntimeError> {
    let challenge = bytes_of(challenge).ok_or_else(|| invalid("the challenge is not readable"))?;
    serde_json::to_vec(&ClientData {
        r#type: kind,
        challenge: &BASE64URL.encode(challenge),
        origin,
        cross_origin: false,
    })
    .map_err(|_| invalid("the client data could not be written"))
}

/// An import may have brought the other spelling.
fn bytes_of(text: &str) -> Option<Vec<u8>> {
    let text = text.trim_end_matches('=').replace('+', "-");
    BASE64URL.decode(text.replace('/', "_")).ok()
}

fn is_same_id(one: &str, other: &str) -> bool {
    one == other || bytes_of(one).is_some_and(|bytes| bytes_of(other) == Some(bytes))
}

fn flags(is_verified: bool) -> u8 {
    let verified = if is_verified { crypto::FLAG_UV } else { 0 };
    crypto::FLAG_UP | crypto::FLAG_BE | crypto::FLAG_BS | verified
}

fn party_of(origin: &str, rp_id: Option<&str>) -> Result<RelyingParty, RuntimeError> {
    relying_party(origin, rp_id).ok_or_else(|| {
        RuntimeError::new(
            RuntimeErrorCode::AccessDenied,
            "this address may not use passkeys of that relying party",
        )
    })
}

impl Runtime {
    /// The passkeys for a website in every open Account. An empty `allowed` allows all of them.
    pub(super) fn find_passkeys(
        &self,
        origin: &str,
        rp_id: Option<&str>,
        allowed: &[String],
    ) -> Answer {
        let party = match party_of(origin, rp_id) {
            Ok(party) => party,
            Err(error) => return Answer::from(Err(error)),
        };
        self.choices(|login, choice, choices| {
            for passkey in &login.passkeys {
                let is_allowed = |id: &String| is_same_id(id, &passkey.credential_id);
                if passkey.rp_id == party.id
                    && (allowed.is_empty() || allowed.iter().any(is_allowed))
                {
                    choices.push(PasskeyChoice {
                        user_name: passkey.user_name.clone(),
                        credential_id: Some(passkey.credential_id.clone()),
                        ..choice.clone()
                    });
                }
            }
        })
    }

    /// The Logins that a new passkey fits to, the one with the same user name first. Then a new Login
    /// in each Vault, the private one first.
    pub(super) fn find_passkey_places(
        &self,
        origin: &str,
        rp_id: Option<&str>,
        user_name: &str,
    ) -> Answer {
        let party = match party_of(origin, rp_id) {
            Ok(party) => party,
            Err(error) => return Answer::from(Err(error)),
        };
        let mut vaults = super::projections::writable_vaults(&self.open_vaults(&self.access()));
        vaults.sort_by_key(|vault| vault.vault_type != VaultProjectionType::Personal);
        let mut answer = self.choices(|login, choice, choices| {
            let mut addresses = login.url.iter().chain(&login.urls);
            if vaults.iter().any(|vault| vault.vault_id == choice.vault_id)
                && addresses.any(|address| is_same_site(address, &party.id))
            {
                choices.push(choice);
            }
        });
        if let Ok(RuntimeResponse::PasskeyChoices { choices }) = &mut answer.outcome {
            let is_other =
                |choice: &PasskeyChoice| !choice.user_name.eq_ignore_ascii_case(user_name);
            choices.sort_by_key(is_other);
            choices.extend(vaults.into_iter().map(|vault| PasskeyChoice {
                account_id: vault.account_id,
                item_id: None,
                title: party.id.clone(),
                user_name: user_name.to_owned(),
                vault_id: vault.vault_id,
                vault_name: vault.name,
                credential_id: None,
            }));
        }
        answer
    }

    /// Goes through the Logins of every open Account. What it finds counts until one of them locks.
    fn choices(
        &self,
        mut choose: impl FnMut(&PublicLoginItemData, PasskeyChoice, &mut Vec<PasskeyChoice>),
    ) -> Answer {
        if let Err(error) = self.ensure_open() {
            return Answer::from(Err(error));
        }
        let mut choices = Vec::new();
        let mut belongs_to = Vec::new();
        let mut accounts = self.unlocked_accounts();
        accounts.sort_by(|one, other| one.as_str().cmp(other.as_str()));
        for account_id in accounts {
            let Some(session) = self.opened(&account_id) else {
                continue;
            };
            let shown = session.shown();
            for item in shown.items.iter().filter(|item| is_here(item)) {
                let PublicItemDraft::Login(login) = &item.data else {
                    continue;
                };
                let mut vaults = shown.vaults.list.iter();
                let vault = vaults.find(|vault| vault.vault_id == item.vault_id);
                let choice = PasskeyChoice {
                    account_id: account_id.clone(),
                    item_id: Some(item.item_id.clone()),
                    title: login.title.clone(),
                    user_name: login.username.clone().unwrap_or_default(),
                    vault_id: item.vault_id.clone(),
                    vault_name: vault.map_or_else(String::new, |vault| vault.name.clone()),
                    credential_id: None,
                };
                choose(login, choice, &mut choices);
            }
            belongs_to.push(session.alive.clone());
        }
        Answer {
            outcome: Ok(RuntimeResponse::PasskeyChoices { choices }),
            belongs_to,
        }
    }

    pub(super) async fn use_passkey(
        &self,
        session: &Session,
        account_id: AccountId,
        asked: PasskeyUse,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let party = party_of(&asked.origin, asked.rp_id.as_deref())?;
        let password = asked.master_password.as_ref();
        let is_verified = self.is_verified(session, &account_id, password).await?;
        let assertion = sign_in(session, &party, &asked, is_verified)?;
        // The person is signed in either way.
        let _ = self.note_item_used(account_id, &asked.item_id).await;
        Ok(RuntimeResponse::PasskeyUsed { assertion })
    }

    pub(super) async fn create_passkey(
        &self,
        session: &Session,
        account_id: AccountId,
        asked: NewPasskey,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let party = party_of(&asked.origin, asked.rp_id.as_deref())?;
        let user_id = bytes_of(&asked.user_id).unwrap_or_default();
        let names = [&asked.rp_name, &asked.user_name, &asked.user_display_name];
        if !(1..=MAX_USER_ID_BYTES).contains(&user_id.len())
            || names.iter().any(|name| name.len() > MAX_NAME_BYTES)
        {
            return Err(invalid("a passkey cannot be made for this user"));
        }
        if !asked.excluded.is_empty() {
            let known = self.find_passkeys(&party.origin, Some(&party.id), &asked.excluded);
            if matches!(known.outcome?, RuntimeResponse::PasskeyChoices { choices } if !choices.is_empty())
            {
                return Ok(RuntimeResponse::PasskeyExists);
            }
        }
        let password = asked.master_password.as_ref();
        let is_verified = self.is_verified(session, &account_id, password).await?;
        let now = rfc3339(self.clock.now_ms()?)?;
        let (passkey, created) = make(&party, &asked, &user_id, is_verified, now)?;
        // The website hears of it only once it is stored.
        match asked.place {
            PasskeyPlace::Login { item_id } => {
                let change = ItemChange::add_passkey(account_id, item_id, passkey);
                self.accept_item_change(change, cancellation).await?;
            }
            PasskeyPlace::NewLogin { vault_id } => {
                let draft = new_login(&party, &asked.user_name, passkey);
                self.accept_new_item(account_id, cancellation, |_, _| {
                    Ok((vault_id.clone(), ItemDraft::clone(&draft)))
                })
                .await?;
            }
        }
        Ok(RuntimeResponse::PasskeyCreated { created })
    }

    /// Whether the person just proved who they are. A wrong password is an error and no "no".
    async fn is_verified(
        &self,
        session: &Session,
        account_id: &AccountId,
        master_password: Option<&SecretString>,
    ) -> Result<bool, RuntimeError> {
        let Some(master_password) = master_password else {
            return Ok(false);
        };
        let (storage, incarnation) = (&self.platform_storage, &session.scope.incarnation);
        let metadata = storage.load_account_metadata(account_id, incarnation);
        let metadata = metadata.await?.ok_or_else(local_access::sign_in_required)?;
        let quick_unlock = storage.load_quick_unlock(account_id, incarnation);
        let quick_unlock = quick_unlock
            .await?
            .ok_or_else(local_access::sign_in_required)?;
        let derived = crypto::derive_keys(
            master_password,
            &quick_unlock.secret_key,
            &crypto::normalize_email(&metadata.email),
            &metadata.pinned_kdf_profile,
        )
        .map_err(|_| credentials_rejected())?;
        let key = Zeroizing::new(derived.master_unlock_key);
        if bool::from(key.ct_eq(&*session.keys.master_unlock_key)) {
            return Ok(true);
        }
        Err(credentials_rejected())
    }
}

fn is_here(item: &ItemProjection) -> bool {
    item.deleted_at.is_none() && item.unsaved.is_none()
}

fn sign_in(
    session: &Session,
    party: &RelyingParty,
    asked: &PasskeyUse,
    is_verified: bool,
) -> Result<PasskeyAssertion, RuntimeError> {
    let gone = || invalid("the selected passkey is not there any more");
    let shown = session.shown();
    let state = shown.state.as_ref().ok_or_else(gone)?;
    let mut items = shown.items.iter().filter(|item| is_here(item));
    let item = items.find(|item| item.item_id == asked.item_id);
    let draft = Zeroizing::new(open_whole(state, session, item.ok_or_else(gone)?)?);
    let ItemDraft::Login(login) = &*draft else {
        return Err(gone());
    };
    let is_it = |passkey: &&Passkey| {
        passkey.rp_id == party.id && is_same_id(&passkey.credential_id, &asked.credential_id)
    };
    let passkey = login.passkeys.iter().find(is_it).ok_or_else(gone)?;

    let client_data = client_data("webauthn.get", &asked.challenge, &party.origin)?;
    let failed = |_| invalid("the passkey could not sign");
    let authenticator_data =
        crypto::build_authenticator_data(&party.id, flags(is_verified), 0, None).map_err(failed)?;
    let key = BASE64.decode(&passkey.private_key);
    let key = Zeroizing::new(key.map_err(|_| invalid("the passkey is not readable"))?);
    let signature =
        crypto::sign_assertion(&key, &authenticator_data, &Sha256::digest(&client_data));
    Ok(PasskeyAssertion {
        credential_id: passkey.credential_id.clone(),
        client_data_json: BASE64URL.encode(client_data),
        authenticator_data: BASE64URL.encode(authenticator_data),
        signature: BASE64URL.encode(signature.map_err(failed)?),
        user_handle: passkey.user_handle.clone(),
    })
}

/// What is stored in the Item, and what the website gets.
fn make(
    party: &RelyingParty,
    asked: &NewPasskey,
    user_id: &[u8],
    is_verified: bool,
    now: String,
) -> Result<(Zeroizing<Passkey>, CreatedPasskey), RuntimeError> {
    let failed = |_| invalid("the passkey could not be made");
    let client_data = client_data("webauthn.create", &asked.challenge, &party.origin)?;
    let pair = crypto::generate_passkey_keypair().map_err(failed)?;
    let credential_id = crypto::generate_credential_id();
    let authenticator_data = crypto::build_authenticator_data(
        &party.id,
        flags(is_verified) | crypto::FLAG_AT,
        0,
        Some(&crypto::AttestedCredentialData {
            aaguid: crypto::PASSKEY_AAGUID,
            credential_id: credential_id.to_vec(),
            credential_public_key: pair.public_key_cose.clone(),
        }),
    )
    .map_err(failed)?;
    let attestation_object =
        crypto::build_attestation_object(&authenticator_data).map_err(failed)?;
    let transports: Vec<String> = TRANSPORTS.map(String::from).to_vec();
    let passkey = Passkey {
        credential_id: BASE64URL.encode(credential_id),
        rp_id: party.id.clone(),
        rp_name: asked.rp_name.clone(),
        user_handle: BASE64URL.encode(user_id),
        user_name: asked.user_name.clone(),
        user_display_name: asked.user_display_name.clone(),
        private_key: BASE64.encode(pair.private_key),
        public_key: BASE64.encode(&pair.public_key_cose),
        algorithm: ES256,
        sign_count: 0,
        transports: transports.clone(),
        created_at: now,
        last_used_at: None,
        status: Some(PasskeyStatus::Active),
        status_reason: None,
        status_updated_at: None,
    };
    let created = CreatedPasskey {
        credential_id: passkey.credential_id.clone(),
        client_data_json: BASE64URL.encode(client_data),
        authenticator_data: BASE64URL.encode(authenticator_data),
        attestation_object: BASE64URL.encode(attestation_object),
        public_key: BASE64URL.encode(&pair.public_key_spki),
        transports,
    };
    Ok((Zeroizing::new(passkey), created))
}

/// Named by its address, because a website could call itself anything.
fn new_login(
    party: &RelyingParty,
    user_name: &str,
    passkey: Zeroizing<Passkey>,
) -> Zeroizing<ItemDraft> {
    Zeroizing::new(ItemDraft::Login(LoginItemData {
        title: party.id.clone(),
        url: Some(party.origin.clone()),
        urls: Vec::new(),
        username: Some(user_name.to_owned()).filter(|name| !name.is_empty()),
        password: None,
        password_history: Vec::new(),
        passkeys: vec![Passkey::clone(&passkey)],
        notes: None,
        note: None,
        custom_fields: Vec::new(),
        tags: Vec::new(),
        totp_secret: None,
        totp_issuer: None,
        totp_account_name: None,
        totp_algorithm: None,
        totp_digits: None,
        totp_period: None,
    }))
}

fn invalid(message: &str) -> RuntimeError {
    RuntimeError::new(RuntimeErrorCode::InvariantViolation, message)
}
