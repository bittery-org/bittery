//! One-time codes without their key: the list says that there is one, and Core makes the code.
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::{AuthenticatorItemData, ItemDraft, PublicItemDraft, TotpDigits};

const VAULT: &str = "vault-1";
/// ASCII "12345678901234567890", the seed of RFC 6238.
const KEY: &str = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";

fn with_code(title: &str) -> ItemDraft {
    let ItemDraft::Login(mut data) = login(title) else {
        unreachable!("this is a Login")
    };
    data.totp_secret = Some(KEY.into());
    data.totp_digits = Some(TotpDigits::Eight);
    ItemDraft::Login(data)
}

fn authenticator() -> ItemDraft {
    ItemDraft::Authenticator(AuthenticatorItemData {
        title: "Router".into(),
        totp_secret: KEY.into(),
        totp_issuer: None,
        totp_account_name: None,
        totp_algorithm: None,
        totp_digits: None,
        totp_period: None,
        linked_item_id: None,
        notes: None,
        custom_fields: Vec::new(),
        tags: Vec::new(),
    })
}

async fn device() -> TestRuntime {
    let server = TestServer::new();
    server.add_vault(VAULT, Holds::AsOwner);
    server.add_item(VAULT, "mail", &with_code("Mail"));
    server.add_item(VAULT, "router", &authenticator());
    server.add_item(VAULT, "forum", &login("Forum"));
    TestRuntime::start(&server).await
}

async fn code_of(device: &TestRuntime, item_id: &str) -> Result<String, RuntimeError> {
    let request = RuntimeRequest::ItemTotp {
        account_id: account(),
        item_id: item_id.into(),
    };
    match device.request(request).await? {
        RuntimeResponse::ItemTotp { code } => Ok(code.as_ref().to_owned()),
        _ => panic!("expected a code"),
    }
}

async fn key_of(device: &TestRuntime, item_id: &str) -> Result<String, RuntimeError> {
    let request = RuntimeRequest::ItemTotpKey {
        account_id: account(),
        item_id: item_id.into(),
    };
    match device.request(request).await? {
        RuntimeResponse::ItemTotpKey { key } => Ok(key.as_ref().to_owned()),
        _ => panic!("expected a key"),
    }
}

/// Saves the Item as the list shows it, after a change to its Login.
async fn edit(device: &TestRuntime, change: impl FnOnce(&mut crate::EditableLoginItemData)) {
    let item = device.item("mail").unwrap();
    let PublicItemDraft::Login(mut login) = item.data else {
        panic!("expected a Login")
    };
    change(&mut login.editable);
    let request = RuntimeRequest::UpdateItem {
        account_id: account(),
        item_id: item.item_id,
        guard: item.edit_guard.unwrap(),
        draft: crate::EditableItemDraft::Login(login.editable).into_private(),
        removed_passkeys: Vec::new(),
        target_vault_id: None,
    };
    device.request(request).await.unwrap();
}

#[tokio::test]
async fn a_list_says_that_there_is_a_code_and_never_its_key() {
    let device = device().await;
    let items = device.items();
    let have: Vec<_> = items.iter().map(|item| item.has_totp).collect();
    assert_eq!(have, [false, true, true]);
    assert!(!serde_json::to_string(&items).unwrap().contains(KEY));

    let now = START_MS / 1_000;
    let expected =
        |digits| bittery_crypto_core::generate_totp_at(KEY, "SHA1", digits, 30, now).unwrap();
    assert_eq!(code_of(&device, "mail").await.unwrap(), expected(8));
    assert_eq!(code_of(&device, "router").await.unwrap(), expected(6));
    assert_eq!(key_of(&device, "router").await.unwrap(), KEY);
    assert!(code_of(&device, "forum").await.is_err());
    assert!(code_of(&device, "nobody").await.is_err());

    device.runtime.lock(&account()).await.unwrap();
    assert!(code_of(&device, "mail").await.is_err());
    assert!(key_of(&device, "mail").await.is_err());
}

#[tokio::test]
async fn an_edit_keeps_the_key_until_somebody_replaces_it_or_takes_it_away() {
    let device = device().await;
    edit(&device, |login| login.password = Some("earlier".into())).await;
    assert_eq!(key_of(&device, "mail").await.unwrap(), KEY);

    let other = "JBSWY3DPEHPK3PXP";
    edit(&device, |login| login.totp_secret = Some(other.into())).await;
    assert_eq!(key_of(&device, "mail").await.unwrap(), other);

    edit(&device, |login| login.totp_secret = Some(String::new())).await;
    assert!(!device.item("mail").unwrap().has_totp);
    assert!(key_of(&device, "mail").await.is_err());
}
