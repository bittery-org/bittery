//! A password that was made, set on a website and never saved.
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::ItemDraft;

const DAY: u64 = 24 * 3_600_000;

fn note(password: &str, address: Option<&str>) -> RuntimeRequest {
    RuntimeRequest::NoteMadePassword {
        account_id: account(),
        password: password.into(),
        address: address.map(Into::into),
        waits_for: None,
    }
}

/// Somebody copies the new password for this Item and goes to the website.
fn take_along(item_id: &str, password: &str) -> RuntimeRequest {
    RuntimeRequest::NoteMadePassword {
        account_id: account(),
        password: password.into(),
        address: None,
        waits_for: Some(item_id.into()),
    }
}

/// The passwords that wait, with their Items.
async fn waiting(device: &TestRuntime) -> Vec<(String, String)> {
    let account_id = account();
    let request = RuntimeRequest::ReadMadePasswords { account_id };
    let answer = device.request(request).await.unwrap();
    let RuntimeResponse::MadePasswords { passwords } = answer else {
        panic!("expected passwords")
    };
    let waiting = passwords.into_iter().filter_map(|made| {
        let item_id = made.waits_for?;
        Some((item_id, made.password.to_string()))
    });
    waiting.collect()
}

async fn with_items() -> TestRuntime {
    let server = TestServer::new();
    server.add_vault("vault-1", Holds::AsOwner);
    for item_id in ["bank", "mail"] {
        server.add_item("vault-1", item_id, &login(item_id));
    }
    TestRuntime::start(&server).await
}

async fn made(device: &TestRuntime) -> Result<Vec<(String, Option<String>)>, RuntimeError> {
    let account_id = account();
    let request = RuntimeRequest::ReadMadePasswords { account_id };
    let RuntimeResponse::MadePasswords { passwords } = device.request(request).await? else {
        panic!("expected passwords")
    };
    let passwords = passwords.into_iter();
    Ok(passwords
        .map(|made| (made.password.to_string(), made.website))
        .collect())
}

#[tokio::test]
async fn a_made_password_is_there_again_after_a_lock_and_a_new_start() {
    let device = TestRuntime::start(&TestServer::new()).await;
    let page = "https://shop.example/join?token=never-kept";
    device
        .request(note("Zzz-Made-Marker", Some(page)))
        .await
        .unwrap();
    let expected = [(
        "Zzz-Made-Marker".into(),
        Some("https://shop.example".into()),
    )];
    assert_eq!(made(&device).await.unwrap(), expected);
    let stored = device.everything_stored().await;
    assert!(!stored.contains("Zzz-Made-Marker") && !stored.contains("shop.example"));

    device.lock().await;
    let refused = made(&device).await.unwrap_err();
    assert_eq!(refused.code, RuntimeErrorCode::AuthenticationRequired);
    let device = device.crash_and_restart().await;
    device.unlock().await;
    assert_eq!(made(&device).await.unwrap(), expected);
}

#[tokio::test]
async fn the_last_twenty_stay_for_thirty_days() {
    let device = TestRuntime::start(&TestServer::new()).await;
    for number in 0..25 {
        let password = format!("made-{number}");
        device.request(note(&password, None)).await.unwrap();
    }
    // Copied once more: it moves to the front and is there once.
    device.request(note("made-10", None)).await.unwrap();
    let passwords = made(&device).await.unwrap();
    assert_eq!(passwords.len(), 20);
    assert_eq!(passwords[0].0, "made-10");
    assert_eq!(passwords[1].0, "made-24");
    assert_eq!(passwords[19].0, "made-5");

    device.sleep(29 * DAY);
    device.unlock().await;
    device.request(note("made-late", None)).await.unwrap();
    assert_eq!(made(&device).await.unwrap().len(), 20);
    device.sleep(DAY);
    device.unlock().await;
    let left = made(&device).await.unwrap();
    assert_eq!(left, [("made-late".into(), None)]);
}

#[tokio::test]
async fn a_website_that_is_known_is_not_forgotten() {
    let device = TestRuntime::start(&TestServer::new()).await;
    let page = Some("https://shop.example/");
    device.request(note("made-1", page)).await.unwrap();
    device.request(note("made-1", None)).await.unwrap();
    let expected = [("made-1".into(), Some("https://shop.example".into()))];
    assert_eq!(made(&device).await.unwrap(), expected);
}

/// In a form it stands as somebody wrote it.
#[tokio::test]
async fn a_website_needs_no_https_in_front() {
    let device = TestRuntime::start(&TestServer::new()).await;
    for (password, address) in [
        ("made-1", "shop.example/login?user=mira"),
        ("made-2", "im Keller links"),
        ("made-3", ""),
    ] {
        device.request(note(password, Some(address))).await.unwrap();
    }
    let expected = [
        ("made-3".into(), None),
        ("made-2".into(), None),
        ("made-1".into(), Some("https://shop.example".into())),
    ];
    assert_eq!(made(&device).await.unwrap(), expected);
}

