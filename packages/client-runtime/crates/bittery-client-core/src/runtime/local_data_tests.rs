use super::*;
use crate::{
    replica::{
        persistence_contract::{snapshot_rows, ReplicaHead, ReplicaStore},
        sqlite::{encode_store, put_head},
        GuardedCommitPlan, PlanMutation, ReplicaState,
    },
    runtime::teardown::{
        TeardownHostCleanup, TeardownHostCleanupRequest, TeardownHostCleanupResponse,
    },
    test_fixtures::{seed_ready_personal_vault, test_operation, test_overlay, TEST_VAULT_ID},
    LocalDataAccount, RuntimeResponse, SqliteReplica,
};
use rusqlite::{params, Connection};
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
    HostFiles,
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
            return Err(startup_invariant("another tab uses the databases"));
        }
        Ok(())
    }
    async fn recreate(&self) -> Result<(), RuntimeError> {
        if self.fault == Fault::Recreate {
            return Err(startup_invariant("a file cannot be deleted"));
        }
        self.recreated.fetch_add(1, Ordering::SeqCst);
        self.replica.recreate()
    }
}

struct HostFiles(Fault);

#[async_trait]
impl TeardownHostCleanup for HostFiles {
    async fn invoke(
        &self,
        _: TeardownHostCleanupRequest,
    ) -> Result<TeardownHostCleanupResponse, RuntimeError> {
        if self.0 == Fault::HostFiles {
            return Err(startup_invariant("a file cannot be deleted"));
        }
        Ok(TeardownHostCleanupResponse::DeviceWiped)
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
        SqliteReplica::open(self.database()).unwrap();
        let id = account(account_id);
        let state = InMemoryReplica::default();
        state
            .install(id.clone(), "user-1".into(), incarnation("generation"))
            .unwrap();
        seed_ready_personal_vault(&state, &id).unwrap();
        for item in unsent {
            let current = state.snapshot(&id).unwrap();
            let operation = format!("operation-{item}");
            state
                .execute(GuardedCommitPlan::new(
                    id.clone(),
                    current.incarnation,
                    current.revision,
                    current.lock_epoch,
                    vec![
                        PlanMutation::AcceptOperation(test_operation(&operation, item)),
                        PlanMutation::PutOptimisticItem(test_overlay(id.clone(), item, &operation)),
                    ],
                ))
                .unwrap();
        }
        let snapshot = state.snapshot(&id).unwrap();
        let mut connection = Connection::open(self.database()).unwrap();
        let transaction = connection.transaction().unwrap();
        put_head(
            &transaction,
            &ReplicaHead {
                account_id: id,
                user_id: snapshot.user_id.clone(),
                incarnation: snapshot.incarnation.clone(),
                replica_revision: snapshot.revision,
                lock_epoch: snapshot.lock_epoch,
                failure: snapshot.failure,
            },
        )
        .unwrap();
        for row in snapshot_rows(snapshot).unwrap() {
            transaction
                .execute(
                    "INSERT INTO replica_rows (account_id, store, record_id, payload_json) \
                     VALUES (?1, ?2, ?3, ?4)",
                    params![
                        row.key.account_id.as_str(),
                        encode_store(row.store),
                        row.key.record_id,
                        row.payload_json
                    ],
                )
                .unwrap();
        }
        transaction.commit().unwrap();
    }

    /// Replaces one stored payload with bytes that are not even text.
    fn damage(&self, account_id: &str, store: ReplicaStore, record_like: &str) {
        let changed = Connection::open(self.database())
            .unwrap()
            .execute(
                "UPDATE replica_rows SET payload_json = x'FFFE00' \
                 WHERE account_id = ?1 AND store = ?2 AND record_id LIKE ?3",
                params![account_id, encode_store(store), record_like],
            )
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
        runtime.install_teardown_host_cleanup(Arc::new(HostFiles(fault)));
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
        .iter()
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
        assert_eq!(
            runtime
                .replica
                .snapshot(&account(id))
                .unwrap()
                .bootstrap
                .state,
            ReplicaState::Cold,
            "the next unlock syncs everything again"
        );
    }
    assert_eq!(*device.platform.values.lock().unwrap(), secrets);
}

