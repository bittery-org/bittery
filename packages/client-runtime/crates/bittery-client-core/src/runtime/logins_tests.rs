//! Which Logins a page gets, in which order, and how an address is added to one.
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::protocol::{
    LoginsForPage, PageValue, PublicItemDraft, ShownForm, TypedLogin, WhatToSave,
};
use crate::ItemDraft;

const HOME: &str = "vault-home";
const WORK: &str = "vault-work";
const HOUR: u64 = 3_600_000;

fn saved(title: &str, address: &str) -> ItemDraft {
    let mut draft = login(title);
    if let ItemDraft::Login(login) = &mut draft {
        login.url = Some(address.into());
    }
    draft
}

async fn device() -> TestRuntime {
    let server = TestServer::new();
    server.add_vault(HOME, Holds::AsOwner);
    server.add_vault(WORK, Holds::AsMember);
    server.state().vaults[1].role = "read-only";
    for (vault_id, item_id, address) in [
        (HOME, "bank", "https://leine-bank.example"),
        (HOME, "bank-account", "https://konto.leine-bank.example"),
        (WORK, "bank-at-work", "leine-bank.example"),
        (HOME, "cloud", "https://wolkenkiste.example"),
    ] {
        server.add_item(vault_id, item_id, &saved(item_id, address));
    }
    TestRuntime::start(&server).await
}

async fn find(device: &TestRuntime, address: &str) -> LoginsForPage {
    let address = address.into();
    match device.request(RuntimeRequest::FindLogins { address }).await {
        Ok(RuntimeResponse::LoginsFound { logins }) => logins,
        other => panic!("expected logins, got {other:?}"),
    }
}

fn ids(found: &LoginsForPage) -> Vec<&str> {
    let logins = found.logins.iter();
    logins.map(|login| login.item_id.as_str()).collect()
}

fn set_address(item_id: &str, address: &str, belongs: bool) -> RuntimeRequest {
    RuntimeRequest::SetLoginAddress {
        account_id: account(),
        item_id: item_id.into(),
        address: address.into(),
        belongs,
    }
}

#[tokio::test]
async fn exactly_this_address_comes_first_and_then_the_last_used_one() {
    let device = device().await;
    let page = "https://leine-bank.example/login?next=/";
    let found = find(&device, page).await;
    assert_eq!(ids(&found), ["bank", "bank-at-work"]);
    assert!(found.logins.iter().all(|login| login.is_exact));
    assert!(found.similar.is_none());

    device.sleep(HOUR);
    let used = RuntimeRequest::NoteItemUsed {
        account_id: account(),
        item_id: "bank-at-work".into(),
    };
    device.request(used).await.unwrap();
    assert_eq!(ids(&find(&device, page).await), ["bank-at-work", "bank"]);

    // Nothing is saved for this host, so the rest of the domain is shown with its address.
    let found = find(&device, "https://depot.leine-bank.example").await;
    assert_eq!(ids(&found).len(), 3);
    let account = found.logins.iter().find(|it| it.item_id == "bank-account");
    let account = account.unwrap();
    assert!(!account.is_exact);
    assert_eq!(account.address, "https://konto.leine-bank.example");
}

#[tokio::test]
async fn a_page_with_a_similar_address_gets_a_warning_and_no_login() {
    let device = device().await;
    let found = find(&device, "https://leine-bank-service.example").await;
    assert!(found.logins.is_empty());
    let similar = found.similar.unwrap();
    assert!(similar.is_suspicious);
    assert_eq!(similar.login.item_id, "bank");

    let found = find(&device, "https://wolkenkiste.test").await;
    assert!(!found.similar.unwrap().is_suspicious);
    for page in [
        "https://other.example",
        "about:blank",
        "file:///leine-bank.example",
    ] {
        let found = find(&device, page).await;
        assert!(found.logins.is_empty() && found.similar.is_none(), "{page}");
    }
    let without_encryption = find(&device, "http://wolkenkiste.example").await;
    assert!(without_encryption.logins[0].loses_encryption);
    // Whoever adds the page as it is has decided that.
    let page = "http://wolkenkiste.example";
    device.accept(set_address("cloud", page, true)).await;
    assert!(!find(&device, page).await.logins[0].loses_encryption);
}

