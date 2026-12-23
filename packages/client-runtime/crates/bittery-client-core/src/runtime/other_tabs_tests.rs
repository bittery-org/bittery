//! Two tabs of one browser: two Runtimes over one stored Replica and one `localStorage`, each with
//! its own `sessionStorage`. Nothing here sends a message between them, as if every one was missed.
use super::operation_fixtures::*;
use super::*;
use crate::{
    platform_storage::{QuickUnlockDocument, SerializedPlatformStorageExecutor},
    protocol::Incarnation,
    test_fixtures::TEST_VAULT_ID,
};
use async_trait::async_trait;

struct TabStorage {
    browser: Arc<MemoryPlatform>,
    tab: Arc<MemoryPlatform>,
}

#[async_trait]
impl SerializedPlatformStorageExecutor for TabStorage {
    async fn invoke(&self, request: Zeroizing<String>) -> Result<Zeroizing<String>, RuntimeError> {
        let value: serde_json::Value = serde_json::from_str(&request).unwrap();
        let storage = if value["area"] == "sessionSecret" {
            &self.tab
        } else {
            &self.browser
        };
        storage.invoke(request).await
    }
}

/// The Web Lock that lets one tab at a time talk to the Server.
struct TabLock(Arc<tokio::sync::Mutex<()>>);

#[async_trait]
impl LocalDatabases for TabLock {
    async fn open(&self) -> Result<(), RuntimeError> {
        Ok(())
    }
    async fn claim(&self) -> Result<(), RuntimeError> {
        Ok(())
    }
    async fn recreate(&self) -> Result<(), RuntimeError> {
        Ok(())
    }
    async fn turn(&self, _: &AccountId) -> Option<Turn> {
        Some(Box::new(Arc::clone(&self.0).lock_owned().await))
    }
}

#[derive(Default)]
struct Shown(Mutex<Option<RuntimeProjection>>);

impl ObservationSink for Shown {
    fn publish(&self, projection: RuntimeProjection) {
        *self.0.lock().unwrap() = Some(projection);
    }
}

struct Tab {
    runtime: Arc<Runtime>,
    account_id: AccountId,
    status: Arc<Shown>,
    items: Arc<Shown>,
    _observations: Vec<Arc<crate::ObservationHandle>>,
}

impl Tab {
    fn new(runtime: Arc<Runtime>, account_id: AccountId) -> Self {
        let status = Arc::new(Shown::default());
        let items = Arc::new(Shown::default());
        let observations = vec![
            runtime
                .observe(
                    ObservationRequest::RuntimeStatus { account_id: None },
                    status.clone(),
                )
                .unwrap(),
            runtime
                .observe(
                    ObservationRequest::Items {
                        account_id: account_id.clone(),
                    },
                    items.clone(),
                )
                .unwrap(),
        ];
        Self {
            runtime,
            account_id,
            status,
            items,
            _observations: observations,
        }
    }

    fn access(&self) -> Option<AccountAccessState> {
        match self.status.0.lock().unwrap().as_ref() {
            Some(RuntimeProjection::RuntimeStatus(status)) => {
                status.accounts.first().map(|account| account.access)
            }
            _ => None,
        }
    }

    fn item_count(&self) -> usize {
        match self.items.0.lock().unwrap().as_ref() {
            Some(RuntimeProjection::Items(items)) => items.items.len(),
            _ => 0,
        }
    }

    async fn request(&self, request: RuntimeRequest) -> RuntimeResponse {
        self.runtime
            .request(request, RequestCancellation::new())
            .await
            .unwrap()
    }

    /// Whether the page has to start again.
    async fn recheck(&self) -> bool {
        match self.request(RuntimeRequest::RecheckDevice).await {
            RuntimeResponse::DeviceRechecked {
                restart_required,
                behind,
            } => {
                assert!(!behind, "nothing else runs in this tab");
                restart_required
            }
            other => panic!("expected DeviceRechecked, got {other:?}"),
        }
    }

    async fn lock(&self) {
        self.request(RuntimeRequest::Lock {
            account_id: self.account_id.clone(),
        })
        .await;
    }

