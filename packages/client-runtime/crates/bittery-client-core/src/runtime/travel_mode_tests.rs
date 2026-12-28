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

/// Its key is still compared when a Vault comes back. How many Items it had stays unknown, so the ones that are
/// back do not pass for all.
#[tokio::test]
async fn a_known_key_stays_without_a_number_after_a_journey() {
    let device = device().await;
    let known = |vault_id| {
        let state = device.runtime.replica.snapshot(&account()).unwrap();
        state.known_keys.get(vault_id).unwrap().clone()
    };
    let before = known(WORK);
    assert_eq!(before.item_count, Some(1));

    travel(&device, &[HOME]).await;
    let on_the_way = known(WORK);
    assert_eq!(on_the_way.item_count, None);
    assert_eq!(on_the_way.key_id, before.key_id);
    assert_eq!(known(HOME).item_count, Some(1));

    device.server.add_item(WORK, "forum", &login("Forum"));
    device.server.hide_vaults(&[]);
    device.settle().await;
    assert_eq!(known(WORK).item_count, None);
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

async fn make_vault(device: &TestRuntime) -> String {
    let new_vault = RuntimeRequest::CreateVault {
        account_id: account(),
        name: "On the way".into(),
        vault_type: crate::CreateVaultType::Personal,
        icon: "globe".into(),
        short_form: None,
        color: None,
    };
    match device.request(new_vault).await.unwrap() {
        RuntimeResponse::VaultCreationAccepted { vault_id, .. } => vault_id,
        other => panic!("expected a new Vault, got {other:?}"),
    }
}

async fn try_to_travel(device: &TestRuntime, staying: &[&str]) -> RuntimeErrorCode {
    let enable = RuntimeRequest::EnableTravelMode {
        account_id: account(),
        staying_vault_ids: staying.iter().map(|id| (*id).to_owned()).collect(),
    };
    device.request(enable).await.unwrap_err().code
}

async fn dismiss(device: &TestRuntime, operation_id: &str) {
    let dismiss = RuntimeRequest::DismissUnsavedChange {
        account_id: account(),
        operation_id: operation_id.to_owned(),
    };
    device.request(dismiss).await.unwrap();
}

/// The Server takes along what is created during a journey. So a new Vault has to be there before it.
#[tokio::test]
async fn a_new_vault_that_was_not_chosen_does_not_come_along() {
    let device = device().await;
    device.server.state().offline = true;
    let left_out = make_vault(&device).await;
    let chosen = make_vault(&device).await;
    device.accept(create(&left_out, "Diary")).await;
    device.settle().await;
    assert_eq!(
        try_to_travel(&device, &[HOME, &chosen]).await,
        RuntimeErrorCode::VaultNotCreated
    );
    assert!(!seen(&device).is_on);

    device.server.state().offline = false;
    assert_eq!(
        travel(&device, &[HOME, &chosen]).await,
        TravelModeCommandResult::Confirmed
    );
    device.wait_a_while().await;

    let mut stays = [HOME.to_owned(), chosen];
    stays.sort();
    let mut here = device.vault_ids();
    here.sort();
    assert_eq!(here, stays);
    assert_eq!(titles(&device), ["Bank"]);
    assert!(device
        .server
        .contents()
        .values()
        .any(|it| it.contains("Diary")));
}

/// Nobody could choose it any more, and what is in it would be seen on the way.
#[tokio::test]
async fn a_journey_waits_for_the_decision_about_a_refused_vault() {
    let device = device().await;
    device.server.state().refuses_new_vaults = true;
    let vault_id = make_vault(&device).await;
    device.accept(create(&vault_id, "Diary")).await;
    assert_eq!(
        try_to_travel(&device, &[HOME]).await,
        RuntimeErrorCode::VaultNotCreated
    );
    for change in device.unsaved() {
        assert_eq!(
            try_to_travel(&device, &[HOME]).await,
            RuntimeErrorCode::VaultNotCreated
        );
        dismiss(&device, &change.operation_id).await;
    }
    assert_eq!(
        travel(&device, &[HOME]).await,
        TravelModeCommandResult::Confirmed
    );
}

#[tokio::test]
async fn what_was_put_into_a_refused_vault_on_the_way_stays_until_somebody_decides() {
    let device = device().await;
    travel(&device, &[HOME]).await;
    device.server.state().offline = true;
    let vault_id = make_vault(&device).await;
    device.accept(create(&vault_id, "Ticket")).await;
    device.accept(import(&vault_id, &["One", "Two"])).await;
    device.accept(move_item("bank", &vault_id)).await;
    device.server.state().refuses_new_vaults = true;
    device.server.state().offline = false;
    device.wait_a_while().await;

    let seen = |device: &TestRuntime| {
        let unsaved = device.unsaved().into_iter();
        let unsaved = unsaved.map(|change| {
            let titles = change.items.into_iter().map(|item| item.title.unwrap());
            (change.rejection_code, titles.collect::<Vec<_>>())
        });
        unsaved.collect::<Vec<_>>()
    };
    let inside = [vec!["Ticket"], vec!["One", "Two"], vec!["Bank"]];
    let inside = inside.map(|titles| {
        let titles = titles.into_iter().map(str::to_owned).collect::<Vec<_>>();
        ("vault_not_created".to_owned(), titles)
    });
    let the_vault = ("vault_id_conflict".to_owned(), Vec::new());
    assert_eq!(seen(&device), [&[the_vault][..], &inside[..]].concat());

    // The Server says again what stays, and the Vault itself is let go first.
    device.server.hide_vaults(&[WORK]);
    device.wait_a_while().await;
    let unsaved = device.unsaved();
    dismiss(&device, &unsaved[0].operation_id).await;
    device.lock().await;
    device.enter_password(PASSWORD).await.unwrap();
    device.server.hide_vaults(&[WORK]);
    device.wait_a_while().await;
    assert_eq!(seen(&device), inside);

    let save = RuntimeRequest::SaveUnsavedChange {
        account_id: account(),
        operation_id: unsaved[1].operation_id.clone(),
        vault_id: HOME.into(),
    };
    device.accept(save).await;
    device.deliver().await;
    assert_eq!(titles(&device), ["Bank", "Ticket"]);
}

fn edit_and_move(device: &TestRuntime, item_id: &str, title: &str, place: &str) -> RuntimeRequest {
    let mut change = device.edit(item_id, title);
    if let RuntimeRequest::UpdateItem {
        target_vault_id, ..
    } = &mut change
    {
        *target_vault_id = Some(place.into());
    }
    change
}

/// They had left the refused Vault again, so only the place where they were going counts.
#[tokio::test]
async fn items_that_only_passed_through_a_refused_vault_can_be_saved() {
    let device = device().await;
    device.server.state().offline = true;
    let vault_id = make_vault(&device).await;
    let new = device.accept(create(&vault_id, "Ticket")).await;
    let train = edit_and_move(&device, &new.item_ids[0], "Train ticket", HOME);
    device.accept(train).await;
    for (title, place) in [("Wiki on the way", &*vault_id), ("Wiki at home", HOME)] {
        let wiki = edit_and_move(&device, "wiki", title, place);
        device.accept(wiki).await;
    }
    device.accept(import(&vault_id, &["One", "Two"])).await;
    device.server.state().refuses_new_vaults = true;
    device.server.state().offline = false;
    device.wait_a_while().await;

    let the_vault = device.unsaved()[0].operation_id.clone();
    dismiss(&device, &the_vault).await;
    let seen = |change: &crate::UnsavedChange| {
        let title = change.items[0].title.clone().unwrap();
        (title, change.vault_id.clone(), change.has_content)
    };
    let unsaved = device.unsaved();
    let expected = [
        ("Train ticket", HOME),
        ("Wiki at home", HOME),
        ("One", &*vault_id),
    ];
    let expected = expected.map(|(title, place)| (title.to_owned(), place.to_owned(), true));
    assert_eq!(unsaved.iter().map(seen).collect::<Vec<_>>(), expected);

    for change in &unsaved[..2] {
        let save = RuntimeRequest::SaveUnsavedChange {
            account_id: account(),
            operation_id: change.operation_id.clone(),
            vault_id: HOME.into(),
        };
        device.accept(save).await;
    }
    device.deliver().await;
    assert_eq!(
        titles(&device),
        ["Bank", "Train ticket", "Wiki", "Wiki at home"]
    );
}

/// Only what is in the refused Vault itself has no other home. Nothing else brings a Vault along.
#[tokio::test]
async fn an_item_that_left_a_refused_vault_keeps_no_other_vault_here() {
    let device = device().await;
    device.server.state().offline = true;
    let vault_id = make_vault(&device).await;
    let new = device.accept(create(&vault_id, "Ticket")).await;
    let train = edit_and_move(&device, &new.item_ids[0], "Train ticket", HOME);
    device.accept(train).await;
    device.server.state().refuses_new_vaults = true;
    device.server.state().offline = false;
    device.wait_a_while().await;
    assert_eq!(device.unsaved().len(), 2);

    // Somebody turns it on at another Device.
    device.server.hide_vaults(&[HOME]);
    device.wait_a_while().await;

    assert_eq!(device.vault_ids(), [WORK]);
    assert_eq!(titles(&device), ["Wiki"]);
    let unsaved = device.unsaved();
    assert_eq!(unsaved.len(), 1, "only the Vault: {unsaved:?}");
}

#[tokio::test]
async fn an_item_between_two_refused_vaults_stays_until_somebody_decides() {
    let device = device().await;
    travel(&device, &[HOME]).await;
    device.server.state().offline = true;
    let (one, other) = (make_vault(&device).await, make_vault(&device).await);
    let new = device.accept(create(&one, "Ticket")).await;
    let train = edit_and_move(&device, &new.item_ids[0], "Train ticket", &other);
    device.accept(train).await;
    let new = device.accept(create(&one, "Map")).await;
    for (title, place) in [("City map", &*other), ("Map of the city", HOME)] {
        let map = edit_and_move(&device, &new.item_ids[0], title, place);
        device.accept(map).await;
    }
    device.server.state().refuses_new_vaults = true;
    device.server.state().offline = false;
    device.wait_a_while().await;

    for change in device.unsaved().iter().filter(|change| !change.has_content) {
        dismiss(&device, &change.operation_id).await;
    }
    device.server.hide_vaults(&[WORK]);
    device.wait_a_while().await;

    let titles = device.unsaved().into_iter();
    let titles = titles.map(|change| change.items[0].title.clone().unwrap());
    assert_eq!(
        titles.collect::<Vec<_>>(),
        ["Train ticket", "Map of the city"]
    );
}

#[tokio::test]
async fn a_move_waits_for_a_rejected_edit_even_when_travel_hides_it() {
    let device = device().await;
    device.server.state().stalled = Some("/items/wiki".into());
    device.accept(device.edit("wiki", "Mine")).await;
    device.settle().await;
    device.server.edit_item("wiki", &login("Theirs"));
    device.server.change(|state| state.stalled = None);
    device.wait_a_while().await;
    assert_eq!(device.unsaved().len(), 1);
    assert_eq!(
        travel(&device, &[HOME]).await,
        TravelModeCommandResult::Confirmed
    );
    assert!(device.unsaved().is_empty());
    // The test transport uses an HTTPS origin. Give the local Account the Desktop origin
    // for the handoff check after the online part of this test.
    device
        .runtime
        .access()
        .accounts
        .get_mut(&account())
        .unwrap()
        .identity
        .as_mut()
        .unwrap()
        .server_url = crate::LOCAL_ORIGIN.to_owned();
    assert!(device.runtime.has_local_account());
    assert_ne!(device.runtime.pending_local_changes(), Some(0));
    assert!(!device.runtime.close_for_server_move().await);
}

#[tokio::test]
async fn move_readiness_hides_pending_work_during_travel() {
    let clean = device().await;
    let device = device().await;
    device.server.state().stalled = Some("/items/wiki".into());
    device.accept(device.edit("wiki", "Mine")).await;
    device.settle().await;
    let pending = |device: &TestRuntime| {
        let runtime = &device.runtime;
        runtime
            .access()
            .accounts
            .get_mut(&account())
            .unwrap()
            .identity
            .as_mut()
            .unwrap()
            .server_url = crate::LOCAL_ORIGIN.to_owned();
        let seen = runtime
            .shown(&ObservationRequest::RuntimeStatus { account_id: None })
            .unwrap();
        let RuntimeProjection::RuntimeStatus(status) = seen else {
            panic!()
        };
        serde_json::to_value(status).unwrap()["pendingLocalChanges"].as_u64()
    };
    assert_eq!(pending(&device), Some(1));
    device.server.hide_vaults(&[WORK]);
    device.wait_a_while().await;
    assert_eq!(titles(&device), ["Bank"]);
    assert!(device.has_pending_work());
    assert_eq!(pending(&device), None);
    assert_eq!(device.runtime.pending_local_changes(), None);

    clean.server.hide_vaults(&[WORK]);
    clean.wait_a_while().await;
    assert!(!clean.has_pending_work());
    assert_eq!(titles(&clean), titles(&device));
    assert_eq!(pending(&clean), pending(&device));
    assert!(!clean.runtime.close_for_server_move().await);
}