#[tokio::test]
async fn nothing_is_left_after_the_sign_out() {
    let device = TestRuntime::start(&TestServer::new()).await;
    device.request(note("made-1", None)).await.unwrap();
    let account_id = account();
    device
        .request(RuntimeRequest::SignOut { account_id })
        .await
        .unwrap();
    device.request(full_sign_in(PASSWORD)).await.unwrap();
    assert!(made(&device).await.unwrap().is_empty());
}

#[tokio::test]
async fn what_is_no_password_is_not_kept() {
    let device = TestRuntime::start(&TestServer::new()).await;
    for wrong in [String::new(), "x".repeat(1_001)] {
        device.request(note(&wrong, None)).await.unwrap_err();
    }
    assert!(made(&device).await.unwrap().is_empty());
}

#[tokio::test]
async fn a_password_that_was_taken_along_waits_through_a_lock_until_the_item_has_it() {
    let device = with_items().await;
    device.request(take_along("bank", "made-1")).await.unwrap();
    device.request(take_along("mail", "made-2")).await.unwrap();
    // Another try for the same Item takes the place of the first, which is still in the list.
    device.request(take_along("bank", "made-3")).await.unwrap();
    device.lock().await;
    device.unlock().await;
    device.settle().await;
    let bank = ("bank".to_owned(), "made-3".to_owned());
    let mail = ("mail".to_owned(), "made-2".to_owned());
    assert_eq!(waiting(&device).await, [bank, mail.clone()]);

    let ItemDraft::Login(mut data) = login("bank") else {
        unreachable!("this is a Login")
    };
    data.password = Some("made-3".into());
    let saved = device.edit_to("bank", ItemDraft::Login(data));
    device.accept(saved).await;
    device.settle().await;
    assert_eq!(waiting(&device).await, [mail]);
    assert_eq!(made(&device).await.unwrap().len(), 3);
}

#[tokio::test]
async fn what_waits_is_not_pushed_out_by_twenty_others() {
    let device = with_items().await;
    device
        .request(take_along("bank", "made-bank"))
        .await
        .unwrap();
    for number in 0..25 {
        let password = format!("made-{number}");
        device.request(note(&password, None)).await.unwrap();
    }
    assert_eq!(waiting(&device).await.len(), 1);
    assert_eq!(made(&device).await.unwrap().len(), 21);
}

#[tokio::test]
async fn nothing_waits_after_somebody_said_forget_it() {
    let device = with_items().await;
    device.request(take_along("bank", "made-1")).await.unwrap();
    device.request(note("made-1", None)).await.unwrap();
    assert!(waiting(&device).await.is_empty());
    assert_eq!(made(&device).await.unwrap().len(), 1);

    device
        .request(take_along("nowhere", "made-2"))
        .await
        .unwrap();
    assert!(waiting(&device).await.is_empty());
}

/// A journey takes everything away that may be about a Vault that stays at home.
#[tokio::test]
async fn nothing_from_before_a_journey_comes_along() {
    let device = with_items().await;
    device.server.add_vault("vault-2", Holds::AsOwner);
    device.server.hint();
    device.settle().await;
    device.request(note("made-1", None)).await.unwrap();
    device.request(take_along("bank", "made-2")).await.unwrap();
    let quiet = RuntimeRequest::SetQuietWebsite {
        account_id: account(),
        address: "https://shop.example".into(),
        is_quiet: true,
    };
    device.request(quiet).await.unwrap();
    let shown = RuntimeRequest::NoteShownForm {
        account_id: account(),
        address: "https://shop.example".into(),
        form: crate::protocol::ShownForm {
            form: "two fields".into(),
            user_name: Some(0),
            password: Some(1),
        },
    };
    device.request(shown).await.unwrap();
    let own = RuntimeRequest::SetServerSignIn {
        account_id: account(),
        address: "https://shop.example".into(),
        item_id: Some("bank".into()),
    };
    device.request(own).await.unwrap();

    device.server.hide_vaults(&["vault-2"]);
    device.settle().await;
    assert!(made(&device).await.unwrap().is_empty());
    let state = device.runtime.require_snapshot(&account()).unwrap();
    assert!(state.made_passwords.is_none(), "not even sealed");
    assert!(state.quiet_websites.is_none(), "it names websites as well");
    assert!(state.shown_forms.is_none(), "so does this");
    assert!(state.server_sign_ins.is_none(), "so does this");

    // What is made on the way stays, also after the next unlock.
    device.request(note("made-3", None)).await.unwrap();
    device.lock().await;
    device.unlock().await;
    device.settle().await;
    assert_eq!(made(&device).await.unwrap().len(), 1);

    // Another Vault has to go as well.
    device.server.hide_vaults(&["vault-1", "vault-2"]);
    device.settle().await;
    assert!(made(&device).await.unwrap().is_empty());
}
