//! The process beside the app that opens an Account for one answer, as the AutoFill extension of iOS does.
use super::passkeys_tests::{at_the_shop, wanted};
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::{
    protocol::{NewPhonePasskey, PageValue, PasskeyCaller},
    ItemDraft,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as BASE64URL, Engine as _};

const HOME: &str = "vault-home";
const WORK: &str = "vault-work";
const SHOP: &str = "https://shop.example/login";
const WIKI: &str = "https://wiki.example";

/// Signed in with everything that the next unlock needs, and open.
async fn app() -> TestRuntime {
    signed_in(TestRuntime::start(&server()).await).await
}

async fn signed_in(app: TestRuntime) -> TestRuntime {
    app.enter_password(PASSWORD).await.unwrap();
    app.settle().await;
    app
}

fn server() -> Arc<TestServer> {
    let server = TestServer::new();
    for (vault_id, item_id, address) in [(HOME, "shop", SHOP), (WORK, "wiki", WIKI)] {
        server.add_vault(vault_id, Holds::AsOwner);
        let mut draft = login(item_id);
        if let ItemDraft::Login(login) = &mut draft {
            login.url = Some(address.into());
            login.password = Some(format!("password of {item_id}"));
        }
        server.add_item(vault_id, item_id, &draft);
    }
    server
}

async fn found(device: &TestRuntime, address: &str) -> Vec<String> {
    let address = address.into();
    let request = RuntimeRequest::FindLogins { address };
    let RuntimeResponse::LoginsFound { logins } = device.request(request).await.unwrap() else {
        panic!("expected logins")
    };
    let logins = logins.logins.into_iter();
    logins.map(|login| login.item_id).collect()
}

async fn filled(
    device: &TestRuntime,
    item_id: &str,
    address: &str,
) -> Result<String, RuntimeError> {
    let request = RuntimeRequest::FillIn {
        account_id: account(),
        item_id: item_id.into(),
        address: address.into(),
        wanted: vec![PageValue::Password],
        is_foreign: false,
        place: None,
    };
    let RuntimeResponse::FilledIn { values, .. } = device.request(request).await? else {
        panic!("expected values")
    };
    Ok(values[0].text.clone())
}

fn export(password: &str) -> RuntimeRequest {
    RuntimeRequest::ExportVaults {
        account_id: account(),
        master_password: password.into(),
        vault_ids: vec![HOME.into()],
    }
}

/// How the Server was asked for a Session, or lost one.
fn about_sessions(server: &TestServer) -> Vec<String> {
    let state = server.state();
    let paths = state.received.iter().map(|request| request.path.clone());
    let is_one = |path: &String| path.contains("/auth/") || path.contains("/sessions");
    paths.filter(is_one).collect()
}

#[tokio::test]
async fn it_answers_after_the_password_and_leaves_the_app_as_it_was() {
    let app = app().await;
    let before = about_sessions(&app.server);
    let beside = app.answering_beside().await;
    // Open in the app says nothing here.
    assert!(found(&beside, SHOP).await.is_empty());
    assert!(filled(&beside, "shop", SHOP).await.is_err());

    beside.enter_password(PASSWORD).await.unwrap();
    assert_eq!(found(&beside, SHOP).await, ["shop"]);
    let password = filled(&beside, "shop", SHOP).await.unwrap();
    assert_eq!(password, "password of shop");
    drop(beside);

    app.settle().await;
    assert_eq!(about_sessions(&app.server), before);
    assert_eq!(filled(&app, "shop", SHOP).await.unwrap(), password);
    app.server.hint();
    app.settle().await;
    assert_eq!(app.server.state().refused_sessions, 0);
}

#[tokio::test]
async fn everything_else_belongs_to_the_app() {
    let app = app().await;
    let beside = app.answering_beside().await;
    beside.enter_password(PASSWORD).await.unwrap();
    let account_id = account();
    for request in [
        RuntimeRequest::Lock {
            account_id: account_id.clone(),
        },
        RuntimeRequest::SignOut {
            account_id: account_id.clone(),
        },
        RuntimeRequest::RemoveAccount { account_id },
        RuntimeRequest::Wipe,
        export(PASSWORD),
    ] {
        let refused = beside.request(request).await.unwrap_err();
        assert_eq!(refused.code, RuntimeErrorCode::AccessDenied);
    }
    assert!(app.has_session().await);
    assert_eq!(found(&app, SHOP).await, ["shop"]);
}

