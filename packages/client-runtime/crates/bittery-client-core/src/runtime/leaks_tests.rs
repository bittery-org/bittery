//! What a check for data leaks sends, and what it says.
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::{protocol::LeakCheck, ItemDraft};
use sha1::{Digest, Sha1};

const HOME: &str = "vault-home";
const WORK: &str = "vault-work";
const HOUR: u64 = 3_600_000;

fn with_password(title: &str, password: &str) -> ItemDraft {
    let ItemDraft::Login(mut data) = login(title) else {
        unreachable!("a Login")
    };
    data.password = Some(password.into());
    ItemDraft::Login(data)
}

fn sha1(password: &str) -> String {
    hex::encode_upper(Sha1::digest(password.as_bytes()))
}

/// The bank and the shop have one password, which is in a leak. The wiki has another one.
async fn device() -> TestRuntime {
    let server = TestServer::new();
    server.add_vault(HOME, Holds::AsOwner);
    server.add_vault(WORK, Holds::AsOwner);
    server.add_item(HOME, "bank", &with_password("Bank", "password"));
    server.add_item(WORK, "shop", &with_password("Shop", "password"));
    server.add_item(WORK, "wiki", &with_password("Wiki", "never leaked"));
    // The service fills its answers up with passwords that it has never seen.
    server.state().leaks = vec![(sha1("password"), 52), (sha1("never leaked"), 0)];
    TestRuntime::start(&server).await
}

fn set(is_on: bool) -> RuntimeRequest {
    RuntimeRequest::SetLeakCheck {
        account_id: account(),
        is_on,
    }
}

/// Long enough for everything that is due.
async fn check(device: &TestRuntime) {
    device.use_the_page().await;
    for _ in 0..20 {
        device.advance(5_000).await;
    }
}

/// Leaked, and not checked yet.
fn found(check: &LeakCheck) -> [Vec<&str>; 2] {
    [&check.leaked, &check.unchecked].map(|ids| ids.iter().map(String::as_str).collect())
}

#[tokio::test]
async fn only_five_characters_leave_and_only_after_the_person_agreed() {
    let device = device().await;
    check(&device).await;
    assert!(device.server.state().asked_about_leaks.is_empty());
    assert_eq!(device.leak_check(), LeakCheck::default());

    device.request(set(true)).await.unwrap();
    assert_eq!(
        found(&device.leak_check()),
        [vec![], vec!["bank", "shop", "wiki"]]
    );
    check(&device).await;

    let checked = device.leak_check();
    assert_eq!(found(&checked), [vec!["bank", "shop"], vec![]]);
    assert!(checked.checked_at.is_some());
    // One request for both Items with the same password.
    let mut asked = device.server.state().asked_about_leaks.clone();
    asked.sort_by(|left, right| left.path.cmp(&right.path));
    let mut paths = ["password", "never leaked"].map(|it| format!("/range/{}", &sha1(it)[..5]));
    paths.sort();
    let sent: Vec<_> = asked.iter().map(|request| request.path.clone()).collect();
    assert_eq!(sent, paths);
    for request in asked {
        assert_eq!(
            (request.method.as_str(), request.query.as_str()),
            ("GET", "")
        );
        assert!(request.body.is_empty());
        let header = ("Add-Padding".to_owned(), "true".to_owned());
        assert_eq!(request.headers, [header]);
    }
    // The Server of the Account hears nothing of it.
    let state = device.server.state();
    assert!(!state.received.iter().any(|it| it.path.contains("range")));
}

/// A leak has the bytes that somebody typed. Only the master password has one spelling.
#[tokio::test]
async fn a_password_is_looked_for_exactly_as_it_was_typed() {
    let spellings = ["Gr\u{fc}\u{df}e", "Gru\u{308}\u{df}e"];
    let server = TestServer::new();
    server.add_vault(HOME, Holds::AsOwner);
    for (item_id, password) in ["one", "two"].into_iter().zip(spellings) {
        server.add_item(HOME, item_id, &with_password(item_id, password));
    }
    server.state().leaks = vec![(sha1(spellings[1]), 3)];
    let device = TestRuntime::start(&server).await;
    device.request(set(true)).await.unwrap();
    check(&device).await;
    assert_eq!(found(&device.leak_check()), [vec!["two"], vec![]]);
    assert_eq!(device.server.state().asked_about_leaks.len(), 2);
}

#[tokio::test]
async fn an_answer_counts_for_a_month_and_for_one_password() {
    let device = device().await;
    device.request(set(true)).await.unwrap();
    check(&device).await;
    let asked = || device.server.state().asked_about_leaks.len();
    assert_eq!(asked(), 2);

    device
        .accept(device.edit_to("bank", with_password("Bank", "new")))
        .await;
    assert_eq!(found(&device.leak_check()), [vec!["shop"], vec!["bank"]]);
    check(&device).await;
    assert_eq!(found(&device.leak_check()), [vec!["shop"], vec![]]);
    assert_eq!(asked(), 3);

    let device = device.crash_and_restart().await;
    assert_eq!(device.leak_check(), LeakCheck::default());
    device.unlock().await;
    let asked = || device.server.state().asked_about_leaks.len();
    check(&device).await;
    assert_eq!(found(&device.leak_check()), [vec!["shop"], vec![]]);
    assert_eq!(asked(), 3);
    let stored = device.disk.stored().await;
    assert!(!stored.contains(&sha1("password")[..5]) && !stored.contains("isLeaked"));

    device.sleep(31 * 24 * HOUR);
    device.settle().await;
    device.sign_in_again().await;
    device.unlock().await;
    check(&device).await;
    assert_eq!(asked(), 6);
}

#[tokio::test]
async fn a_check_that_failed_never_says_that_there_is_no_leak() {
    let device = device().await;
    let portal = portal(200);
    for answer in [Some(portal), Some(problem(503, "UNAVAILABLE")), None] {
        device.server.state().leak_service = Some(answer);
        device.request(set(true)).await.unwrap();
        check(&device).await;
        let unknown = device.leak_check();
        assert_eq!(found(&unknown), [vec![], vec!["bank", "shop", "wiki"]]);
        assert_eq!(unknown.checked_at, None);
        device.request(set(false)).await.unwrap();
    }
    // It tries again by itself.
    device.request(set(true)).await.unwrap();
    device.server.state().leak_service = None;
    device.use_the_page().await;
    device.advance(5 * 60_000).await;
    check(&device).await;
    assert_eq!(found(&device.leak_check()), [vec!["bank", "shop"], vec![]]);
}

#[tokio::test]
async fn nothing_is_left_after_turning_it_off_or_of_a_hidden_vault() {
    let device = device().await;
    device.request(set(true)).await.unwrap();
    check(&device).await;
    device.server.hide_vaults(&[WORK]);
    device.settle().await;
    assert_eq!(found(&device.leak_check()), [vec!["bank"], vec![]]);
    assert_eq!(device.disk.stored().await.matches("deviceNotes").count(), 1);

    device.request(set(false)).await.unwrap();
    assert_eq!(device.leak_check(), LeakCheck::default());
    assert!(!device.disk.stored().await.contains("deviceNotes"));
    let asked = device.server.state().asked_about_leaks.len();
    check(&device).await;
    assert_eq!(device.server.state().asked_about_leaks.len(), asked);
}