#[tokio::test]
async fn an_added_address_counts_for_others_and_can_be_taken_back() {
    let device = device().await;
    let page = "https://leine-bank-service.example/login?user=mira";
    device.accept(set_address("bank", page, true)).await;
    device.deliver().await;
    // Another Device sees what the Server has now.
    let other = TestRuntime::start(&device.server).await;
    let found = find(&other, page).await;
    assert_eq!(ids(&found), ["bank"]);
    assert_eq!(
        found.logins[0].address,
        "https://leine-bank-service.example"
    );
    let PublicItemDraft::Login(login) = &other.item("bank").unwrap().data else {
        panic!("expected a Login");
    };
    // Everything else about it stayed.
    assert_eq!(login.password.as_deref(), Some("secret"));
    assert_eq!(login.url.as_deref(), Some("https://leine-bank.example"));

    device.accept(set_address("bank", page, true)).await;
    device.accept(set_address("bank", page, false)).await;
    assert!(find(&device, page).await.logins.is_empty());
}

#[tokio::test]
async fn whoever_may_only_read_adds_nothing() {
    let device = device().await;
    let found = find(&device, "https://leine-bank.example").await;
    let can_add = found.logins.iter().map(|login| login.can_add_address);
    assert_eq!(can_add.collect::<Vec<_>>(), [true, false]);
    let page = "https://other.example";
    let refused = device
        .request(set_address("bank-at-work", page, true))
        .await;
    assert!(refused.is_err());
    let refused = device
        .request(set_address("bank", "file:///tmp", true))
        .await;
    assert!(refused.is_err());
}

#[tokio::test]
async fn a_lock_takes_the_logins_away() {
    let device = device().await;
    device.lock().await;
    let found = find(&device, "https://leine-bank.example").await;
    assert!(found.logins.is_empty() && found.similar.is_none());
}

/// The values in the order in which they were asked for.
async fn fill_with(
    device: &TestRuntime,
    item_id: &str,
    address: &str,
    wanted: &[PageValue],
    is_foreign: bool,
) -> Result<Vec<(PageValue, String)>, RuntimeError> {
    let request = RuntimeRequest::FillIn {
        account_id: account(),
        item_id: item_id.into(),
        address: address.into(),
        wanted: wanted.to_vec(),
        is_foreign,
        place: None,
    };
    match device.request(request).await? {
        RuntimeResponse::FilledIn { values, has_more } => {
            assert!(!has_more, "nobody asked for the pages after this one");
            assert!(values
                .iter()
                .all(|it| !format!("{it:?}").contains(&it.text)));
            Ok(values
                .iter()
                .map(|it| (it.value, it.text.clone()))
                .collect())
        }
        other => panic!("expected values, got {other:?}"),
    }
}

async fn fill(
    device: &TestRuntime,
    address: &str,
    wanted: &[PageValue],
    is_foreign: bool,
) -> Result<Vec<(PageValue, String)>, RuntimeError> {
    fill_with(device, "bank", address, wanted, is_foreign).await
}

#[tokio::test]
async fn a_page_gets_only_what_it_has_fields_for() {
    let device = device().await;
    let page = "https://leine-bank.example/login";
    let values = fill(&device, page, &[PageValue::UserName], false).await;
    assert_eq!(values.unwrap(), [(PageValue::UserName, "user".into())]);

    // This one has no key for codes, and no Login has a card.
    let all = [
        PageValue::Password,
        PageValue::OneTimeCode,
        PageValue::CardNumber,
    ];
    let values = fill(&device, page, &all, false).await.unwrap();
    assert_eq!(values, [(PageValue::Password, "secret".into())]);
    assert!(device.last_used().items.contains_key("bank"));
}