#[tokio::test]
async fn the_confirmation_names_the_unsent_changes_of_every_account() {
    let device = Device::new(&["readable", "missing"]);
    device.store("readable", &["one", "two"]);
    device.damage("readable", ReplicaStore::Operations, "operation-one");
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
    for fault in [Fault::Recreate, Fault::HostFiles] {
        let device = Device::new(&["account", "missing"]);
        device.store("account", &["old"]);
        let interrupted = device.start(fault);
        assert!(interrupted.open().await.is_err());
        assert!(request(&interrupted, RuntimeRequest::ResetLocalData)
            .await
            .is_err());
        assert!(device.reset_is_pending());
        interrupted.close().await;

        // Still impossible: the start fails instead of showing half of the old data.
        let blocked = device.start(fault);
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
async fn an_unreadable_notice_still_says_that_something_was_lost() {
    let device = Device::new(&["account"]);
    device.store("account", &["lost"]);
    device.damage("account", ReplicaStore::Operations, "operation-lost");
    let runtime = device.start(Fault::None);
    runtime.open().await.unwrap();
    runtime.close().await;
    device.damage("account", ReplicaStore::ReplicaMetadata, "lost-changes");
    let runtime = device.start(Fault::None);
    runtime.open().await.unwrap();
    assert_eq!(status(&runtime, "account").lost_changes, 1);
    let snapshot = runtime.replica.snapshot(&account("account")).unwrap();
    assert_eq!(snapshot.bootstrap.state, ReplicaState::Ready);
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
    for (store, record, expected) in [
        (
            ReplicaStore::AuthorityVaults,
            "%",
            ReplicaState::RefreshRequired,
        ),
        (
            ReplicaStore::ReplicaMetadata,
            "bootstrap",
            ReplicaState::Cold,
        ),
        (ReplicaStore::BootstrapGenerations, "%", ReplicaState::Cold),
    ] {
        let device = Device::new(&["damaged", "healthy"]);
        device.store("damaged", &["unsent"]);
        device.store("healthy", &[]);
        device.damage("damaged", store, record);
        for _start in 0..2 {
            let runtime = device.start(Fault::None);
            runtime.open().await.unwrap();
            let snapshot = runtime.replica.snapshot(&account("damaged")).unwrap();
            assert_eq!(snapshot.bootstrap.state, expected, "{store:?}");
            // Without its record nobody knows whether a hidden Vault may be shown again.
            assert_eq!(
                snapshot.bootstrap.policy_verification_pending,
                store == ReplicaStore::ReplicaMetadata
            );
            assert_eq!(pending_items(&runtime, "damaged"), ["unsent"]);
            assert_eq!(status(&runtime, "damaged").lost_changes, 0);
            assert_eq!(
                runtime
                    .replica
                    .snapshot(&account("healthy"))
                    .unwrap()
                    .bootstrap
                    .state,
                ReplicaState::Ready
            );
            runtime.close().await;
        }
    }
}

#[tokio::test]
async fn an_unreadable_operation_is_reported_until_the_person_has_seen_it() {
    let device = Device::new(&["account"]);
    device.store("account", &["lost", "kept"]);
    device.damage("account", ReplicaStore::Operations, "operation-lost");
    for _start in 0..2 {
        let runtime = device.start(Fault::None);
        runtime.open().await.unwrap();
        assert_eq!(status(&runtime, "account").lost_changes, 1);
        assert_eq!(pending_items(&runtime, "account"), ["kept"]);
        let snapshot = runtime.replica.snapshot(&account("account")).unwrap();
        assert_eq!(
            snapshot.items.len(),
            1,
            "a lost change is not shown as pending"
        );
        assert_eq!(snapshot.bootstrap.state, ReplicaState::Ready);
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
async fn an_unreadable_overlay_keeps_the_change_that_will_still_be_sent() {
    let device = Device::new(&["account"]);
    device.store("account", &["sent-later"]);
    device.damage("account", ReplicaStore::OptimisticItems, "sent-later");
    let runtime = device.start(Fault::None);
    runtime.open().await.unwrap();
    assert_eq!(pending_items(&runtime, "account"), ["sent-later"]);
    assert_eq!(status(&runtime, "account").lost_changes, 0);
}

#[tokio::test]
async fn an_unreadable_head_does_not_stop_its_account() {
    let device = Device::new(&["account"]);
    device.store("account", &["unsent"]);
    Connection::open(device.database())
        .unwrap()
        .execute(
            "UPDATE replica_heads SET replica_revision = 'unreadable'",
            [],
        )
        .unwrap();
    let runtime = device.start(Fault::None);
    runtime.open().await.unwrap();
    assert_eq!(pending_items(&runtime, "account"), ["unsent"]);
    let snapshot = runtime.replica.snapshot(&account("account")).unwrap();
    assert_eq!(
        snapshot.bootstrap.snapshot().visible_vaults[0].id,
        TEST_VAULT_ID
    );
    assert_eq!(
        status(&runtime, "account").access,
        AccountAccessState::Locked
    );
}
