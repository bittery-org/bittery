//! One Device of a person, for tests that say what happens to them.
//!
//! The real Runtime runs with all of its background work against [`TestServer`], a disk that can
//! stop at any write and a clock that only moves when a test moves it. Tests ask through `request`
//! and look at what `observe` delivered.
use super::operation_fixtures::{auth_config, MemoryPlatform, PlainReplica};
use super::test_server::{TestServer, TOKEN, USER};
use super::*;
use crate::{
    platform_storage::{
        AccountMetadataDocument, CurrentSessionDocument, DeviceCatalogAccount,
        DeviceCatalogDocument, QuickUnlockDocument, SerializedPlatformStorageExecutor,
    },
    replica::{
        InMemoryReplica, ReplicaPersistenceRequest, SerializedReplicaExecutor,
        SerializedReplicaPersistence,
    },
    ItemDraft, ItemProjectionStatus, LoginItemData, OperationProjection, OperationResolution,
};
use async_trait::async_trait;

const START_MS: u64 = 1_700_000_000_000;
const INCARNATION: &str = "incarnation-1";

pub(super) fn account() -> AccountId {
    AccountId::from("account-1")
}

pub(super) fn login(title: &str) -> ItemDraft {
    ItemDraft::Login(LoginItemData {
        title: title.into(),
        url: None,
        urls: Vec::new(),
        username: Some("user".into()),
        password: Some("secret".into()),
        password_history: Vec::new(),
        passkeys: Vec::new(),
        notes: None,
        note: None,
        custom_fields: Vec::new(),
        tags: Vec::new(),
        totp_secret: None,
        totp_issuer: None,
        totp_account_name: None,
        totp_algorithm: None,
        totp_digits: None,
        totp_period: None,
    })
}

/// Time passes only in `advance`.
#[derive(Default)]
struct ManualClock {
    passed_ms: AtomicU64,
    moved: tokio::sync::Notify,
}

impl ManualClock {
    fn now(&self) -> u64 {
        START_MS + self.passed_ms.load(Ordering::SeqCst)
    }
}

impl Clock for ManualClock {
    fn now_ms(&self) -> Result<u64, RuntimeError> {
        Ok(self.now())
    }
}

#[async_trait]
impl DeviceTimer for ManualClock {
    async fn sleep_ms(&self, milliseconds: u64) {
        let deadline = self.now().saturating_add(milliseconds);
        loop {
            let mut moved = std::pin::pin!(self.moved.notified());
            moved.as_mut().enable();
            if self.now() >= deadline {
                return;
            }
            moved.await;
        }
    }
}

/// Everything one Device stores. It outlives every Runtime that uses it.
pub(super) struct TestDisk {
    rows: Arc<dyn SerializedReplicaExecutor>,
    documents: Arc<MemoryPlatform>,
    /// How many more writes happen before the power goes out.
    writes_left: Mutex<Option<usize>>,
    calls: AtomicU64,
    /// How often somebody read all rows of the Account.
    full_reads: AtomicU64,
    /// Whoever holds it is the one tab that may talk to the Server.
    pub(super) turn: Arc<tokio::sync::Mutex<()>>,
    /// Like a browser without Web Locks, or a tab that waited too long.
    pub(super) has_no_turns: std::sync::atomic::AtomicBool,
}

#[async_trait]
impl LocalDatabases for TestDisk {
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
        if self.has_no_turns.load(Ordering::SeqCst) {
            return None;
        }
        Some(Box::new(Arc::clone(&self.turn).lock_owned().await))
    }
}

/// The storage as one tab sees it. The Session is its own, everything else is shared.
pub(super) struct TabStorage {
    pub(super) browser: Arc<dyn SerializedPlatformStorageExecutor>,
    pub(super) tab: Arc<dyn SerializedPlatformStorageExecutor>,
}

#[async_trait]
impl SerializedPlatformStorageExecutor for TabStorage {
    async fn invoke(&self, request: Zeroizing<String>) -> Result<Zeroizing<String>, RuntimeError> {
        let value: serde_json::Value = serde_json::from_str(&request).unwrap();
        let is_of_the_tab = value["area"] == "sessionSecret";
        let storage = if is_of_the_tab {
            &self.tab
        } else {
            &self.browser
        };
        storage.invoke(request).await
    }
}