#[tokio::test]
async fn another_page_gets_nothing_until_the_person_wants_it() {
    let device = device().await;
    let password = [PageValue::Password];
    for page in [
        "https://leine-bank-service.example",
        "https://wolkenkiste.example",
        "about:blank",
    ] {
        let refused = fill(&device, page, &password, false).await;
        assert_eq!(refused.unwrap_err().code, RuntimeErrorCode::AccessDenied);
    }
    assert!(device.last_used().items.is_empty());
    let page = "https://leine-bank-service.example";
    let values = fill(&device, page, &password, true).await.unwrap();
    assert_eq!(values, [(PageValue::Password, "secret".into())]);
    // No choice makes a website of this.
    assert!(fill(&device, "about:blank", &password, true).await.is_err());

    device.lock().await;
    let locked = fill(&device, "https://leine-bank.example", &password, false).await;
    assert_eq!(
        locked.unwrap_err().code,
        RuntimeErrorCode::AuthenticationRequired
    );
}

#[tokio::test]
async fn the_code_is_the_one_of_this_moment() {
    let server = TestServer::new();
    server.add_vault(HOME, Holds::AsOwner);
    let mut draft = saved("Bank", "https://leine-bank.example");
    if let ItemDraft::Login(login) = &mut draft {
        login.totp_secret = Some("GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ".into());
    }
    server.add_item(HOME, "bank", &draft);
    let device = TestRuntime::start(&server).await;
    let page = "https://leine-bank.example";
    let code = || fill(&device, page, &[PageValue::OneTimeCode], false);
    let expected = |at_ms: u64| {
        let secret = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";
        bittery_crypto_core::totp::generate_totp_at(secret, "SHA1", 6, 30, at_ms / 1_000).unwrap()
    };
    let first = code().await.unwrap();
    assert_eq!(first, [(PageValue::OneTimeCode, expected(START_MS))]);
    device.sleep(30_000);
    let second = code().await.unwrap();
    assert_eq!(second[0].1, expected(START_MS + 30_000));
    assert_ne!(first, second);
}

#[tokio::test]
async fn cards_and_people_go_only_into_pages_with_encryption() {
    let server = TestServer::new();
    server.add_vault(HOME, Holds::AsOwner);
    let card = serde_json::json!({ "category": "credit-card", "data": {
        "title": "Family card", "cardholderName": "Mira Sommer", "cardNumber": "4242424242424242",
        "expiryDate": "08/29", "cvv": "123", "pin": "9876",
    }});
    let person = serde_json::json!({ "category": "identity", "data": {
        "title": "Mira", "firstName": "Mira", "lastName": "Sommer", "email": "mira@example.com",
        "passportNumber": "C01X00T47",
        "addresses": [{
            "id": "1", "street": "Amselgrund 12", "city": "Leinestadt", "state": "", "zip": "37073",
            "country": "Germany",
        }],
    }});
    for (id, draft) in [("card", card), ("person", person)] {
        server.add_item(HOME, id, &serde_json::from_value(draft).unwrap());
    }
    let device = TestRuntime::start(&server).await;
    let all = [
        PageValue::UserName,
        PageValue::Password,
        PageValue::CardNumber,
        PageValue::CardExpiry,
        PageValue::CardCvv,
        PageValue::Name,
        PageValue::Phone,
        PageValue::Street,
        PageValue::State,
        PageValue::PostalCode,
    ];
    let shop = "https://kornblume.example/checkout";
    for (id, expected) in [
        ("card", vec!["4242424242424242", "08/29", "123"]),
        ("person", vec!["Mira Sommer", "Amselgrund 12", "37073"]),
    ] {
        let values = fill_with(&device, id, shop, &all, false).await.unwrap();
        let texts = values.iter().map(|(_, text)| text.as_str());
        assert_eq!(texts.collect::<Vec<_>>(), expected);
        // No answer of a person changes who listens on the way.
        let open = "http://kornblume.example/checkout";
        let refused = fill_with(&device, id, open, &all, true).await;
        assert_eq!(refused.unwrap_err().code, RuntimeErrorCode::AccessDenied);
    }
}

