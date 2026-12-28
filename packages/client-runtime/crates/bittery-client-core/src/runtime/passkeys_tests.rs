//! Passkeys as a website meets them: everything it gets is checked with the public key it was given.
//! They go in where the connection of a browser and the system of a phone do. No request of a page does.
use super::passkeys::{party_of, ClientDataOf, NewPasskey};
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::protocol::{
    CreatedPasskey, PasskeyAssertion, PasskeyChoice, PasskeyPlace, PublicItemDraft,
};
use crate::ItemDraft;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as BASE64URL, Engine as _};
use p256::ecdsa::{signature::Verifier as _, Signature, VerifyingKey};
use p256::pkcs8::DecodePublicKey as _;
use sha2::{Digest, Sha256};

const HOME: &str = "vault-home";
const SHOP: &str = "https://login.shop.example";
const RP_ID: Option<&str> = Some("shop.example");
const PRESENT: u8 = 0x01;
const VERIFIED: u8 = 0x04;

pub(super) async fn device() -> TestRuntime {
    let server = TestServer::new();
    server.add_vault(HOME, Holds::AsOwner);
    for (item_id, address) in [
        ("shop", "https://www.shop.example"),
        ("bank", "bank.example"),
    ] {
        let mut draft = login(item_id);
        if let ItemDraft::Login(login) = &mut draft {
            login.url = Some(address.into());
        }
        server.add_item(HOME, item_id, &draft);
    }
    TestRuntime::start(&server).await
}

pub(super) fn wanted(place: PasskeyPlace) -> NewPasskey {
    NewPasskey {
        origin: SHOP.into(),
        rp_id: Some("shop.example".into()),
        rp_name: "Shop".into(),
        user_id: BASE64URL.encode(b"user-7"),
        user_name: "mira".into(),
        user_display_name: "Mira Sommer".into(),
        challenge: BASE64URL.encode(b"first challenge"),
        excluded: Vec::new(),
        place,
    }
}

pub(super) fn at_the_shop() -> PasskeyPlace {
    PasskeyPlace::Login {
        item_id: "shop".into(),
    }
}

async fn try_create(
    device: &TestRuntime,
    passkey: NewPasskey,
) -> Result<RuntimeResponse, RuntimeError> {
    let cancellation = RequestCancellation::new();
    let runtime = &device.runtime;
    let created = runtime.create_verified_passkey(account(), passkey, false, cancellation, None);
    let created = created.await;
    device.settle().await;
    created
}

pub(super) async fn create_passkey(device: &TestRuntime, passkey: NewPasskey) -> CreatedPasskey {
    match try_create(device, passkey).await.unwrap() {
        RuntimeResponse::PasskeyCreated { created } => created,
        other => panic!("expected a passkey, got {other:?}"),
    }
}

fn find(device: &TestRuntime, origin: &str, allowed: &[&str]) -> Vec<PasskeyChoice> {
    let allowed: Vec<_> = allowed.iter().map(|id| (*id).to_owned()).collect();
    let found = device.runtime.find_passkeys(origin, RP_ID, &allowed);
    match found.outcome.unwrap() {
        RuntimeResponse::PasskeyChoices { choices } => choices,
        other => panic!("expected choices, got {other:?}"),
    }
}

/// Signs in with the passkey in `shop`.
async fn try_use(
    device: &TestRuntime,
    (origin, rp_id): (&str, Option<&str>),
    credential_id: &str,
) -> Result<PasskeyAssertion, RuntimeError> {
    let session = device.runtime.session(&account())?;
    let party = party_of(origin, rp_id)?;
    let challenge = BASE64URL.encode(b"second challenge");
    let data = ClientDataOf::core(false, &challenge, &party.origin)?;
    let which = ("shop", credential_id);
    let runtime = &device.runtime;
    let used = runtime.sign_in_with_passkey(&session, account(), &party, which, data, false);
    let used = used.await;
    device.settle().await;
    match used? {
        RuntimeResponse::PasskeyUsed { assertion } => Ok(assertion),
        other => panic!("expected a signature, got {other:?}"),
    }
}

pub(super) fn bytes(text: &str) -> Vec<u8> {
    BASE64URL.decode(text).unwrap()
}