    async fn unlock(&self) {
        self.runtime.unlock_account(&self.account_id).await.unwrap();
        self.runtime
            .note_local_unlock_completed(&self.account_id)
            .await;
    }

    async fn use_the_page(&self) {
        self.request(RuntimeRequest::RecordActivity {
            account_id: self.account_id.clone(),
            kind: crate::ActivityKind::Interaction,
        })
        .await;
    }

    async fn create_item(&self) {
        self.request(RuntimeRequest::CreateItem {
            account_id: self.account_id.clone(),
            vault_id: TEST_VAULT_ID.to_owned(),
            draft: draft(),
        })
        .await;
    }
}

struct Browser {
    first: Tab,
    second: Tab,
    server: Arc<FakeServer>,
    clock: Arc<TestClock>,
    /// Whoever holds it has the turn.
    lock: Arc<tokio::sync::Mutex<()>>,
}

/// One Account that is unlocked in two tabs.
async fn browser() -> Browser {
    let harness = seeded(true).await;
    store_installation(&harness.runtime, &harness.account_id).await;
    super::teardown_tests::install_empty_cleanup_ports(&harness.runtime);
    let second = Runtime::with_test_dispatch_environment(
        harness.replica.clone(),
        Arc::new(TabStorage {
            browser: harness.platform.clone(),
            tab: MemoryPlatform::new(),
        }),
        harness.server.clone(),
        auth_config(),
        harness.clock.clone(),
        harness.timer.clone(),
    );
    super::teardown_tests::install_empty_cleanup_ports(&second);
    second
        .replica()
        .load(&harness.account_id)
        .await
        .unwrap()
        .unwrap();
    second.unlock_account(&harness.account_id).await.unwrap();
    store_session(&second, &harness.account_id, FIRST_TOKEN).await;
    let lock = Arc::new(tokio::sync::Mutex::new(()));
    for runtime in [&harness.runtime, &second] {
        runtime.install_local_databases(Arc::new(TabLock(Arc::clone(&lock))));
        runtime
            .note_local_unlock_completed(&harness.account_id)
            .await;
    }
    Browser {
        first: Tab::new(harness.runtime, harness.account_id.clone()),
        second: Tab::new(second, harness.account_id),
        server: harness.server,
        clock: harness.clock,
        lock,
    }
}

