//! What a server gets that asks who somebody is before it shows a page.
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::{
    protocol::{PageValue, ServerLogins, ServerSignIn},
    ItemDraft,
};

const STAGE: &str = "https://stage.leine-bank.example";

async fn device() -> TestRuntime {
    let server = TestServer::new();
    server.add_vault("home", Holds::AsOwner);
    for (item_id, address) in [
        ("stage", "https://stage.leine-bank.example/admin"),
        ("typed", "stage.leine-bank.example"),
        ("bank", "https://leine-bank.example"),
        ("www", "https://www.stage.leine-bank.example"),
        ("port", "https://stage.leine-bank.example:8443"),
        ("local", "http://localhost:3000"),
        ("photos", "http://nas.fritz.box:5000"),
        ("printer", "http://drucker.fritz.box"),
    ] {
        let mut draft = login(item_id);
        if let ItemDraft::Login(login) = &mut draft {
            login.url = Some(address.into());
        }
        server.add_item("home", item_id, &draft);
    }
    TestRuntime::start(&server).await
}

async fn find(device: &TestRuntime, address: &str) -> ServerLogins {
    let request = RuntimeRequest::FindServerLogins {
        address: address.into(),
        account_id: Some(account()),
    };
    match device.request(request).await {
        Ok(RuntimeResponse::ServerLogins { answer }) => answer,
        other => panic!("expected logins, got {other:?}"),
    }
}

async fn ids(device: &TestRuntime, address: &str) -> Vec<String> {
    let logins = find(device, address).await.logins.into_iter();
    let mut ids: Vec<_> = logins.map(|login| login.item_id).collect();
    ids.sort_unstable();
    ids
}

fn by_itself(address: &str, item_id: Option<&str>) -> RuntimeRequest {
    RuntimeRequest::SetServerSignIn {
        account_id: account(),
        address: address.into(),
        item_id: item_id.map(Into::into),
    }
}

async fn use_login(
    device: &TestRuntime,
    item_id: &str,
    address: &str,
) -> Result<Vec<PageValue>, RuntimeErrorCode> {
    let request = RuntimeRequest::UseServerLogin {
        account_id: account(),
        item_id: item_id.into(),
        address: address.into(),
    };
    match device.request(request).await {
        Ok(RuntimeResponse::FilledIn { values, .. }) => {
            Ok(values.iter().map(|it| it.value).collect())
        }
        Ok(other) => panic!("expected values, got {other:?}"),
        Err(error) => Err(error.code),
    }
}

#[tokio::test]
async fn only_a_login_for_exactly_this_host_and_port_counts() {
    let device = device().await;
    assert_eq!(ids(&device, STAGE).await, ["stage", "typed"]);
    assert_eq!(
        ids(&device, "https://stage.leine-bank.example:8443/").await,
        ["port"]
    );
    assert_eq!(ids(&device, "http://localhost:3000/").await, ["local"]);
    assert_eq!(ids(&device, "http://nas.fritz.box:5000/").await, ["photos"]);
    assert_eq!(ids(&device, "http://drucker.fritz.box/").await, ["printer"]);
    for other in [
        "http://nas.fritz.box:8080",
        "http://nas.fritz.box",
        "http://localhost:3001",
        "https://other.leine-bank.example",
        "https://stage.leine-bank.example.evil.example",
        "about:blank",
    ] {
        assert!(ids(&device, other).await.is_empty(), "{other}");
    }

    let both = Ok(vec![PageValue::UserName, PageValue::Password]);
    assert_eq!(use_login(&device, "stage", STAGE).await, both);
    // A page of the same domain gets it, and this server does not.
    for item_id in ["bank", "www", "port", "nobody"] {
        let refused = use_login(&device, item_id, STAGE).await;
        assert_eq!(refused, Err(RuntimeErrorCode::AccessDenied), "{item_id}");
    }
    device.lock().await;
    assert!(use_login(&device, "stage", STAGE).await.is_err());
}

#[tokio::test]
async fn by_itself_only_where_somebody_wants_it_and_only_with_encryption() {
    let device = device().await;
    assert!(find(&device, STAGE).await.own.is_none());
    let page = "https://stage.leine-bank.example/admin?token=never-kept";
    device
        .request(by_itself(page, Some("stage")))
        .await
        .unwrap();
    let open = "http://stage.leine-bank.example";
    let refused = device.request(by_itself(open, Some("stage"))).await;
    assert_eq!(refused.unwrap_err().code, RuntimeErrorCode::AccessDenied);

    device.lock().await;
    let device = device.crash_and_restart().await;
    assert!(!device
        .everything_stored()
        .await
        .contains("stage.leine-bank"));
    device.unlock().await;
    let own = Some(ServerSignIn {
        account_id: account(),
        website: STAGE.into(),
        item_id: "stage".into(),
    });
    assert!(find(&device, STAGE).await.own == own);
    assert!(find(&device, open).await.own.is_none());
    let other = "https://stage.leine-bank.example:8443";
    assert!(find(&device, other).await.own.is_none());

    // The Login is in the Trash, or somebody takes it back.
    let trash = RuntimeRequest::TrashItem {
        account_id: account(),
        item_id: "stage".into(),
    };
    device.accept(trash).await;
    assert!(find(&device, STAGE).await.own.is_none());
    device.request(by_itself(STAGE, None)).await.unwrap();
    let account_id = account();
    let read = RuntimeRequest::ReadServerSignIns { account_id };
    match device.request(read).await {
        Ok(RuntimeResponse::ServerSignIns { own }) => assert!(own.is_empty()),
        other => panic!("expected websites, got {other:?}"),
    }
}
