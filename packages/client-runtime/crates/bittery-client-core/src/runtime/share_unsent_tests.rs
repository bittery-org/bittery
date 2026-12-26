//! Sharing an Item whose last change is not at the Server yet. Whoever gets the link sees what the
//! person saw who shared it.
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::server_contract::ShareLinkAccessMode;
use crate::{open_shared_item, CreateShareDraft, ShareExpiration};
use serde_json::Value;

const HOME: &str = "vault-home";

async fn device() -> TestRuntime {
    let server = TestServer::new();
    server.add_vault(HOME, Holds::AsOwner);
    server.add_item(HOME, "bank", &login("Before"));
    TestRuntime::start(&server).await
}

fn share(item_id: &str) -> RuntimeRequest {
    RuntimeRequest::CreateShare {
        account_id: account(),
        item_id: item_id.into(),
        draft: CreateShareDraft {
            access_mode: ShareLinkAccessMode::Anyone,
            expires_in: ShareExpiration::OneDay,
            is_one_time_use: false,
            allowed_email: None,
            show_sender_name: false,
            include_one_time_secret: false,
        },
    }
}

/// The Items that were asked to be shared, and the content of each request.
fn sent(device: &TestRuntime) -> Vec<(String, Value)> {
    let state = device.server.state();
    let sent = state.received.iter().filter_map(|sent| {
        let path = sent.path.strip_suffix("/share-links")?;
        Some((path.rsplit('/').next()?.to_owned(), sent.json()))
    });
    sent.collect()
}

/// The title that somebody reads who opens the link.
fn title_behind(device: &TestRuntime, answer: Result<RuntimeResponse, RuntimeError>) -> String {
    let RuntimeResponse::ShareLinkCreated { item_id, link, .. } = answer.unwrap() else {
        panic!("the Item is shared")
    };
    let (shared, body) = sent(device).pop().unwrap();
    assert_eq!(shared, item_id);
    let (_, key) = link.share_url.split_once('#').unwrap();
    let text = |name: &str| body[name].as_str().unwrap().to_owned();
    let item = open_shared_item(key, text("encryptedItemData"), text("encryptionIv")).unwrap();
    let item: Value = serde_json::from_str(&item).unwrap();
    item["title"].as_str().unwrap().to_owned()
}

#[tokio::test]
async fn an_item_that_was_just_created_can_be_shared() {
    let device = device().await;
    let created = device.accept(create(HOME, "New")).await;
    let answer = device.request(share(&created.item_ids[0])).await;
    assert_eq!(title_behind(&device, answer), "New");
}

#[tokio::test]
async fn an_item_that_was_just_edited_is_shared_as_it_is_now() {
    let device = device().await;
    device.accept(device.edit("bank", "First")).await;
    device.accept(device.edit("bank", "Now")).await;
    let answer = device.request(share("bank")).await;
    assert_eq!(title_behind(&device, answer), "Now");
}

/// The Server has answered the edit, and this Device still has the content from before.
#[tokio::test]
async fn sharing_waits_until_the_edit_is_here_too() {
    let device = device().await;
    device.server.state().stalled = Some("/authority".into());
    device.accept(device.edit("bank", "Now")).await;
    device.settle().await;
    assert_eq!(device.server.state().effects.len(), 1);
    let sharing = device.begin(share("bank"), None);
    device.settle().await;
    assert!(!sharing.is_finished() && sent(&device).is_empty());

    device.server.change(|state| state.stalled = None);
    let answer = sharing.await.unwrap();
    assert_eq!(title_behind(&device, answer), "Now");
}

/// The edit was answered while nobody could open its content, so only a refresh brings it.
#[tokio::test]
async fn an_edit_that_was_answered_while_locked_is_shared_after_the_unlock() {
    let device = device().await;
    device.server.state().offline = true;
    device.accept(device.edit("bank", "Now")).await;
    device.lock().await;
    device.server.state().offline = false;
    device.deliver().await;
    device.server.state().stalled = Some("/sync/".into());
    device.unlock().await;
    let sharing = device.begin(share("bank"), None);
    device.settle().await;
    device.server.change(|state| state.stalled = None);
    let answer = sharing.await.unwrap();
    assert_eq!(title_behind(&device, answer), "Now");
}

/// An edit waits longer after each failure. Whoever shares the Item does not wait with it.
#[tokio::test]
async fn sharing_works_as_soon_as_the_server_is_there_again() {
    for fails_often in [false, true] {
        let device = device().await;
        device.server.state().writes_fail = true;
        device.accept(device.edit("bank", "Now")).await;
        device.settle().await;
        if fails_often {
            device.wait_a_while().await;
        }
        device.server.state().writes_fail = false;
        let answer = device.request(share("bank")).await;
        assert_eq!(title_behind(&device, answer), "Now", "{fails_often}");
    }
}

#[tokio::test]
async fn without_a_connection_nothing_old_is_shared() {
    let device = device().await;
    let refused = async || device.request(share("bank")).await.unwrap_err().code;
    device.server.state().writes_fail = true;
    device.accept(device.edit("bank", "Now")).await;
    assert_eq!(refused().await, RuntimeErrorCode::ConnectionRequired);
    device.server.state().offline = true;
    assert_eq!(refused().await, RuntimeErrorCode::ConnectionRequired);

    assert!(sent(&device).is_empty());
}

/// Somebody else was faster, so the Server refuses the edit that the person wants to share.
#[tokio::test]
async fn a_refused_edit_is_not_shared_as_the_item_from_before() {
    let device = device().await;
    device.server.state().stalled = Some("/items/bank".into());
    device.accept(device.edit("bank", "Mine")).await;
    let sharing = device.begin(share("bank"), None);
    device.settle().await;
    device.server.edit_item("bank", &login("Theirs"));
    device.server.change(|state| state.stalled = None);
    let error = sharing.await.unwrap().unwrap_err();
    assert_eq!(error.code, RuntimeErrorCode::NotApplied);
    assert!(sent(&device).is_empty());

    // From here on the list shows what the Server has, and beside it what was not saved.
    let answer = device.request(share("bank")).await;
    assert_eq!(title_behind(&device, answer), "Theirs");
}
