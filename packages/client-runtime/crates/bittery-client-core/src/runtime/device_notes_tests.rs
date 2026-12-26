//! When this person used something, and which Items they starred. Both belong to one person.
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::{LastUsed, OperationResolution};

const HOME: &str = "vault-home";
const WORK: &str = "vault-work";
const HOUR: u64 = 3_600_000;

async fn device() -> TestRuntime {
    let server = TestServer::new();
    for (vault_id, item_id, title) in [(HOME, "bank", "Bank"), (WORK, "wiki", "Wiki")] {
        server.add_vault(vault_id, Holds::AsOwner);
        server.add_item(vault_id, item_id, &login(title));
    }
    TestRuntime::start(&server).await
}

fn used(item_id: &str) -> RuntimeRequest {
    RuntimeRequest::NoteItemUsed {
        account_id: account(),
        item_id: item_id.into(),
    }
}

fn opened(vault_id: &str) -> RuntimeRequest {
    RuntimeRequest::NoteVaultOpened {
        account_id: account(),
        vault_id: vault_id.into(),
    }
}

/// So many hours after the start, as the hosts see it.
fn at(hours: u64) -> String {
    super::create::rfc3339(START_MS + hours * HOUR).unwrap()
}

fn times(items: &[(&str, u64)], vaults: &[(&str, u64)]) -> LastUsed {
    let spelled = |times: &[(&str, u64)]| {
        let times = times.iter();
        times
            .map(|(id, hours)| ((*id).to_owned(), at(*hours)))
            .collect()
    };
    LastUsed {
        items: spelled(items),
        vaults: spelled(vaults),
    }
}

#[tokio::test]
async fn a_copied_password_is_remembered_here_and_told_to_nobody() {
    let device = device().await;
    let sent = device.server.state().received.len();
    device.request(opened(WORK)).await.unwrap();
    device.sleep(HOUR);
    device.request(used("bank")).await.unwrap();
    // The last customer is the one whose Item was used last.
    let expected = times(&[("bank", 1)], &[(WORK, 0), (HOME, 1)]);
    assert_eq!(device.last_used(), expected);
    device.advance(1_000).await;

    device.lock().await;
    assert_eq!(device.last_used(), LastUsed::default());
    assert!(device.request(used("bank")).await.is_err());
    device.unlock().await;
    assert_eq!(device.last_used(), expected);
    assert!(!device.server.state().received[sent..]
        .iter()
        .any(|request| request.method != "GET"));

    let device = device.crash_and_restart().await;
    device.unlock().await;
    assert_eq!(device.last_used(), expected);
    let stored = device.disk.stored().await;
    assert!(stored.contains("deviceNotes"));
    assert!(!stored.contains(&(START_MS + HOUR).to_string()));
}

#[tokio::test]
async fn a_use_sends_neither_the_items_nor_the_vaults_again() {
    let device = device().await;
    let frames = || (device.item_frames(), device.vault_frames());
    let before = frames();
    for item_id in ["bank", "wiki", "bank"] {
        device.request(used(item_id)).await.unwrap();
    }
    device.request(opened(HOME)).await.unwrap();
    assert_eq!(device.last_used().items.len(), 2);
    assert_eq!(frames(), before);
    // A form that was open meanwhile still fits.
    device.accept(device.edit("bank", "Bank 2")).await;
    assert_eq!(frames(), (before.0 + 1, before.1));
}

#[tokio::test]
async fn every_tab_adds_to_the_same_times() {
    let first = device().await;
    let second = first.another_tab().await;
    first.request(used("bank")).await.unwrap();
    second.request(used("wiki")).await.unwrap();
    first.recheck().await;
    let expected = times(&[("bank", 0), ("wiki", 0)], &[(HOME, 0), (WORK, 0)]);
    assert_eq!(first.last_used(), expected);
    assert_eq!(second.last_used(), expected);
}

#[tokio::test]
async fn the_time_follows_an_item_into_another_vault_and_ends_with_it() {
    let device = device().await;
    device.request(used("bank")).await.unwrap();
    device.accept(move_item("bank", WORK)).await;
    device.deliver().await;
    assert_eq!(device.last_used(), times(&[("bank", 0)], &[(WORK, 0)]));

    device.server.hide_vaults(&[WORK]);
    device.settle().await;
    assert_eq!(device.last_used(), LastUsed::default());
    assert!(!device.disk.stored().await.contains("deviceNotes"));
}

/// The unlock hears of it first and opens nothing of that Vault.
#[tokio::test]
async fn a_vault_that_was_hidden_while_the_account_was_locked_takes_its_times_along() {
    let device = device().await;
    device.request(used("bank")).await.unwrap();
    device.request(used("wiki")).await.unwrap();
    device.lock().await;
    device.server.hide_vaults(&[WORK]);
    device.enter_password(PASSWORD).await.unwrap();
    device.settle().await;
    assert_eq!(device.last_used(), times(&[("bank", 0)], &[(HOME, 0)]));
    let stored = device.disk.stored().await;
    assert_eq!(stored.matches("deviceNotes").count(), 1);

    // The times do not come back with the Vault.
    device.server.hide_vaults(&[]);
    device.settle().await;
    assert_eq!(device.vault_ids().len(), 2);
    assert_eq!(device.last_used(), times(&[("bank", 0)], &[(HOME, 0)]));
}

