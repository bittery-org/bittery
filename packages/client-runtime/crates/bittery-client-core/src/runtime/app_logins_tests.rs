//! What another app on the phone gets of the Logins, and when.
use super::phone_passkeys_tests::{answer, certificate, statement};
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::protocol::{
    AppOfLogin, LoginForPage, PageValue, PhoneApp, RuntimeProjection, WhatToSave,
};
use crate::ItemDraft;

const HOME: &str = "vault-home";
const WORK: &str = "vault-work";
const SHOP: &str = "example.shop.app";

fn app(package_name: &str, certificate: &str) -> PhoneApp {
    PhoneApp {
        package_name: package_name.into(),
        // The one before is still told, as after a change of the key.
        certificates: vec![certificate.into(), "cd".repeat(32)],
    }
}

fn the_shop() -> PhoneApp {
    app(SHOP, &certificate())
}

fn a_game() -> PhoneApp {
    app("example.game", &certificate())
}

/// The website of the shop names its app.
async fn device() -> TestRuntime {
    let server = TestServer::new();
    server.add_vault(HOME, Holds::AsOwner);
    server.add_vault(WORK, Holds::AsMember);
    for (vault_id, item_id, address) in [
        (HOME, "shop", "https://login.shop.example"),
        (WORK, "shop-at-work", "shop.example"),
        (HOME, "bank", "https://leine-bank.example"),
    ] {
        let mut draft = login(item_id);
        if let ItemDraft::Login(login) = &mut draft {
            login.url = Some(address.into());
        }
        server.add_item(vault_id, item_id, &draft);
    }
    let device = TestRuntime::start(&server).await;
    let links = statement(SHOP, &certificate()).to_string();
    answer(&device, 200, &links);
    device
}

async fn find(device: &TestRuntime, app: PhoneApp) -> Vec<LoginForPage> {
    match device
        .request(RuntimeRequest::FindLoginsForApp { app })
        .await
    {
        Ok(RuntimeResponse::LoginsFound { logins }) => logins.logins,
        other => panic!("expected logins, got {other:?}"),
    }
}

async fn ids(device: &TestRuntime, app: PhoneApp) -> Vec<String> {
    let found = find(device, app).await.into_iter();
    found.map(|login| login.item_id).collect()
}

async fn fill(
    device: &TestRuntime,
    item_id: &str,
    app: PhoneApp,
    is_foreign: bool,
) -> Result<String, RuntimeErrorCode> {
    let request = RuntimeRequest::FillInApp {
        account_id: account(),
        item_id: item_id.into(),
        app,
        wanted: vec![PageValue::Password],
        is_foreign,
    };
    match device.request(request).await {
        Ok(RuntimeResponse::FilledIn { values, .. }) => Ok(values[0].text.clone()),
        Err(error) => Err(error.code),
        other => panic!("expected values, got {other:?}"),
    }
}

async fn remember(device: &TestRuntime, item_id: &str, app: PhoneApp) {
    let request = RuntimeRequest::RememberLoginApp {
        account_id: account(),
        item_id: item_id.into(),
        app,
        name: "The game".into(),
    };
    device.request(request).await.unwrap();
}

fn apps_of(device: &TestRuntime, item_id: &str) -> Vec<AppOfLogin> {
    let observation = ObservationRequest::OpenItem {
        account_id: account(),
        item_id: item_id.into(),
    };
    let access = device.runtime.access();
    let opened = device
        .runtime
        .projection(&access, &observation, &mut Default::default());
    match opened {
        Ok(RuntimeProjection::OpenItem(open)) => open.item.map_or(Vec::new(), |item| item.apps),
        _ => panic!("expected the Item"),
    }
}

#[tokio::test]
async fn an_app_gets_the_logins_of_the_website_that_names_it() {
    let device = device().await;
    assert_eq!(ids(&device, the_shop()).await, ["shop", "shop-at-work"]);
    assert_eq!(
        fill(&device, "shop", the_shop(), false).await.unwrap(),
        "secret"
    );
    // Whoever only takes the name gets nothing, and neither does the shop get the bank.
    let fake = || app(SHOP, &"ef".repeat(32));
    assert!(ids(&device, fake()).await.is_empty());
    for (item_id, app) in [("shop", fake()), ("bank", the_shop()), ("shop", a_game())] {
        let refused = fill(&device, item_id, app, false).await;
        assert_eq!(refused.unwrap_err(), RuntimeErrorCode::AccessDenied);
    }
    // Only websites are asked whose name is in the package.
    let asked = device.server.state().asked_for_links.clone();
    assert!(asked
        .iter()
        .all(|it| it["url"].as_str().unwrap().contains("shop.example/")));
}