impl TestDisk {
    /// A write after the power went out never answers, because nobody is there to hear it.
    async fn write(&self) {
        let is_stopped = match &mut *self.writes_left.lock().unwrap() {
            None => false,
            Some(0) => true,
            Some(left) => {
                *left -= 1;
                false
            }
        };
        if is_stopped {
            std::future::pending::<()>().await;
        }
    }

    /// Lets this many more writes happen. `None` brings the power back.
    pub(super) fn stop_after(&self, writes: impl Into<Option<usize>>) {
        *self.writes_left.lock().unwrap() = writes.into();
    }

    pub(super) fn is_stopped(&self) -> bool {
        *self.writes_left.lock().unwrap() == Some(0)
    }

    pub(super) fn full_reads(&self) -> u64 {
        self.full_reads.load(Ordering::SeqCst)
    }

    /// Every stored byte about Vaults, Items and accepted work.
    pub(super) async fn stored(&self) -> String {
        let account_id = account();
        let request =
            serde_json::to_string(&ReplicaPersistenceRequest::Load { account_id }).unwrap();
        SerializedReplicaExecutor::invoke(self, request)
            .await
            .unwrap()
    }
}

#[async_trait]
impl SerializedReplicaExecutor for TestDisk {
    async fn invoke(&self, request: String) -> Result<String, RuntimeError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if request.contains("\"type\":\"load\"") {
            self.full_reads.fetch_add(1, Ordering::SeqCst);
        } else if !request.contains("\"type\":\"loadHead\"") {
            self.write().await;
        }
        self.rows.invoke(request).await
    }
}

#[async_trait]
impl SerializedPlatformStorageExecutor for TestDisk {
    async fn invoke(&self, request: Zeroizing<String>) -> Result<Zeroizing<String>, RuntimeError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if !request.contains("\"type\":\"get\"") {
            self.write().await;
        }
        SerializedPlatformStorageExecutor::invoke(&*self.documents, request).await
    }
}

/// The newest frame of every observation.
#[derive(Default)]
struct Seen {
    items: Mutex<Vec<crate::ItemProjection>>,
    vaults: Mutex<Vec<VaultProjection>>,
    operations: Mutex<Vec<OperationProjection>>,
    status: Mutex<Option<AccountStatus>>,
}

impl ObservationSink for Seen {
    fn publish(&self, projection: RuntimeProjection) {
        match projection {
            RuntimeProjection::Items(items) => {
                *self.items.lock().unwrap() = items.items;
                *self.vaults.lock().unwrap() = items.vaults;
            }
            RuntimeProjection::Operations(operations) => {
                *self.operations.lock().unwrap() = operations.operations;
            }
            RuntimeProjection::RuntimeStatus(status) => {
                *self.status.lock().unwrap() = status.accounts.into_iter().next();
            }
            _ => {}
        }
    }
}

pub(super) struct TestRuntime {
    pub(super) runtime: Arc<Runtime>,
    pub(super) server: Arc<TestServer>,
    pub(super) disk: Arc<TestDisk>,
    tab: Arc<MemoryPlatform>,
    clock: Arc<ManualClock>,
    background: Vec<tokio::task::JoinHandle<()>>,
    seen: Arc<Seen>,
    observations: Mutex<Vec<Arc<ObservationHandle>>>,
}

impl Drop for TestRuntime {
    fn drop(&mut self) {
        for task in &self.background {
            task.abort();
        }
    }
}

