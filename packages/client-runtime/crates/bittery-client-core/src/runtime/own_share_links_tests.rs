//! All open links of a person on one page.
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::OwnShareLink;
use serde_json::{json, Value};

const HOME: &str = "vault-home";
const WORK: &str = "vault-work";

fn link(id: &str, item_id: &str) -> Value {
    json!({
        "id": id, "itemId": item_id, "status": "active", "accessMode": "anyone",
        "isOneTimeUse": true, "accessCount": 0, "maxAccessCount": 1, "allowedEmails": [],
        "expiresAt": "2099-01-01T00:00:00Z", "createdAt": "2026-01-01T00:00:00Z"
    })
}

/// A person with a link to an Item in each of two Vaults, and one that this Device does not know.
async fn device() -> TestRuntime {
    let server = TestServer::new();
    for (vault_id, item_id, title) in [(HOME, "bank", "Bank"), (WORK, "wiki", "Wiki")] {
        server.add_vault(vault_id, Holds::AsOwner);
        server.add_item(vault_id, item_id, &login(title));
    }
    let items = [
        link("link-3", "wiki"),
        link("link-2", "somewhere"),
        link("link-1", "bank"),
    ];
    let page = json!({ "items": items, "hasMore": false, "nextCursor": null });
    let links = ("/api/v1/share-links".to_owned(), completed(200, &page));
    let device = TestRuntime::start(&server).await;
    server.state().strange = Some(links);
    device
}

fn own_links() -> RuntimeRequest {
    RuntimeRequest::ListOwnShareLinks {
        account_id: account(),
    }
}

/// The link, the title of its Item and the name of the Vault.
fn names(answer: Result<RuntimeResponse, RuntimeError>) -> Vec<[String; 3]> {
    let RuntimeResponse::OwnShareLinks { links } = answer.unwrap() else {
        panic!("the links are answered")
    };
    let name = |link: OwnShareLink| {
        let (title, vault_name) = link.item.as_ref().map_or_else(Default::default, |item| {
            (item.title.clone(), item.vault_name.clone())
        });
        [link.link.id.clone(), title, vault_name]
    };
    links.into_iter().map(name).collect()
}

#[tokio::test]
async fn every_link_says_which_item_it_opens() {
    let device = device().await;
    assert_eq!(
        names(device.request(own_links()).await),
        [
            ["link-3", "Wiki", "Vault vault-work"],
            ["link-2", "", ""],
            ["link-1", "Bank", "Vault vault-home"],
        ]
    );
    // The Server is not told the title.
    let sent = format!("{:?}", device.server.state().received);
    assert!(!sent.contains("Wiki"));
}

#[tokio::test]
async fn travel_mode_does_not_say_that_a_link_is_missing() {
    let device = device().await;
    device.server.hide_vaults(&[WORK]);
    device.settle().await;
    let links = names(device.request(own_links()).await);
    assert_eq!(links, [["link-1", "Bank", "Vault vault-home"]]);
}

#[tokio::test]
async fn a_lock_ends_the_list() {
    let device = device().await;
    device.server.steps.stop_at_the_network();
    let hanging = device.begin(own_links(), None);
    device.server.steps.reached().await;
    device.lock().await;
    let error = hanging.await.unwrap().unwrap_err();
    assert_eq!(error.code, RuntimeErrorCode::Cancelled);
}
