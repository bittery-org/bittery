//! The name of a person and their Emergency Kit.
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::{AccountKeyKind, EmergencyKit};

async fn device() -> TestRuntime {
    let server = TestServer::new();
    server.add_vault("vault-home", Holds::AsOwner);
    TestRuntime::start(&server).await
}

fn change_name(name: &str) -> RuntimeRequest {
    RuntimeRequest::ChangeName {
        account_id: account(),
        name: name.into(),
    }
}

fn shown_name(device: &TestRuntime) -> String {
    device.status().display_identity.unwrap().name
}

/// How many requests changed something at the Server.
fn told(device: &TestRuntime) -> usize {
    let state = device.server.state();
    let changes = state.received.iter().filter(|it| it.method != "GET");
    changes.count()
}

async fn read(device: &TestRuntime) -> crate::protocol::CurrentUserData {
    let account_id = account();
    let request = RuntimeRequest::ReadCurrentUser { account_id };
    match device.request(request).await.unwrap() {
        RuntimeResponse::CurrentUser { user } => user,
        other => panic!("expected the User, got {other:?}"),
    }
}

async fn check(device: &TestRuntime, typed: &str) -> Result<bool, RuntimeError> {
    let request = RuntimeRequest::CheckEmergencyKit {
        account_id: account(),
        last_characters: typed.into(),
    };
    Ok(match device.request(request).await? {
        RuntimeResponse::EmergencyKitChecked { is_right } => is_right,
        other => panic!("expected an answer, got {other:?}"),
    })
}

#[tokio::test]
async fn a_new_name_is_shown_at_once_and_after_a_new_start() {
    let device = device().await;
    device.request(change_name("  Karla Nord ")).await.unwrap();
    assert_eq!(device.server.state().name, "Karla Nord");
    assert_eq!(shown_name(&device), "Karla Nord");
    let device = device.crash_and_restart().await;
    assert_eq!(shown_name(&device), "Karla Nord");

    // Changed on another device.
    device.unlock().await;
    device.server.state().name = "Karla Süd".into();
    read(&device).await;
    assert_eq!(shown_name(&device), "Karla Süd");
}

#[tokio::test]
async fn a_name_that_the_server_would_refuse_is_not_sent() {
    let device = device().await;
    let before = told(&device);
    for wrong in ["", "   ", "Kar\u{7}la", &"x".repeat(101)] {
        assert!(device.request(change_name(wrong)).await.is_err());
    }
    assert_eq!(told(&device), before);
    device.server.state().offline = true;
    let error = device.request(change_name("Karla")).await.unwrap_err();
    assert_eq!(error.code, RuntimeErrorCode::ConnectionRequired);
    assert_eq!(shown_name(&device), "User One");
}

#[tokio::test]
async fn only_the_right_characters_count_as_having_the_kit() {
    let device = device().await;
    let before = told(&device);
    for wrong in ["", "WXYZ", "WXYZ3", "RSTUV", "-WXYZ2", SECRET_KEY] {
        assert!(!check(&device, wrong).await.unwrap(), "{wrong}");
    }
    assert_eq!(told(&device), before, "the Server hears nothing about it");
    assert_eq!(read(&device).await.kit_checked_at, None);

    assert!(check(&device, " wxyz2 ").await.unwrap());
    let user = read(&device).await;
    assert!(user.kit_checked_at.is_some());
    assert!(user.recovery_key_created_at.is_some());
    let sent = format!("{:?}", device.server.state().received);
    assert!(!sent.contains("WXYZ2"));

    device.server.state().offline = true;
    let error = check(&device, "WXYZ2").await.unwrap_err();
    assert_eq!(error.code, RuntimeErrorCode::ConnectionRequired);
}

/// The sheet of a new Recovery Key has the Secret Key that stays, and one of a new Secret Key has no
/// Recovery Key, because that ends.
#[tokio::test]
async fn a_new_kit_names_every_key_that_will_count() {
    let device = device().await;
    let kit = async |kind| {
        let request = RuntimeRequest::PrepareAccountKey {
            account_id: account(),
            current_master_password: PASSWORD.into(),
            kind,
        };
        match device.request(request).await.unwrap() {
            RuntimeResponse::AccountKeyPrepared { key, kit } => (key, kit),
            other => panic!("expected a key, got {other:?}"),
        }
    };
    let (recovery_key, recovery) = kit(AccountKeyKind::RecoveryKey).await;
    assert_eq!(recovery.secret_key.as_deref(), Some(SECRET_KEY));
    assert_eq!(recovery.recovery_key, Some(recovery_key));
    assert_eq!(recovery.email, EMAIL);
    let (secret_key, secret) = kit(AccountKeyKind::SecretKey).await;
    assert_eq!(secret.secret_key, Some(secret_key));
    assert_eq!(secret.recovery_key, None);

    // A person without an Account on this Device reads it.
    let new_device = TestRuntime::empty(&device.server).await;
    let written = RuntimeRequest::WriteEmergencyKit {
        kit: recovery.clone(),
    };
    let RuntimeResponse::EmergencyKitWritten { text } = new_device.request(written).await.unwrap()
    else {
        panic!("the kit is written")
    };
    let read = async |text: &str| {
        let request = RuntimeRequest::ReadEmergencyKit { text: text.into() };
        match new_device.request(request).await.unwrap() {
            RuntimeResponse::EmergencyKitRead { kit } => kit,
            other => panic!("expected a kit, got {other:?}"),
        }
    };
    assert_eq!(read(&text).await, Some::<EmergencyKit>(recovery));
    assert_eq!(read("https://somewhere.example").await, None);
}
