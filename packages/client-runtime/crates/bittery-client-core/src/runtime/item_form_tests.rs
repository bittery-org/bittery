//! What becomes of a form that somebody saves. The cases are the ones of the Web.
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::protocol::{ItemDraftField, ItemSuggestions, PublicItemDraft, TotpSetup, WrittenLine};
use crate::{ItemDraft, TotpAlgorithm, TotpDigits};
use serde_json::{json, Value};

const HOME: &str = "vault-home";
const KEY: &str = "JBSWY3DPEHPK3PXP";

fn draft(category: &str, data: Value) -> ItemDraft {
    serde_json::from_value(json!({ "category": category, "data": data })).unwrap()
}

async fn device(items: &[(&str, ItemDraft)]) -> TestRuntime {
    let server = TestServer::new();
    server.add_vault(HOME, Holds::AsOwner);
    for (item_id, content) in items {
        server.add_item(HOME, item_id, content);
    }
    TestRuntime::start(&server).await
}

fn new_item(category: &str, data: Value) -> RuntimeRequest {
    RuntimeRequest::CreateItem {
        account_id: account(),
        vault_id: HOME.into(),
        draft: draft(category, data),
    }
}

/// What the Item says, without what every list hides.
fn content(device: &TestRuntime, item_id: &str) -> Value {
    let item = device.item(item_id).expect("the Item is in the list");
    serde_json::to_value(item.data).unwrap()["data"].take()
}

async fn created(device: &TestRuntime, category: &str, data: Value) -> Value {
    let item = device.accept(new_item(category, data)).await;
    content(device, &item.item_ids[0])
}

async fn refused(device: &TestRuntime, request: RuntimeRequest) -> ItemDraftField {
    match device.request(request).await {
        Ok(RuntimeResponse::ItemDraftRefused { field }) => field,
        other => panic!("expected a line, got {other:?}"),
    }
}

#[tokio::test]
async fn an_imported_card_with_gaps_can_get_another_name_and_nothing_is_made_up() {
    let imported = json!({
        "title": "Imported card",
        "cardNumber": "4111 1111 1111 1112",
        "expiryDate": "sometime",
        "billingAddress": "",
    });
    let device = device(&[("card", draft("credit-card", imported.clone()))]).await;
    let mut edited = imported.clone();
    edited["title"] = json!("Edited");
    // The form shows the number in other groups, and has a line that nobody filled in.
    let mut form = edited.clone();
    form["cardNumber"] = json!("41111111 11111112");
    form["notes"] = json!("");
    device
        .accept(device.edit_to("card", draft("credit-card", form)))
        .await;
    assert_eq!(content(&device, "card"), edited);
    device.settle().await;
    // Whoever writes a number themselves has to write one that can be right.
    edited["cardNumber"] = json!("4111 1111 1111 1113");
    let wrong = device.edit_to("card", draft("credit-card", edited));
    assert_eq!(refused(&device, wrong).await, ItemDraftField::CardNumber);
    assert!(!device.has_pending_work());
}

#[tokio::test]
async fn a_new_card_needs_a_number_and_a_date_that_can_be_right() {
    let device = device(&[]).await;
    let card = |number: &str, date: &str| {
        let data = json!({ "title": "Visa", "cardNumber": number, "expiryDate": date });
        new_item("credit-card", data)
    };
    let good = "4242 4242 4242 4242";
    for (number, date, field) in [
        ("", "", ItemDraftField::CardNumber),
        ("4242 4242 4242 4243", "08 / 29", ItemDraftField::CardNumber),
        ("4242 4242", "08 / 29", ItemDraftField::CardNumber),
        (good, "", ItemDraftField::ExpiryDate),
        (good, "13 / 29", ItemDraftField::ExpiryDate),
        (good, "08 / 2", ItemDraftField::ExpiryDate),
    ] {
        assert_eq!(refused(&device, card(number, date)).await, field);
    }
    assert!(device.items().is_empty());
    for date in ["08 / 29", "8/29", "0829", "08/2029"] {
        let item = device.accept(card(good, date)).await;
        let stored = json!({
            "title": "Visa",
            "cardNumber": "4242424242424242",
            "expiryDate": "08/29",
        });
        assert_eq!(content(&device, &item.item_ids[0]), stored);
    }
}

