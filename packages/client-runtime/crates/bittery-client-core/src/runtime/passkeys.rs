//! Passkeys: finding, creating and using them. The private key is opened here and never leaves.
//!
//! The host says where a request comes from, and shows the choice. Core decides which relying party
//! that place may speak for, and writes itself what is signed. The counter is always 0, because several
//! Devices and people use one passkey.
use super::create::{rfc3339, ItemChange};
use super::export::open_whole;
use super::logins::OpenLogin;
use super::*;
use crate::{
    protocol::{
        CreatedPasskey, NewPasskey, PasskeyAssertion, PasskeyChoice, PasskeyPlace, PasskeyUse,
    },
    websites::{fit, relying_party, RelyingParty},
    ItemDraft, LoginItemData, Passkey, PasskeyStatus, SecretString, VaultProjectionType,
};
use base64::{
    engine::general_purpose::{STANDARD as BASE64, URL_SAFE_NO_PAD as BASE64URL},
    Engine as _,
};
use bittery_crypto_core as crypto;
use serde::Serialize;
use sha2::{Digest, Sha256};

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
    let challenge = bytes_of(challenge)
        .ok_or_else(|| RuntimeError::invariant("the challenge is not readable"))?;
    serde_json::to_vec(&ClientData {
        r#type: kind,
        challenge: &BASE64URL.encode(challenge),
        origin,
        cross_origin: false,
    })
    .map_err(|_| RuntimeError::invariant("the client data could not be written"))
}

/// What the signature is about, besides the relying party.
pub(super) enum ClientDataOf {
    /// Core wrote it.
    Core(Vec<u8>),
    /// Somebody who may do that wrote it, and gave only the hash.
    #[cfg(feature = "mobile")]
    Caller([u8; 32]),
}

impl ClientDataOf {
    pub(super) fn core(is_new: bool, challenge: &str, origin: &str) -> Result<Self, RuntimeError> {
        let kind = if is_new {
            "webauthn.create"
        } else {
            "webauthn.get"
        };
        client_data(kind, challenge, origin).map(Self::Core)
    }

    fn hash(&self) -> [u8; 32] {
        match self {
            Self::Core(json) => Sha256::digest(json).into(),
            #[cfg(feature = "mobile")]
            Self::Caller(hash) => *hash,
        }
    }

    /// Empty when only the caller knows it.
    fn spelled(&self) -> String {
        match self {
            Self::Core(json) => BASE64URL.encode(json),
            #[cfg(feature = "mobile")]
            Self::Caller(_) => String::new(),
        }
    }
}

