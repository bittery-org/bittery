//! Two people changed the same Item, and the second one says which version counts.
use super::passkeys::NewPasskey;
use super::passkeys_tests::create_passkey;
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::{
    protocol::{OwnVersion, PasskeyPlace, PublicItemDraft, VersionToKeep},
    ItemDraft,
};
use serde_json::{json, Value};

const HOME: &str = "vault-home";

fn mail(password: &str) -> ItemDraft {
    let ItemDraft::Login(mut data) = login("Mail") else {
        unreachable!("a Login")
    };
    data.password = Some(password.into());
    ItemDraft::Login(data)
}

async fn device() -> TestRuntime {
    let server = TestServer::new();
    server.add_vault(HOME, Holds::AsOwner);
    server.add_item(HOME, "mail", &mail("first"));
    TestRuntime::start(&server).await
}

fn password(data: &PublicItemDraft) -> &str {
    match data {
        PublicItemDraft::Login(login) => login.password.as_deref().unwrap(),
        _ => panic!("a Login"),
    }
}

fn question(device: &TestRuntime) -> Option<OwnVersion> {
    device.item("mail").unwrap().own_version
}

/// The answer of somebody who sees the question as it is now.
fn choose(device: &TestRuntime, keep: VersionToKeep) -> RuntimeRequest {
    let shown = device.item("mail").unwrap();
    RuntimeRequest::ChooseVersion {
        account_id: account(),
        operation_id: shown.own_version.unwrap().operation_id,
        keep,
        guard: shown.edit_guard.unwrap(),
    }
}

/// What this person wrote offline, while somebody else was faster.
async fn change_at_once(device: &TestRuntime, own: ItemDraft, theirs: &ItemDraft) {
    device.server.state().offline = true;
    device.accept(device.edit_to("mail", own)).await;
    device.server.edit_item("mail", theirs);
    device.server.state().offline = false;
    device.wait_a_while().await;
}

fn stored(device: &TestRuntime) -> Value {
    serde_json::from_str(&device.server.contents()["mail"]).unwrap()
}

/// The password that counts, and the ones before.
fn passwords(device: &TestRuntime) -> (String, Vec<String>) {
    let content = stored(device);
    let text = |value: &Value| value["password"].as_str().unwrap().to_owned();
    let history = content["passwordHistory"].as_array().into_iter().flatten();
    (text(&content), history.map(text).collect())
}

#[tokio::test]
async fn one_password_changed_on_two_clients_ends_as_the_one_that_was_chosen() {
    for (keep, chosen, other) in [
        (VersionToKeep::Own, "mine", "theirs"),
        (VersionToKeep::Theirs, "theirs", "mine"),
    ] {
        let device = device().await;
        let second = TestRuntime::start(&device.server).await;
        device.server.state().offline = true;
        device.accept(device.edit_to("mail", mail("mine"))).await;
        device.settle().await;
        device.server.state().offline = false;
        second.accept(second.edit_to("mail", mail("theirs"))).await;
        second.deliver().await;
        device.wait_a_while().await;

        let device = device.crash_and_restart().await;
        assert!(device.item("mail").is_none());
        device.unlock().await;
        let shown = device.item("mail").unwrap();
        assert_eq!(password(&shown.data), "theirs");
        assert_eq!(device.items().len(), 1);
        let own = shown.own_version.unwrap();
        assert_eq!(
            (password(&own.data), &own.differs[..]),
            ("mine", &["password".to_owned()][..])
        );
        assert!(device.unsaved()[0].is_question);

        device.request(choose(&device, keep)).await.unwrap();
        assert_eq!(question(&device), None);
        assert!(device.unsaved().is_empty());
        device.deliver().await;
        second.wait_a_while().await;

        for client in [&device, &second] {
            assert_eq!(password(&client.item("mail").unwrap().data), chosen);
        }
        let before = vec![other.to_owned(), "first".to_owned()];
        assert_eq!(passwords(&device), (chosen.to_owned(), before));
    }
}

/// After somebody signed in to a website with another password, and said that it counts.
fn password_from_a_website(password: &str) -> RuntimeRequest {
    RuntimeRequest::SetLoginPassword {
        account_id: account(),
        item_id: "mail".into(),
        password: serde_json::from_value(password.into()).unwrap(),
    }
}