#[tokio::test]
async fn a_line_that_nobody_filled_in_is_none_and_an_emptied_one_stays_empty() {
    let shop = json!({ "title": "Shop", "notes": "Ring twice", "password": "secret" });
    let device = device(&[("shop", draft("login", shop))]).await;
    let form = json!({ "title": " Shop ", "notes": "", "username": "", "password": "secret" });
    device
        .accept(device.edit_to("shop", draft("login", form.clone())))
        .await;
    let now = content(&device, "shop");
    assert_eq!(now["title"], "Shop");
    assert_eq!(now["notes"], "");
    assert_eq!(now.get("username"), None);
    let new = created(&device, "login", form).await;
    assert_eq!(new, json!({ "title": "Shop", "password": "secret" }));
    let nameless = new_item("login", json!({ "title": "  " }));
    assert_eq!(refused(&device, nameless).await, ItemDraftField::Title);
}

/// The earlier passwords belong to the Item. No form decides about them, also not one that comes too late.
#[tokio::test]
async fn an_edit_keeps_the_earlier_passwords_whatever_the_form_says_about_them() {
    let old = |password: &str| json!({ "password": password, "changedAt": "2020-01-01T00:00:00Z" });
    let shop = json!({
        "title": "Shop",
        "password": "third",
        "passwordHistory": [old("second"), old("first")],
    });
    let passwords = |device: &TestRuntime| -> Vec<String> {
        let now = content(device, "shop");
        let history = now["passwordHistory"].as_array().into_iter().flatten();
        let all = std::iter::once(&now).chain(history);
        all.map(|it| it["password"].as_str().unwrap().to_owned())
            .collect()
    };
    let device = device(&[("shop", draft("login", shop))]).await;
    let form = device.edit_to(
        "shop",
        draft("login", json!({ "title": "Shop", "password": "mine" })),
    );

    let renamed = json!({ "title": "Laden", "password": "third" });
    device
        .accept(device.edit_to("shop", draft("login", renamed)))
        .await;
    assert_eq!(passwords(&device), ["third", "second", "first"]);
    let ItemDraft::Login(mut made_up) =
        draft("login", json!({ "title": "Laden", "password": "fourth" }))
    else {
        unreachable!("a Login")
    };
    made_up.password_history = vec![serde_json::from_value(old("made up")).unwrap()];
    device
        .accept(device.edit_to("shop", ItemDraft::Login(made_up)))
        .await;
    let expected = ["fourth", "third", "second", "first"];
    assert_eq!(passwords(&device), expected);
    device.deliver().await;

    device.request(form).await.unwrap();
    let shown = device.item("shop").unwrap();
    let answer = RuntimeRequest::ChooseVersion {
        account_id: account(),
        operation_id: shown.own_version.unwrap().operation_id,
        keep: crate::protocol::VersionToKeep::Own,
        guard: shown.edit_guard.unwrap(),
    };
    device.request(answer).await.unwrap();
    device.deliver().await;
    let expected = ["mine", "fourth", "third", "second", "first"];
    assert_eq!(passwords(&device), expected);
}