/// An import may have brought the other spelling.
pub(super) fn bytes_of(text: &str) -> Option<Vec<u8>> {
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

pub(super) fn party_of(origin: &str, rp_id: Option<&str>) -> Result<RelyingParty, RuntimeError> {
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
            for passkey in &login.data.passkeys {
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
        let open = self.open_vaults(&self.access()).into_iter();
        let open = open.map(|(account_id, vaults)| {
            let confirmed = vaults.only(|vault| vaults.is_confirmed(&vault.vault_id));
            (account_id, Arc::new(confirmed))
        });
        let mut vaults = super::projections::writable_vaults(&open.collect::<Vec<_>>());
        vaults.sort_by_key(|vault| vault.vault_type != VaultProjectionType::Personal);
        let mut answer = self.choices(|login, choice, choices| {
            if vaults.iter().any(|vault| vault.vault_id == choice.vault_id)
                && login
                    .addresses()
                    .any(|address| fit(address, &party.page).is_some())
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

    fn choices(
        &self,
        mut choose: impl FnMut(&OpenLogin<'_>, PasskeyChoice, &mut Vec<PasskeyChoice>),
    ) -> Answer {
        let mut choices = Vec::new();
        let looked = self.each_login(|login| {
            if !login.may_be_offered {
                return;
            }
            let choice = PasskeyChoice {
                account_id: login.account_id.clone(),
                item_id: Some(login.item.item_id.clone()),
                title: login.data.title.clone(),
                user_name: login.data.username.clone().unwrap_or_default(),
                vault_id: login.vault.vault_id.clone(),
                vault_name: login.vault.name.clone(),
                credential_id: None,
            };
            choose(&login, choice, &mut choices);
        });
        match looked {
            Ok(belongs_to) => Answer {
                outcome: Ok(RuntimeResponse::PasskeyChoices { choices }),
                belongs_to,
            },
            Err(error) => Answer::from(Err(error)),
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
        let is_verified = self.is_verified(session, password).await?;
        let client_data = ClientDataOf::core(false, &asked.challenge, &party.origin)?;
        let which = (&*asked.item_id, &*asked.credential_id);
        self.sign_in_with_passkey(session, account_id, &party, which, client_data, is_verified)
            .await
    }

    /// `which` names the Item and the passkey in it.
    pub(super) async fn sign_in_with_passkey(
        &self,
        session: &Session,
        account_id: AccountId,
        party: &RelyingParty,
        which: (&str, &str),
        client_data: ClientDataOf,
        is_verified: bool,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let assertion = sign_in(session, party, which, &client_data, is_verified)?;
        // The person is signed in either way.
        let _ = self.note_item_used(account_id, which.0).await;
        Ok(RuntimeResponse::PasskeyUsed { assertion })
    }

    pub(super) async fn create_passkey(
        &self,
        session: &Session,
        account_id: AccountId,
        asked: NewPasskey,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let verified = self
            .is_verified(session, asked.master_password.as_ref())
            .await?;
        self.create_verified_passkey(account_id, asked, verified, cancellation, None)
            .await
    }

    pub(super) async fn create_verified_passkey(
        &self,
        account_id: AccountId,
        asked: NewPasskey,
        is_verified: bool,
        cancellation: RequestCancellation,
        browser: Option<crate::SavePlace>,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let party = party_of(&asked.origin, asked.rp_id.as_deref())?;
        let client_data = ClientDataOf::core(true, &asked.challenge, &party.origin)?;
        let user_id = user_of(&asked)?;
        if self.knows_one_of_in(&party, &asked.excluded, |candidate| {
            browser.is_none() || candidate == &account_id
        })? {
            return Ok(RuntimeResponse::PasskeyExists);
        }
        let making = Making {
            party: &party,
            user_id: &user_id,
            client_data,
            is_verified,
        };
        self.store_new_passkey(
            account_id,
            making,
            asked,
            cancellation,
            browser.and_then(|place| place.guard).map(Box::new),
        )
        .await
    }

    /// Whether one of the passkeys that the website knows is here.
    #[cfg(feature = "mobile")]
    pub(super) fn knows_one_of(
        &self,
        party: &RelyingParty,
        excluded: &[String],
    ) -> Result<bool, RuntimeError> {
        self.knows_one_of_in(party, excluded, |_| true)
    }

    fn knows_one_of_in(
        &self,
        party: &RelyingParty,
        excluded: &[String],
        can_see: impl Fn(&AccountId) -> bool,
    ) -> Result<bool, RuntimeError> {
        if excluded.is_empty() {
            return Ok(false);
        }
        let known = self.find_passkeys(&party.origin, Some(&party.id), excluded);
        Ok(
            matches!(known.outcome?, RuntimeResponse::PasskeyChoices { choices } if choices.iter().any(|choice| can_see(&choice.account_id))),
        )
    }

    pub(super) async fn store_new_passkey(
        &self,
        account_id: AccountId,
        making: Making<'_>,
        asked: NewPasskey,
        cancellation: RequestCancellation,
        browser: Option<Box<crate::ItemEditGuard>>,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let now = rfc3339(self.clock.now_ms()?)?;
        let (passkey, created) = make(&making, &asked, now)?;
        // The website hears of it only once it is stored.
        match asked.place {
            PasskeyPlace::Login { item_id } => {
                let change = ItemChange::add_passkey(account_id, item_id, passkey, browser);
                self.accept_item_change(change, cancellation).await?;
            }
            PasskeyPlace::NewLogin { vault_id } => {
                let draft = new_login(making.party, &asked.user_name, passkey);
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
        master_password: Option<&SecretString>,
    ) -> Result<bool, RuntimeError> {
        let Some(master_password) = master_password else {
            return Ok(false);
        };
        self.require_password(session, master_password).await?;
        Ok(true)
    }
}

/// The ID that the website gave the person, if a passkey can be made for it.
pub(super) fn user_of(asked: &NewPasskey) -> Result<Vec<u8>, RuntimeError> {
    let user_id = bytes_of(&asked.user_id).unwrap_or_default();
    let names = [&asked.rp_name, &asked.user_name, &asked.user_display_name];
    if !(1..=MAX_USER_ID_BYTES).contains(&user_id.len())
        || names.iter().any(|name| name.len() > MAX_NAME_BYTES)
    {
        return Err(RuntimeError::invariant(
            "a passkey cannot be made for this user",
        ));
    }
    Ok(user_id)
}

/// Everything about a new passkey that has been checked.
pub(super) struct Making<'a> {
    pub(super) party: &'a RelyingParty,
    pub(super) user_id: &'a [u8],
    pub(super) client_data: ClientDataOf,
    pub(super) is_verified: bool,
}

fn sign_in(
    session: &Session,
    party: &RelyingParty,
    (item_id, credential_id): (&str, &str),
    client_data: &ClientDataOf,
    is_verified: bool,
) -> Result<PasskeyAssertion, RuntimeError> {
    let gone = || RuntimeError::invariant("the selected passkey is not there any more");
    let shown = session.shown();
    let state = shown.state.as_ref().ok_or_else(gone)?;
    let item = shown.chosen(item_id)?.ok_or_else(gone)?;
    let draft = Zeroizing::new(open_whole(state, session, item)?);
    let ItemDraft::Login(login) = &*draft else {
        return Err(gone());
    };
    let is_it = |passkey: &&Passkey| {
        passkey.rp_id == party.id && is_same_id(&passkey.credential_id, credential_id)
    };
    let passkey = login.passkeys.iter().find(is_it).ok_or_else(gone)?;

    let failed = |_| RuntimeError::invariant("the passkey could not sign");
    let authenticator_data =
        crypto::build_authenticator_data(&party.id, flags(is_verified), 0, None).map_err(failed)?;
    let key = BASE64.decode(&passkey.private_key);
    let key =
        Zeroizing::new(key.map_err(|_| RuntimeError::invariant("the passkey is not readable"))?);
    let signature = crypto::sign_assertion(&key, &authenticator_data, &client_data.hash());
    Ok(PasskeyAssertion {
        credential_id: passkey.credential_id.clone(),
        client_data_json: client_data.spelled(),
        authenticator_data: BASE64URL.encode(authenticator_data),
        signature: BASE64URL.encode(signature.map_err(failed)?),
        user_handle: passkey.user_handle.clone(),
    })
}

/// What is stored in the Item, and what the website gets.
fn make(
    making: &Making<'_>,
    asked: &NewPasskey,
    now: String,
) -> Result<(Zeroizing<Passkey>, CreatedPasskey), RuntimeError> {
    let Making {
        party,
        user_id,
        client_data,
        is_verified,
    } = making;
    let failed = |_| RuntimeError::invariant("the passkey could not be made");
    let pair = crypto::generate_passkey_keypair().map_err(failed)?;
    let credential_id = crypto::generate_credential_id();
    let authenticator_data = crypto::build_authenticator_data(
        &party.id,
        flags(*is_verified) | crypto::FLAG_AT,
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
        client_data_json: client_data.spelled(),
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
