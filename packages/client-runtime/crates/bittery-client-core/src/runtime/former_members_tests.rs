//! Which passwords still count that somebody could see before they lost access.
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::{FormerMember, ItemDraft};

const TEAM: &str = "vault-team";
const OWN: &str = "vault-own";
const MINUTE: u64 = 60_000;

fn with_password(title: &str, password: &str) -> ItemDraft {
    let ItemDraft::Login(mut data) = login(title) else {
        unreachable!("a Login")
    };
    data.password = Some(password.into());
    ItemDraft::Login(data)
}

/// Paula is in the Vault with the bank and the shop. The private mail has the password of the shop, and
/// the router is older than all of them.
async fn device() -> TestRuntime {
    let server = TestServer::new();
    server.add_vault(OWN, Holds::AsOwner);
    server.add_vault(TEAM, Holds::AsOwner);
    server.slip_in(TEAM, "paula");
    server.add_item(TEAM, "bank", &with_password("Bank", "money"));
    server.add_item(TEAM, "shop", &with_password("Shop", "shared"));
    server.add_item(OWN, "mail", &with_password("Mail", "shared"));
    server.add_item(OWN, "router", &with_password("Router", "home"));
    TestRuntime::start(&server).await
}

/// Item, and with which other one it shares the password.
type Left<'a> = Vec<(&'a str, Option<&'a str>)>;

fn left(person: &FormerMember) -> Left<'_> {
    let passwords = person.passwords.iter();
    passwords
        .map(|it| (it.item_id.as_str(), it.same_as.as_deref()))
        .collect()
}

fn change_password(
    device: &TestRuntime,
    item_id: &str,
    title: &str,
    password: &str,
) -> RuntimeRequest {
    device.edit_to(item_id, with_password(title, password))
}

fn handled(item_id: &str, is_handled: bool) -> RuntimeRequest {
    RuntimeRequest::NotePasswordHandled {
        account_id: account(),
        item_id: item_id.into(),
        is_handled,
    }
}

fn hide(user_id: &str) -> RuntimeRequest {
    RuntimeRequest::HideFormerMember {
        account_id: account(),
        user_id: user_id.into(),
    }
}

async fn count_seen(device: &TestRuntime, vaults: &[&str]) -> u32 {
    let request = RuntimeRequest::CountPasswordsSeen {
        account_id: account(),
        vault_ids: vaults.iter().map(|id| id.to_string()).collect(),
    };
    match device.request(request).await {
        Ok(RuntimeResponse::PasswordsSeenCounted { count }) => count,
        other => panic!("expected a number, got {other:?}"),
    }
}

#[tokio::test]
async fn a_list_says_what_somebody_could_see_and_gets_shorter() {
    let device = device().await;
    assert!(device.former_members().is_empty());
    assert_eq!(count_seen(&device, &[]).await, 0);
    assert_eq!(count_seen(&device, &[TEAM]).await, 3);
    assert_eq!(count_seen(&device, &[TEAM, OWN]).await, 4);
    device.advance(MINUTE).await;
    device.server.remove_member(TEAM, "paula");
    device.settle().await;
    device.advance(MINUTE).await;

    let people = device.former_members();
    let [paula] = &people[..] else {
        panic!("one person: {people:?}")
    };
    assert_eq!((paula.name.as_str(), paula.handled), ("PAULA", 0));
    assert_eq!(paula.vaults[0].vault_id, TEAM);
    let expected = [("bank", None), ("mail", Some("shop")), ("shop", None)];
    assert_eq!(left(paula), expected);

    // An older Login comes into the Vault. Paula never saw it there.
    device.accept(move_item("router", TEAM)).await;
    assert_eq!(left(&device.former_members()[0]), expected);
    device.deliver().await;
    // Here the change waits, and the list knows it already. The other one still has the password.
    device.server.state().offline = true;
    device
        .accept(change_password(&device, "shop", "Shop", "new"))
        .await;
    let paula = &device.former_members()[0];
    assert_eq!(left(paula), [("bank", None), ("mail", Some("shop"))]);
    assert_eq!(paula.handled, 1);
    device.server.state().offline = false;
    device.settle().await;

    let device = device.crash_and_restart().await;
    device.unlock().await;
    device.settle().await;
    let paula = &device.former_members()[0];
    assert_eq!(left(paula), [("bank", None), ("mail", Some("shop"))]);
    // Everybody who manages the Vault finds the same.
    let other = TestRuntime::start(&device.server).await;
    assert_eq!(other.former_members(), device.former_members());

    let mail = change_password(&device, "mail", "Mail", "newer");
    device.accept(mail).await;
    device.request(handled("bank", true)).await.unwrap();
    device.settle().await;
    let paula = &device.former_members()[0];
    assert_eq!((left(paula), paula.handled), (vec![], 3));
}