#[tokio::test]
async fn five_wrong_passwords_count_in_both_and_after_every_start() {
    let app = app().await;
    for wrong in ["1", "2", "3"] {
        // Closing it saves no try.
        let beside = app.answering_beside().await;
        let refused = beside.enter_password(wrong).await.unwrap_err();
        assert_eq!(refused.code, RuntimeErrorCode::CredentialsRejected);
    }
    for wrong in ["4", "5"] {
        let refused = app.request(export(wrong)).await.unwrap_err();
        assert_eq!(refused.code, RuntimeErrorCode::CredentialsRejected);
    }
    let beside = app.answering_beside().await;
    let wait = |error: RuntimeError| {
        assert_eq!(error.code, RuntimeErrorCode::RateLimited);
        error.team_page_problem.unwrap().retry_after_seconds
    };
    let paused = beside.enter_password(PASSWORD).await.unwrap_err();
    assert_eq!(wait(paused), Some(30));
    let paused = app.request(export(PASSWORD)).await.unwrap_err();
    assert_eq!(wait(paused), Some(30));

    // A clock that is set back makes no pause longer.
    app.set_clock_back(3_600_000);
    let paused = beside.enter_password(PASSWORD).await.unwrap_err();
    assert_eq!(wait(paused), Some(30));
    app.advance(30_000).await;
    beside.enter_password(PASSWORD).await.unwrap();
}

#[tokio::test]
async fn once_the_app_has_signed_out_nothing_goes_out_any_more() {
    for removes in [false, true] {
        let app = app().await;
        let beside = app.answering_beside().await;
        beside.enter_password(PASSWORD).await.unwrap();
        let account_id = account();
        let leave = match removes {
            true => RuntimeRequest::RemoveAccount { account_id },
            false => RuntimeRequest::SignOut { account_id },
        };
        app.request(leave).await.unwrap();
        assert!(filled(&beside, "shop", SHOP).await.is_err());
        assert!(found(&beside, SHOP).await.is_empty());
        assert!(beside.enter_password(PASSWORD).await.is_err());
    }
}

#[tokio::test]
async fn a_device_that_was_signed_out_elsewhere_gets_nothing() {
    for code in [None, Some("DEVICE_SIGNED_OUT"), Some("ACCOUNT_LOCKED")] {
        let app = app().await;
        app.lock().await;
        app.server.end_sessions(code);
        let beside = app.answering_beside().await;
        beside.enter_password(PASSWORD).await.unwrap_err();
        assert!(found(&beside, SHOP).await.is_empty(), "{code:?}");
    }
}

#[tokio::test]
async fn a_vault_that_stays_at_home_is_not_there_either() {
    let app = app().await;
    let beside = app.answering_beside().await;
    app.server.hide_vaults(&[WORK]);
    // The app has not heard of it, and the first question here finds out.
    beside.enter_password(PASSWORD).await.unwrap();
    assert!(found(&beside, WIKI).await.is_empty());
    assert_eq!(found(&beside, SHOP).await, ["shop"]);
    drop(beside);

    app.server.state().offline = true;
    let beside = app.answering_beside().await;
    beside.enter_password(PASSWORD).await.unwrap();
    assert!(found(&beside, WIKI).await.is_empty());
    assert_eq!(found(&beside, SHOP).await, ["shop"]);
}

/// Bad reception: the request goes out, and nothing comes back for a while.
async fn opened_with_bad_reception(app: &TestRuntime) -> TestRuntime {
    let beside = app.answering_beside().await;
    app.server.state().stalled = Some("/".into());
    let unlocking = beside.begin(quick_unlock(PASSWORD), None);
    beside.settle().await;
    beside.advance(2_999).await;
    assert!(!unlocking.is_finished());
    beside.advance(1).await;
    assert!(unlocking.is_finished());
    unlocking.await.unwrap().unwrap();
    beside
}

