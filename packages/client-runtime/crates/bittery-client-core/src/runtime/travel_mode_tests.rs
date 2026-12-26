//! What a Device keeps during a journey, and what it says about it.
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::{CredentialChange, TravelModeCommandResult};

const HOME: &str = "vault-home";
const WORK: &str = "vault-work";

async fn device() -> TestRuntime {
    let server = TestServer::new();
    server.add_vault(HOME, Holds::AsOwner);
    server.add_vault(WORK, Holds::AsOwner);
    server.add_item(HOME, "bank", &login("Bank"));
    server.add_item(WORK, "wiki", &login("Wiki"));
    TestRuntime::start(&server).await
}

async fn travel(device: &TestRuntime, staying: &[&str]) -> TravelModeCommandResult {
    let enable = RuntimeRequest::EnableTravelMode {
        account_id: account(),
        staying_vault_ids: staying.iter().map(|id| (*id).to_owned()).collect(),
    };
    let RuntimeResponse::TravelMode { result, .. } = device.request(enable).await.unwrap() else {
        panic!("expected an answer about Travel mode")
    };
    device.settle().await;
    result
}

fn titles(device: &TestRuntime) -> Vec<String> {
    let titles = device.titles().into_iter();
    titles.map(|(title, _)| title).collect()
}

/// What a host can see of Travel mode.
fn seen(device: &TestRuntime) -> crate::TravelModeProjection {
    struct Sink(Mutex<Option<crate::TravelModeProjection>>);
    impl ObservationSink for Sink {
        fn publish(&self, projection: RuntimeProjection) {
            if let RuntimeProjection::TravelMode(travel) = projection {
                *self.0.lock().unwrap() = Some(travel);
            }
        }
        fn retract(&self) {}
    }
    let sink = Arc::new(Sink(Mutex::default()));
    let request = ObservationRequest::TravelMode {
        account_id: account(),
    };
    let observed = device.runtime.observe(request, sink.clone()).unwrap();
    drop(observed);
    let seen = sink.0.lock().unwrap().take();
    seen.expect("a new observation gets what is there")
}

#[tokio::test]
async fn only_what_stays_is_left_and_nothing_says_what_is_missing() {
    let device = device().await;
    assert!(!seen(&device).is_on);

    let result = travel(&device, &[HOME]).await;

    assert_eq!(result, TravelModeCommandResult::Confirmed);
    assert_eq!(device.vault_ids(), [HOME]);
    assert_eq!(titles(&device), ["Bank"]);
    assert!(!device.disk.stored().await.contains("wiki"));
    let seen = seen(&device);
    assert!(seen.is_on);
    assert!(!serde_json::to_string(&seen).unwrap().contains("vault"));
}

/// Its key is still compared when a Vault comes back, and its Items are counted from the beginning.
#[tokio::test]
async fn a_known_key_waits_without_a_number_until_its_vault_is_back() {
    let device = device().await;
    let known = |vault_id| {
        let state = device.runtime.replica.snapshot(&account()).unwrap();
        state.known_keys.get(vault_id).unwrap().clone()
    };
    let before = known(WORK);
    assert_eq!(before.item_count, 1);

    travel(&device, &[HOME]).await;
    let on_the_way = known(WORK);
    assert_eq!(on_the_way.item_count, 0);
    assert_eq!(on_the_way.key_id, before.key_id);
    assert_eq!(known(HOME).item_count, 1);

    device.server.add_item(WORK, "forum", &login("Forum"));
    device.server.hide_vaults(&[]);
    device.settle().await;
    assert_eq!(known(WORK).item_count, 2);
    assert_eq!(known(WORK).key_id, before.key_id);
}

#[tokio::test]
async fn a_vault_that_somebody_shares_on_the_way_does_not_appear_and_an_own_new_one_does() {
    let device = device().await;
    travel(&device, &[HOME]).await;
    device.server.add_vault("vault-shared", Holds::AsMember);
    device
        .server
        .add_item("vault-shared", "plan", &login("Plan"));
    device.server.change(|state| {
        state.event(
            "vault_created",
            "vault",
            "vault-shared",
            Some("vault-shared"),
        );
    });
    device.settle().await;
    assert_eq!(titles(&device), ["Bank"]);

    let new_vault = RuntimeRequest::CreateVault {
        account_id: account(),
        name: "On the way".into(),
        vault_type: crate::CreateVaultType::Personal,
        icon: "globe".into(),
        short_form: None,
        color: None,
    };
    let answer = device.request(new_vault).await.unwrap();
    let RuntimeResponse::VaultCreationAccepted { vault_id, .. } = answer else {
        panic!("expected a new Vault")
    };
    device.deliver().await;
    device.accept(create(&vault_id, "Hotel")).await;
    device.deliver().await;

    assert_eq!(titles(&device), ["Bank", "Hotel"]);
    assert_eq!(device.vault_ids().len(), 2);
    assert!(!device.disk.stored().await.contains("plan"));
}

#[tokio::test]
async fn a_locked_device_that_is_online_gives_up_what_does_not_stay() {
    let device = device().await;
    device.lock().await;
    device.server.hide_vaults(&[WORK]);

    device.advance(16 * 60_000).await;

    assert!(!device.disk.stored().await.contains("wiki"));
    device.enter_password(PASSWORD).await.unwrap();
    device.settle().await;
    assert_eq!(device.vault_ids(), [HOME]);
}

#[tokio::test]
async fn a_lost_answer_is_found_out() {
    let device = device().await;
    device.server.state().lose_replies = 1;
    assert_eq!(
        travel(&device, &[HOME]).await,
        TravelModeCommandResult::Confirmed
    );
    // Another journey needs the master password first.
    assert_eq!(
        travel(&device, &[]).await,
        TravelModeCommandResult::RetryRequired
    );
    assert_eq!(device.vault_ids(), [HOME]);
    device.server.state().offline = true;
    assert_eq!(
        travel(&device, &[HOME]).await,
        TravelModeCommandResult::Uncertain
    );
}

/// The keys of all own Vaults have to be wrapped again, and the Server does not name them all.
#[tokio::test]
async fn new_credentials_wait_until_every_vault_is_back() {
    let device = device().await;
    travel(&device, &[HOME]).await;
    let change = RuntimeRequest::ChangeCredentials {
        account_id: account(),
        current_master_password: PASSWORD.into(),
        change: CredentialChange::MasterPassword {
            new_master_password: "another password".into(),
        },
    };
    let refused = device.request(change).await.unwrap_err();
    assert_eq!(refused.code, RuntimeErrorCode::TravelModeOn);
}

/// The Server takes what was changed before the journey, and says nothing more about its Vault.
#[tokio::test]
async fn an_edit_that_arrives_on_a_journey_is_saved() {
    let device = device().await;
    device.server.state().offline = true;
    device.accept(device.edit("wiki", "Wiki, mine")).await;
    device.settle().await;
    device.server.state().offline = false;
    device.server.hide_vaults(&[WORK]);
    device.wait_a_while().await;
    assert!(device.server.contents()["wiki"].contains("Wiki, mine"));
    assert_eq!(titles(&device), ["Bank"]);

    // Somebody else goes on with it.
    let theirs = login("Wiki, mine and theirs");
    device.server.edit_item("wiki", &theirs);
    device.server.hide_vaults(&[]);
    device.wait_a_while().await;

    assert!(titles(&device).contains(&"Wiki, mine and theirs".into()));
    assert!(device.unsaved().is_empty());
}