/// What a Sign-in leaves in the browser, so that a lock and a Sign-out differ.
async fn store_installation(runtime: &Runtime, account_id: &AccountId) {
    let storage = &runtime.platform_storage;
    storage
        .store_device_catalog(
            &DeviceCatalogDocument::new(vec![DeviceCatalogAccount {
                account_id: account_id.clone(),
                active_incarnation: Some(Incarnation::from(INCARNATION)),
                removal_pending: false,
                pending_install: None,
            }])
            .unwrap(),
        )
        .await
        .unwrap();
    storage
        .store_device_key(&DeviceKeyDocument::new([7; 32]))
        .await
        .unwrap();
    storage
        .store_quick_unlock(
            &QuickUnlockDocument::new(
                account_id.clone(),
                Incarnation::from(INCARNATION),
                bittery_crypto_core::EncryptedData {
                    ciphertext: "ciphertext".into(),
                    iv: "iv".into(),
                    algorithm: "AES-GCM-AAD-V1".into(),
                },
                "A3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2".into(),
                START_MS,
                Some(START_MS),
                false,
            )
            .unwrap(),
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn a_tab_that_slept_through_several_locks_locks_and_leaves_the_open_tab_alone() {
    let Browser { first, second, .. } = browser().await;
    first.create_item().await;
    second.recheck().await;
    assert_eq!(second.item_count(), 1);

    first.lock().await;
    first.unlock().await;
    first.lock().await;
    first.unlock().await;
    assert_eq!(second.access(), Some(AccountAccessState::Unlocked));

    assert!(!second.recheck().await);
    assert_eq!(second.access(), Some(AccountAccessState::Locked));
    assert!(second
        .runtime
        .projection(&ObservationRequest::Items {
            account_id: second.account_id.clone()
        })
        .is_err());
    assert!(!first.recheck().await);
    assert_eq!(first.access(), Some(AccountAccessState::Unlocked));

    second.unlock().await;
    second.create_item().await;
    first.recheck().await;
    assert_eq!(first.item_count(), 2);
}

#[tokio::test]
async fn a_sign_out_a_removal_and_a_wipe_take_the_access_of_every_tab() {
    let account_id = AccountId::from(ACCOUNT);
    for ending in [
        RuntimeRequest::SignOut {
            account_id: account_id.clone(),
        },
        RuntimeRequest::RemoveAccount { account_id },
        RuntimeRequest::Wipe,
    ] {
        let Browser { first, second, .. } = browser().await;
        first.request(ending).await;

        assert!(
            second.recheck().await,
            "only a new start shows what is left"
        );
        assert_ne!(second.access(), Some(AccountAccessState::Unlocked));
        assert!(!second
            .runtime
            .has_live_master_unlock_key(&second.account_id, &Incarnation::from(INCARNATION)));
        assert!(second
            .runtime
            .platform_storage
            .load_current_session(&second.account_id, &Incarnation::from(INCARNATION))
            .await
            .unwrap()
            .is_none());
    }
}

#[tokio::test]
async fn both_tabs_edit_and_every_change_is_sent_once() {
    let Browser {
        first,
        second,
        server,
        ..
    } = browser().await;
    let tabs = [&first, &second];
    let drivers = tabs.map(|tab| tokio::spawn(Arc::clone(&tab.runtime).run_operation_dispatch()));
    tokio::join!(first.create_item(), second.create_item());
    first.create_item().await;
    settle().await;

    assert_eq!(server.created_items().len(), 3);
    assert_eq!(server.create_requests().len(), 3);
    for tab in tabs {
        tab.recheck().await;
        assert_eq!(tab.item_count(), 3);
        let stored = tab.runtime.replica.snapshot(&tab.account_id).unwrap();
        assert!(stored.operations.is_empty());
        tab.runtime.close().await;
    }
    for driver in drivers {
        driver.await.unwrap();
    }
}

/// An import into a new Vault relies on the Sync before it, also while another tab has the turn.
#[tokio::test]
async fn a_request_does_not_overtake_the_work_that_waits_for_its_turn() {
    let Browser { first, lock, .. } = browser().await;
    first.create_item().await;
    let other_tab = lock.lock().await;
    let mut sending = Box::pin(first.runtime.dispatch_eligible_operations());
    let mut request = Box::pin(first.create_item());
    for _ in 0..50 {
        assert!(is_pending(&mut sending).await);
        assert!(is_pending(&mut request).await);
    }
    drop(other_tab);
    sending.await;
    request.await;
}

async fn is_pending<F: std::future::Future + Unpin>(future: &mut F) -> bool {
    std::future::poll_fn(|context| {
        std::task::Poll::Ready(std::pin::Pin::new(&mut *future).poll(context).is_pending())
    })
    .await
}

#[tokio::test]
async fn a_change_is_sent_by_another_tab_when_the_first_one_is_gone() {
    let Browser {
        first,
        second,
        server,
        ..
    } = browser().await;
    first.create_item().await;
    second.recheck().await;
    second.runtime.dispatch_eligible_operations().await;
    assert_eq!(server.created_items().len(), 1);
}

#[tokio::test]
async fn activity_in_one_tab_keeps_every_tab_open_until_nobody_uses_any() {
    let Browser {
        first,
        second,
        clock,
        ..
    } = browser().await;
    for _ in 0..3 {
        clock.advance(400_000);
        first.use_the_page().await;
    }
    second.recheck().await;
    assert_eq!(second.access(), Some(AccountAccessState::Unlocked));

    clock.advance(600_000);
    second.recheck().await;
    assert_eq!(second.access(), Some(AccountAccessState::Locked));
    first.recheck().await;
    assert_eq!(first.access(), Some(AccountAccessState::Locked));
}

#[tokio::test]
async fn input_after_the_time_was_over_locks_instead_of_extending_it() {
    let Browser { first, clock, .. } = browser().await;
    clock.advance(600_000);
    first.use_the_page().await;
    assert_eq!(first.access(), Some(AccountAccessState::Locked));
}