async fn what_to_save(
    device: &TestRuntime,
    (address, user_name, password): (&str, &str, &str),
    page: &str,
) -> WhatToSave {
    let typed = TypedLogin {
        address: address.into(),
        user_name: user_name.into(),
        password: serde_json::from_value(password.into()).unwrap(),
    };
    let request = RuntimeRequest::FindWhatToSave {
        typed,
        page: page.into(),
        account_id: Some(account()),
    };
    assert!(password.is_empty() || !format!("{request:?}").contains(password));
    match device.request(request).await {
        Ok(RuntimeResponse::WhatToSave { answer }) => answer,
        other => panic!("expected an answer, got {other:?}"),
    }
}

#[tokio::test]
async fn only_what_is_new_is_worth_a_question() {
    let device = device().await;
    let bank = "https://leine-bank.example/login";
    let inside = "https://konto.leine-bank.example/";
    for (typed, page) in [
        // It is saved like this, whoever wrote the name how, and also without a name.
        ((bank, "USER ", "secret"), inside),
        ((bank, "", "secret"), inside),
        ((bank, "user", ""), inside),
        (("about:blank", "mira", "new one"), inside),
    ] {
        assert_eq!(
            what_to_save(&device, typed, page).await,
            WhatToSave::Nothing
        );
    }

    let other = "https://wolkenkiste.example";
    let elsewhere = what_to_save(&device, (bank, "mira", "new one"), other).await;
    assert_eq!(elsewhere, WhatToSave::Elsewhere);

    // The one at work may only be read.
    let changed = what_to_save(&device, (bank, "user", "new one"), inside).await;
    let WhatToSave::Changed { logins } = changed else {
        panic!("expected a change, got {changed:?}");
    };
    let ids = logins.iter().map(|login| login.item_id.as_str());
    let mut ids = ids.collect::<Vec<_>>();
    ids.sort_unstable();
    assert_eq!(ids, ["bank", "bank-account"]);
    let request = RuntimeRequest::SetLoginPassword {
        account_id: account(),
        item_id: "bank".into(),
        password: serde_json::from_value("new one".into()).unwrap(),
    };
    device.accept(request).await;
    let known = what_to_save(&device, (bank, "user", "new one"), inside).await;
    assert_eq!(known, WhatToSave::Nothing);
    let values = fill(&device, bank, &[PageValue::Password], false).await;
    assert_eq!(values.unwrap(), [(PageValue::Password, "new one".into())]);
    device.lock().await;
    let locked = what_to_save(&device, (bank, "mira", "another"), inside).await;
    assert_eq!(locked, WhatToSave::Locked);
}

#[tokio::test]
async fn a_new_login_goes_where_its_neighbours_are() {
    let server = TestServer::new();
    for (vault_id, name) in [(HOME, "Private"), (WORK, "Müller GmbH"), ("wiki", "Wiki")] {
        server.add_vault(vault_id, Holds::AsOwner);
        server.state().rename_vault(vault_id, name);
    }
    server.add_item("wiki", "wiki", &saved("wiki", "https://wiki.example"));
    let device = TestRuntime::start(&server).await;
    for (address, expected) in [
        ("https://wiki.example", "wiki"),
        ("https://intern.mueller.example", WORK),
        ("https://kornblume.example", HOME),
    ] {
        let answer = what_to_save(&device, (address, "mira", "new one"), address).await;
        let WhatToSave::New { vault_id, .. } = answer else {
            panic!("expected something new, got {answer:?}");
        };
        assert_eq!(vault_id, expected, "{address}");
    }
}

