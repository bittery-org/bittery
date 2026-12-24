//! One Device of a person, for tests that say what happens to them.
//!
//! The real Runtime runs with all of its background work against [`TestServer`], a disk that can
//! stop at any write and a clock that only moves when a test moves it. Tests ask through `request`
//! and look at what `observe` delivered.
use super::operation_fixtures::{auth_config, MemoryPlatform, PlainReplica};
use super::test_server::{TestServer, NEIGHBOUR, USER};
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

pub(super) const START_MS: u64 = 1_700_000_000_000;
const INCARNATION: &str = "incarnation-1";

/// An Account at another Server, for tests about two of them.
pub(super) fn other_account() -> AccountId {
    AccountId::from("account-2")
}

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
    /// How far somebody set the clock back. It shows another time then, and a timer runs on.
    set_back_ms: AtomicU64,
    moved: tokio::sync::Notify,
}

impl ManualClock {
    fn now(&self) -> u64 {
        START_MS + self.passed_ms.load(Ordering::SeqCst)
    }
}

impl Clock for ManualClock {
    fn now_ms(&self) -> Result<u64, RuntimeError> {
        Ok(self.now() - self.set_back_ms.load(Ordering::SeqCst))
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

    fn elapsed_ms(&self) -> u64 {
        self.passed_ms.load(Ordering::SeqCst)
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
    other_turn: Arc<tokio::sync::Mutex<()>>,
    /// Every write fails.
    pub(super) is_full: std::sync::atomic::AtomicBool,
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
    async fn turn(&self, account_id: &AccountId) -> Option<Turn> {
        if self.has_no_turns.load(Ordering::SeqCst) {
            return None;
        }
        let turn = if *account_id == account() {
            &self.turn
        } else {
            &self.other_turn
        };
        Some(Box::new(Arc::clone(turn).lock_owned().await))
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
    async fn write(&self) -> Result<(), RuntimeError> {
        if self.is_full.load(Ordering::SeqCst) {
            let code = RuntimeErrorCode::StorageUnavailable;
            return Err(RuntimeError::new(code, "the disk is full"));
        }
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
        Ok(())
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
            self.write().await?;
        }
        self.rows.invoke(request).await
    }
}

#[async_trait]
impl SerializedPlatformStorageExecutor for TestDisk {
    async fn invoke(&self, request: Zeroizing<String>) -> Result<Zeroizing<String>, RuntimeError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if !request.contains("\"type\":\"get\"") {
            self.write().await?;
        }
        SerializedPlatformStorageExecutor::invoke(&*self.documents, request).await
    }
}

/// The newest frame of every observation.
#[derive(Default)]
struct Seen {
    items: Mutex<Vec<crate::ItemProjection>>,
    unreadable: Mutex<Vec<crate::UnreadableItem>>,
    unsaved: Mutex<Vec<crate::UnsavedChange>>,
    vaults: Mutex<Vec<VaultProjection>>,
    operations: Mutex<Vec<OperationProjection>>,
    status: Mutex<Option<AccountStatus>>,
}

impl ObservationSink for Seen {
    fn publish(&self, projection: RuntimeProjection) {
        match projection {
            RuntimeProjection::Items(items) => {
                *self.items.lock().unwrap() = items.items;
                *self.unreadable.lock().unwrap() = items.unreadable;
                *self.unsaved.lock().unwrap() = items.unsaved;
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

/// An empty Device with Accounts that signed in before.
async fn installed_disk(
    rows: Arc<dyn SerializedReplicaExecutor>,
    accounts: &[(AccountId, &str)],
) -> Arc<TestDisk> {
    let disk = Arc::new(TestDisk {
        rows,
        documents: MemoryPlatform::new(),
        writes_left: Mutex::new(None),
        calls: AtomicU64::new(0),
        full_reads: AtomicU64::new(0),
        turn: Arc::default(),
        other_turn: Arc::default(),
        is_full: Default::default(),
        has_no_turns: Default::default(),
    });
    let incarnation = crate::Incarnation::from(INCARNATION);
    let replica = Replica::new(Arc::new(SerializedReplicaPersistence::new(disk.clone())));
    let storage = PlatformStorage::for_platform(disk.clone(), crate::ClientPlatform::Web);
    let mut catalog = Vec::new();
    for (account_id, server_url) in accounts {
        replica
            .install(account_id.clone(), USER.into(), incarnation.clone(), None)
            .await
            .unwrap();
        let metadata = AccountMetadataDocument::new(
            account_id.clone(),
            incarnation.clone(),
            USER.into(),
            "user-1@example.com".into(),
            "User One".into(),
            (*server_url).into(),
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
            account_id.clone(),
            incarnation.clone(),
            "A3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2".into(),
            START_MS,
            Some(START_MS),
        );
        storage
            .store_quick_unlock(&quick_unlock.unwrap())
            .await
            .unwrap();
        catalog.push(DeviceCatalogAccount {
            account_id: account_id.clone(),
            active_incarnation: Some(incarnation.clone()),
            pending_install: None,
            removal_pending: false,
        });
    }
    storage
        .store_device_catalog(&DeviceCatalogDocument::new(catalog).unwrap())
        .await
        .unwrap();
    disk
}

/// What a tab keeps for itself after the password was entered in it.
async fn new_tab(server: &TestServer) -> Arc<MemoryPlatform> {
    let tab = MemoryPlatform::new();
    sign_in(&tab, account(), server).await;
    tab
}

async fn sign_in(tab: &Arc<MemoryPlatform>, account_id: AccountId, server: &TestServer) {
    let (token, expires) = server.state().sign_in();
    let mut session = CurrentSessionDocument::new(
        account_id,
        INCARNATION.into(),
        token,
        Some("session-1".into()),
        expires,
        Some(expires),
        "encrypted-private-key".into(),
    )
    .unwrap();
    session.renew_halfway(server.state().now_ms);
    PlatformStorage::for_platform(tab.clone(), crate::ClientPlatform::Web)
        .store_current_session(&session)
        .await
        .unwrap();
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
        let disk = installed_disk(rows, &[(account(), "https://vault.example.test")]).await;
        let device = Self::open(server.clone(), disk, new_tab(server).await, Arc::default()).await;
        device.unlock().await;
        device
    }

    /// A Device with a second Account at another Server. Both are unlocked.
    pub(super) async fn start_with_two_accounts(
        server: &Arc<TestServer>,
        other: &Arc<TestServer>,
    ) -> Self {
        server.set_neighbour(other);
        let accounts = [
            (account(), "https://vault.example.test"),
            (other_account(), NEIGHBOUR),
        ];
        let rows = PlainReplica::new(InMemoryReplica::default());
        let disk = installed_disk(rows, &accounts).await;
        let tab = new_tab(server).await;
        sign_in(&tab, other_account(), other).await;
        let device = Self::open(server.clone(), disk, tab, Arc::default()).await;
        device.unlock_as(&other_account()).await;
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
            Arc::new(HttpTransport::with_timer(server.clone(), clock.clone())),
            Some(config),
            false,
            clock.clone(),
            clock.clone(),
        );
        runtime.install_local_databases(disk.clone());
        super::teardown_tests::install_empty_cleanup_ports(&runtime);
        runtime.open().await.unwrap();
        let device = Self {
            background: vec![tokio::spawn(Arc::clone(&runtime).run_background_work())],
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
        let tab = new_tab(&self.server).await;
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
        self.unlock_as(&account()).await;
        self.observe(ObservationRequest::Items {
            account_id: account(),
        });
        self.settle().await;
    }

    async fn unlock_as(&self, account_id: &AccountId) {
        self.runtime.unlock_account(account_id).await.unwrap();
        self.runtime.note_local_unlock_completed(account_id).await;
        self.runtime.note_session_available(account_id);
    }

    /// The person proves the master password again, which brings a new Session.
    pub(super) async fn sign_in_again(&self) {
        sign_in(&self.tab, account(), &self.server).await;
        self.runtime.note_session_available(&account());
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
        self.server.state().now_ms = self.clock.now();
        self.clock.moved.notify_waiters();
        self.settle().await;
    }

    pub(super) fn set_clock_back(&self, milliseconds: u64) {
        let set_back = &self.clock.set_back_ms;
        set_back.fetch_add(milliseconds, Ordering::SeqCst);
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

    /// What the person still has to decide about.
    pub(super) fn unsaved(&self) -> Vec<crate::UnsavedChange> {
        self.seen.unsaved.lock().unwrap().clone()
    }

    /// The Items that are named without any content.
    pub(super) fn unreadable(&self) -> Vec<String> {
        let unreadable = self.seen.unreadable.lock().unwrap();
        unreadable.iter().map(|item| item.item_id.clone()).collect()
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

/// A page that only the Server can fill.
pub(super) fn members_page(vault_id: &str) -> RuntimeRequest {
    RuntimeRequest::ListVaultMembers {
        account_id: account(),
        vault_id: vault_id.into(),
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
