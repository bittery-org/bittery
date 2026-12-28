use super::*;
use crate::platform_storage::CurrentSessionDocument;
use crate::{
    replica::{Replica, SerializedReplicaPersistence, SyncCursor},
    test_fixtures::{now, personal_vault, seed_cache, test_operation, TEST_VAULT_ID},
    LocalDataAccount, RuntimeResponse, SqliteReplica,
};
use rusqlite::{params_from_iter, Connection};
use std::path::PathBuf;

/// One Device on disk. Every `start` is a new process or tab over the same files.
struct Device {
    directory: PathBuf,
    platform: Arc<MemoryPlatformExecutor>,
}

impl Drop for Device {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Fault {
    None,
    InUse,
    Recreate,
}

struct Files {
    replica: Arc<SqliteReplica>,
    fault: Fault,
    recreated: AtomicUsize,
}

#[async_trait]
impl LocalDatabases for Files {
    async fn open(&self) -> Result<(), RuntimeError> {
        self.replica.reopen()
    }
    async fn claim(&self) -> Result<(), RuntimeError> {
        if self.fault == Fault::InUse {
            return Err(RuntimeError::invariant("another tab uses the databases"));
        }
        Ok(())
    }
    async fn recreate(&self) -> Result<(), RuntimeError> {
        if self.fault == Fault::Recreate {
            return Err(RuntimeError::invariant("a file cannot be deleted"));
        }
        self.recreated.fetch_add(1, Ordering::SeqCst);
        self.replica.recreate()
    }
}

impl Device {
    fn new(accounts: &[&str]) -> Self {
        let directory = std::env::temp_dir().join(format!(
            "bittery-local-data-{}",
            bittery_crypto_core::generate_uuid()
        ));
        std::fs::create_dir(&directory).unwrap();
        let platform = Arc::new(MemoryPlatformExecutor::default());
        seed_catalog(
            &platform,
            accounts.iter().map(|id| active(id, "generation")).collect(),
        );
        for id in accounts {
            seed_metadata(&platform, id, "generation", "user-1");
            seed_quick_unlock_material(&platform, id, "generation");
        }
        Self {
            directory,
            platform,
        }
    }

    fn database(&self) -> PathBuf {
        self.directory.join("replica.sqlite")
    }

    /// A synced Account with one Vault and these unsent Items.
    fn store(&self, account_id: &str, unsent: &[&str]) {
        let id = account(account_id);
        let file = Arc::new(SqliteReplica::open(self.database()).unwrap());
        let replica = Replica::new(Arc::new(SerializedReplicaPersistence::new(file)));
        now(async {
            let generation = incarnation("generation");
            let installed = replica.install(id.clone(), "user-1".into(), generation, None, &[]);
            installed.await.unwrap();
            let vault = personal_vault(TEST_VAULT_ID, "user-1");
            seed_cache(&replica, &id, vec![vault], Vec::new()).await;
            for item in unsent {
                let work = test_operation(&format!("operation-{item}"), item);
                let accepted = replica.update(&id, |state| state.accept(work.clone()));
                accepted.await.unwrap();
            }
        });
    }

    /// Replaces one stored row with bytes that are not even text.
    fn damage(&self, account_id: &str, kind: &str, id: &str) {
        let damage = "UPDATE rows SET payload = x'FFFE00' \
                      WHERE account_id = ?1 AND kind = ?2 AND id = ?3";
        self.damage_one(damage, &[account_id, kind, id]);
    }

    fn damage_head(&self, account_id: &str) {
        let damage = "UPDATE heads SET payload = x'FFFE00' WHERE account_id = ?1";
        self.damage_one(damage, &[account_id]);
    }

    fn damage_one(&self, statement: &str, parameters: &[&str]) {
        let changed = Connection::open(self.database())
            .unwrap()
            .execute(statement, params_from_iter(parameters))
            .unwrap();
        assert_eq!(changed, 1, "the fixture must damage exactly one row");
    }

    fn start(&self, fault: Fault) -> Arc<Runtime> {
        let replica = Arc::new(SqliteReplica::closed(self.database()));
        let runtime = Runtime::with_serialized_executors(
            replica.clone(),
            self.platform.clone(),
            Arc::new(UnusedHttpExecutor),
        );
        runtime.install_local_databases(Arc::new(Files {
            replica,
            fault,
            recreated: AtomicUsize::new(0),
        }));
        runtime
    }

