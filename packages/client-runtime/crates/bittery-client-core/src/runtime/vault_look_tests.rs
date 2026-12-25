//! The short form and the colour of a Vault.
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::{server_contract::VaultColor, CreateVaultType, VaultTextPatch};
use serde_json::json;

const HOME: &str = "vault-home";

async fn device() -> TestRuntime {
    let server = TestServer::new();
    server.add_vault(HOME, Holds::AsOwner);
    TestRuntime::start(&server).await
}

fn new_vault(short_form: Option<&str>, color: Option<VaultColor>) -> RuntimeRequest {
    RuntimeRequest::CreateVault {
        account_id: account(),
        name: "Lindenhof".into(),
        vault_type: CreateVaultType::Personal,
        icon: "house".into(),
        short_form: short_form.map(str::to_owned),
        color,
    }
}

fn change(short_form: VaultTextPatch, color: Option<VaultColor>) -> RuntimeRequest {
    RuntimeRequest::UpdateVault {
        account_id: account(),
        vault_id: HOME.into(),
        name: None,
        icon: VaultTextPatch::Unchanged,
        short_form,
        color,
    }
}

fn set(value: &str) -> VaultTextPatch {
    VaultTextPatch::Set {
        value: value.into(),
    }
}

/// How a Vault looks to the person.
fn look(device: &TestRuntime, vault_id: &str) -> (Option<String>, VaultColor) {
    let mut vaults = device.vaults().into_iter();
    let vault = vaults.find(|vault| vault.vault_id == vault_id).unwrap();
    (vault.short_form, vault.color)
}

#[tokio::test]
async fn a_new_vault_keeps_the_short_form_and_the_colour_that_were_chosen() {
    let device = device().await;
    let request = new_vault(Some(" LH "), Some(VaultColor::Pink));
    let answer = device.request(request).await.unwrap();
    let RuntimeResponse::VaultCreationAccepted { vault_id, .. } = answer else {
        panic!("the Vault is accepted")
    };
    device.deliver().await;
    let chosen = (Some("LH".to_owned()), VaultColor::Pink);
    assert_eq!(look(&device, &vault_id), chosen);
    let another = device.another_tab().await;
    assert_eq!(look(&another, &vault_id), chosen);
}

/// Also while none of them has reached the Server.
#[tokio::test]
async fn new_vaults_get_the_colour_that_is_used_least() {
    let device = device().await;
    device.server.state().offline = true;
    // The first Vault has no colour of its own and is shown in the first one.
    let first = look(&device, HOME).1;
    let mut offered = vec![first.clone()];
    for _ in 0..8 {
        offered.push(device.next_vault_color());
        device.request(new_vault(None, None)).await.unwrap();
    }
    assert_eq!(offered[8], first, "the ninth begins again");
    for (index, color) in offered[..8].iter().enumerate() {
        assert!(!offered[..index].contains(color), "{color:?} comes twice");
    }

    device.server.state().offline = false;
    device.deliver().await;
    let sent = device.server.writes().into_iter();
    let sent: Vec<_> = sent.map(|(_, body)| body["color"].clone()).collect();
    let offered: Vec<_> = offered[1..].iter().map(|color| json!(color)).collect();
    assert!(offered.iter().all(|color| sent.contains(color)));
}

#[tokio::test]
async fn a_change_names_only_what_was_changed_and_everybody_sees_it() {
    let device = device().await;
    let send = async |request| {
        device.request(request).await.unwrap();
        device.deliver().await;
        device.server.writes().pop().unwrap().1
    };
    let body = send(change(set("LH"), None)).await;
    assert_eq!(body, json!({ "shortForm": "LH" }));
    let body = send(change(VaultTextPatch::Unchanged, Some(VaultColor::Red))).await;
    assert_eq!(body, json!({ "color": "red" }));
    assert_eq!(look(&device, HOME), (Some("LH".into()), VaultColor::Red));

    let body = send(change(VaultTextPatch::Clear, None)).await;
    assert_eq!(body, json!({ "shortForm": null }));
    assert_eq!(look(&device, HOME), (None, VaultColor::Red));
}

#[tokio::test]
async fn a_short_form_has_two_to_five_visible_characters() {
    let device = device().await;
    for wrong in ["L", "LINDEN", "L H", "L\u{7}", " "] {
        let changed = device.request(change(set(wrong), None)).await;
        assert!(changed.is_err(), "{wrong:?}");
        let created = device.request(new_vault(Some(wrong), None)).await;
        assert!(created.is_err(), "{wrong:?}");
    }
    for right in ["LH", "Müß\u{e9}5"] {
        let changed = device.request(change(set(right), None)).await;
        assert!(changed.is_ok(), "{right:?}");
    }
}

#[tokio::test]
async fn one_character_is_a_name() {
    let device = device().await;
    let named = |name: &str| {
        let mut created = new_vault(None, None);
        let mut changed = change(VaultTextPatch::Unchanged, None);
        if let RuntimeRequest::CreateVault { name: new, .. } = &mut created {
            *new = name.into();
        }
        if let RuntimeRequest::UpdateVault { name: new, .. } = &mut changed {
            *new = Some(name.into());
        }
        [created, changed]
    };
    for request in named(" ") {
        assert!(device.request(request).await.is_err());
    }
    for request in named(" X ") {
        device.request(request).await.unwrap();
        device.deliver().await;
        assert_eq!(device.server.writes().pop().unwrap().1["name"], "X");
    }
}