/// An empty Device with one Account that signed in before.
async fn installed_disk(rows: Arc<dyn SerializedReplicaExecutor>) -> Arc<TestDisk> {
    let disk = Arc::new(TestDisk {
        rows,
        documents: MemoryPlatform::new(),
        writes_left: Mutex::new(None),
        calls: AtomicU64::new(0),
        full_reads: AtomicU64::new(0),
        turn: Arc::default(),
        has_no_turns: Default::default(),
    });
    let incarnation = crate::Incarnation::from(INCARNATION);
    let replica = Replica::new(Arc::new(SerializedReplicaPersistence::new(disk.clone())));
    replica
        .install(account(), USER.into(), incarnation.clone(), None)
        .await
        .unwrap();
    let storage = PlatformStorage::for_platform(disk.clone(), crate::ClientPlatform::Web);
    let metadata = AccountMetadataDocument::new(
        account(),
        incarnation.clone(),
        USER.into(),
        "user-1@example.com".into(),
        "User One".into(),
        "https://vault.example.test".into(),
        None,
        None,
        "A3".into(),
        START_MS,
        START_MS,
        false,
        bittery_crypto_core::current_kdf_profile(),
    );
    storage
        .store_account_metadata(&metadata.unwrap())
        .await
        .unwrap();
    let quick_unlock = QuickUnlockDocument::new(
        account(),
        incarnation.clone(),
        "A3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2".into(),
        START_MS,
        Some(START_MS),
    );
    storage
        .store_quick_unlock(&quick_unlock.unwrap())
        .await
        .unwrap();
    let catalog = DeviceCatalogDocument::new(vec![DeviceCatalogAccount {
        account_id: account(),
        active_incarnation: Some(incarnation),
        pending_install: None,
        removal_pending: false,
    }]);
    storage
        .store_device_catalog(&catalog.unwrap())
        .await
        .unwrap();
    disk
}

/// What a tab keeps for itself after the password was entered in it.
async fn new_tab() -> Arc<MemoryPlatform> {
    let tab = MemoryPlatform::new();
    let expires = START_MS + 365 * 24 * 3_600_000;
    let session = CurrentSessionDocument::new(
        account(),
        INCARNATION.into(),
        TOKEN.into(),
        Some("session-1".into()),
        expires,
        Some(expires),
        "encrypted-private-key".into(),
    );
    PlatformStorage::for_platform(tab.clone(), crate::ClientPlatform::Web)
        .store_current_session(&session.unwrap())
        .await
        .unwrap();
    tab
}

impl TestRuntime {
    /// A Device that is unlocked and has everything the Server has.
    pub(super) async fn start(server: &Arc<TestServer>) -> Self {
        Self::start_on(server, PlainReplica::new(InMemoryReplica::default())).await
    }

    pub(super) async fn start_on(
        server: &Arc<TestServer>,
        rows: Arc<dyn SerializedReplicaExecutor>,
    ) -> Self {
        let disk = installed_disk(rows).await;
        let device = Self::open(server.clone(), disk, new_tab().await, Arc::default()).await;
        device.unlock().await;
        device
    }

    /// Opens a Runtime like a start of the app does. The Account is not unlocked yet.
    async fn open(
        server: Arc<TestServer>,
        disk: Arc<TestDisk>,
        tab: Arc<MemoryPlatform>,
        clock: Arc<ManualClock>,
    ) -> Self {
        let config = auth_config();
        let runtime = Runtime::with_persistence(
            Arc::new(SerializedReplicaPersistence::new(disk.clone())),
            Arc::new(PlatformStorage::for_platform(
                Arc::new(TabStorage {
                    browser: disk.clone(),
                    tab: tab.clone(),
                }),
                config.platform,
            )),
            Arc::new(HttpTransport::new(server.clone())),
            Some(config),
            false,
            clock.clone(),
            clock.clone(),
        );
        runtime.install_local_databases(disk.clone());
        super::teardown_tests::install_empty_cleanup_ports(&runtime);
        runtime.open().await.unwrap();
        let device = Self {
            background: vec![
                tokio::spawn(Arc::clone(&runtime).run_operation_dispatch()),
                tokio::spawn(Arc::clone(&runtime).run_live_sync()),
            ],
            runtime,
            server,
            disk,
            tab,
            clock,
            seen: Arc::default(),
            observations: Mutex::default(),
        };
        device.observe(ObservationRequest::Operations {
            account_id: account(),
        });
        device.observe(ObservationRequest::RuntimeStatus {
            account_id: Some(account()),
        });
        device.settle().await;
        device
    }

    /// The process ends without a word and the app starts again. The Account is locked.
    pub(super) async fn crash_and_restart(self) -> Self {
        for task in &self.background {
            task.abort();
        }
        self.disk.stop_after(None);
        Self::open(
            self.server.clone(),
            self.disk.clone(),
            self.tab.clone(),
            self.clock.clone(),
        )
        .await
    }