#[tokio::test]
async fn a_password_from_a_website_keeps_the_ones_before() {
    let device = device().await;
    // The second time nothing is different any more.
    for _ in 0..2 {
        device.accept(password_from_a_website("second")).await;
        device.deliver().await;
        let expected = ("second".to_owned(), vec!["first".to_owned()]);
        assert_eq!(passwords(&device), expected);
    }

    device.server.state().offline = true;
    device.accept(password_from_a_website("mine")).await;
    device.server.edit_item("mail", &mail("theirs"));
    device.server.state().offline = false;
    device.wait_a_while().await;
    let own = question(&device).unwrap();
    assert_eq!(password(&own.data), "mine");
    let answer = choose(&device, VersionToKeep::Own);
    device.request(answer).await.unwrap();
    device.deliver().await;
    let before = ["theirs", "second", "first"].map(str::to_owned);
    assert_eq!(passwords(&device), ("mine".to_owned(), before.to_vec()));
}

#[tokio::test]
async fn two_equal_changes_ask_nothing() {
    let device = device().await;
    change_at_once(&device, mail("same"), &mail("same")).await;
    assert_eq!(question(&device), None);
    assert!(device.unsaved().is_empty());
    assert_eq!(device.status().unsaved_changes, 0);

    // The same with a form that was open meanwhile.
    let form = device.edit_to("mail", mail("next"));
    device.server.edit_item("mail", &mail("next"));
    device.wait_a_while().await;
    device.accept(form).await;
    device.deliver().await;
    assert!(device.unsaved().is_empty());
    assert_eq!(passwords(&device).0, "next");

    // The difference is gone, because somebody else wrote the same by now.
    change_at_once(&device, mail("mine"), &mail("theirs")).await;
    assert!(question(&device).is_some());
    device.server.edit_item("mail", &mail("mine"));
    device.wait_a_while().await;
    assert_eq!(question(&device), None);
    assert!(device.unsaved().is_empty());
}

#[tokio::test]
async fn a_question_comes_back_when_the_item_changes_again() {
    let device = device().await;
    change_at_once(&device, mail("mine"), &mail("theirs")).await;
    let answer = choose(&device, VersionToKeep::Own);
    let ItemDraft::Login(mut login) = mail("newer") else {
        unreachable!("a Login")
    };
    login.username = Some("somebody".into());
    device.server.edit_item("mail", &ItemDraft::Login(login));
    device.wait_a_while().await;

    let too_late = device.request(answer).await.unwrap();
    let RuntimeResponse::ItemEditNotSaved { .. } = too_late else {
        panic!("nobody has read this question: {too_late:?}")
    };
    let own = question(&device).unwrap();
    assert_eq!(own.differs, ["password", "username"]);
    device
        .request(choose(&device, VersionToKeep::Own))
        .await
        .unwrap();
    device.deliver().await;
    assert_eq!(passwords(&device).0, "mine");
    assert_eq!(passwords(&device).1[0], "newer");
}

/// Then the change can be saved as a new Item or let go, as an entry of its own.
#[tokio::test]
async fn without_the_item_or_the_right_there_is_no_question() {
    for lose in ["right", "item"] {
        let device = device().await;
        change_at_once(&device, mail("mine"), &mail("theirs")).await;
        assert!(question(&device).is_some());
        device.server.change(|state| match lose {
            "right" => {
                state.vaults[0].role = "read-only";
                state.event("vault_updated", "vault", HOME, Some(HOME));
            }
            _ => {
                state.items[0].deleted_at = Some(CREATED_AT.into());
                state.event("item_deleted", "item", "mail", Some(HOME));
            }
        });
        device.wait_a_while().await;

        assert_eq!(question(&device), None, "{lose}");
        assert!(!device.unsaved()[0].is_question, "{lose}");
        let entries = device.items().into_iter();
        let entries: Vec<_> = entries.filter(|item| item.unsaved.is_some()).collect();
        assert_eq!(password(&entries[0].data), "mine", "{lose}");
    }
}