#[tokio::test]
async fn what_is_ticked_off_stays_so_on_this_device_until_somebody_else_leaves() {
    let device = device().await;
    device.server.slip_in(TEAM, "max");
    device.server.remove_member(TEAM, "paula");
    device.settle().await;
    let sent = device.server.state().received.len();
    device.request(handled("bank", true)).await.unwrap();
    device.request(handled("shop", true)).await.unwrap();
    device.request(handled("shop", false)).await.unwrap();
    let is_change = |request: &Received| request.method != "GET";
    assert!(!device.server.state().received[sent..].iter().any(is_change));
    let expected = [("mail", Some("shop")), ("shop", None)];
    assert_eq!(left(&device.former_members()[0]), expected);

    device.lock().await;
    assert!(device.former_members().is_empty());
    device.unlock().await;
    assert_eq!(left(&device.former_members()[0]), expected);

    device.advance(MINUTE).await;
    device.server.remove_member(TEAM, "max");
    device.advance(MINUTE).await;
    let people = device.former_members();
    let names: Vec<_> = people.iter().map(|person| person.name.as_str()).collect();
    assert_eq!(names, ["MAX", "PAULA"]);
    assert_eq!(left(&people[0]).len(), 3);
    assert_eq!(left(&people[1]), expected);
    let other = TestRuntime::start(&device.server).await;
    assert_eq!(left(&other.former_members()[1]).len(), 3);
}

#[tokio::test]
async fn hiding_somebody_ends_the_note_in_every_vault() {
    let device = device().await;
    device.server.slip_in(OWN, "paula");
    for vault_id in [TEAM, OWN] {
        device.server.remove_member(vault_id, "paula");
    }
    device.settle().await;
    assert_eq!(device.former_members()[0].vaults.len(), 2);
    assert_eq!(left(&device.former_members()[0]).len(), 4);

    device.server.state().offline = true;
    let refused = device.request(hide("paula")).await.unwrap_err();
    assert_eq!(refused.code, RuntimeErrorCode::ConnectionRequired);
    assert_eq!(device.former_members().len(), 1);
    device.server.state().offline = false;
    device.request(hide("paula")).await.unwrap();
    assert!(device.former_members().is_empty());
}

/// The Device that changes the password dates it to tomorrow, and Paula has seen it today.
#[tokio::test]
async fn a_clock_that_is_ahead_does_not_hide_a_password_that_somebody_saw() {
    const DAY: u64 = 24 * 60 * MINUTE;
    let device = device().await;
    device.server.state().session_ms = 30 * DAY;
    // Another time on the clock locks the Account.
    device.set_clock_ahead(DAY);
    device.enter_password(PASSWORD).await.unwrap();
    device
        .accept(change_password(&device, "bank", "Bank", "gold"))
        .await;
    device.deliver().await;
    device.set_clock_back(DAY);
    device.enter_password(PASSWORD).await.unwrap();
    device.advance(MINUTE).await;
    device.server.remove_member(TEAM, "paula");
    device.wait_a_while().await;
    let banks = |device: &TestRuntime| {
        let people = device.former_members();
        left(&people[0])
            .iter()
            .filter(|(id, _)| *id == "bank")
            .count()
    };
    assert_eq!(banks(&device), 1);

    // Another change of the Login says nothing about its password.
    device.advance(MINUTE).await;
    device
        .accept(change_password(&device, "bank", "The bank", "gold"))
        .await;
    device.deliver().await;
    assert_eq!(banks(&device), 1);
    device
        .accept(change_password(&device, "bank", "The bank", "silver"))
        .await;
    device.deliver().await;
    assert_eq!(banks(&device), 0);
}

#[tokio::test]
async fn a_hidden_vault_takes_its_former_members_along() {
    let device = device().await;
    device.server.remove_member(TEAM, "paula");
    device.settle().await;
    assert_eq!(device.former_members().len(), 1);
    device.server.hide_vaults(&[TEAM]);
    device.settle().await;
    assert!(device.former_members().is_empty());
    assert!(!device.disk.stored().await.contains("PAULA"));
}