    /// The same Account in another tab of the same browser.
    pub(super) async fn another_tab(&self) -> Self {
        let tab = new_tab().await;
        let tab = Self::open(
            self.server.clone(),
            self.disk.clone(),
            tab,
            self.clock.clone(),
        )
        .await;
        tab.unlock().await;
        tab
    }

    fn observe(&self, request: ObservationRequest) {
        let handle = self.runtime.observe(request, self.seen.clone()).unwrap();
        self.observations.lock().unwrap().push(handle);
    }

    /// Ends like an unlock does. The ceremony itself has tests of its own.
    pub(super) async fn unlock(&self) {
        self.runtime.unlock_account(&account()).await.unwrap();
        self.runtime.note_local_unlock_completed(&account()).await;
        self.runtime.note_session_available(&account());
        self.observe(ObservationRequest::Items {
            account_id: account(),
        });
        self.settle().await;
    }

    /// What a page does when it becomes visible again. Answers whether it has to start again.
    pub(super) async fn recheck(&self) -> bool {
        let answer = self.request(RuntimeRequest::RecheckDevice).await.unwrap();
        self.settle().await;
        match answer {
            RuntimeResponse::DeviceRechecked {
                restart_required, ..
            } => restart_required,
            other => panic!("expected DeviceRechecked, got {other:?}"),
        }
    }

    pub(super) async fn has_session(&self) -> bool {
        let storage = &self.runtime.platform_storage;
        let session = storage
            .load_current_session(&account(), &INCARNATION.into())
            .await;
        session.unwrap().is_some()
    }

    pub(super) async fn lock(&self) {
        self.request(RuntimeRequest::Lock {
            account_id: account(),
        })
        .await
        .unwrap();
        self.settle().await;
    }

    pub(super) async fn request(
        &self,
        request: RuntimeRequest,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.runtime
            .request(request, RequestCancellation::new())
            .await
    }

    /// Lets all background work run until none of it uses the disk or the Server any more.
    pub(super) async fn settle(&self) {
        let calls = || self.disk.calls.load(Ordering::SeqCst) + self.server.calls();
        for _ in 0..500 {
            let before = calls();
            for _ in 0..100 {
                tokio::task::yield_now().await;
            }
            if calls() == before {
                return;
            }
        }
        panic!(
            "the Device never comes to rest: {:?}",
            self.server.last_requests()
        );
    }

    pub(super) async fn advance(&self, milliseconds: u64) {
        self.clock
            .passed_ms
            .fetch_add(milliseconds, Ordering::SeqCst);
        self.clock.moved.notify_waiters();
        self.settle().await;
    }

    /// Ten minutes in which somebody uses the page now and then.
    pub(super) async fn wait_a_while(&self) {
        for _ in 0..20 {
            self.use_the_page().await;
            self.advance(30_000).await;
        }
    }

    pub(super) async fn use_the_page(&self) {
        let used = RuntimeRequest::RecordActivity {
            account_id: account(),
            kind: crate::ActivityKind::Interaction,
        };
        // Nobody can use a page that is locked.
        let _ = self.request(used).await;
    }

    /// Until all accepted work has an answer, ten minutes at most.
    pub(super) async fn deliver(&self) {
        for _ in 0..20 {
            self.advance(30_000).await;
            if !self.has_pending_work() {
                return;
            }
        }
        panic!("the work never arrives: {:?}", self.operations());
    }

    pub(super) fn items(&self) -> Vec<crate::ItemProjection> {
        self.seen.items.lock().unwrap().clone()
    }

    pub(super) fn item(&self, item_id: &str) -> Option<crate::ItemProjection> {
        self.items()
            .into_iter()
            .find(|item| item.item_id == item_id)
    }

    /// The title and the status of every Item in the list.
    pub(super) fn titles(&self) -> Vec<(String, ItemProjectionStatus)> {
        let mut titles: Vec<_> = self
            .items()
            .iter()
            .map(|item| (title(&item.data), item.status))
            .collect();
        titles.sort_by(|left, right| left.0.cmp(&right.0));
        titles
    }

    pub(super) fn vault_ids(&self) -> Vec<String> {
        let vaults = self.seen.vaults.lock().unwrap();
        vaults.iter().map(|vault| vault.vault_id.clone()).collect()
    }