/// A website knows the passkey already, so it must be in the Item whatever the answer is.
#[tokio::test]
async fn no_answer_loses_a_passkey() {
    let create = || NewPasskey {
        origin: "https://mail.example".into(),
        rp_id: None,
        rp_name: "Mail".into(),
        user_id: "dXNlci03".into(),
        user_name: "mira".into(),
        user_display_name: "Mira".into(),
        challenge: "Zmlyc3Q".into(),
        excluded: Vec::new(),
        place: PasskeyPlace::Login {
            item_id: "mail".into(),
        },
    };
    let passkeys = |device: &TestRuntime| stored(device)["passkeys"].as_array().map(Vec::len);
    // Somebody else changed the password, or something that is no part of the content.
    for theirs in ["theirs", "first"] {
        let device = device().await;
        device.server.state().offline = true;
        create_passkey(&device, create()).await;
        device.server.edit_item("mail", &mail(theirs));
        device.server.state().offline = false;
        device.deliver().await;
        if theirs != "first" {
            device
                .request(choose(&device, VersionToKeep::Theirs))
                .await
                .unwrap();
        }
        device.deliver().await;
        assert_eq!(question(&device), None);
        assert!(device.unsaved().is_empty());
        assert_eq!(stored(&device)["password"], json!(theirs));
        assert_eq!(passkeys(&device), Some(1));
    }
}

/// No list shows the key of the codes, so a form does not mention it. It stays, and the question names it
/// only when the two keys are different.
#[tokio::test]
async fn the_key_of_the_codes_survives_a_question_that_does_not_show_it() {
    let with_key = |password: &str, key: Option<&str>| {
        let ItemDraft::Login(mut data) = mail(password) else {
            unreachable!("a Login")
        };
        data.totp_secret = key.map(str::to_owned);
        ItemDraft::Login(data)
    };
    let device = device().await;
    device
        .server
        .edit_item("mail", &with_key("first", Some("KEYONE")));
    device.settle().await;
    let guard = device.item("mail").unwrap().edit_guard.unwrap();
    device
        .server
        .edit_item("mail", &with_key("theirs", Some("KEYONE")));
    device.settle().await;
    // The form was open the whole time.
    let late = RuntimeRequest::UpdateItem {
        account_id: account(),
        item_id: "mail".into(),
        guard,
        draft: with_key("mine", None),
        removed_passkeys: Vec::new(),
        target_vault_id: None,
    };
    device.request(late).await.unwrap();
    let own = question(&device).unwrap();
    assert_eq!(own.differs, ["password"]);
    assert!(own.has_totp);
    assert!(!serde_json::to_string(&own).unwrap().contains("KEYONE"));

    device
        .request(choose(&device, VersionToKeep::Own))
        .await
        .unwrap();
    device.wait_a_while().await;
    assert_eq!(stored(&device)["totpSecret"], "KEYONE");
    assert_eq!(passwords(&device).0, "mine");

    change_at_once(
        &device,
        with_key("mine", Some("KEYTWO")),
        &with_key("mine", Some("KEYTHREE")),
    )
    .await;
    assert_eq!(question(&device).unwrap().differs, ["totpSecret"]);
}

/// Whoever may write there can store something that nobody opens. The passkey waits then, and is not sent for ever.
#[tokio::test]
async fn a_passkey_beside_a_version_that_nobody_can_open_is_a_question() {
    let create = NewPasskey {
        origin: "https://mail.example".into(),
        rp_id: None,
        rp_name: "Mail".into(),
        user_id: "dXNlci03".into(),
        user_name: "mira".into(),
        user_display_name: "Mira".into(),
        challenge: "Zmlyc3Q".into(),
        excluded: Vec::new(),
        place: PasskeyPlace::Login {
            item_id: "mail".into(),
        },
    };
    let device = device().await;
    device.server.state().offline = true;
    create_passkey(&device, create).await;
    device.server.edit_item("mail", &mail("theirs"));
    device
        .server
        .change(|state| state.items[0].encryption_iv = "AAAAAAAAAAAAAAAA".into());
    let before = device.server.state().received.len();
    device.server.state().offline = false;
    // Ends what would go on for ever.
    let server = device.server.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(2));
        server.state().offline = true;
    });
    device.advance(1_000).await;

    let sent = device.server.state().received.len() - before;
    assert!(sent < 30, "{sent}");
    assert_eq!(device.unsaved().len(), 1);
}