#[tokio::test]
async fn signing_out_and_new_credentials_start_again_empty() {
    let device = device().await;
    device.request(used("bank")).await.unwrap();
    let account_id = account();
    let sign_out = RuntimeRequest::SignOut { account_id };
    device.request(sign_out).await.unwrap();
    assert!(!device.disk.stored().await.contains("deviceNotes"));

    device.request(full_sign_in(PASSWORD)).await.unwrap();
    device.settle().await;
    device.request(used("bank")).await.unwrap();
    device.lock().await;
    device
        .server
        .change(|state| state.change_password("another password"));
    device.enter_password("another password").await.unwrap();
    device.settle().await;
    assert_eq!(device.last_used(), LastUsed::default());
    device.request(used("wiki")).await.unwrap();
    assert_eq!(device.last_used(), times(&[("wiki", 0)], &[(WORK, 0)]));
}

/// The star is sent between two edits. Neither of them may notice.
#[tokio::test]
async fn a_star_raises_no_version_and_no_date() {
    let device = device().await;
    let before = device.item("bank").unwrap();
    device.server.state().offline = true;
    let edit = device.accept(device.edit("bank", "One")).await;
    let star = device.accept(favorite("bank")).await;
    let shown = device.item("bank").unwrap();
    assert!(shown.favorite);
    let later = device.accept(device.edit("bank", "Two")).await;
    device.server.state().offline = false;
    device.deliver().await;
    for accepted in [&edit, &star, &later] {
        let resolution = device.resolution(&accepted.operation_id);
        assert_eq!(resolution, OperationResolution::Applied);
    }
    assert_eq!(device.titles()[0].0, "Two");
    assert!(device.item("bank").unwrap().favorite);
    assert_eq!(device.server.state().items[0].version, 3);
    assert_eq!(before.changed_by, device.item("bank").unwrap().changed_by);
}

#[tokio::test]
async fn a_member_who_may_only_read_stars_as_well() {
    let device = device().await;
    device.server.add_vault("vault-team", Holds::AsMember);
    device
        .server
        .add_item("vault-team", "router", &login("Router"));
    device.server.change(|state| {
        state.vault_mut("vault-team").role = "read-only";
        state.event("vault_updated", "vault", "vault-team", Some("vault-team"));
    });
    device.settle().await;
    let updated_at = device.item("router").unwrap().updated_at;
    device.accept(favorite("router")).await;
    let starred = || {
        let item = device.item("router").unwrap();
        (item.favorite, item.updated_at, item.status)
    };
    let expected = (true, updated_at, crate::ItemProjectionStatus::Authoritative);
    assert_eq!(starred(), expected);
    device.deliver().await;
    assert_eq!(starred(), expected);

    // The same person on another device.
    let another = device.another_tab().await;
    assert!(another.item("router").unwrap().favorite);
}

/// The edit was refused. The star says nothing about the content and arrives all the same.
#[tokio::test]
async fn a_refused_edit_does_not_take_the_star_along() {
    let device = device().await;
    device.server.state().offline = true;
    device.accept(device.edit("bank", "Mine")).await;
    device.accept(favorite("bank")).await;
    device.server.edit_item("bank", &login("Theirs"));
    device.server.state().offline = false;
    device.deliver().await;
    assert_eq!(device.unsaved().len(), 1);
    let bank = device.item("bank").unwrap();
    assert_eq!(
        (title(&bank.data).as_str(), bank.favorite),
        ("Theirs", true)
    );
}

#[tokio::test]
async fn a_star_for_an_item_that_is_gone_leaves_nothing_behind() {
    let device = device().await;
    device.server.state().offline = true;
    device.accept(favorite("wiki")).await;
    device.server.revoke_access(WORK);
    device.server.state().offline = false;
    device.deliver().await;
    assert!(device.unsaved().is_empty());
    assert!(device.item("wiki").is_none());
}

/// Nobody who once turned them off has to look after that again.
#[tokio::test]
async fn the_icons_of_websites_are_on_until_the_person_turns_them_off_on_this_device() {
    let device = device().await;
    assert!(!device.status().hides_website_icons);
    let set = |is_on| RuntimeRequest::SetWebsiteIcons {
        account_id: account(),
        is_on,
    };
    device.request(set(false)).await.unwrap();
    assert!(device.status().hides_website_icons);

    let account_id = account();
    let sign_out = RuntimeRequest::SignOut { account_id };
    device.request(sign_out).await.unwrap();
    device.sign_in_again().await;
    device.unlock().await;
    assert!(device.status().hides_website_icons);

    device.request(set(true)).await.unwrap();
    assert!(!device.status().hides_website_icons);
}