/// Android hides an app until it has opened a page of Bittery.
#[tokio::test]
async fn nobody_is_asked_about_an_app_without_a_certificate() {
    let device = device().await;
    let hidden = || PhoneApp {
        package_name: SHOP.into(),
        certificates: Vec::new(),
    };
    assert!(find(&device, hidden()).await.is_empty());
    let refused = fill(&device, "shop", hidden(), false).await;
    assert_eq!(refused.unwrap_err(), RuntimeErrorCode::AccessDenied);
    assert!(device.server.state().asked_for_links.is_empty());
    // What a person has chosen needs no answer from anybody.
    assert_eq!(
        fill(&device, "shop", hidden(), true).await.unwrap(),
        "secret"
    );
}

#[tokio::test]
async fn a_lock_tells_nobody_whether_there_is_a_login() {
    let device = device().await;
    device.lock().await;
    assert!(find(&device, the_shop()).await.is_empty());
    let locked = fill(&device, "shop", the_shop(), true).await;
    assert_eq!(
        locked.unwrap_err(),
        RuntimeErrorCode::AuthenticationRequired
    );
    assert!(device.server.state().asked_for_links.is_empty());
}

#[tokio::test]
async fn a_remembered_choice_counts_for_this_app_alone_and_can_be_taken_back() {
    let device = device().await;
    assert_eq!(
        fill(&device, "bank", a_game(), true).await.unwrap(),
        "secret"
    );
    assert!(
        ids(&device, a_game()).await.is_empty(),
        "one choice is no yes for the next time"
    );

    remember(&device, "bank", a_game()).await;
    assert_eq!(ids(&device, a_game()).await, ["bank"]);
    assert_eq!(
        fill(&device, "bank", a_game(), false).await.unwrap(),
        "secret"
    );
    let expected = AppOfLogin {
        name: "The game".into(),
        package_name: "example.game".into(),
    };
    assert_eq!(apps_of(&device, "bank"), [expected]);

    let fake = app("example.game", &"ef".repeat(32));
    assert!(ids(&device, fake.clone()).await.is_empty());
    assert!(fill(&device, "bank", fake, false).await.is_err());
    assert!(!device.disk.stored().await.contains("example.game"));

    let move_item = RuntimeRequest::MoveItem {
        account_id: account(),
        item_id: "bank".into(),
        target_vault_id: WORK.into(),
    };
    device.accept(move_item).await;
    device.deliver().await;
    assert_eq!(ids(&device, a_game()).await, ["bank"]);

    let forget = RuntimeRequest::ForgetLoginApp {
        account_id: account(),
        item_id: "bank".into(),
        package_name: "example.game".into(),
    };
    device.request(forget).await.unwrap();
    assert!(apps_of(&device, "bank").is_empty());
    assert!(ids(&device, a_game()).await.is_empty());
}

#[tokio::test]
async fn a_remembered_choice_goes_with_the_sign_out() {
    let device = device().await;
    remember(&device, "bank", a_game()).await;
    let account_id = account();
    device
        .request(RuntimeRequest::SignOut { account_id })
        .await
        .unwrap();
    device.request(full_sign_in(PASSWORD)).await.unwrap();
    device.settle().await;
    assert!(ids(&device, a_game()).await.is_empty());
}

#[tokio::test]
async fn what_somebody_types_into_an_app_is_compared_with_its_logins() {
    let device = device().await;
    let what = async |app, user_name: &str, password: &str| {
        let request = RuntimeRequest::FindWhatToSaveForApp {
            app,
            user_name: user_name.into(),
            password: password.into(),
            account_id: None,
        };
        match device.request(request).await {
            Ok(RuntimeResponse::WhatToSave { answer }) => answer,
            other => panic!("expected an answer, got {other:?}"),
        }
    };
    assert!(matches!(
        what(the_shop(), "", "secret").await,
        WhatToSave::Nothing
    ));
    let changed = what(the_shop(), "", "another one").await;
    assert!(matches!(changed, WhatToSave::Changed { logins } if logins.len() == 2));
    let new = what(a_game(), "mira", "secret").await;
    assert!(matches!(new, WhatToSave::New { vault_id, .. } if vault_id == HOME));
    device.lock().await;
    assert!(matches!(
        what(the_shop(), "", "secret").await,
        WhatToSave::Locked
    ));
}