#[tokio::test]
async fn an_entry_that_somebody_left_empty_goes_and_an_imported_one_stays() {
    let field = |id: &str, label: &str, value: &str| json!({ "id": id, "label": label, "value": value, "type": "text" });
    let address = |id: &str, city: &str| json!({ "id": id, "street": "", "city": city, "state": "", "zip": "", "country": "" });
    let phone = |id: &str, number: &str| json!({ "id": id, "label": "Mobile", "number": number });
    let person = json!({
        "title": "Lena",
        "customFields": [field("was-empty", "", ""), field("full", "Shoe size", "39")],
    });
    let device = device(&[("lena", draft("identity", person.clone()))]).await;
    let mut form = person;
    let fields = form["customFields"].as_array_mut().unwrap();
    fields.push(field("new", " ", ""));
    fields.push(field("only-value", "", "1234"));
    form["addresses"] = json!([address("a", ""), address("b", "Köln")]);
    form["phoneNumbers"] = json!([phone("a", " "), phone("b", "0221 1")]);
    device
        .accept(device.edit_to("lena", draft("identity", form)))
        .await;
    let now = content(&device, "lena");
    let ids = |list: &str| -> Vec<String> {
        let list = now[list].as_array().unwrap().iter();
        list.map(|entry| entry["id"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(ids("customFields"), ["was-empty", "full", "only-value"]);
    assert_eq!(ids("addresses"), ["b"]);
    assert_eq!(ids("phoneNumbers"), ["b"]);
}

#[tokio::test]
async fn a_website_is_stored_whole_and_stays_as_it_was_if_nobody_changed_it() {
    let shop = json!({
        "title": "Shop",
        "url": "https://shop.example/",
        "urls": ["https://one.example/login"],
    });
    let device = device(&[("shop", draft("login", shop.clone()))]).await;
    // The form shows the short one.
    let mut form = shop;
    form["title"] = json!("Laden");
    form["url"] = json!("shop.example");
    form["urls"] = json!([
        "https://one.example/login",
        " ",
        "two.example",
        "localhost:3000"
    ]);
    device
        .accept(device.edit_to("shop", draft("login", form.clone())))
        .await;
    let now = content(&device, "shop");
    assert_eq!(now["url"], "https://shop.example/");
    let urls = [
        "https://one.example/login",
        "https://two.example",
        "localhost:3000",
    ];
    assert_eq!(now["urls"], json!(urls));
    form["url"] = json!("new.example");
    device
        .accept(device.edit_to("shop", draft("login", form)))
        .await;
    assert_eq!(content(&device, "shop")["url"], "https://new.example");
}

#[tokio::test]
async fn a_day_of_birth_has_to_be_a_day() {
    let device = device(&[]).await;
    let person = |date: &str| json!({ "title": "Lena", "dateOfBirth": date });
    for date in ["1984-02-30", "14.05.1984", "1984-5-14"] {
        let field = refused(&device, new_item("identity", person(date))).await;
        assert_eq!(field, ItemDraftField::DateOfBirth);
    }
    let stored = created(&device, "identity", person("1984-05-14")).await;
    assert_eq!(stored["dateOfBirth"], "1984-05-14");
    let without = created(&device, "identity", person("")).await;
    assert_eq!(without.get("dateOfBirth"), None);
}

async fn stored_key(device: &TestRuntime, item_id: &str) -> Option<String> {
    let request = RuntimeRequest::ItemTotpKey {
        account_id: account(),
        item_id: item_id.into(),
    };
    match device.request(request).await {
        Ok(RuntimeResponse::ItemTotpKey { key }) => Some(key.as_ref().to_owned()),
        _ => None,
    }
}

#[tokio::test]
async fn the_key_of_the_codes_is_stored_in_one_spelling_and_has_to_be_one() {
    let device = device(&[]).await;
    let code = |key: &str| json!({ "title": "Example", "totpSecret": key });
    for (category, key) in [
        ("authenticator", ""),
        ("authenticator", "not a key!"),
        ("login", "0189"),
    ] {
        let field = refused(&device, new_item(category, code(key))).await;
        assert_eq!(field, ItemDraftField::TotpSecret);
    }
    for category in ["authenticator", "login"] {
        let item = new_item(category, code("jbsw y3dp ehpk 3pxp"));
        let item = device.accept(item).await;
        assert_eq!(stored_key(&device, &item.item_ids[0]).await.unwrap(), KEY);
        // A list never shows the key, so an edit does not name it.
        let mut edit = json!({ "title": "Other" });
        if category == "authenticator" {
            edit["totpSecret"] = json!("");
        }
        device
            .accept(device.edit_to(&item.item_ids[0], draft(category, edit)))
            .await;
        assert_eq!(stored_key(&device, &item.item_ids[0]).await.unwrap(), KEY);
    }
}

#[tokio::test]
async fn taking_the_codes_away_from_a_login_leaves_nothing_of_them_behind() {
    let shop = json!({
        "title": "Shop",
        "totpSecret": KEY,
        "totpIssuer": "Shop",
        "totpAccountName": "lena",
        "totpAlgorithm": "SHA256",
        "totpDigits": 8,
        "totpPeriod": 60,
    });
    let device = device(&[("shop", draft("login", shop.clone()))]).await;
    let mut form = shop;
    form["totpSecret"] = json!("");
    device
        .accept(device.edit_to("shop", draft("login", form)))
        .await;
    assert_eq!(content(&device, "shop"), json!({ "title": "Shop" }));
    assert_eq!(stored_key(&device, "shop").await, None);
}

#[tokio::test]
async fn a_form_that_comes_too_late_is_kept_even_if_a_line_is_wrong() {
    let device = device(&[("mail", login("Mail"))]).await;
    let shown = device.item("mail").unwrap();
    device.server.edit_item("mail", &login("Theirs"));
    device.settle().await;
    let late = RuntimeRequest::UpdateItem {
        account_id: account(),
        item_id: "mail".into(),
        guard: shown.edit_guard.unwrap(),
        draft: draft("login", json!({ "title": "Mine", "totpSecret": "0189" })),
        removed_passkeys: Vec::new(),
        target_vault_id: None,
    };
    let answer = device.request(late).await.unwrap();
    assert!(matches!(answer, RuntimeResponse::ItemEditNotSaved { .. }));
    let own = device.item("mail").unwrap().own_version.unwrap();
    assert!(matches!(&own.data, PublicItemDraft::Login(own) if own.title == "Mine"));
}

#[tokio::test]
async fn a_form_can_be_checked_without_saving_it() {
    let device = device(&[("mail", login("Mail"))]).await;
    let guard = device.item("mail").unwrap().edit_guard.unwrap();
    let check = |key: &str| RuntimeRequest::CheckItemDraft {
        account_id: account(),
        guard: guard.clone(),
        draft: draft("login", json!({ "title": "Mail", "totpSecret": key })),
    };
    assert_eq!(
        refused(&device, check("0189")).await,
        ItemDraftField::TotpSecret
    );
    let answer = device.request(check(KEY)).await.unwrap();
    assert!(matches!(answer, RuntimeResponse::ItemDraftFits));
    assert!(!device.has_pending_work());
    assert_eq!(stored_key(&device, "mail").await, None);
}

/// One Item of each kind with everything in it, partly in a way that nobody could write today.
#[tokio::test]
async fn whoever_changes_only_the_name_finds_everything_else_as_it_was() {
    let field = |label: &str, value: &str, kind: &str| json!({ "id": format!("{label}-{kind}"), "label": label, "value": value, "type": kind });
    let own = json!([
        field("", "", "text"),
        field("Shop", "https://shop.example", "url"),
        field("Key", "one\ntwo\r\nthree", "password"),
    ]);
    let codes = |mut item: Value| {
        item["totpSecret"] = json!(KEY);
        item["totpIssuer"] = json!("Other");
        item["totpAccountName"] = json!("lena");
        item["totpAlgorithm"] = json!("SHA512");
        item["totpDigits"] = json!(8);
        item["totpPeriod"] = json!(90);
        item
    };
    let everything = [
        (
            "login",
            codes(json!({
                "url": "HTTP://Old.example/ ", "urls": ["https://one.example/", "two.example", ""],
                "username": " lena ", "password": "two\nlines", "note": "older",
                "passwordHistory": [{ "password": "before", "changedAt": "2024-01-01" }],
                "passkeys": [{
                    "credentialId": "credential", "rpId": "old.example", "rpName": "Old",
                    "userHandle": "handle", "userName": "user", "userDisplayName": "User",
                    "privateKey": "private", "publicKey": "public", "algorithm": -7, "signCount": 3,
                    "transports": ["internal"], "createdAt": "2026-01-01T00:00:00Z"
                }],
            })),
        ),
        (
            "credit-card",
            codes(json!({
                "cardNumber": "ends in 4242", "expiryDate": "someday", "cvv": "12345",
                "pin": "12345678", "cardholderName": "Lena", "billingAddress": "one\ntwo",
            })),
        ),
        (
            "identity",
            codes(json!({
                "firstName": "Lena", "middleName": "Maria", "lastName": "Brandt", "email": "lena",
                "dateOfBirth": "14.05.1984", "ssn": "1", "passportNumber": "2",
                "driversLicense": "3", "identityCardNumber": "4",
                "phoneNumbers": [{ "id": "p", "label": "Fax", "number": "" }],
                "addresses": [{ "id": "a", "street": "", "city": "", "state": "", "zip": "", "country": "" }],
            })),
        ),
        ("authenticator", codes(json!({ "linkedItemId": "other" }))),
        ("secure-note", json!({ "note": " one\n\ntwo " })),
    ];
    for (category, mut item) in everything {
        item["title"] = json!(" Old ");
        item["notes"] = json!("one\ntwo");
        item["tags"] = json!(["Travel"]);
        item["customFields"] = own.clone();
        let device = device(&[("it", draft(category, item.clone()))]).await;
        device.server.add_file("it");
        device.settle().await;
        let files = device.item("it").unwrap().attachments;
        // What a form gets to see, without what it cannot send.
        let mut form = content(&device, "it");
        form["title"] = json!("New");
        form.as_object_mut().unwrap().remove("passkeys");
        form.as_object_mut().unwrap().remove("passwordHistory");
        if category == "authenticator" {
            form["totpSecret"] = json!("");
        }
        device
            .accept(device.edit_to("it", draft(category, form)))
            .await;
        device.deliver().await;
        let stored: Value = serde_json::from_str(&device.server.contents()["it"]).unwrap();
        item["title"] = json!("New");
        assert_eq!(stored, item, "{category}");
        assert_eq!(files.len(), 1);
        assert_eq!(device.item("it").unwrap().attachments, files);
    }
}

#[tokio::test]
async fn an_import_brings_its_items_as_they_are() {
    let device = device(&[]).await;
    let card = json!({ "title": "", "cardNumber": "4111 1111", "customFields": [] });
    let request = RuntimeRequest::ImportItems {
        reservation: None,
        account_id: account(),
        vault_id: HOME.into(),
        items: vec![crate::protocol::ImportItemDraft {
            sealed_passkeys: None,
            draft: draft("credit-card", card),
            favorite: false,
        }],
    };
    device.accept(request).await;
    device.settle().await;
    let PublicItemDraft::CreditCard(stored) = &device.items()[0].data else {
        panic!("expected a card");
    };
    assert_eq!(stored.card_number.as_deref(), Some("4111 1111"));
}

async fn read_link(device: &TestRuntime, link: &str) -> Option<TotpSetup> {
    let link = link.to_owned();
    match device.request(RuntimeRequest::ReadTotpLink { link }).await {
        Ok(RuntimeResponse::TotpLinkRead { setup }) => setup,
        other => panic!("expected an answer, got {other:?}"),
    }
}

#[tokio::test]
async fn a_link_for_one_time_codes_says_everything_it_knows() {
    let device = device(&[]).await;
    let link = "otpauth://totp/Example:alice?secret=JBSWY3DPEHPK3PXP&issuer=Example&digits=8";
    let setup = read_link(&device, link).await.unwrap();
    let expected = TotpSetup {
        secret: KEY.into(),
        issuer: Some("Example".into()),
        account_name: Some("alice".into()),
        algorithm: TotpAlgorithm::Sha1,
        digits: TotpDigits::Eight,
        period: 30,
    };
    assert!(setup == expected);
    let link = " otpauth://totp/B%C3%A4cker%3A%20me%2Bshop%40a.example?secret=jbswy3dpehpk3pxp&algorithm=sha256&period=60 ";
    let setup = read_link(&device, link).await.unwrap();
    assert_eq!(setup.issuer.as_deref(), Some("Bäcker"));
    assert_eq!(setup.account_name.as_deref(), Some("me+shop@a.example"));
    assert!(setup.algorithm == TotpAlgorithm::Sha256);
    assert_eq!((setup.secret.as_str(), setup.period), (KEY, 60));
    for text in [
        "hello",
        "https://totp/a?secret=JBSWY3DPEHPK3PXP",
        "otpauth://hotp/a?secret=JBSWY3DPEHPK3PXP&counter=1",
        "otpauth://totp/a",
        "otpauth://totp/a?secret=0189",
    ] {
        assert!(read_link(&device, text).await.is_none(), "{text}");
    }
}

#[tokio::test]
async fn a_new_form_gets_its_suggestions_from_what_the_account_has() {
    let own = |title: &str, user: &str, url: &str| {
        let data = json!({ "title": title, "username": user, "url": url });
        draft("login", data)
    };
    let device = device(&[
        (
            "ads",
            own("Google Ads", "me@a.example", "https://ads.google.com"),
        ),
        (
            "gone",
            own("Netflix", "old@a.example", "https://old.example"),
        ),
    ])
    .await;
    device.accept(trash("gone")).await;
    let suggest = async |written: Option<WrittenLine>| -> ItemSuggestions {
        let request = RuntimeRequest::SuggestItemValues {
            account_id: account(),
            vault_id: HOME.into(),
            written,
        };
        match device.request(request).await {
            Ok(RuntimeResponse::ItemValuesSuggested { suggestions }) => suggestions,
            other => panic!("expected suggestions, got {other:?}"),
        }
    };
    let opened = suggest(None).await;
    assert_eq!(opened.usernames, ["me@a.example"]);
    assert_eq!((opened.title, opened.website), (None, None));
    let title = |text: &str| Some(WrittenLine::LoginTitle { text: text.into() });
    let website = suggest(title("My Google Ads")).await.website;
    assert_eq!(website.as_deref(), Some("ads.google.com"));
    // Nothing of what is in the Trash counts.
    let website = suggest(title("Netflix")).await.website;
    assert_eq!(website.as_deref(), Some("netflix.com"));
    device.lock().await;
    let request = RuntimeRequest::SuggestItemValues {
        account_id: account(),
        vault_id: HOME.into(),
        written: None,
    };
    assert!(device.request(request).await.is_err());
}

/// Somebody else deletes the Item, or takes its Vault away, while the form is open. What this person
/// wrote is kept, and they can save it as a new Item.
#[tokio::test]
async fn a_form_whose_item_is_gone_is_kept_as_not_saved() {
    for gone in ["in the Trash", "deleted for good", "with its Vault"] {
        let server = TestServer::new();
        server.add_vault(HOME, Holds::AsOwner);
        server.add_vault("vault-work", Holds::AsMember);
        server.add_item("vault-work", "mail", &login("Mail"));
        let device = TestRuntime::start(&server).await;
        let form = device.edit("mail", "Typed");
        server.change(|state| match gone {
            "in the Trash" => {
                state.items[0].deleted_at = Some(CREATED_AT.into());
                state.items[0].version += 1;
                state.event("item_deleted", "item", "mail", Some("vault-work"));
            }
            "deleted for good" => {
                state.items.clear();
                state.event("item_deleted", "item", "mail", Some("vault-work"));
            }
            _ => {
                state.items.clear();
                state.vaults.retain(|vault| vault.id != "vault-work");
                state.event(
                    "vault_access_revoked",
                    "vault",
                    "vault-work",
                    Some("vault-work"),
                );
            }
        });
        device.settle().await;

        let answer = device.request(form).await;
        assert!(answer.is_ok(), "{gone}: {answer:?}");
        device.wait_a_while().await;
        let device = device.crash_and_restart().await;
        device.unlock().await;
        let unsaved = device.unsaved();
        assert_eq!(unsaved.len(), 1, "{gone}");
        let (change, item) = (&unsaved[0], &unsaved[0].items[0]);
        assert_eq!(item.title.as_deref(), Some("Typed"), "{gone}");
        let save = RuntimeRequest::SaveUnsavedChange {
            account_id: account(),
            operation_id: change.operation_id.clone(),
            vault_id: HOME.into(),
        };
        device.request(save).await.unwrap();
        device.deliver().await;
        assert!(device.unsaved().is_empty(), "{gone}");
        let titles: Vec<_> = device
            .items()
            .iter()
            .map(|it| it.data.title().to_owned())
            .collect();
        assert!(titles.contains(&"Typed".to_owned()), "{gone}: {titles:?}");
    }
}

async fn two_vaults() -> TestRuntime {
    let server = TestServer::new();
    server.add_vault(HOME, Holds::AsOwner);
    server.add_vault("vault-work", Holds::AsOwner);
    server.add_item("vault-work", "mail", &login("Mail"));
    TestRuntime::start(&server).await
}

fn work_on_disk(device: &TestRuntime) -> usize {
    let state = device.runtime.replica().snapshot(&account()).unwrap();
    state.operations.len()
}

/// A Vault stays at home. A form that is still open somewhere must not leave its content on the Device.
#[tokio::test]
async fn during_a_journey_nothing_is_kept_of_a_vault_that_does_not_stay() {
    let device = two_vaults().await;
    let form = device.edit("mail", "Typed");
    device.server.hide_vaults(&["vault-work"]);
    device.settle().await;

    let answer = device.request(form).await;
    assert_eq!(answer.unwrap_err().code, RuntimeErrorCode::AuthorityMissing);
    assert_eq!(work_on_disk(&device), 0);
}

/// Nobody can open a form that was refused before while they travel. Afterwards its Vault opens it again.
#[tokio::test]
async fn a_form_that_was_refused_before_a_journey_is_there_again_afterwards() {
    let device = two_vaults().await;
    let form = device.edit("mail", "Typed");
    device.server.change(|state| {
        state.items[0].deleted_at = Some(CREATED_AT.into());
        state.event("item_deleted", "item", "mail", Some("vault-work"));
    });
    device.settle().await;
    device.request(form).await.unwrap();
    assert_eq!(device.unsaved().len(), 1);

    device.server.hide_vaults(&["vault-work"]);
    device.settle().await;
    assert!(device.unsaved().is_empty());
    let state = device.runtime.replica().snapshot(&account()).unwrap();
    let mut kept = state.operations.values();
    assert!(kept.all(|change| change.sealed_under.is_none()));

    device.server.hide_vaults(&[]);
    device.settle().await;
    let unsaved = device.unsaved();
    assert_eq!(unsaved[0].items[0].title.as_deref(), Some("Typed"));
}

/// Without its Vault only a key on this Device opens it, and that one goes with the journey.
#[tokio::test]
async fn a_refused_form_without_its_vault_goes_with_a_journey() {
    let device = two_vaults().await;
    let form = device.edit("mail", "Typed");
    device.server.revoke_access("vault-work");
    device.settle().await;
    device.request(form).await.unwrap();
    assert_eq!(device.unsaved().len(), 1);

    device.server.hide_vaults(&["vault-work"]);
    device.settle().await;
    assert_eq!(work_on_disk(&device), 0);
    device.server.hide_vaults(&[]);
    device.settle().await;
    assert!(device.unsaved().is_empty());
}

fn passkey(id: &str) -> Value {
    json!({
        "credentialId": id, "rpId": "mail.example", "rpName": "Mail",
        "userHandle": "handle", "userName": "lena", "userDisplayName": "Lena",
        "privateKey": format!("private {id}"), "publicKey": "public", "algorithm": -7,
        "signCount": 0, "transports": ["internal"], "createdAt": "2026-01-01T00:00:00Z"
    })
}

/// Its website knows a passkey no longer. It goes with the edit that says so, and with no other one.
#[tokio::test]
async fn a_passkey_goes_with_the_edit_that_takes_it_away() {
    let mail = json!({ "title": "Mail", "passkeys": [passkey("old"), passkey("new")] });
    let device = device(&[("mail", draft("login", mail))]).await;
    let without_old = |device: &TestRuntime, title: &str| {
        let mut edit = device.edit_to("mail", draft("login", json!({ "title": title })));
        if let RuntimeRequest::UpdateItem {
            removed_passkeys, ..
        } = &mut edit
        {
            removed_passkeys.push("old".into());
        }
        edit
    };
    let stored = |device: &TestRuntime| -> Value {
        serde_json::from_str(&device.server.contents()["mail"]).unwrap()
    };
    let late = without_old(&device, "Mine");
    let equal = without_old(&device, "Theirs");
    let theirs = json!({ "title": "Theirs", "passkeys": [passkey("old"), passkey("new")] });
    device.server.edit_item("mail", &draft("login", theirs));
    device.settle().await;

    // The person is asked, and until then nothing of it counts.
    device.request(late).await.unwrap();
    device.deliver().await;
    assert_eq!(stored(&device)["passkeys"].as_array().unwrap().len(), 2);
    assert_eq!(device.unsaved().len(), 1);

    // Nobody disagrees about anything else, so it goes.
    device.accept(equal).await;
    device.deliver().await;
    let expected = json!([passkey("new")]);
    assert_eq!(stored(&device)["passkeys"], expected);
    device.accept(without_old(&device, "Mail")).await;
    device.deliver().await;
    assert_eq!(stored(&device)["passkeys"], expected);
}
