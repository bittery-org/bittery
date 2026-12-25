//! What somebody was writing when Bittery locked.
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::protocol::{DraftPlace, FormDraft};

const HOME: &str = "vault-home";
const WORK: &str = "vault-work";
const WORDS: &str = "a thought that nobody else may read";

async fn device() -> TestRuntime {
    let server = TestServer::new();
    for vault_id in [HOME, WORK] {
        server.add_vault(vault_id, Holds::AsOwner);
    }
    server.add_item(WORK, "wiki", &login("Wiki"));
    let device = TestRuntime::start(&server).await;
    device.enter_password(PASSWORD).await.unwrap();
    device
}

fn a_note() -> DraftPlace {
    DraftPlace::New {
        category: crate::ItemCategory::SecureNote,
    }
}

fn a_login() -> DraftPlace {
    DraftPlace::New {
        category: crate::ItemCategory::Login,
    }
}

fn the_wiki() -> DraftPlace {
    DraftPlace::Item {
        item_id: "wiki".into(),
    }
}

async fn keep(device: &TestRuntime, place: DraftPlace, vault_id: &str, content: &str) {
    let request = RuntimeRequest::KeepDraft {
        account_id: account(),
        place,
        vault_id: vault_id.into(),
        content: content.to_owned().into(),
    };
    device.request(request).await.unwrap();
}

async fn read(device: &TestRuntime) -> Option<FormDraft> {
    let account_id = account();
    let request = RuntimeRequest::ReadDraft { account_id };
    match device.request(request).await.unwrap() {
        RuntimeResponse::DraftRead { draft } => draft,
        other => panic!("expected a draft, got {other:?}"),
    }
}

#[tokio::test]
async fn it_outlives_a_lock_and_opens_with_the_account_alone() {
    let device = device().await;
    assert!(read(&device).await.is_none());
    keep(&device, a_login(), HOME, "the one before").await;
    keep(&device, a_note(), HOME, WORDS).await;
    device.lock().await;

    let account_id = account();
    let request = RuntimeRequest::ReadDraft { account_id };
    assert!(device.request(request).await.is_err());
    assert!(!device.everything_stored().await.contains("form_draft"));

    device.enter_password(PASSWORD).await.unwrap();
    let draft = read(&device).await.unwrap();
    assert!(draft.place == a_note() && draft.vault_id == HOME);
    assert_eq!(&*draft.content, WORDS);
    assert!(!format!("{draft:?}").contains(WORDS));

    let account_id = account();
    let request = RuntimeRequest::DropDraft { account_id };
    device.request(request).await.unwrap();
    assert!(read(&device).await.is_none());
}

#[tokio::test]
async fn it_ends_when_its_item_is_saved_and_only_then() {
    let device = device().await;
    keep(&device, the_wiki(), WORK, WORDS).await;
    device.accept(create(HOME, "Something else")).await;
    device.accept(favorite("wiki")).await;
    assert!(read(&device).await.is_some());
    device.accept(device.edit("wiki", "Wiki of today")).await;
    assert!(read(&device).await.is_none());

    // A new one can also come from filling in, so only the form knows whether it was its own.
    keep(&device, a_login(), HOME, WORDS).await;
    device.accept(create(HOME, "New")).await;
    assert!(read(&device).await.is_some());
}

#[tokio::test]
async fn one_that_is_too_long_takes_the_place_of_the_last_one_and_is_not_kept() {
    let device = device().await;
    keep(&device, a_note(), HOME, &"x".repeat(256 * 1024)).await;
    assert!(read(&device).await.is_some());
    keep(&device, a_note(), HOME, &"x".repeat(256 * 1024 + 1)).await;
    assert!(read(&device).await.is_none());
}

/// Also when somebody has already chosen another Vault for the Item in the form.
#[tokio::test]
async fn nothing_of_a_vault_that_stays_at_home_comes_back() {
    for (place, vault_id) in [(a_note(), WORK), (the_wiki(), HOME)] {
        let device = device().await;
        keep(&device, place, vault_id, WORDS).await;
        device.lock().await;
        device.server.hide_vaults(&[WORK]);
        device.enter_password(PASSWORD).await.unwrap();
        device.wait_a_while().await;
        assert!(read(&device).await.is_none());
    }
}

#[tokio::test]
async fn it_goes_with_a_sign_out() {
    let device = device().await;
    keep(&device, a_note(), HOME, WORDS).await;
    let account_id = account();
    let request = RuntimeRequest::SignOut { account_id };
    device.request(request).await.unwrap();
    device.request(full_sign_in(PASSWORD)).await.unwrap();
    assert!(read(&device).await.is_none());
}

#[tokio::test]
async fn one_that_is_being_sealed_goes_with_a_sign_out_as_well() {
    let device = device().await;
    let session = device.runtime.opened(&account()).unwrap();
    let account_id = account();
    let leaving = device.begin(RuntimeRequest::SignOut { account_id }, None);
    while device.runtime.is_unlocked(&account()) {
        tokio::task::yield_now().await;
    }
    let content = WORDS.to_owned().into();
    let kept = device
        .runtime
        .keep_draft(&session, a_note(), HOME.into(), &content);
    kept.unwrap();
    drop(session);
    leaving.await.unwrap().unwrap();

    device.request(full_sign_in(PASSWORD)).await.unwrap();
    assert!(read(&device).await.is_none());
}
