//! Passkeys as a browser, an app and iOS ask for them on a phone.
use super::passkeys_tests::{at_the_shop, bytes, device, wanted};
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::protocol::{
    CreatedPasskey, NewPhonePasskey, PasskeyAssertion, PasskeyCaller, PhonePasskeyUse,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as BASE64URL, Engine as _};
use p256::ecdsa::{signature::Verifier as _, Signature, VerifyingKey};
use p256::pkcs8::DecodePublicKey as _;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

const VERIFIED: u8 = 0x04;
const PACKAGE: &str = "example.shop.app";
const HASH: [u8; 32] = [7; 32];

pub(super) fn certificate() -> String {
    "ab".repeat(32)
}

fn the_app() -> PasskeyCaller {
    PasskeyCaller::App {
        package_name: PACKAGE.into(),
        certificates: vec![certificate(), "cd".repeat(32)],
    }
}

fn a_browser() -> PasskeyCaller {
    PasskeyCaller::Browser {
        origin: "https://login.shop.example".into(),
    }
}

/// As a website writes it, with colons and capital letters.
pub(super) fn statement(package_name: &str, certificate: &str) -> Value {
    let pairs: Vec<_> = certificate.as_bytes().chunks(2).collect();
    let pairs = pairs
        .iter()
        .map(|pair| String::from_utf8_lossy(pair).to_uppercase());
    json!([
        { "relation": "of tomorrow", "target": [] },
        {
            "relation": ["delegate_permission/common.get_login_creds"],
            "target": {
                "namespace": "android_app", "package_name": package_name,
                "sha256_cert_fingerprints": [pairs.collect::<Vec<_>>().join(":")]
            }
        }
    ])
}

pub(super) fn answer(device: &TestRuntime, status: u16, body: &str) {
    let mut state = device.server.state();
    let links = &mut state.asset_links;
    links.insert("https://shop.example".into(), (status, body.to_owned()));
}

fn new_passkey(caller: PasskeyCaller, hash: Option<&[u8]>) -> NewPhonePasskey {
    let wanted = wanted(at_the_shop());
    NewPhonePasskey {
        caller,
        rp_id: wanted.rp_id,
        rp_name: wanted.rp_name,
        user_id: wanted.user_id,
        user_name: wanted.user_name,
        user_display_name: wanted.user_display_name,
        challenge: wanted.challenge,
        client_data_hash: hash.map(|hash| BASE64URL.encode(hash)),
        excluded: Vec::new(),
        place: at_the_shop(),
        needs_person: false,
    }
}

async fn try_create(
    device: &TestRuntime,
    passkey: NewPhonePasskey,
) -> Result<RuntimeResponse, RuntimeError> {
    let account_id = account();
    let request = RuntimeRequest::CreatePhonePasskey {
        account_id,
        passkey,
    };
    device.request(request).await
}

async fn create(device: &TestRuntime, passkey: NewPhonePasskey) -> CreatedPasskey {
    match try_create(device, passkey).await.unwrap() {
        RuntimeResponse::PasskeyCreated { created } => created,
        other => panic!("expected a passkey, got {other:?}"),
    }
}

fn use_of(caller: PasskeyCaller, hash: Option<&[u8]>, created: &CreatedPasskey) -> PhonePasskeyUse {
    PhonePasskeyUse {
        caller,
        rp_id: Some("shop.example".into()),
        challenge: BASE64URL.encode(b"second challenge"),
        client_data_hash: hash.map(|hash| BASE64URL.encode(hash)),
        item_id: "shop".into(),
        credential_id: created.credential_id.clone(),
        needs_person: false,
    }
}

async fn sign(device: &TestRuntime, passkey: PhonePasskeyUse) -> Option<PasskeyAssertion> {
    let account_id = account();
    let request = RuntimeRequest::UsePhonePasskey {
        account_id,
        passkey,
    };
    match device.request(request).await.unwrap() {
        RuntimeResponse::PasskeyUsed { assertion } => Some(assertion),
        RuntimeResponse::PersonRequired => None,
        other => panic!("expected a signature, got {other:?}"),
    }
}

