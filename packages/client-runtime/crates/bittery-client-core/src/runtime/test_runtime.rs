//! One Device of a person, for tests that say what happens to them.
//!
//! The real Runtime runs with all of its background work against [`TestServer`], a disk that can
//! stop at any write and a clock that only moves when a test moves it. Tests ask through `request`
//! and look at what `observe` delivered.
use super::operation_fixtures::{auth_config, MemoryPlatform, PlainReplica};
use super::projections::SeenParts;
use super::test_files::chosen;
use super::test_server::{
    Credentials, Step, Steps, TestServer, DOOR, NEIGHBOUR, NEIGHBOUR_DOOR, SECRET_KEY, USER,
};
use super::*;
use crate::server_address::DoorSecret;
use crate::{
    platform_storage::{
        AccountMetadataDocument, CurrentSessionDocument, DeviceCatalogAccount,
        DeviceCatalogDocument, QuickUnlockDocument, SerializedPlatformStorageExecutor,
    },
    replica::{
        InMemoryReplica, ReplicaPersistenceRequest, SerializedReplicaExecutor,
        SerializedReplicaPersistence,
    },
    AccountStatus, ItemDraft, ItemProjectionStatus, LoginItemData, OperationProjection,
    OperationResolution, VaultProjection,
};
use async_trait::async_trait;

pub(super) const START_MS: u64 = 1_700_000_000_000;
const INCARNATION: &str = "incarnation-1";
pub(super) const HOME_SERVER: &str = "https://vault.example.test";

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
    /// How long the computer slept. Its clocks go on then, and whoever waits for a timer waits longer.
    slept_ms: AtomicU64,
    /// How far the clock is set wrong. It shows another time then, and a timer runs on.
    wrong_by_ms: std::sync::atomic::AtomicI64,
    moved: tokio::sync::Notify,
}

impl ManualClock {
    fn now(&self) -> u64 {
        START_MS + self.passed_ms.load(Ordering::SeqCst)
    }
}

impl Clock for ManualClock {
    fn now_ms(&self) -> Result<u64, RuntimeError> {
        let slept_ms = self.slept_ms.load(Ordering::SeqCst);
        let wrong_by_ms = self.wrong_by_ms.load(Ordering::SeqCst);
        Ok((self.now() + slept_ms).saturating_add_signed(wrong_by_ms))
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
        self.passed_ms.load(Ordering::SeqCst) + self.slept_ms.load(Ordering::SeqCst)
    }
}

/// Everything one Device stores. It outlives every Runtime that uses it.
pub(super) struct TestDisk {
    steps: Arc<Steps>,
    rows: Arc<dyn SerializedReplicaExecutor>,
    pub(super) documents: Arc<MemoryPlatform>,
    /// The caller goes away after the write reaches disk but before the Runtime hears back.
    pub(super) cancel_after_commit: Mutex<Option<RequestCancellation>>,
    /// How many more writes happen before the power goes out.
    writes_left: Mutex<Option<usize>>,
    /// How many more writes work before the disk is full.
    room: Mutex<Option<usize>>,
    /// Only one write does not fit any more.
    is_full_once: std::sync::atomic::AtomicBool,
    calls: AtomicU64,
    /// How often somebody read all rows of the Account.
    full_reads: AtomicU64,
    /// What only one tab at a time does.
    turns: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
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
    async fn turn(&self, at: &str) -> Option<Turn> {
        if self.has_no_turns.load(Ordering::SeqCst) {
            return None;
        }
        Some(Box::new(self.take_turn(at).await))
    }
}

/// The storage as one tab sees it. The Session is its own, everything else is shared.
#[derive(Clone)]
pub(super) struct TabStorage {
    pub(super) steps: Arc<Steps>,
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
        self.steps.pass(Step::Local).await;
        storage.invoke(request).await
    }
}

impl TestDisk {
    /// Whoever holds it is the only tab that does this.
    async fn take_turn(&self, at: &str) -> tokio::sync::OwnedMutexGuard<()> {
        let turn = {
            let mut turns = self.turns.lock().unwrap();
            Arc::clone(turns.entry(at.to_owned()).or_default())
        };
        turn.lock_owned().await
    }

    /// Whoever holds it is the one tab that may talk to the Server.
    pub(super) async fn turn_at_the_server(&self) -> tokio::sync::OwnedMutexGuard<()> {
        self.take_turn(&format!("server:{}", account().as_str()))
            .await
    }

