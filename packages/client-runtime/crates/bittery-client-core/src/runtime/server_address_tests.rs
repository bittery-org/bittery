//! What the secret part of the address of a Server changes, and what it does not. The fake Server asks
//! for it with every request, so all the other tests show that it is always there.
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::server_address::{picture_key, DoorSecret};

const VAULT: &str = "vault-home";
const NEW_DOOR: &str = "wwww-xxxx-yyyy-zzzz-2345";

async fn device() -> TestRuntime {
    let server = TestServer::new();
    server.add_vault(VAULT, Holds::AsOwner);
    server.add_item(VAULT, "bank", &login("Bank"));
    TestRuntime::start(&server).await
}

/// The address on a new Emergency Kit.
async fn passed_on(device: &TestRuntime) -> Result<String, RuntimeError> {
    let new_key = RuntimeRequest::PrepareAccountKey {
        account_id: account(),
        current_master_password: PASSWORD.into(),
        kind: crate::AccountKeyKind::RecoveryKey,
    };
    match device.request(new_key).await? {
        RuntimeResponse::AccountKeyPrepared { kit, .. } => Ok(kit.server_url),
        other => panic!("expected a kit, got {other:?}"),
    }
}

fn sign_in_with(door: &str) -> RuntimeRequest {
    let RuntimeRequest::SignIn {
        email,
        master_password,
        secret_key,
        ..
    } = full_sign_in(PASSWORD)
    else {
        unreachable!("it is a sign-in")
    };
    RuntimeRequest::SignIn {
        server_url: format!("{HOME_SERVER}/open#{door}"),
        email,
        master_password,
        secret_key,
        insecure_transport_confirmed: false,
    }
}

async fn stored_secret(device: &TestRuntime) -> Option<String> {
    let account_id = account();
    let state = device.runtime.require_snapshot(&account_id).unwrap();
    let storage = &device.runtime.platform_storage;
    let metadata = storage.load_account_metadata(&account_id, &state.incarnation);
    let metadata = metadata.await.unwrap().unwrap();
    assert_eq!(metadata.normalized_server_url, HOME_SERVER);
    metadata.door.map(|door| door.shown())
}

#[tokio::test]
async fn a_new_secret_leaves_the_account_its_keys_and_its_changes_as_they_were() {
    let device = device().await;
    let before = device.runtime.require_snapshot(&account()).unwrap();
    device.server.state().door = NEW_DOOR.into();
    device.accept(device.edit("bank", "Not sent yet")).await;
    device.advance(60_000).await;

    // The Account stays open, and nothing of it is given up or refused.
    let status = device.status();
    assert_eq!(status.access, AccountAccessState::Unlocked);
    assert_eq!(
        status.waiting_reason,
        Some(AccountWaitingReason::ServerClosed)
    );
    assert_eq!((status.unsent_changes, status.unsaved_changes), (1, 0));

    // Whoever has only the old address cannot make this Device forget the one that worked.
    let refused = device
        .request(sign_in_with("aaaa-aaaa-aaaa-aaaa-aaaa"))
        .await;
    assert_eq!(refused.unwrap_err().code, RuntimeErrorCode::ServerClosed);
    assert_eq!(stored_secret(&device).await.as_deref(), Some(DOOR));

    device.request(sign_in_with(NEW_DOOR)).await.unwrap();
    device.deliver().await;
    assert_eq!(stored_secret(&device).await.as_deref(), Some(NEW_DOOR));
    let status = device.status();
    assert_eq!((status.waiting_reason, status.unsent_changes), (None, 0));
    let after = device.runtime.require_snapshot(&account()).unwrap();
    assert_eq!(
        (&after.account_id, &after.user_id),
        (&before.account_id, &before.user_id)
    );
    assert!(after.trusted_keys().eq(before.trusted_keys()));
    assert_eq!(device.titles()[0].0, "Not sent yet");
    assert_eq!(
        device.runtime.replica.snapshots().len(),
        1,
        "it is no second Account"
    );
}

/// The Server cannot say whether the password is right, so it is the same as no connection.
#[tokio::test]
async fn a_locked_account_still_opens_with_what_is_here() {
    let device = device().await;
    device.lock().await;
    device.server.state().door = NEW_DOOR.into();
    device.enter_password(PASSWORD).await.unwrap();
    assert_eq!(device.titles()[0].0, "Bank");
    device.settle().await;
    let reason = device.status().waiting_reason;
    assert_eq!(reason, Some(AccountWaitingReason::ServerClosed));
}

#[tokio::test]
async fn only_what_somebody_passes_on_shows_the_secret() {
    let device = device().await;
    let status = device.status();
    let shown = status.display_identity.clone().unwrap();
    assert_eq!(shown.server_url, HOME_SERVER);
    let key = picture_key(DoorSecret::parse(DOOR).as_ref());
    assert_eq!(shown.picture_key, key);
    assert!(!format!("{status:?}").contains(DOOR));
    let request = sign_in_with(DOOR);
    assert!(!format!("{request:?}").contains(DOOR));

    let whole = format!("{HOME_SERVER}/open#{DOOR}");
    assert_eq!(passed_on(&device).await.unwrap(), whole);
}

/// The secret comes from the Server, and the place is where this Device has reached it.
#[tokio::test]
async fn a_browser_passes_on_the_address_that_it_uses_itself() {
    let device = device().await;
    let state = device.runtime.require_snapshot(&account()).unwrap();
    let storage = &device.runtime.platform_storage;
    let metadata = storage.load_account_metadata(&state.account_id, &state.incarnation);
    let mut metadata = metadata.await.unwrap().unwrap();
    metadata.door = None;
    storage.store_account_metadata(&metadata).await.unwrap();
    device.server.state().has_cookie = true;

    let whole = format!("{HOME_SERVER}/open#{DOOR}");
    assert_eq!(passed_on(&device).await.unwrap(), whole);

    let official = RuntimeRequest::ReadServerAddress {
        account_id: account(),
    };
    let RuntimeResponse::ServerAddress { address, .. } = device.request(official).await.unwrap()
    else {
        panic!("expected the address of the Server")
    };
    assert_eq!(
        &*address,
        format!("https://official.example.test/open#{DOOR}")
    );
}

#[tokio::test]
async fn a_host_gets_the_address_of_a_picture_that_opens() {
    let device = device().await;
    let key = picture_key(DoorSecret::parse(DOOR).as_ref()).unwrap();
    let sign = format!("{HOME_SERVER}/favicon/example.com");
    let opened = device.runtime.picture_address(sign.clone());
    assert_eq!(opened, format!("{sign}?k={key}"));
    assert_eq!(device.runtime.picture_address(opened.clone()), opened);
    for foreign in [
        "https://example.com/favicon/a",
        "https://vault.example.test.evil/cdn/a/b/c",
    ] {
        assert_eq!(device.runtime.picture_address(foreign.into()), foreign);
    }
}