/// What a website checks. Answers the flags.
fn check(created: &CreatedPasskey, assertion: &PasskeyAssertion, hash: &[u8]) -> u8 {
    let data = bytes(&assertion.authenticator_data);
    assert_eq!(data[..32], Sha256::digest(b"shop.example")[..]);
    let key = VerifyingKey::from_public_key_der(&bytes(&created.public_key)).unwrap();
    let signature = Signature::from_der(&bytes(&assertion.signature)).unwrap();
    let signed = [&data[..], hash].concat();
    key.verify(&signed, &signature).unwrap();
    data[32]
}

#[tokio::test]
async fn an_app_that_its_website_names_signs_in_under_its_own_origin() {
    let device = device().await;
    answer(
        &device,
        200,
        &statement(PACKAGE, &certificate()).to_string(),
    );
    let created = create(&device, new_passkey(the_app(), None)).await;
    let assertion = sign(&device, use_of(the_app(), None, &created))
        .await
        .unwrap();
    let client_data = bytes(&assertion.client_data_json);
    let read: Value = serde_json::from_slice(&client_data).unwrap();
    let origin = format!("android:apk-key-hash:{}", BASE64URL.encode([0xab; 32]));
    assert_eq!(read["origin"], origin);
    check(&created, &assertion, &Sha256::digest(&client_data));

    // A yes counts until the next Lock, and the question tells nothing about the person.
    let asked = device.server.state().asked_for_links.clone();
    assert_eq!(asked.len(), 1);
    assert_eq!(
        (&asked[0]["headers"], &asked[0]["body"]),
        (&json!([]), &json!([]))
    );
    device.lock().await;
    device.unlock().await;
    sign(&device, use_of(the_app(), None, &created))
        .await
        .unwrap();
    assert_eq!(device.server.state().asked_for_links.len(), 2);
}

#[tokio::test]
async fn an_app_that_nobody_names_gets_nothing() {
    let device = device().await;
    let mut other_relation = statement(PACKAGE, &certificate());
    other_relation[1]["relation"] = json!(["delegate_permission/common.handle_all_urls"]);
    let right = statement(PACKAGE, &certificate()).to_string();
    for (status, body) in [
        (200, statement(PACKAGE, &"ef".repeat(32)).to_string()),
        (
            200,
            statement("example.shop.fake", &certificate()).to_string(),
        ),
        (200, other_relation.to_string()),
        (200, "<html>".into()),
        (301, right.clone()),
        (404, right.clone()),
    ] {
        answer(&device, status, &body);
        let refused = try_create(&device, new_passkey(the_app(), None)).await;
        assert_eq!(
            refused.unwrap_err().code,
            RuntimeErrorCode::AccessDenied,
            "{status} {body}"
        );
    }
    device.server.state().asset_links.clear();
    let silent = try_create(&device, new_passkey(the_app(), None)).await;
    assert_eq!(silent.unwrap_err().code, RuntimeErrorCode::AccessDenied);
    // A no is no answer for the next time.
    answer(&device, 200, &right);
    create(&device, new_passkey(the_app(), None)).await;
}

#[tokio::test]
async fn a_website_is_asked_about_an_app_only_when_there_is_a_passkey_for_it() {
    let device = device().await;
    let links = statement(PACKAGE, &certificate()).to_string();
    answer(&device, 200, &links);
    let find = || RuntimeRequest::FindPhonePasskeys {
        caller: the_app(),
        rp_id: Some("shop.example".into()),
        allowed: Vec::new(),
    };
    let count = async || match device.request(find()).await.unwrap() {
        RuntimeResponse::PasskeyChoices { choices } => choices.len(),
        other => panic!("expected choices, got {other:?}"),
    };
    assert_eq!(count().await, 0);
    let created = create(&device, new_passkey(a_browser(), Some(&HASH))).await;
    let unknown = PhonePasskeyUse {
        credential_id: "AAAA".into(),
        ..use_of(the_app(), None, &created)
    };
    let request = RuntimeRequest::UsePhonePasskey {
        account_id: account(),
        passkey: unknown,
    };
    let refused = device.request(request).await.unwrap_err();
    assert_eq!(refused.code, RuntimeErrorCode::AccessDenied);
    assert!(device.server.state().asked_for_links.is_empty());
    assert_eq!(count().await, 1);
    assert_eq!(device.server.state().asked_for_links.len(), 1);
}