    fn has_no_room(&self) -> bool {
        let mut left = self.room.lock().unwrap();
        match &mut *left {
            Some(0) => {
                if self.is_full_once.load(Ordering::SeqCst) {
                    *left = None;
                }
                true
            }
            Some(room) => {
                *room -= 1;
                false
            }
            None => false,
        }
    }

    /// A write after the power went out never answers, because nobody is there to hear it.
    async fn write(&self) -> Result<(), RuntimeError> {
        let is_full = self.has_no_room();
        if is_full || self.is_full.load(Ordering::SeqCst) {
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

    /// The settings of the Account say nothing readable any more.
    pub(super) fn spoil(&self, document: &str) {
        let mut values = self.documents.values.lock().unwrap();
        let key = format!("{}:{document}", account().as_str());
        let area = "devicePlain".to_owned();
        let stored = values.keys().find(|(_, stored)| stored.ends_with(&key));
        let key = stored.map_or(
            format!("bittery:runtime:platform-storage:account:9:{key}"),
            |(_, stored)| stored.clone(),
        );
        values.insert((area, key), "{".into());
    }

    /// The disk is full after this many writes. `None` makes room again.
    pub(super) fn fail_after(&self, writes: impl Into<Option<usize>>) {
        *self.room.lock().unwrap() = writes.into();
        self.is_full_once.store(false, Ordering::SeqCst);
    }

    /// The write after these does not fit. Whatever comes then is smaller and does.
    pub(super) fn fail_once_after(&self, writes: usize) {
        self.fail_after(writes);
        self.is_full_once.store(true, Ordering::SeqCst);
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
        self.steps.pass(Step::Local).await;
        let committing = request.contains("\"type\":\"commit\"");
        let answer = self.rows.invoke(request).await;
        if committing {
            let cancel = self.cancel_after_commit.lock().unwrap().take();
            if let Some(cancel) = cancel {
                cancel.cancel();
                tokio::task::yield_now().await;
            }
        }
        answer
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
    next_vault_color: Mutex<Option<crate::server_contract::VaultColor>>,
    /// How often the Vaults were sent.
    vault_frames: AtomicU64,
    /// How often the Items were sent after the first time.
    item_frames: AtomicU64,
    last_used: Mutex<crate::LastUsed>,
    former_members: Mutex<Vec<crate::FormerMember>>,
    leak_check: Mutex<crate::LeakCheck>,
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
                *self.last_used.lock().unwrap() = items.last_used;
                *self.former_members.lock().unwrap() = items.former_members;
                *self.leak_check.lock().unwrap() = items.leak_check;
                *self.next_vault_color.lock().unwrap() = Some(items.next_vault_color);
                self.vault_frames.fetch_add(1, Ordering::SeqCst);
            }
            RuntimeProjection::ItemsUpdate(update) => {
                if let Some(items) = update.items {
                    self.item_frames.fetch_add(1, Ordering::SeqCst);
                    *self.items.lock().unwrap() = items;
                    *self.unreadable.lock().unwrap() = update.unreadable.unwrap();
                    *self.unsaved.lock().unwrap() = update.unsaved.unwrap();
                }
                if let Some(vaults) = update.vaults {
                    *self.vaults.lock().unwrap() = vaults;
                    *self.next_vault_color.lock().unwrap() = update.next_vault_color;
                    self.vault_frames.fetch_add(1, Ordering::SeqCst);
                }
                if let Some(last_used) = update.last_used {
                    *self.last_used.lock().unwrap() = last_used;
                }
                if let Some(leak_check) = update.leak_check {
                    *self.leak_check.lock().unwrap() = leak_check;
                }
                if let Some(former_members) = update.former_members {
                    *self.former_members.lock().unwrap() = former_members;
                }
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

    fn retract(&self) {
        self.items.lock().unwrap().clear();
        self.unreadable.lock().unwrap().clear();
        self.unsaved.lock().unwrap().clear();
        self.vaults.lock().unwrap().clear();
        *self.last_used.lock().unwrap() = Default::default();
        self.former_members.lock().unwrap().clear();
        *self.leak_check.lock().unwrap() = Default::default();
    }
}

/// Shortcuts to a state that a person reaches with requests. The ceremonies have tests of their own.
impl Runtime {
    pub(crate) fn replica(&self) -> Arc<Replica> {
        Arc::clone(&self.replica)
    }

    /// Builds a Runtime for a test that decides itself when time passes.
    pub(crate) fn with_test_dispatch_environment(
        replica: Arc<dyn SerializedReplicaExecutor>,
        platform: Arc<dyn SerializedPlatformStorageExecutor>,
        http: Arc<dyn SerializedHttpExecutor>,
        auth_config: AuthClientConfig,
        clock: Arc<dyn Clock>,
        device_timer: Arc<dyn DeviceTimer>,
    ) -> Arc<Self> {
        let platform = PlatformStorage::for_platform(platform, auth_config.platform);
        Self::with_persistence(
            Arc::new(SerializedReplicaPersistence::new(replica)),
            Arc::new(platform),
            Arc::new(HttpTransport::new(http)),
            Some(auth_config),
            true,
            clock,
            device_timer,
        )
    }

    /// Unlocks an Account whose keys are those of the fixtures.
    pub(crate) async fn unlock_account(&self, account_id: &AccountId) -> Result<(), RuntimeError> {
        self.unlock_now(account_id)
    }

    fn unlock_now(&self, account_id: &AccountId) -> Result<(), RuntimeError> {
        self.open_with_keys(
            account_id,
            crate::test_fixtures::TEST_MASTER_UNLOCK_KEY,
            crate::test_fixtures::encrypted_private_key(),
        )
    }

    fn open_with(&self, account_id: &AccountId, person: &Credentials) -> Result<(), RuntimeError> {
        self.open_with_keys(
            account_id,
            person.master_unlock_key,
            &person.encrypted_private_key,
        )
    }

    fn open_with_keys(
        &self,
        account_id: &AccountId,
        master_unlock_key: [u8; 32],
        encrypted_private_key: &str,
    ) -> Result<(), RuntimeError> {
        let alive = self.until_lock(account_id)?;
        let keys = vault_key::VaultKeyMaterial::new(
            Zeroizing::new(master_unlock_key),
            encrypted_private_key.to_owned(),
        );
        self.open_session(alive, &self.require_snapshot(account_id)?, keys)
    }

    /// An Account that has just signed in for the first time.
    pub(crate) fn install_account(
        &self,
        account_id: AccountId,
        user_id: String,
        incarnation: crate::Incarnation,
    ) -> Result<(), RuntimeError> {
        self.ensure_open()?;
        let installed = self
            .replica
            .install(account_id.clone(), user_id, incarnation, None, &[]);
        self.replica.cache(crate::test_fixtures::now(installed)?);
        self.unlock_now(&account_id)
    }

    /// Reads what is stored, like a start without any of its checks.
    pub(crate) async fn restore_known_accounts(
        &self,
        account_ids: Vec<AccountId>,
    ) -> Result<(), RuntimeError> {
        let mut restored = Vec::new();
        for account_id in &account_ids {
            let state = self.replica.load(account_id).await?;
            restored.push(state.ok_or_else(local_access::sign_in_required)?);
        }
        self.replica.replace_cache(&restored);
        self.publish_change();
        Ok(())
    }

    /// Changes an Account like another tab would, and shows it.
    pub(crate) fn edit_account<T>(
        &self,
        account_id: &AccountId,
        mut change: impl FnMut(&mut AccountState) -> T,
    ) -> T {
        let change = self.replica.update(account_id, |state| Ok(change(state)));
        let value = crate::test_fixtures::now(change);
        let _ = self.follow_stored(account_id);
        self.publish_change();
        value.unwrap()
    }

    /// Leaves an Account as ready for local writes as a first Sync would.
    pub(crate) fn seed_personal_vault(&self, account_id: &AccountId) {
        self.edit_account(account_id, |state| {
            let vault = crate::test_fixtures::personal_vault("vault-1", &state.user_id);
            let cursor = crate::replica::SyncCursor::CapturedValue {
                id: "history_0".into(),
            };
            state.replace_cache(vec![vault], Vec::new(), cursor);
        });
    }

    /// What an observation would show now.
    pub(crate) fn shown(
        &self,
        request: &ObservationRequest,
    ) -> Result<RuntimeProjection, RuntimeError> {
        self.projection(&self.access(), request, &mut SeenParts::default())
    }

    pub(crate) fn lock_epoch(&self, account_id: &AccountId) -> Option<u64> {
        let state = self.replica.snapshot(account_id);
        state.map(|state| state.lock_epoch)
    }

    pub(crate) fn account_access_state(
        &self,
        account_id: &AccountId,
    ) -> Option<AccountAccessState> {
        let access = self.access();
        access
            .accounts
            .get(account_id)
            .map(|account| account.state())
    }

    /// The guard of an Item as the list shows it now.
    pub(crate) fn edit_guard_of(
        &self,
        account_id: &AccountId,
        item_id: &str,
    ) -> crate::ItemEditGuard {
        let session = self.opened(account_id).expect("the Account is unlocked");
        let shown = session.shown();
        let item = shown.items.iter().find(|item| item.item_id == item_id);
        item.unwrap().edit_guard.clone().unwrap()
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
    steps: &Arc<Steps>,
) -> Arc<TestDisk> {
    let disk = Arc::new(TestDisk {
        steps: steps.clone(),
        rows,
        documents: MemoryPlatform::new(),
        cancel_after_commit: Mutex::default(),
        writes_left: Mutex::new(None),
        room: Mutex::new(None),
        is_full_once: Default::default(),
        calls: AtomicU64::new(0),
        full_reads: AtomicU64::new(0),
        turns: Mutex::default(),
        is_full: Default::default(),
        has_no_turns: Default::default(),
    });
    let incarnation = crate::Incarnation::from(INCARNATION);
    let replica = Replica::new(Arc::new(SerializedReplicaPersistence::new(disk.clone())));
    let storage = PlatformStorage::for_platform(disk.clone(), crate::ClientPlatform::Web);
    let mut catalog = Vec::new();
    for (account_id, server_url) in accounts {
        replica
            .install(
                account_id.clone(),
                USER.into(),
                incarnation.clone(),
                None,
                &[],
            )
            .await
            .unwrap();
        let mut metadata = AccountMetadataDocument::new(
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
        )
        .unwrap();
        metadata.door = DoorSecret::parse(match *server_url {
            NEIGHBOUR => NEIGHBOUR_DOOR,
            _ => DOOR,
        });
        storage.store_account_metadata(&metadata).await.unwrap();
        let quick_unlock = QuickUnlockDocument::new(
            account_id.clone(),
            incarnation.clone(),
            SECRET_KEY.into(),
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
    let storage = PlatformStorage::for_platform(tab.clone(), crate::ClientPlatform::Web);
    sign_in_to(storage, account_id, server).await;
}

async fn sign_in_to(storage: PlatformStorage, account_id: AccountId, server: &TestServer) {
    let (token, expires) = server.state().sign_in();
    let mut session = CurrentSessionDocument::new(
        account_id,
        INCARNATION.into(),
        token,
        Some("session-1".into()),
        expires,
        Some(expires),
        server.state().credentials.encrypted_private_key.clone(),
    )
    .unwrap();
    session.renew_halfway(server.state().now_ms);
    storage.store_current_session(&session).await.unwrap();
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
        let disk = installed_disk(rows, &[(account(), HOME_SERVER)], &server.steps).await;
        let device = Self::open(server.clone(), disk, new_tab(server).await, Arc::default()).await;
        device.unlock().await;
        device
    }

    /// The same person with a phone, whose system names a page without its port.
    pub(super) async fn on_a_phone(server: &Arc<TestServer>) -> Self {
        Self::phone_at(server, HOME_SERVER).await
    }

    pub(super) async fn phone_at(server: &Arc<TestServer>, origin: &str) -> Self {
        let rows = PlainReplica::new(InMemoryReplica::default());
        let disk = installed_disk(rows, &[(account(), origin)], &server.steps).await;
        let mut config = auth_config();
        config.platform = crate::ClientPlatform::Mobile;
        // A phone keeps its Session, and there is no tab.
        let storage = PlatformStorage::for_platform(disk.clone(), config.platform);
        sign_in_to(storage, account(), server).await;
        let tab = MemoryPlatform::new();
        let device = Self::start_as(config, server.clone(), disk, tab, Arc::default());
        let device = device.opened().await;
        device.unlock().await;
        device
    }

    /// A Device that nobody has used yet.
    pub(super) async fn empty(server: &Arc<TestServer>) -> Self {
        let rows = PlainReplica::new(InMemoryReplica::default());
        let disk = installed_disk(rows, &[], &server.steps).await;
        let device = Self::start_up(server.clone(), disk, MemoryPlatform::new(), Arc::default());
        device.runtime.open().await.unwrap();
        device
    }

    /// A Device with a second Account at another Server. Both are unlocked.
    pub(super) async fn start_with_two_accounts(
        server: &Arc<TestServer>,
        other: &Arc<TestServer>,
    ) -> Self {
        server.set_neighbour(other);
        let accounts = [(account(), HOME_SERVER), (other_account(), NEIGHBOUR)];
        let rows = PlainReplica::new(InMemoryReplica::default());
        let disk = installed_disk(rows, &accounts, &server.steps).await;
        let tab = new_tab(server).await;
        sign_in(&tab, other_account(), other).await;
        let device = Self::open(server.clone(), disk, tab, Arc::default()).await;
        device.unlock_as(&other_account()).await;
        device.unlock().await;
        device
    }

    pub(super) async fn two_paired_accounts(
        server: &Arc<TestServer>,
        other: &Arc<TestServer>,
    ) -> Self {
        server.set_neighbour(other);
        let accounts = [(account(), HOME_SERVER), (other_account(), NEIGHBOUR)];
        let rows = PlainReplica::new(InMemoryReplica::default());
        let disk = installed_disk(rows, &accounts, &server.steps).await;
        let mut config = auth_config();
        config.platform = crate::ClientPlatform::Mobile;
        for (id, source) in [(account(), server), (other_account(), other)] {
            let storage = PlatformStorage::for_platform(disk.clone(), config.platform);
            let mut metadata = storage
                .load_account_metadata(&id, &crate::Incarnation::from(INCARNATION))
                .await
                .unwrap()
                .unwrap();
            metadata.door.as_mut().unwrap().pin = Some([0xab; 32]);
            metadata.routes = vec!["https://vpn.test".into()];
            storage.store_account_metadata(&metadata).await.unwrap();
            sign_in_to(storage, id, source).await;
        }
        let device = Self::start_as(
            config,
            server.clone(),
            disk,
            MemoryPlatform::new(),
            Arc::default(),
        )
        .opened()
        .await;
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
        Self::start_up(server, disk, tab, clock).opened().await
    }

    async fn opened(self) -> Self {
        self.runtime.open().await.unwrap();
        self.observe(ObservationRequest::Operations {
            account_id: account(),
        });
        self.observe(ObservationRequest::RuntimeStatus {
            account_id: Some(account()),
        });
        self.settle().await;
        self
    }

    fn start_up(
        server: Arc<TestServer>,
        disk: Arc<TestDisk>,
        tab: Arc<MemoryPlatform>,
        clock: Arc<ManualClock>,
    ) -> Self {
        Self::start_as(auth_config(), server, disk, tab, clock)
    }

    fn start_as(
        config: crate::AuthClientConfig,
        server: Arc<TestServer>,
        disk: Arc<TestDisk>,
        tab: Arc<MemoryPlatform>,
        clock: Arc<ManualClock>,
    ) -> Self {
        let runtime = Runtime::with_persistence(
            Arc::new(SerializedReplicaPersistence::new(disk.clone())),
            Arc::new(PlatformStorage::for_platform(
                Arc::new(TabStorage {
                    steps: server.steps.clone(),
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
        Self {
            background: vec![tokio::spawn(Arc::clone(&runtime).run_background_work())],
            runtime,
            server,
            disk,
            tab,
            clock,
            seen: Arc::default(),
            observations: Mutex::default(),
        }
    }

    /// The process ends without a word and the app starts again. The Account is locked.
    pub(super) async fn crash_and_restart(self) -> Self {
        let (device, opened) = self.crash_and_try_again().await;
        opened.unwrap();
        if device.runtime.replica.snapshot(&account()).is_some() {
            device.observe(ObservationRequest::Operations {
                account_id: account(),
            });
            device.observe(ObservationRequest::RuntimeStatus {
                account_id: Some(account()),
            });
        }
        device.settle().await;
        device
    }

    /// Also answers whether the start worked.
    pub(super) async fn crash_and_try_again(self) -> (Self, Result<(), RuntimeError>) {
        for task in &self.background {
            task.abort();
        }
        self.disk.stop_after(None);
        let device = Self::start_up(
            self.server.clone(),
            self.disk.clone(),
            self.tab.clone(),
            self.clock.clone(),
        );
        let opened = device.runtime.open().await;
        (device, opened)
    }

    /// The process beside the app that only answers. It has the same databases and the same stored Session.
    #[cfg(feature = "mobile")]
    pub(super) async fn answering_beside(&self) -> Self {
        let config = self.runtime.auth_client_config.clone().unwrap();
        let config = config.only_for_answers();
        let (server, disk) = (self.server.clone(), self.disk.clone());
        let beside = Self::start_as(config, server, disk, self.tab.clone(), self.clock.clone());
        beside.runtime.open().await.unwrap();
        beside
    }

    /// Somebody opens another tab of the same browser.
    pub(super) async fn start_another_tab(&self) -> (Self, Result<(), RuntimeError>) {
        let clock = self.clock.clone();
        let (server, disk) = (self.server.clone(), self.disk.clone());
        let tab = Self::start_up(server, disk, MemoryPlatform::new(), clock);
        let opened = tab.runtime.open().await;
        (tab, opened)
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

    pub(super) fn observe(&self, request: ObservationRequest) {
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
        let person = self.server.state().credentials.clone();
        self.runtime.open_with(account_id, &person).unwrap();
        self.runtime.share_unlock().await;
    }

    /// What the person types on the lock screen.
    pub(super) async fn enter_password(
        &self,
        password: &str,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.request(quick_unlock(password)).await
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
            .load_current_session(&account(), &self.incarnation())
            .await;
        session.unwrap().is_some()
    }

    /// Whether the master password alone could open the Account.
    pub(super) async fn has_unlock_material(&self) -> bool {
        let storage = &self.runtime.platform_storage;
        let quick_unlock = storage
            .load_quick_unlock(&account(), &self.incarnation())
            .await;
        quick_unlock.unwrap().is_some() || self.has_session().await
    }

    fn incarnation(&self) -> crate::Incarnation {
        let state = self.runtime.replica.snapshot(&account());
        state.map_or(INCARNATION.into(), |state| state.incarnation.clone())
    }

    /// Everything this Device stores, with the names under which it does.
    pub(super) async fn everything_stored(&self) -> String {
        let shared = self.disk.documents.values.lock().unwrap().clone();
        let of_the_tab = self.tab.values.lock().unwrap().clone();
        format!("{shared:?}{of_the_tab:?}{}", self.disk.stored().await)
    }

    /// Takes away how many there were. Nothing else of the Device changes.
    pub(super) fn forget_wrong_passwords(&self) {
        let mut documents = self.disk.documents.values.lock().unwrap();
        let before = documents.len();
        documents.retain(|(_, key), _| !key.ends_with(":wrong-passwords"));
        assert_eq!(documents.len(), before - 1);
    }

    /// How many sign-ins have left something on this Device.
    pub(super) async fn incarnations_stored(&self) -> usize {
        let keys = self.disk.documents.values.lock().unwrap();
        let of_an_account = keys.keys().filter_map(|(_, key)| {
            let (_, rest) = key.split_once(":incarnation:")?;
            rest.split(':').nth(1).map(str::to_owned)
        });
        of_an_account
            .collect::<std::collections::BTreeSet<_>>()
            .len()
    }

    /// Like a host that sends a request and goes on.
    pub(super) fn begin(
        &self,
        request: RuntimeRequest,
        file: Option<RequestFile>,
    ) -> tokio::task::JoinHandle<Result<RuntimeResponse, RuntimeError>> {
        let runtime = Arc::clone(&self.runtime);
        tokio::spawn(async move {
            runtime
                .answer(request, file, RequestCancellation::new(), |outcome| outcome)
                .await
        })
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

    pub(super) async fn upload(
        &self,
        item_id: &str,
        content: &[u8],
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.request_with(upload(item_id, content), chosen(content))
            .await
    }

    pub(super) async fn request_with(
        &self,
        request: RuntimeRequest,
        file: Option<RequestFile>,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.runtime
            .answer(request, file, RequestCancellation::new(), |outcome| outcome)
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

    /// The person closes the computer and opens it again.
    pub(super) fn sleep(&self, milliseconds: u64) {
        let slept = &self.clock.slept_ms;
        slept.fetch_add(milliseconds, Ordering::SeqCst);
    }

    pub(super) fn set_clock_back(&self, milliseconds: u64) {
        let wrong_by = &self.clock.wrong_by_ms;
        wrong_by.fetch_sub(milliseconds as i64, Ordering::SeqCst);
    }

    pub(super) fn set_clock_ahead(&self, milliseconds: u64) {
        let wrong_by = &self.clock.wrong_by_ms;
        wrong_by.fetch_add(milliseconds as i64, Ordering::SeqCst);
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

    pub(super) fn vaults(&self) -> Vec<VaultProjection> {
        self.seen.vaults.lock().unwrap().clone()
    }

    pub(super) fn next_vault_color(&self) -> crate::server_contract::VaultColor {
        let next = *self.seen.next_vault_color.lock().unwrap();
        next.expect("the Vaults were shown")
    }

    pub(super) fn vault_ids(&self) -> Vec<String> {
        let vaults = self.vaults().into_iter();
        vaults.map(|vault| vault.vault_id).collect()
    }

    /// Who can open a Vault, by name.
    pub(super) fn members(&self, vault_id: &str) -> Vec<String> {
        let mut vaults = self.vaults().into_iter();
        let vault = vaults.find(|vault| vault.vault_id == vault_id);
        let members = vault.map_or(Vec::new(), |vault| vault.members);
        members.into_iter().map(|member| member.name).collect()
    }

    pub(super) fn item_frames(&self) -> u64 {
        self.seen.item_frames.load(Ordering::SeqCst)
    }

    pub(super) fn last_used(&self) -> crate::LastUsed {
        self.seen.last_used.lock().unwrap().clone()
    }

    pub(super) fn leak_check(&self) -> crate::LeakCheck {
        self.seen.leak_check.lock().unwrap().clone()
    }

    pub(super) fn former_members(&self) -> Vec<crate::FormerMember> {
        self.seen.former_members.lock().unwrap().clone()
    }

    pub(super) fn vault_frames(&self) -> u64 {
        self.seen.vault_frames.load(Ordering::SeqCst)
    }

    /// The new key of a Vault that this person is asked to confirm.
    pub(super) fn unconfirmed_key(&self, vault_id: &str) -> Option<String> {
        self.shown_vault(vault_id).unconfirmed_key_id
    }

    pub(super) fn shown_vault(&self, vault_id: &str) -> VaultProjection {
        let vaults = self.seen.vaults.lock().unwrap();
        let vault = vaults.iter().find(|vault| vault.vault_id == vault_id);
        vault.expect("the Vault is visible").clone()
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
        self.edit_to(item_id, login(title))
    }

    pub(super) fn edit_to(&self, item_id: &str, draft: ItemDraft) -> RuntimeRequest {
        let shown = self.item(item_id).expect("the Item is in the list");
        RuntimeRequest::UpdateItem {
            account_id: account(),
            item_id: item_id.into(),
            guard: shown.edit_guard.expect("the Item can be edited"),
            draft,
            removed_passkeys: Vec::new(),
            target_vault_id: None,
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

pub(super) fn quick_unlock(password: &str) -> RuntimeRequest {
    RuntimeRequest::QuickUnlock {
        account_id: account(),
        master_password: password.into(),
    }
}

/// Everything that a new Device asks for.
pub(super) fn full_sign_in(password: &str) -> RuntimeRequest {
    RuntimeRequest::SignIn {
        server_url: format!("{HOME_SERVER}/open#{DOOR}"),
        email: super::test_server::EMAIL.into(),
        master_password: password.into(),
        secret_key: SECRET_KEY.into(),
        insecure_transport_confirmed: false,
    }
}

/// `report.txt` as a new file of an Item.
pub(super) fn upload(item_id: &str, content: &[u8]) -> RuntimeRequest {
    RuntimeRequest::UploadAttachment {
        import_file: None,
        account_id: account(),
        item_id: item_id.into(),
        name: "report.txt".into(),
        content_type: "text/plain".into(),
        file_size: content.len() as u64,
        vault_id: None,
    }
}

/// A page that only the Server can fill.
pub(super) fn members_page() -> RuntimeRequest {
    RuntimeRequest::ReadTeamPage {
        account_id: account(),
    }
}

pub(super) fn favorite(item_id: &str) -> RuntimeRequest {
    RuntimeRequest::SetItemFavorite {
        account_id: account(),
        item_id: item_id.into(),
        favorite: true,
    }
}

pub(super) fn trash(item_id: &str) -> RuntimeRequest {
    RuntimeRequest::TrashItem {
        account_id: account(),
        item_id: item_id.into(),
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
        sealed_passkeys: None,
        draft: login(title),
        favorite: false,
    });
    RuntimeRequest::ImportItems {
        reservation: None,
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
