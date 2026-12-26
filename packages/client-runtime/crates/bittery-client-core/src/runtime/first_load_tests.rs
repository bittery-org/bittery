//! A Device that has just been signed in and has nothing of the Account yet.
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::protocol::ItemPlace;
use std::collections::BTreeMap;

const HOME: &str = "vault-home";

/// How many Items the last answer of each kind has, and nothing before the first one.
#[derive(Default)]
struct Shown(Mutex<BTreeMap<&'static str, usize>>);

impl ObservationSink for Shown {
    fn publish(&self, projection: RuntimeProjection) {
        let (kind, count) = match projection {
            RuntimeProjection::Items(items) => ("items", items.items.len()),
            RuntimeProjection::ItemsUpdate(update) => match update.items {
                Some(items) => ("items", items.len()),
                None => return,
            },
            RuntimeProjection::ItemList(list) => {
                let rows = list.sections.iter().map(|section| section.items.len());
                ("list", rows.sum())
            }
            RuntimeProjection::ItemPlaces(places) => ("places", places.item_count as usize),
            other => panic!("nobody asked for {other:?}"),
        };
        self.0.lock().unwrap().insert(kind, count);
    }
    fn retract(&self) {}
}

struct NewDevice {
    device: TestRuntime,
    shown: Arc<Shown>,
    _observations: Vec<Arc<ObservationHandle>>,
}

/// Signs in and looks at everything that a host shows, as soon as the Account is open.
async fn signed_in(server: &Arc<TestServer>, before: impl FnOnce(&mut ServerState)) -> NewDevice {
    let device = TestRuntime::empty(server).await;
    server.change(before);
    let _signing_in = device.begin(full_sign_in(PASSWORD), None);
    device.settle().await;
    let account_id = status(&device).account_id;
    let shown = Arc::new(Shown::default());
    let requests = [
        ObservationRequest::Items {
            account_id: account_id.clone(),
        },
        ObservationRequest::ItemList {
            account_id: account_id.clone(),
            place: ItemPlace::Everything,
            sorting: None,
            utc_offset_minutes: 0,
        },
        ObservationRequest::ItemPlaces { account_id },
    ];
    let observations = requests.map(|request| {
        let observed = device.runtime.observe(request, shown.clone());
        observed.expect("the Account is open")
    });
    NewDevice {
        device,
        shown,
        _observations: observations.into(),
    }
}

fn status(device: &TestRuntime) -> crate::AccountStatus {
    let request = ObservationRequest::RuntimeStatus { account_id: None };
    let RuntimeProjection::RuntimeStatus(status) = device.runtime.shown(&request).unwrap() else {
        unreachable!()
    };
    let account = status.accounts.into_iter().next().expect("an Account");
    assert_eq!(account.access, AccountAccessState::Unlocked);
    account
}

impl NewDevice {
    /// Step by step, because each request may take half a minute before the next one begins.
    async fn wait_for_minutes(&self, minutes: u32) {
        for _ in 0..minutes * 6 {
            self.device.advance(10_000).await;
        }
    }

    fn shows(&self) -> Vec<(&'static str, usize)> {
        let shown = self.shown.0.lock().unwrap();
        shown.iter().map(|(kind, count)| (*kind, *count)).collect()
    }

    /// What a host is told about the Server. The inner one says since when everything was here.
    fn offline(&self) -> Option<Option<String>> {
        let offline = status(&self.device).offline;
        offline.map(|offline| offline.complete_at)
    }
}

fn all(count: usize) -> Vec<(&'static str, usize)> {
    vec![("items", count), ("list", count), ("places", count)]
}

fn server() -> Arc<TestServer> {
    let server = TestServer::new();
    server.add_vault(HOME, Holds::AsOwner);
    server
}

fn stall(state: &mut ServerState) {
    state.stalled = Some("/sync/".into());
}

#[tokio::test]
async fn nothing_is_shown_before_the_first_load_has_brought_it() {
    let server = server();
    server.add_item(HOME, "bank", &login("Bank"));
    let new = signed_in(&server, stall).await;
    assert_eq!(new.shows(), []);
    new.device.advance(20_000).await;
    assert_eq!(new.shows(), []);
    assert_eq!(new.offline(), None);

    server.change(|state| state.stalled = None);
    new.device.settle().await;
    assert_eq!(new.shows(), all(1));
}

#[tokio::test]
async fn an_empty_account_is_empty_once_it_is_loaded() {
    let server = server();
    let new = signed_in(&server, stall).await;
    assert_eq!(new.shows(), []);
    server.change(|state| state.stalled = None);
    new.device.settle().await;
    assert_eq!(new.shows(), all(0));
    assert_eq!(new.offline(), None);
}

/// The Server answers nothing at all, or only that it cannot. Then the person hears that nothing is here yet.
#[tokio::test]
async fn a_first_load_that_fails_does_not_go_on_for_ever() {
    let failures: [fn(&mut ServerState); 2] = [stall, |state| state.sync_fails = true];
    for fail in failures {
        let server = server();
        server.add_item(HOME, "bank", &login("Bank"));
        let new = signed_in(&server, fail).await;
        new.wait_for_minutes(2).await;
        assert_eq!(new.shows(), all(0));
        assert_eq!(new.offline(), Some(None));

        server.change(|state| (state.stalled, state.sync_fails) = (None, false));
        new.wait_for_minutes(1).await;
        assert_eq!(new.shows(), all(1));
        assert_eq!(new.offline(), None);
    }
}

/// Nobody waits for the first load to begin something.
#[tokio::test]
async fn what_somebody_makes_before_everything_is_here_is_shown() {
    let server = server();
    server.add_item(HOME, "bank", &login("Bank"));
    let new = signed_in(&server, stall).await;
    let account_id = status(&new.device).account_id;
    let create = RuntimeRequest::CreateVault {
        account_id: account_id.clone(),
        name: "New".into(),
        vault_type: crate::CreateVaultType::Personal,
        icon: "house".into(),
        short_form: None,
        color: None,
    };
    let created = new.device.request(create).await.unwrap();
    let RuntimeResponse::VaultCreationAccepted { vault_id, .. } = created else {
        panic!("the Vault is accepted")
    };
    // It is on its way, and that still does not mean that the Account is empty.
    assert_eq!(new.shows(), []);
    // The first attempt to load ends without an answer, and then the Vault goes out.
    for _ in 0..4 {
        new.device.advance(10_000).await;
    }
    assert_eq!(new.shows(), all(0));
    assert_eq!(new.offline(), None);
    let create = RuntimeRequest::CreateItem {
        account_id,
        vault_id,
        draft: login("Made here"),
    };
    new.device.accept(create).await;
    assert_eq!(new.shows(), all(1));

    server.change(|state| state.stalled = None);
    new.device.settle().await;
    assert_eq!(new.shows(), all(2));
}