#[tokio::test]
async fn only_who_has_checked_the_website_hands_over_a_hash() {
    let device = device().await;
    answer(
        &device,
        200,
        &statement(PACKAGE, &certificate()).to_string(),
    );
    let elsewhere = PasskeyCaller::Browser {
        origin: "https://bank.example".into(),
    };
    for (caller, hash) in [
        (the_app(), Some(&HASH[..])),
        (a_browser(), None),
        (a_browser(), Some(&HASH[..31])),
        (elsewhere, Some(&HASH[..])),
        (PasskeyCaller::System, None),
    ] {
        let refused = try_create(&device, new_passkey(caller, hash)).await;
        assert_eq!(refused.unwrap_err().code, RuntimeErrorCode::AccessDenied);
    }
    for caller in [a_browser(), PasskeyCaller::System] {
        let created = create(&device, new_passkey(caller.clone(), Some(&HASH))).await;
        let assertion = sign(&device, use_of(caller, Some(&HASH), &created)).await;
        let assertion = assertion.unwrap();
        assert_eq!(assertion.client_data_json, "");
        check(&created, &assertion, &HASH);
    }
}

#[tokio::test]
async fn each_unlock_proves_once_and_not_for_long_that_the_person_is_there() {
    let device = device().await;
    let created = create(&device, new_passkey(a_browser(), Some(&HASH))).await;
    let asked = |needs_person| PhonePasskeyUse {
        needs_person,
        ..use_of(a_browser(), Some(&HASH), &created)
    };
    let flags = async |needs_person| {
        let assertion = sign(&device, asked(needs_person)).await;
        assertion.map(|assertion| check(&created, &assertion, &HASH) & VERIFIED)
    };
    // The one from the start is used up by now, or never was.
    flags(false).await;
    assert_eq!(flags(true).await, None);
    assert_eq!(flags(false).await, Some(0));

    let again = || device.enter_password(PASSWORD);
    again().await.unwrap();
    assert_eq!(flags(true).await, Some(VERIFIED));
    assert_eq!(flags(true).await, None);

    // An Account that opens along with another one proves nothing.
    let along = RuntimeRequest::QuickUnlockAccounts {
        account_ids: vec![account()],
        master_password: PASSWORD.into(),
    };
    device.request(along).await.unwrap();
    assert_eq!(flags(true).await, None);

    again().await.unwrap();
    device.sleep(60_000);
    assert_eq!(flags(true).await, None);

    again().await.unwrap();
    device.set_clock_back(1_000);
    assert_eq!(flags(true).await, None);

    // Two minutes ago, and the clock says that it was half a minute.
    again().await.unwrap();
    device.sleep(120_000);
    device.set_clock_back(90_000);
    assert_eq!(flags(true).await, None);
}

#[tokio::test]
async fn while_locked_nobody_learns_whether_there_is_a_passkey() {
    let device = device().await;
    create(&device, new_passkey(a_browser(), Some(&HASH))).await;
    let find = |caller| {
        device.request(RuntimeRequest::FindPhonePasskeys {
            caller,
            rp_id: Some("shop.example".into()),
            allowed: Vec::new(),
        })
    };
    let count = |answer| match answer {
        RuntimeResponse::PasskeyChoices { choices } => choices.len(),
        other => panic!("expected choices, got {other:?}"),
    };
    assert_eq!(count(find(a_browser()).await.unwrap()), 1);
    device.lock().await;
    assert_eq!(count(find(a_browser()).await.unwrap()), 0);
    // Not even the website is asked about the app.
    assert_eq!(count(find(the_app()).await.unwrap()), 0);
    assert!(device.server.state().asked_for_links.is_empty());
}