#[tokio::test]
async fn nobody_is_asked_where_they_never_want_it() {
    let device = device().await;
    let shop = "https://kornblume.example/join?token=never-kept";
    let quiet = |address: &str, is_quiet| RuntimeRequest::SetQuietWebsite {
        account_id: account(),
        address: address.into(),
        is_quiet,
    };
    let known = async |device: &TestRuntime| {
        let account_id = account();
        let request = RuntimeRequest::ReadQuietWebsites { account_id };
        match device.request(request).await {
            Ok(RuntimeResponse::QuietWebsites { websites }) => websites,
            other => panic!("expected websites, got {other:?}"),
        }
    };
    device.request(quiet(shop, true)).await.unwrap();
    device
        .request(quiet("https://wiki.example", true))
        .await
        .unwrap();
    device.request(quiet(shop, true)).await.unwrap();
    let both = ["https://kornblume.example", "https://wiki.example"];
    assert_eq!(known(&device).await, both);
    let stored = device.everything_stored().await;
    assert!(!stored.contains("kornblume.example"));

    device.lock().await;
    let device = device.crash_and_restart().await;
    device.unlock().await;
    let typed = (shop, "mira", "new one");
    let answer = what_to_save(&device, typed, shop).await;
    assert_eq!(answer, WhatToSave::Nothing);
    let other = "https://other.example";
    let answer = what_to_save(&device, (other, "mira", "new one"), other).await;
    assert!(matches!(answer, WhatToSave::New { .. }));

    device.request(quiet(shop, false)).await.unwrap();
    assert_eq!(known(&device).await, ["https://wiki.example"]);
    let answer = what_to_save(&device, typed, shop).await;
    assert!(matches!(answer, WhatToSave::New { .. }));
}

#[tokio::test]
async fn shown_fields_count_for_exactly_this_address_while_it_is_open() {
    let device = device().await;
    let page = "https://leine-bank.example/login";
    let form = |form: &str, password| ShownForm {
        form: form.into(),
        user_name: Some(0),
        password: Some(password),
    };
    let show = async |device: &TestRuntime, address: &str, form: ShownForm| {
        let account_id = account();
        let address = address.into();
        let request = RuntimeRequest::NoteShownForm {
            account_id,
            address,
            form,
        };
        device.request(request).await
    };
    let found = async |device: &TestRuntime, address: &str| {
        let address = address.into();
        let request = RuntimeRequest::FindShownForms { address };
        match device.request(request).await {
            Ok(RuntimeResponse::ShownForms { forms }) => forms,
            other => panic!("expected forms, got {other:?}"),
        }
    };
    let secret = format!("{page}?token=never-kept#more");
    show(&device, &secret, form("a form", 1)).await.unwrap();
    show(&device, page, form("a form", 2)).await.unwrap();
    assert_eq!(found(&device, &secret).await, [form("a form", 2)]);
    for other in [
        "https://leine-bank.example/",
        "https://leine-bank.example/login/2",
        "http://leine-bank.example/login",
        "https://konto.leine-bank.example/login",
        "about:blank",
    ] {
        assert!(found(&device, other).await.is_empty(), "{other}");
    }
    for number in 0..9 {
        let form = form(&number.to_string(), 1);
        show(&device, page, form).await.unwrap();
    }
    assert_eq!(found(&device, page).await.len(), 4);
    let long = form(&"a".repeat(16_001), 1);
    assert!(show(&device, page, long).await.is_err());
    let stored = device.everything_stored().await;
    assert!(!stored.contains("leine-bank.example/login") && !stored.contains("a form"));

    device.lock().await;
    assert!(found(&device, page).await.is_empty());
    let device = device.crash_and_restart().await;
    device.unlock().await;
    assert_eq!(found(&device, page).await.len(), 4);
}
