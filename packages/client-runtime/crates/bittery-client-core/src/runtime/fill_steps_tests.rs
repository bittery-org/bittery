//! One choice for a sign-in over several pages.
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::{
    protocol::PageValue::{self, OneTimeCode, Password, UserName},
    ItemDraft,
};

const TAB: &str = "tab-1";
const FIRST: &str = "https://leine-bank.example/login";
const SECONDS: u64 = 1_000;

async fn device() -> TestRuntime {
    let server = TestServer::new();
    server.add_vault("vault-1", Holds::AsOwner);
    let ItemDraft::Login(mut data) = login("Bank") else {
        unreachable!("this is a Login")
    };
    data.url = Some("https://leine-bank.example".into());
    data.totp_secret = Some("GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ".into());
    server.add_item("vault-1", "bank", &ItemDraft::Login(data));
    TestRuntime::start(&server).await
}

type Filled = (Vec<PageValue>, bool);

async fn values(device: &TestRuntime, request: RuntimeRequest) -> Filled {
    match device.request(request).await.unwrap() {
        RuntimeResponse::FilledIn { values, has_more } => {
            (values.iter().map(|it| it.value).collect(), has_more)
        }
        other => panic!("expected values, got {other:?}"),
    }
}

async fn choose(device: &TestRuntime, address: &str, is_foreign: bool) -> Filled {
    let request = RuntimeRequest::FillIn {
        account_id: account(),
        item_id: "bank".into(),
        address: address.into(),
        wanted: vec![UserName],
        is_foreign,
        place: Some(TAB.into()),
    };
    values(device, request).await
}

async fn next(device: &TestRuntime, place: &str, address: &str, user_name: Option<&str>) -> Filled {
    let request = RuntimeRequest::FillInNext {
        place: place.into(),
        address: address.into(),
        user_name: user_name.map(Into::into),
        wanted: vec![UserName, Password],
    };
    values(device, request).await
}

const OVER: Filled = (Vec::new(), false);

#[tokio::test]
async fn one_choice_is_enough_for_three_pages() {
    let device = device().await;
    assert_eq!(choose(&device, FIRST, false).await, (vec![UserName], true));
    let page = "https://leine-bank.example/password";
    let filled = next(&device, TAB, page, Some("USER ")).await;
    assert_eq!(filled, (vec![Password], true));
    // It asks for the password again, because that was wrong.
    assert_eq!(next(&device, TAB, page, None).await, (vec![], true));

    let code = || RuntimeRequest::FillInNext {
        place: TAB.into(),
        address: "https://leine-bank.example/code".into(),
        user_name: None,
        wanted: vec![OneTimeCode],
    };
    assert_eq!(values(&device, code()).await, (vec![OneTimeCode], false));
    assert_eq!(values(&device, code()).await, OVER);
}

#[tokio::test]
async fn it_ends_on_a_page_that_the_login_was_not_chosen_for() {
    for (page, user_name) in [
        ("https://other.example/", None),
        ("https://konto.leine-bank.example/", None),
        ("http://leine-bank.example/password", None),
        ("about:blank", None),
        (FIRST, Some("somebody else")),
    ] {
        let device = device().await;
        choose(&device, FIRST, false).await;
        assert_eq!(next(&device, TAB, page, user_name).await, OVER, "{page}");
        // Coming back does not begin it again.
        assert_eq!(next(&device, TAB, FIRST, None).await, OVER, "{page}");
    }
}

#[tokio::test]
async fn it_counts_for_one_tab_for_three_minutes_and_until_the_next_lock() {
    let device = device().await;
    choose(&device, FIRST, false).await;
    assert_eq!(next(&device, "tab-2", FIRST, None).await, OVER);
    device.sleep(180 * SECONDS);
    assert_eq!(next(&device, TAB, FIRST, None).await, OVER);

    choose(&device, FIRST, false).await;
    device.lock().await;
    device.unlock().await;
    device.settle().await;
    assert_eq!(next(&device, TAB, FIRST, None).await, OVER);
}

/// The person has seen that the Login belongs to another website, and has agreed for this one.
#[tokio::test]
async fn a_login_of_another_website_stays_where_it_was_chosen() {
    let device = device().await;
    let page = "https://test.example/login";
    choose(&device, page, true).await;
    let filled = next(&device, TAB, "https://test.example/password", None).await;
    assert_eq!(filled, (vec![Password], true));
    choose(&device, page, true).await;
    let own = "https://leine-bank.example/";
    assert_eq!(next(&device, TAB, own, None).await, OVER);
}