#[tokio::test]
async fn it_waits_three_seconds_and_what_the_server_says_later_still_counts() {
    let app = app().await;
    app.server.hide_vaults(&[WORK]);
    let beside = opened_with_bad_reception(&app).await;
    assert_eq!(found(&beside, WIKI).await, ["wiki"]);
    // Nobody answers this request either, and the next one brings it.
    beside.advance(31_000).await;
    app.server.change(|state| state.stalled = None);
    beside.advance(3_000).await;
    assert!(found(&beside, WIKI).await.is_empty());
    assert_eq!(found(&beside, SHOP).await, ["shop"]);

    // Then it is quiet.
    let asked = app.server.state().received.len();
    beside.advance(60_000).await;
    assert_eq!(app.server.state().received.len(), asked);
}

#[tokio::test]
async fn a_device_that_was_signed_out_elsewhere_closes_when_the_server_says_so_later() {
    let app = app().await;
    app.lock().await;
    let beside = opened_with_bad_reception(&app).await;
    assert_eq!(found(&beside, SHOP).await, ["shop"]);
    app.server.end_sessions(Some("DEVICE_SIGNED_OUT"));
    app.server.change(|state| state.stalled = None);
    beside.settle().await;
    assert!(found(&beside, SHOP).await.is_empty());
    assert!(filled(&beside, "shop", SHOP).await.is_err());
}

#[tokio::test]
async fn the_app_sends_the_passkey_that_was_made_beside_it() {
    let app = app().await;
    let beside = app.answering_beside().await;
    beside.enter_password(PASSWORD).await.unwrap();
    let new = wanted(at_the_shop());
    let request = RuntimeRequest::CreatePhonePasskey {
        account_id: account(),
        passkey: NewPhonePasskey {
            caller: PasskeyCaller::System,
            rp_id: Some("shop.example".into()),
            rp_name: "shop.example".into(),
            user_id: new.user_id,
            user_name: new.user_name.clone(),
            user_display_name: new.user_name,
            challenge: String::new(),
            client_data_hash: Some(BASE64URL.encode([7; 32])),
            excluded: Vec::new(),
            place: at_the_shop(),
            // The password was the proof, a moment ago.
            needs_person: true,
        },
    };
    let made = beside.request(request).await.unwrap();
    assert!(matches!(made, RuntimeResponse::PasskeyCreated { .. }));
    drop(beside);
    assert!(app.server.writes().is_empty());

    app.recheck().await;
    app.settle().await;
    let contents = app.server.contents();
    assert!(contents["shop"].contains("shop.example"));
    assert!(contents["shop"].contains("credentialId"));
}

#[tokio::test]
async fn a_password_typed_beside_the_app_counts_for_the_next_face() {
    const HOUR: u64 = 60 * 60 * 1_000;
    let app = app().await;
    let entered = || async {
        let state = app.runtime.replica.snapshot(&account()).unwrap();
        let storage = &app.runtime.platform_storage;
        let stored = storage
            .load_quick_unlock(&state.account_id, &state.incarnation)
            .await;
        stored.unwrap().unwrap().last_master_password_entry_ms
    };
    let before = entered().await.unwrap();
    let beside = app.answering_beside().await;
    app.advance(HOUR).await;
    assert!(beside.enter_password("not this one").await.is_err());
    assert_eq!(entered().await, Some(before));
    beside.enter_password(PASSWORD).await.unwrap();
    assert!(entered().await.unwrap() >= before + HOUR);
}

#[tokio::test]
async fn what_is_open_beside_the_app_closes_by_itself_and_leaves_the_app_open() {
    const MINUTE: u64 = 60 * 1_000;
    // Tabs of a browser share when somebody was there. These two do not.
    let app = signed_in(TestRuntime::on_a_phone(&server()).await).await;
    let beside = app.answering_beside().await;
    beside.enter_password(PASSWORD).await.unwrap();
    let is_open = |device: &TestRuntime| !device.runtime.unlocked_accounts().is_empty();
    for _ in 0..6 {
        let account_id = account();
        let kind = crate::ActivityKind::Interaction;
        let used = RuntimeRequest::RecordActivity { account_id, kind };
        app.request(used).await.unwrap();
        app.advance(2 * MINUTE).await;
    }
    beside.settle().await;
    assert!(!is_open(&beside) && is_open(&app));
    assert_eq!(found(&app, SHOP).await, ["shop"]);
}