/// What a website checks when somebody signs in. Answers the flags and the counter.
fn check(created: &CreatedPasskey, assertion: &PasskeyAssertion) -> (u8, [u8; 4]) {
    let client_data = bytes(&assertion.client_data_json);
    let expected = format!(
        r#"{{"type":"webauthn.get","challenge":"{}","origin":"{SHOP}","crossOrigin":false}}"#,
        BASE64URL.encode(b"second challenge")
    );
    assert_eq!(String::from_utf8(client_data.clone()).unwrap(), expected);
    let data = bytes(&assertion.authenticator_data);
    assert_eq!(data[..32], Sha256::digest(b"shop.example")[..]);
    let signed = [&data[..], &Sha256::digest(&client_data)[..]].concat();
    let key = VerifyingKey::from_public_key_der(&bytes(&created.public_key)).unwrap();
    let signature = Signature::from_der(&bytes(&assertion.signature)).unwrap();
    key.verify(&signed, &signature).unwrap();
    (data[32], data[33..37].try_into().unwrap())
}

#[tokio::test]
async fn a_passkey_that_was_created_signs_in_also_after_a_restart() {
    let device = device().await;
    let created = create_passkey(&device, wanted(at_the_shop())).await;
    let client_data = String::from_utf8(bytes(&created.client_data_json)).unwrap();
    assert!(client_data.starts_with(r#"{"type":"webauthn.create","challenge":""#));
    device.deliver().await;

    let device = device.crash_and_restart().await;
    device.unlock().await;
    let [found] = &find(&device, SHOP, &[])[..] else {
        panic!("expected one passkey");
    };
    assert_eq!(
        (found.item_id.as_deref(), found.user_name.as_str()),
        (Some("shop"), "mira")
    );
    assert_eq!(found.credential_id.as_ref(), Some(&created.credential_id));
    let assertion = try_use(&device, (SHOP, RP_ID), &created.credential_id).await;
    let assertion = assertion.unwrap();
    assert_eq!(bytes(&assertion.user_handle), b"user-7");
    let (flags, counter) = check(&created, &assertion);
    assert_eq!(flags & (PRESENT | VERIFIED), PRESENT);
    assert_eq!(counter, [0; 4]);
    assert!(device.last_used().items.contains_key("shop"));
    // Signing in changes nothing that others see.
    assert!(!device.has_pending_work());
}

#[tokio::test]
async fn nobody_but_core_sees_the_private_key() {
    let device = device().await;
    let created = create_passkey(&device, wanted(at_the_shop())).await;
    let export = RuntimeRequest::ExportVaults {
        account_id: account(),
        master_password: PASSWORD.into(),
        vault_ids: vec![HOME.into()],
    };
    let RuntimeResponse::VaultsExported { export } = device.request(export).await.unwrap() else {
        panic!("expected an export");
    };
    let mut items = export.items.iter();
    let ItemDraft::Login(stored) = &items.find(|item| item.item_id == "shop").unwrap().data else {
        panic!("expected a Login");
    };
    let private_key = &stored.passkeys[0].private_key;
    assert_eq!(stored.passkeys[0].sign_count, 0);
    // The password beside it stays.
    assert_eq!(stored.password.as_deref(), Some("secret"));

    let assertion = try_use(&device, (SHOP, RP_ID), &created.credential_id).await;
    for seen in [
        serde_json::to_string(&created).unwrap(),
        serde_json::to_string(&assertion.unwrap()).unwrap(),
        serde_json::to_string(&device.items()).unwrap(),
        device.everything_stored().await,
    ] {
        assert!(!seen.contains(private_key));
    }
}

#[tokio::test]
async fn a_website_gets_only_its_own_passkeys() {
    let device = device().await;
    let created = create_passkey(&device, wanted(at_the_shop())).await;
    let id = created.credential_id.as_str();
    assert_eq!(find(&device, SHOP, &[id]).len(), 1);
    assert!(find(&device, SHOP, &["b3RoZXI"]).is_empty());

    for origin in [
        "https://bank.example",
        "https://shop.example.evil.example",
        "null",
    ] {
        let refused = device.runtime.find_passkeys(origin, RP_ID, &[]).outcome;
        assert_eq!(refused.unwrap_err().code, RuntimeErrorCode::AccessDenied);
        let refused = try_use(&device, (origin, RP_ID), id).await.unwrap_err();
        assert_eq!(refused.code, RuntimeErrorCode::AccessDenied);
        let mut elsewhere = wanted(at_the_shop());
        elsewhere.origin = origin.into();
        let refused = try_create(&device, elsewhere).await.unwrap_err();
        assert_eq!(refused.code, RuntimeErrorCode::AccessDenied);
    }
    // The website of the relying party may ask, but this passkey belongs to another one.
    let own = try_use(&device, ("https://bank.example", None), id).await;
    assert!(own.is_err());
}

#[tokio::test]
async fn a_new_login_is_named_by_its_address() {
    let device = device().await;
    let place = PasskeyPlace::NewLogin {
        vault_id: HOME.into(),
    };
    let mut asked = wanted(place);
    asked.rp_name = "Your bank".into();
    create_passkey(&device, asked).await;
    let items = device.items();
    let new = items
        .iter()
        .find(|item| !["shop", "bank"].contains(&item.item_id.as_str()));
    let PublicItemDraft::Login(login) = &new.unwrap().data else {
        panic!("expected a Login");
    };
    assert_eq!(login.title, "shop.example");
    assert_eq!(login.url.as_deref(), Some(SHOP));
    assert_eq!(login.username.as_deref(), Some("mira"));
    assert_eq!(login.passkeys.len(), 1);
}

#[tokio::test]
async fn a_website_that_knows_the_passkey_gets_no_second_one() {
    let device = device().await;
    let created = create_passkey(&device, wanted(at_the_shop())).await;
    let mut again = wanted(at_the_shop());
    again.excluded = vec![created.credential_id];
    let answer = try_create(&device, again).await.unwrap();
    assert_eq!(answer, RuntimeResponse::PasskeyExists);
    assert_eq!(find(&device, SHOP, &[]).len(), 1);
}

#[tokio::test]
async fn a_lock_takes_the_passkeys_away() {
    let device = device().await;
    let created = create_passkey(&device, wanted(at_the_shop())).await;
    device.lock().await;
    assert!(find(&device, SHOP, &[]).is_empty());
    let refused = try_use(&device, (SHOP, RP_ID), &created.credential_id).await;
    assert_eq!(
        refused.unwrap_err().code,
        RuntimeErrorCode::AuthenticationRequired
    );
    let refused = try_create(&device, wanted(at_the_shop())).await;
    assert!(refused.is_err());
}

#[tokio::test]
async fn a_new_passkey_goes_where_the_person_may_write() {
    let server = TestServer::new();
    server.add_vault(HOME, Holds::AsOwner);
    server.add_vault("vault-to-read", Holds::AsMember);
    server.state().vaults[1].role = "read-only";
    let logins = [
        (HOME, "bank", "https://bank.example", "mira"),
        (HOME, "other-user", "https://www.shop.example", "jonas"),
        (HOME, "same-user", "shop.example", "Mira"),
        ("vault-to-read", "to-read", "https://shop.example", "mira"),
    ];
    for (vault_id, item_id, address, user_name) in logins {
        let mut draft = login(item_id);
        if let ItemDraft::Login(login) = &mut draft {
            login.url = Some(address.into());
            login.username = Some(user_name.into());
        }
        server.add_item(vault_id, item_id, &draft);
    }
    let device = TestRuntime::start(&server).await;
    let places = device.runtime.find_passkey_places(SHOP, RP_ID, "mira");
    let Ok(RuntimeResponse::PasskeyChoices { choices }) = places.outcome else {
        panic!("expected choices");
    };
    let places = choices.iter();
    let places: Vec<_> = places
        .map(|place| (place.item_id.as_deref(), place.vault_id.as_str()))
        .collect();
    let expected = [
        (Some("same-user"), HOME),
        (Some("other-user"), HOME),
        (None, HOME),
    ];
    assert_eq!(places, expected);
}

/// Script in a page could ask for a signature that nobody has chosen.
#[test]
fn a_page_has_no_request_for_passkeys() {
    for request in [
        "findPasskeys",
        "findPasskeyPlaces",
        "usePasskey",
        "createPasskey",
    ] {
        let request = serde_json::json!({ "type": request });
        let error = serde_json::from_value::<RuntimeRequest>(request).unwrap_err();
        assert!(error.to_string().contains("unknown variant"), "{error}");
    }
}
