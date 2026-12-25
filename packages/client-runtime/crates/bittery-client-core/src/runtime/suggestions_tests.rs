//! What the system of a phone gets for its suggestions.
use super::passkeys_tests::{at_the_shop, wanted};
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::{protocol::LoginSuggestion, ItemDraft};

const HOME: &str = "vault-home";
const WORK: &str = "vault-work";

fn at(title: &str, url: &str, others: &[&str], code: Option<&str>) -> ItemDraft {
    let mut draft = login(title);
    if let ItemDraft::Login(login) = &mut draft {
        login.url = Some(url.into());
        login.urls = others.iter().map(|&url| url.into()).collect();
        login.username = Some("mira".into());
        login.password = Some("Zzz-Password-Marker".into());
        login.notes = Some("Zzz-Note-Marker".into());
        login.totp_secret = code.map(Into::into);
    }
    draft
}

async fn device() -> TestRuntime {
    let server = TestServer::new();
    server.add_vault(HOME, Holds::AsOwner);
    server.add_vault(WORK, Holds::AsOwner);
    let shop = at(
        "Zzz-Title-Marker",
        "https://www.shop.example/login?from=Zzz-Page-Marker",
        &["shop.example", "pay.example"],
        Some("JBSWY3DPEHPK3PXP"),
    );
    server.add_item(HOME, "shop", &shop);
    server.add_item(WORK, "wiki", &at("Wiki", "wiki.example", &[], None));
    server.add_item(HOME, "note", &login("no website"));
    // The system would name neither of them with its port.
    server.add_item(
        HOME,
        "nas",
        &at("NAS", "http://nas.home:5000", &["192.0.2.1"], None),
    );
    TestRuntime::start(&server).await
}

async fn read(device: &TestRuntime) -> Result<Vec<LoginSuggestion>, RuntimeError> {
    let account_id = account();
    let request = RuntimeRequest::ReadLoginSuggestions { account_id };
    match device.request(request).await? {
        RuntimeResponse::LoginSuggestions { suggestions } => Ok(suggestions),
        other => panic!("expected suggestions, got {other:?}"),
    }
}

fn password(item_id: &str, website: &str) -> LoginSuggestion {
    LoginSuggestion::Password {
        item_id: item_id.into(),
        website: website.into(),
        user_name: "mira".into(),
    }
}

fn code(item_id: &str, website: &str) -> LoginSuggestion {
    LoginSuggestion::OneTimeCode {
        item_id: item_id.into(),
        website: website.into(),
        user_name: "mira".into(),
    }
}

#[tokio::test]
async fn it_is_a_website_and_a_user_name_and_nothing_else() {
    let device = device().await;
    let suggestions = read(&device).await.unwrap();
    let of_the_shop = [
        password("shop", "pay.example"),
        code("shop", "pay.example"),
        password("shop", "shop.example"),
        code("shop", "shop.example"),
    ];
    assert_eq!(suggestions.len(), 5);
    assert!(of_the_shop.iter().all(|it| suggestions.contains(it)));
    assert!(suggestions.contains(&password("wiki", "wiki.example")));
    let all = serde_json::to_string(&suggestions).unwrap();
    assert!(!all.contains("Zzz-") && !all.contains("JBSWY3DP"));
}

#[tokio::test]
async fn a_passkey_comes_with_what_the_system_compares() {
    let device = device().await;
    let new = RuntimeRequest::CreatePasskey {
        account_id: account(),
        passkey: wanted(at_the_shop()),
    };
    let RuntimeResponse::PasskeyCreated { created } = device.request(new).await.unwrap() else {
        panic!("expected a passkey")
    };
    let passkey = LoginSuggestion::Passkey {
        item_id: "shop".into(),
        rp_id: "shop.example".into(),
        user_name: "mira".into(),
        credential_id: created.credential_id,
        user_handle: wanted(at_the_shop()).user_id,
    };
    assert!(read(&device).await.unwrap().contains(&passkey));
}

#[tokio::test]
async fn a_vault_that_stays_at_home_suggests_nothing_and_neither_does_a_locked_account() {
    let device = device().await;
    device.server.hide_vaults(&[WORK]);
    device.settle().await;
    let suggestions = read(&device).await.unwrap();
    assert!(!suggestions.contains(&password("wiki", "wiki.example")));
    assert_eq!(suggestions.len(), 4);
    device.lock().await;
    assert!(read(&device).await.is_err());
}