    fn reset_is_pending(&self) -> bool {
        self.platform.catalog().unwrap().local_data_reset_pending
    }
}

async fn request(
    runtime: &Arc<Runtime>,
    request: RuntimeRequest,
) -> Result<RuntimeResponse, RuntimeError> {
    runtime.request(request, RequestCancellation::new()).await
}

async fn unsent_changes(runtime: &Arc<Runtime>) -> Vec<(String, Option<u32>)> {
    let RuntimeResponse::LocalData { accounts } =
        request(runtime, RuntimeRequest::InspectLocalData)
            .await
            .unwrap()
    else {
        panic!("expected the local data of this Device");
    };
    accounts
        .into_iter()
        .map(|account: LocalDataAccount| {
            assert_eq!(account.display_identity.unwrap().email, "user@example.com");
            (
                account.account_id.as_str().to_owned(),
                account.unsent_changes,
            )
        })
        .collect()
}

fn status(runtime: &Arc<Runtime>, account_id: &str) -> crate::AccountStatus {
    let sink = Arc::new(Sink::default());
    let _observation = runtime
        .observe(
            ObservationRequest::RuntimeStatus {
                account_id: Some(account(account_id)),
            },
            sink.clone(),
        )
        .unwrap();
    let RuntimeProjection::RuntimeStatus(status) = sink.0.lock().unwrap().pop().unwrap() else {
        panic!("expected the Runtime status");
    };
    status.accounts.into_iter().next().unwrap()
}

fn pending_items(runtime: &Arc<Runtime>, account_id: &str) -> Vec<String> {
    runtime
        .replica
        .snapshot(&account(account_id))
        .unwrap()
        .operations
        .values()
        .map(|operation| operation.target.item_id().unwrap().to_owned())
        .collect()
}

#[tokio::test]
async fn a_reset_replaces_an_unreadable_database_and_keeps_quick_unlock() {
    let device = Device::new(&["first", "second"]);
    std::fs::write(device.database(), b"not a database").unwrap();
    let secrets = device.platform.values.lock().unwrap().clone();

    let broken = device.start(Fault::None);
    assert_eq!(
        broken.open().await.unwrap_err().code,
        RuntimeErrorCode::StorageUnavailable
    );
    // Nobody can count them, so nobody claims to know.
    assert_eq!(
        unsent_changes(&broken).await,
        [("first".to_owned(), None), ("second".to_owned(), None)]
    );
    assert_eq!(
        request(&broken, RuntimeRequest::ResetLocalData)
            .await
            .unwrap(),
        RuntimeResponse::LocalDataReset
    );
    broken.close().await;

    let runtime = device.start(Fault::None);
    runtime.open().await.unwrap();
    for id in ["first", "second"] {
        assert_eq!(status(&runtime, id).access, AccountAccessState::Locked);
        assert_eq!(status(&runtime, id).lost_changes, 0);
        let snapshot = runtime.replica.snapshot(&account(id)).unwrap();
        assert!(
            snapshot.needs_refresh && snapshot.cursor == SyncCursor::Cold,
            "the next unlock syncs everything again"
        );
    }
    assert_eq!(*device.platform.values.lock().unwrap(), secrets);
}

/// Whoever is in the list and has nothing else can only sign in again. The others go on.
/// Or with metadata of a version that derived its keys in another way.
#[tokio::test]
async fn a_reset_also_repairs_an_account_without_metadata_that_can_be_read() {
    for is_there in [false, true] {
        let device = Device::new(&["first", "second"]);
        {
            let mut stored = device.platform.values.lock().unwrap();
            let (key, metadata) = stored
                .iter()
                .find(|((_, key), _)| key.contains("first") && key.contains("metadata"))
                .map(|(key, value)| (key.clone(), value.clone()))
                .unwrap();
            stored.remove(&key);
            if is_there {
                let mut metadata: Value = serde_json::from_str(&metadata).unwrap();
                metadata["pinnedKdfProfile"] = json!({
                    "schemaVersion": 1, "algorithm": "pbkdf2-sha256", "iterations": 600_000
                });
                stored.insert(key, metadata.to_string());
            }
        }

        let broken = device.start(Fault::None);
        let error = broken.open().await.unwrap_err();
        assert_eq!(error.code, RuntimeErrorCode::StorageUnavailable);
        let RuntimeResponse::LocalData { accounts } =
            request(&broken, RuntimeRequest::InspectLocalData)
                .await
                .unwrap()
        else {
            panic!("expected what a reset would cost");
        };
        assert_eq!(accounts.len(), 2);
        let reset = request(&broken, RuntimeRequest::ResetLocalData).await;
        assert_eq!(reset.unwrap(), RuntimeResponse::LocalDataReset);
        broken.close().await;

        let runtime = device.start(Fault::None);
        runtime.open().await.unwrap();
        assert_eq!(
            status(&runtime, "second").access,
            AccountAccessState::Locked
        );
        assert!(runtime.replica.snapshot(&account("first")).is_none());
        let stored = device.platform.values.lock().unwrap();
        assert!(!stored
            .keys()
            .any(|(_, key)| key.contains("first") && key.contains("incarnation")));
    }
}

/// The version before this one kept more in these two documents.
#[tokio::test]
async fn after_an_update_with_another_layout_a_reset_is_enough() {
    let device = Device::new(&["account"]);
    std::fs::write(device.database(), b"another layout").unwrap();
    let session = CurrentSessionDocument::new(
        account("account"),
        incarnation("generation"),
        "token".into(),
        None,
        1,
        None,
        "private-key".into(),
    )
    .unwrap();
    for (area, document, value, old_field) in [
        (
            "devicePlain",
            "metadata",
            serde_json::to_value(metadata("account", "generation", "user-1")).unwrap(),
            "verifiedTravelMode",
        ),
        (
            "sessionSecret",
            "current-session",
            serde_json::to_value(session).unwrap(),
            "vaultKeys",
        ),
    ] {
        let mut value = value;
        value[old_field] = serde_json::json!([]);
        let key = generation_key("account", "generation", document);
        device.platform.put(area, key, &value);
    }

    let broken = device.start(Fault::None);
    assert_eq!(
        broken.open().await.unwrap_err().code,
        RuntimeErrorCode::StorageUnavailable
    );
    assert_eq!(
        unsent_changes(&broken).await,
        [("account".to_owned(), None)]
    );
    request(&broken, RuntimeRequest::ResetLocalData)
        .await
        .unwrap();
    broken.close().await;

    let runtime = device.start(Fault::None);
    runtime.open().await.unwrap();
    assert_eq!(
        status(&runtime, "account").access,
        AccountAccessState::Locked
    );
    let stored = runtime
        .platform_storage
        .load_current_session(&account("account"), &incarnation("generation"))
        .await
        .unwrap();
    assert!(stored.is_some());
}

#[tokio::test]
async fn the_confirmation_names_the_unsent_changes_of_every_account() {
    let device = Device::new(&["readable", "missing"]);
    device.store("readable", &["one", "two"]);
    device.damage("readable", "operation", "operation-one");
    let runtime = device.start(Fault::None);
    assert!(runtime.open().await.is_err());
    assert_eq!(
        unsent_changes(&runtime).await,
        [
            ("readable".to_owned(), Some(2)),
            ("missing".to_owned(), None)
        ]
    );
}

#[tokio::test]
async fn an_interrupted_reset_is_never_reported_as_done_and_the_next_start_finishes_it() {
    let device = Device::new(&["account", "missing"]);
    device.store("account", &["old"]);
    let interrupted = device.start(Fault::Recreate);
    assert!(interrupted.open().await.is_err());
    assert!(request(&interrupted, RuntimeRequest::ResetLocalData)
        .await
        .is_err());
    assert!(device.reset_is_pending());
    interrupted.close().await;

    // Still impossible: the start fails instead of showing half of the old data.
    let blocked = device.start(Fault::Recreate);
    assert!(blocked.open().await.is_err());
    assert!(device.reset_is_pending());
    blocked.close().await;

    let runtime = device.start(Fault::None);
    runtime.open().await.unwrap();
    assert!(!device.reset_is_pending());
    assert!(pending_items(&runtime, "account").is_empty());
    assert_eq!(
        status(&runtime, "missing").access,
        AccountAccessState::Locked
    );
}

#[tokio::test]
async fn a_reset_also_finishes_the_removal_of_an_account() {
    let device = Device::new(&["kept", "removed"]);
    let mut catalog = device.platform.catalog().unwrap();
    catalog.accounts[1].removal_pending = true;
    device.platform.put("devicePlain", catalog_key(), &catalog);
    std::fs::write(device.database(), b"not a database").unwrap();
    let broken = device.start(Fault::None);
    assert!(broken.open().await.is_err());
    assert_eq!(unsent_changes(&broken).await, [("kept".to_owned(), None)]);
    request(&broken, RuntimeRequest::ResetLocalData)
        .await
        .unwrap();
    broken.close().await;
    let runtime = device.start(Fault::None);
    runtime.open().await.unwrap();
    assert_eq!(status(&runtime, "kept").access, AccountAccessState::Locked);
    assert_eq!(device.platform.catalog().unwrap().accounts.len(), 1);
}

#[tokio::test]
async fn a_reset_touches_nothing_while_another_tab_uses_the_data() {
    let device = Device::new(&["account", "missing"]);
    device.store("account", &["kept"]);
    let before = std::fs::read(device.database()).unwrap();
    let runtime = device.start(Fault::InUse);
    assert!(runtime.open().await.is_err());
    assert!(request(&runtime, RuntimeRequest::ResetLocalData)
        .await
        .is_err());
    assert!(!device.reset_is_pending());
    assert_eq!(std::fs::read(device.database()).unwrap(), before);
}

#[tokio::test]
async fn a_start_that_waited_for_another_tab_does_not_repeat_its_reset() {
    struct FinishedElsewhere {
        inner: Files,
        platform: Arc<MemoryPlatformExecutor>,
    }
    #[async_trait]
    impl LocalDatabases for FinishedElsewhere {
        async fn open(&self) -> Result<(), RuntimeError> {
            self.inner.open().await
        }
        async fn claim(&self) -> Result<(), RuntimeError> {
            seed_catalog(&self.platform, vec![active("account", "generation")]);
            Ok(())
        }
        async fn recreate(&self) -> Result<(), RuntimeError> {
            panic!("the other tab has already accepted new work")
        }
    }
    let device = Device::new(&["account"]);
    device.store("account", &["accepted-after-the-reset"]);
    let mut catalog = device.platform.catalog().unwrap();
    catalog.local_data_reset_pending = true;
    device.platform.put("devicePlain", catalog_key(), &catalog);
    let runtime = device.start(Fault::None);
    let replica = Arc::new(SqliteReplica::closed(device.database()));
    drop(runtime);
    let runtime = Runtime::with_serialized_executors(
        replica.clone(),
        device.platform.clone(),
        Arc::new(UnusedHttpExecutor),
    );
    runtime.install_local_databases(Arc::new(FinishedElsewhere {
        inner: Files {
            replica,
            fault: Fault::None,
            recreated: AtomicUsize::new(0),
        },
        platform: device.platform.clone(),
    }));
    runtime.open().await.unwrap();
    assert_eq!(
        pending_items(&runtime, "account"),
        ["accepted-after-the-reset"]
    );
}

#[tokio::test]
async fn a_start_finishes_the_reset_that_another_tab_began_in_the_meantime() {
    struct BegunElsewhere {
        inner: Files,
        platform: Arc<MemoryPlatformExecutor>,
        opened: AtomicUsize,
    }
    #[async_trait]
    impl LocalDatabases for BegunElsewhere {
        async fn open(&self) -> Result<(), RuntimeError> {
            if self.opened.fetch_add(1, Ordering::SeqCst) == 0 {
                let mut catalog = self.platform.catalog().unwrap();
                catalog.local_data_reset_pending = true;
                self.platform.put("devicePlain", catalog_key(), &catalog);
            }
            self.inner.open().await
        }
        async fn claim(&self) -> Result<(), RuntimeError> {
            self.inner.claim().await
        }
        async fn recreate(&self) -> Result<(), RuntimeError> {
            self.inner.recreate().await
        }
    }
    let device = Device::new(&["account"]);
    device.store("account", &["old"]);
    let replica = Arc::new(SqliteReplica::closed(device.database()));
    let runtime = Runtime::with_serialized_executors(
        replica.clone(),
        device.platform.clone(),
        Arc::new(UnusedHttpExecutor),
    );
    runtime.install_local_databases(Arc::new(BegunElsewhere {
        inner: Files {
            replica,
            fault: Fault::None,
            recreated: AtomicUsize::new(0),
        },
        platform: device.platform.clone(),
        opened: AtomicUsize::new(0),
    }));
    runtime.open().await.unwrap();
    // Otherwise the next start would delete what is accepted from now on.
    assert!(!device.reset_is_pending());
    assert!(pending_items(&runtime, "account").is_empty());
}

#[tokio::test]
async fn readable_local_data_cannot_be_reset() {
    let device = Device::new(&["account"]);
    device.store("account", &["kept"]);
    let runtime = device.start(Fault::None);
    runtime.open().await.unwrap();
    assert!(request(&runtime, RuntimeRequest::ResetLocalData)
        .await
        .is_err());
    assert!(!device.reset_is_pending());
    assert_eq!(pending_items(&runtime, "account"), ["kept"]);
}

#[tokio::test]
async fn unreadable_cached_rows_are_fetched_again_without_a_word() {
    for damaged_row in ["vault", "head"] {
        let device = Device::new(&["damaged", "healthy"]);
        device.store("damaged", &["unsent"]);
        device.store("healthy", &[]);
        match damaged_row {
            "vault" => device.damage("damaged", "vault", TEST_VAULT_ID),
            _ => device.damage_head("damaged"),
        }
        for _start in 0..2 {
            let runtime = device.start(Fault::None);
            runtime.open().await.unwrap();
            let snapshot = runtime.replica.snapshot(&account("damaged")).unwrap();
            assert!(snapshot.needs_refresh, "{damaged_row}");
            assert_eq!(pending_items(&runtime, "damaged"), ["unsent"]);
            assert_eq!(status(&runtime, "damaged").lost_changes, 0);
            let healthy = runtime.replica.snapshot(&account("healthy")).unwrap();
            assert!(!healthy.needs_refresh);
            runtime.close().await;
        }
    }
}

#[tokio::test]
async fn an_unreadable_operation_is_reported_until_the_person_has_seen_it() {
    let device = Device::new(&["account"]);
    device.store("account", &["lost", "kept"]);
    device.damage("account", "operation", "operation-lost");
    for _start in 0..2 {
        let runtime = device.start(Fault::None);
        runtime.open().await.unwrap();
        assert_eq!(status(&runtime, "account").lost_changes, 1);
        assert_eq!(pending_items(&runtime, "account"), ["kept"]);
        let snapshot = runtime.replica.snapshot(&account("account")).unwrap();
        assert!(!snapshot.needs_refresh);
        runtime.close().await;
    }

    let runtime = device.start(Fault::None);
    runtime.open().await.unwrap();
    for _repeated in 0..2 {
        assert_eq!(
            request(
                &runtime,
                RuntimeRequest::AcknowledgeLostChanges {
                    account_id: account("account"),
                },
            )
            .await
            .unwrap(),
            RuntimeResponse::LostChangesAcknowledged {
                account_id: account("account"),
            }
        );
        assert_eq!(status(&runtime, "account").lost_changes, 0);
    }
    runtime.close().await;
    let runtime = device.start(Fault::None);
    runtime.open().await.unwrap();
    assert_eq!(status(&runtime, "account").lost_changes, 0);
    assert_eq!(pending_items(&runtime, "account"), ["kept"]);
}

#[tokio::test]
async fn an_unreadable_head_does_not_stop_its_account() {
    let device = Device::new(&["account"]);
    device.store("account", &["unsent"]);
    device.damage_head("account");
    let runtime = device.start(Fault::None);
    runtime.open().await.unwrap();
    assert_eq!(pending_items(&runtime, "account"), ["unsent"]);
    let snapshot = runtime.replica.snapshot(&account("account")).unwrap();
    assert_eq!(snapshot.vaults.values().next().unwrap().id, TEST_VAULT_ID);
    assert_eq!(
        status(&runtime, "account").access,
        AccountAccessState::Locked
    );
}