    /// The new key of a Vault that this person is asked to confirm.
    pub(super) fn unconfirmed_key(&self, vault_id: &str) -> Option<String> {
        let vaults = self.seen.vaults.lock().unwrap();
        let vault = vaults.iter().find(|vault| vault.vault_id == vault_id);
        vault
            .expect("the Vault is visible")
            .unconfirmed_key_id
            .clone()
    }

    pub(super) fn operations(&self) -> Vec<OperationProjection> {
        self.seen.operations.lock().unwrap().clone()
    }

    /// Every resolution the host sees for an identity it was given. It has to be exactly one.
    pub(super) fn resolution(&self, operation_id: &str) -> OperationResolution {
        let known: Vec<_> = self
            .operations()
            .into_iter()
            .filter(|operation| operation.operation_id == operation_id)
            .map(|operation| operation.resolution)
            .collect();
        assert_eq!(known.len(), 1, "one answer for {operation_id}: {known:?}");
        known[0]
    }

    pub(super) fn has_pending_work(&self) -> bool {
        self.operations()
            .iter()
            .any(|operation| operation.resolution == OperationResolution::Pending)
    }

    pub(super) fn status(&self) -> AccountStatus {
        self.seen.status.lock().unwrap().clone().unwrap()
    }

    pub(super) async fn accept(&self, request: RuntimeRequest) -> Accepted {
        self.try_accept(request).await.unwrap()
    }

    pub(super) async fn try_accept(
        &self,
        request: RuntimeRequest,
    ) -> Result<Accepted, RuntimeError> {
        Ok(match self.request(request).await? {
            RuntimeResponse::Accepted {
                operation_id,
                item_id,
                ..
            } => Accepted {
                operation_id,
                item_ids: vec![item_id],
            },
            RuntimeResponse::ImportBatchAccepted {
                operation_id,
                item_ids,
                ..
            } => Accepted {
                operation_id,
                item_ids,
            },
            other => panic!("expected acceptance, got {other:?}"),
        })
    }

    /// The edit that a person makes who sees the Item as it is in the list now.
    pub(super) fn edit(&self, item_id: &str, title: &str) -> RuntimeRequest {
        let shown = self.item(item_id).expect("the Item is in the list");
        RuntimeRequest::UpdateItem {
            account_id: account(),
            item_id: item_id.into(),
            guard: shown.edit_guard.expect("the Item can be edited"),
            draft: login(title),
        }
    }
}

pub(super) fn create(vault_id: &str, title: &str) -> RuntimeRequest {
    RuntimeRequest::CreateItem {
        account_id: account(),
        vault_id: vault_id.into(),
        draft: login(title),
    }
}

pub(super) fn favorite(item_id: &str) -> RuntimeRequest {
    RuntimeRequest::SetItemFavorite {
        account_id: account(),
        item_id: item_id.into(),
        favorite: true,
    }
}

pub(super) fn move_item(item_id: &str, target_vault_id: &str) -> RuntimeRequest {
    RuntimeRequest::MoveItem {
        account_id: account(),
        item_id: item_id.into(),
        target_vault_id: target_vault_id.into(),
    }
}

pub(super) fn import(vault_id: &str, titles: &[&str]) -> RuntimeRequest {
    let items = titles.iter().map(|title| crate::ImportItemDraft {
        draft: login(title),
        favorite: false,
    });
    RuntimeRequest::ImportItems {
        account_id: account(),
        vault_id: vault_id.into(),
        items: items.collect(),
    }
}

/// What the host was told when the Device took responsibility for a change.
#[derive(Clone, Debug)]
pub(super) struct Accepted {
    pub(super) operation_id: String,
    pub(super) item_ids: Vec<String>,
}

pub(super) fn title(data: &crate::protocol::PublicItemDraft) -> String {
    let data = serde_json::to_value(data).unwrap();
    find_title(&data).expect("an Item has a title")
}

fn find_title(data: &serde_json::Value) -> Option<String> {
    let fields = data.as_object()?;
    match fields.get("title").and_then(|title| title.as_str()) {
        Some(title) => Some(title.to_owned()),
        None => fields.values().find_map(find_title),
    }
}
