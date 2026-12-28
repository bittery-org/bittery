//! What exists only while an Account is unlocked, and who may see it.
//!
//! An unlock makes a `Session`. A Lock takes it away, ends its lifetime and waits until nobody holds
//! any of it. So whatever needs a key either finishes on this Device at once, or runs in
//! `Alive::run`, which drops it together with everything it holds.
//!
//! One mutex guards all of it. A host gets something only under this mutex and after a look at the
//! Session, so nothing that was opened reaches it once a Lock has begun.
use super::account_setup::AccountSetup;
use super::changes::AccountScope;
#[cfg(feature = "mobile")]
use super::password_report::Ratings;
use super::projections::{is_empty_update, SeenParts};
use super::shown_items::{show, ShownItems};
use super::vault_key::VaultKeyMaterial;
use super::*;
use crate::{platform_storage::AccountMetadataDocument, server_address::DoorSecret};
#[cfg(feature = "mobile")]
use std::collections::HashSet;
use std::{collections::BTreeMap, future::Future, sync::MutexGuard};
use tokio::sync::watch;

/// Work that ends together.
pub(super) struct Lifetime {
    alive: Alive,
    gone: watch::Receiver<()>,
    /// The ones before this. Whoever ends this one waits for them too.
    before: Ended,
}

/// Part of a lifetime. Its end is complete when the last of these is dropped.
#[derive(Clone)]
pub(super) struct Alive(Arc<Shared>);

/// A sign-in, a signup or a recovery from its start until its Account is known.
#[derive(Clone)]
pub(super) struct SigningIn {
    alive: Alive,
    /// How often somebody had left the app by then.
    departures: u64,
}

impl std::ops::Deref for SigningIn {
    type Target = Alive;
    fn deref(&self) -> &Alive {
        &self.alive
    }
}

struct Shared {
    over: RequestCancellation,
    /// Nothing is ever sent. The receivers see when it is dropped.
    _gone: watch::Sender<()>,
}

/// A Lock whose number is not stored yet. Whoever unlocks waits for it, or the number that comes then
/// would close the Account again.
pub(super) struct Storing(
    #[allow(dead_code, reason = "it only has to be dropped")] watch::Sender<()>,
);

/// Lifetimes that are over. Some of the work may still have to notice.
#[must_use = "whoever ends something decides whether to wait for it"]
#[derive(Clone, Default)]
pub(super) struct Ended(Vec<watch::Receiver<()>>);

impl Default for Lifetime {
    fn default() -> Self {
        let (sender, gone) = watch::channel(());
        let over = RequestCancellation::new();
        let alive = Alive(Arc::new(Shared {
            over,
            _gone: sender,
        }));
        Self {
            alive,
            gone,
            before: Ended::default(),
        }
    }
}

impl Lifetime {
    pub(super) fn alive(&self) -> Alive {
        self.alive.clone()
    }

    /// Ends this one. The next begins at once.
    fn end(&mut self) -> Ended {
        let over = std::mem::take(self);
        over.alive.0.over.cancel();
        let mut ended = over.before;
        ended.0.retain(|gone| gone.has_changed().is_ok());
        ended.0.push(over.gone);
        self.before = ended.clone();
        ended
    }
}

impl Ended {
    pub(super) fn and(mut self, other: Self) -> Self {
        self.0.extend(other.0);
        self
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Waits for the work itself and never for the network. The caller holds none of it.
    pub(super) async fn gone(self) {
        for mut gone in self.0 {
            while gone.changed().await.is_ok() {}
        }
    }
}

impl Alive {
    pub(super) fn is_over(&self) -> bool {
        self.0.over.is_cancelled()
    }

    pub(super) async fn over(&self) {
        self.0.over.cancelled().await;
    }

    /// For somebody who asks whether this is over and must not hold up its end.
    pub(super) fn cancellation(&self) -> RequestCancellation {
        self.0.over.clone()
    }

    /// Runs work until it is done, its caller gives up, or this is over. Then it is dropped here,
    /// with everything it holds.
    pub(super) async fn run<T>(
        &self,
        cancellation: &RequestCancellation,
        work: impl Future<Output = Result<T, RuntimeError>>,
    ) -> Result<T, RuntimeError> {
        tokio::select! {
            biased;
            () = self.over() => Err(ended_meanwhile()),
            () = cancellation.cancelled() => Err(ended_meanwhile()),
            result = work => result,
        }
    }
}

/// The keys and the decrypted Items of one unlocked Account.
pub(super) struct Session {
    /// The Account as it was stored when it was opened. Another Lock number there means that another
    /// tab has locked.
    pub(super) scope: AccountScope,
    pub(super) keys: VaultKeyMaterial,
    shown: Mutex<ShownItems>,
    /// Whoever holds both has taken `shown` first.
    #[cfg(feature = "mobile")]
    ratings: Mutex<Ratings>,
    /// Files on their way and exports. They end as soon as one Vault disappears.
    transfers: Mutex<Lifetime>,
    pub(super) steps: super::fill_steps::FillSteps,
    /// The last field, so that the keys are gone before the end of the lifetime is known.
    pub(super) alive: Alive,
}

impl Session {
    fn new(scope: AccountScope, keys: VaultKeyMaterial, alive: Alive) -> Self {
        Self {
            scope,
            keys,
            shown: Mutex::default(),
            #[cfg(feature = "mobile")]
            ratings: Mutex::default(),
            transfers: Mutex::default(),
            steps: Default::default(),
            alive,
        }
    }

    #[cfg(feature = "mobile")]
    pub(super) fn ratings(&self) -> MutexGuard<'_, Ratings> {
        self.ratings.lock().expect("ratings lock poisoned")
    }

    pub(super) fn shown(&self) -> MutexGuard<'_, ShownItems> {
        self.shown.lock().expect("shown Items lock poisoned")
    }

    pub(super) fn transfers(&self) -> Alive {
        let transfers = self.transfers.lock().expect("transfer lock poisoned");
        transfers.alive()
    }

    fn end_transfers(&self) -> Ended {
        let mut transfers = self.transfers.lock().expect("transfer lock poisoned");
        transfers.end()
    }

    /// Decrypts what changed since the last time. What belongs to a Vault that is gone leaves in the
    /// same step: its key, its Items and every transfer. Answers whether there was one.
    pub(super) fn show(&self, state: &Arc<AccountState>) -> Option<Ended> {
        let mut shown = self.shown();
        let before = shown.state.as_ref();
        if before.is_some_and(|before| before.revision >= state.revision) {
            return None;
        }
        let has_lost_a_vault = before.is_some_and(|before| {
            let mut vaults = before.vaults.keys().chain(before.new_vaults.keys());
            vaults.any(|vault_id| state.vault(vault_id).is_none())
        });
        let previous = std::mem::take(&mut *shown);
        *shown = show(state, &self.keys, previous);
        self.keys.keep_only(state);
        has_lost_a_vault.then(|| self.end_transfers())
    }
}

/// One Account as the hosts see it.
pub(super) struct AccountAccess {
    session: Option<Arc<Session>>,
    /// Every unlock on its way, the Session that comes of it, and all work with it.
    until_lock: Lifetime,
    storing: Ended,
    /// What it is without a Session.
    pub(super) closed_as: AccountAccessState,
    pub(super) identity: Option<AccountDisplayIdentity>,
    /// What opens its Server. No host sees it here.
    pub(super) door: Option<DoorSecret>,
    pub(super) routes: DirectRoutes,
    pub(super) waiting_reason: Option<AccountWaitingReason>,
    /// The Server refused a password that fits here, so somebody has changed it elsewhere.
    pub(super) has_other_password: bool,
    pub(super) contact: super::freshness::Contact,
    /// A Lock leaves it. Whoever signs out or removes the Account takes it away.
    pub(super) draft: Option<super::form_drafts::KeptDraft>,
    /// It is being removed. Nothing starts for it any more.
    pub(super) is_leaving: bool,
}

impl Default for AccountAccess {
    fn default() -> Self {
        Self {
            session: None,
            until_lock: Lifetime::default(),
            storing: Ended::default(),
            closed_as: AccountAccessState::SignedOut,
            identity: None,
            door: None,
            routes: DirectRoutes::default(),
            waiting_reason: None,
            has_other_password: false,
            contact: Default::default(),
            draft: None,
            is_leaving: false,
        }
    }
}

impl AccountAccess {
    pub(super) fn begin_storing(&mut self) -> Storing {
        let (sender, stored) = watch::channel(());
        self.storing.0.retain(|stored| stored.has_changed().is_ok());
        self.storing.0.push(stored);
        Storing(sender)
    }

    pub(super) fn describe(&mut self, metadata: &AccountMetadataDocument) {
        if self.routes.saved != metadata.routes
            || self.door != metadata.door
            || self
                .identity
                .as_ref()
                .and_then(|identity| identity.uses_desktop_server)
                != metadata.uses_desktop_server
        {
            self.routes
                .replace(&metadata.routes, metadata.uses_desktop_server == Some(true));
        }
        self.identity = Some(account_presentation(metadata));
        self.door = metadata.door.clone();
    }

    pub(super) fn state(&self) -> AccountAccessState {
        match self.session {
            Some(_) => AccountAccessState::Unlocked,
            None if self.is_leaving => AccountAccessState::SignedOut,
            None => self.closed_as,
        }
    }
}

struct Observer {
    request: ObservationRequest,
    sink: Arc<dyn ObservationSink>,
    /// The revision it saw last.
    seen: Option<u64>,
    parts: SeenParts,
}

#[derive(Default)]
pub(super) struct Access {
    pub(super) local_server_retired: bool,
    pub(super) accounts: HashMap<AccountId, AccountAccess>,
    pub(super) publication: Option<Arc<dyn DesktopPublication>>,
    /// Revoking browser access also invalidates any grant still held by the native host.
    pub(super) browser_generation: u64,
    /// Sign-ins, signups and recoveries. Their Account may not be known yet, so every Lock ends them.
    sign_in: Lifetime,
    /// What waits for the next request of a signup, a recovery or a new key.
    pub(super) setup: Option<AccountSetup>,
    /// Only the exact address that prompted the question can be approved.
    pub(super) pending_address: Option<crate::SecretString>,
    /// A replacement key approved for one sign-in. Cleared on Lock and never used by existing Sessions.
    pub(super) approved_address: Option<crate::SecretString>,
    /// The person was here a moment ago.
    #[cfg(feature = "mobile")]
    pub(super) person: Option<super::phone_passkeys::Person>,
    /// Apps that a website has named as its own, until the next Lock.
    #[cfg(feature = "mobile")]
    pub(super) app_links: HashSet<super::app_links::AppLink>,
    /// How often somebody has left the app who wants it locked then.
    departures: u64,
    observers: BTreeMap<u64, Observer>,
    next_observer: u64,
    /// Counts what hosts can see besides the Items and the accepted work.
    pub(super) revision: u64,
    is_wiping: bool,
}

impl Access {
    pub(super) fn retired_local_account(&self, id: &AccountId) -> bool {
        self.local_server_retired
            && self
                .accounts
                .get(id)
                .and_then(|account| account.identity.as_ref())
                .is_some_and(|identity| identity.server_url == crate::LOCAL_ORIGIN)
    }

    /// Something changed that a host may see.
    pub(super) fn touch(&mut self) {
        self.revision += 1;
    }

    pub(super) fn account(&mut self, account_id: &AccountId) -> &mut AccountAccess {
        self.accounts.entry(account_id.clone()).or_default()
    }

    pub(super) fn session(&self, account_id: &AccountId) -> Option<&Arc<Session>> {
        self.accounts.get(account_id)?.session.as_ref()
    }

    pub(super) fn is_leaving(&self, account_id: Option<&AccountId>) -> bool {
        let account = account_id.and_then(|account_id| self.accounts.get(account_id));
        self.is_wiping || account.is_some_and(|account| account.is_leaving)
    }

    pub(super) fn sign_in(&self) -> SigningIn {
        SigningIn {
            alive: self.sign_in.alive(),
            departures: self.departures,
        }
    }

    /// Then the Account of this one stays locked.
    pub(super) fn has_left_since(&self, sign_in: &SigningIn) -> bool {
        self.departures != sign_in.departures
    }

    pub(super) fn end_sign_ins(&mut self) -> Ended {
        self.approved_address = None;
        self.cancel_setup()
    }

    fn cancel_setup(&mut self) -> Ended {
        self.setup = None;
        self.pending_address = None;
        self.sign_in.end()
    }

    /// Somebody has left the app, and these Accounts have to be locked then. Whatever is about to open one ends.
    ///
    /// A sign-in, a signup and a recovery go on, because the Server may have the new keys already. Their Account
    /// stays locked. What they have reached stays too: the person may only be looking for the code in their mails.
    #[cfg(feature = "mobile")]
    pub(super) fn leave_app(&mut self, locked: &HashSet<AccountId>) -> Ended {
        let mut ended = Ended::default();
        for (account_id, account) in &mut self.accounts {
            if account.session.is_none() && locked.contains(account_id) {
                ended = ended.and(account.until_lock.end());
            }
        }
        self.departures += u64::from(!locked.is_empty());
        ended
    }

    /// Takes the Session away, together with everything that is about to make one. From here on no
    /// host gets anything that was opened, also not what waits in its sink.
    pub(super) fn close(
        &mut self,
        account_id: &AccountId,
        closed_as: Option<AccountAccessState>,
    ) -> Ended {
        #[cfg(feature = "mobile")]
        {
            self.person = None;
            self.app_links.clear();
        }
        let account = self.account(account_id);
        account.session = None;
        account.closed_as = closed_as.unwrap_or(account.closed_as);
        if closed_as == Some(AccountAccessState::SignedOut) {
            account.draft = None;
            account.contact.failed_loads = 0;
        }
        let ended = account.until_lock.end();
        self.show_items_again(account_id);
        self.touch();
        ended
    }

    /// Takes back what no host has read yet. Whatever may still be seen comes again.
    fn show_items_again(&mut self, account_id: &AccountId) {
        for observer in self.observers.values_mut() {
            if observer.request.shows_items_of() == Some(account_id) {
                observer.sink.retract();
                observer.seen = None;
                observer.parts = SeenParts::default();
            }
        }
    }

    /// Marks what is about to be removed, ends all of it, and lets nobody observe it any more.
    pub(super) fn leave(&mut self, scope: &TeardownScope) -> Ended {
        let mut ended = Ended::default();
        let leaving: Vec<_> = match scope {
            TeardownScope::Account { account_id } => vec![account_id.clone()],
            TeardownScope::Device => {
                self.is_wiping = true;
                ended = self.end_sign_ins();
                self.accounts.keys().cloned().collect()
            }
        };
        for account_id in &leaving {
            ended = ended.and(self.close(account_id, None));
            self.account(account_id).is_leaving = true;
        }
        self.observers.retain(|_, observer| {
            let account_id = observer.request.account_id();
            *scope != TeardownScope::Device
                && account_id.is_none_or(|account_id| !scope.covers(account_id))
        });
        ended
    }

    /// Nothing of it is left.
    pub(super) fn has_left(&mut self, scope: &TeardownScope) {
        match scope {
            TeardownScope::Account { account_id } => {
                self.accounts.remove(account_id);
            }
            TeardownScope::Device => {
                self.accounts.clear();
                self.is_wiping = false;
            }
        }
        self.touch();
    }

    fn end_everything(&mut self) -> Ended {
        self.observers.clear();
        let mut ended = self.end_sign_ins();
        for (_, mut account) in self.accounts.drain() {
            ended = ended.and(account.until_lock.end());
        }
        ended
    }
}

impl Runtime {
    pub(super) fn access(&self) -> MutexGuard<'_, Access> {
        self.access.lock().expect("access lock poisoned")
    }

    pub(super) fn opened(&self, account_id: &AccountId) -> Option<Arc<Session>> {
        self.access().session(account_id).cloned()
    }

    pub(super) fn is_unlocked(&self, account_id: &AccountId) -> bool {
        self.access().session(account_id).is_some()
    }

    /// The keys of an unlocked Account. Whoever holds them ends in `Alive::run` or without waiting
    /// for anything but this Device.
    pub(super) fn session(&self, account_id: &AccountId) -> Result<Arc<Session>, RuntimeError> {
        self.ensure_open()?;
        self.require_snapshot(account_id)?;
        let access = self.access();
        require_staying(&access, Some(account_id))?;
        access.session(account_id).cloned().ok_or_else(|| {
            RuntimeError::new(
                RuntimeErrorCode::AuthenticationRequired,
                "the selected Account is signed out or locked",
            )
        })
    }

    /// The time until the next Lock. An unlock that began before a Lock loses.
    pub(super) fn until_lock(&self, account_id: &AccountId) -> Result<Alive, RuntimeError> {
        self.ensure_open()?;
        self.require_snapshot(account_id)?;
        let mut access = self.access();
        require_staying(&access, Some(account_id))?;
        if access.retired_local_account(account_id) {
            return Err(RuntimeError::new(
                RuntimeErrorCode::AccessDenied,
                "The local Server has moved.",
            ));
        }
        Ok(access.account(account_id).until_lock.alive())
    }

    pub(super) async fn until_locks_are_stored(&self, account_id: &AccountId) {
        let storing = {
            let access = self.access();
            let account = access.accounts.get(account_id);
            account.map(|account| account.storing.clone())
        };
        storing.unwrap_or_default().gone().await;
    }

    pub(super) fn until_any_lock(&self) -> Result<SigningIn, RuntimeError> {
        self.ensure_open()?;
        let access = self.access();
        require_staying(&access, None)?;
        Ok(access.sign_in())
    }

    /// The same for work that takes the place of every sign-in, signup and recovery before it. Whatever ended
    /// `begun` came later than this work, and ends it as well.
    pub(super) fn start_recovery(
        &self,
        begun: &SigningIn,
        server_url: &str,
    ) -> Result<SigningIn, RuntimeError> {
        let mut access = self.access();
        if begun.is_over() {
            return Err(ended_meanwhile());
        }
        // Recovery continues discovery on the exact address the person confirmed.
        // Keep no approval from a different setup.
        if access.approved_address.as_deref() != Some(server_url) {
            access.approved_address = None;
        }
        let _ = access.cancel_setup();
        Ok(access.sign_in())
    }

    pub(super) fn is_leaving(&self, account_id: &AccountId) -> bool {
        self.access().is_leaving(Some(account_id))
    }

    /// Held while the list of Accounts changes, and before any `sign_in_of` or `storage_of`. No other
    /// tab touches the list meanwhile. Nobody waits for the network with it.
    pub(super) async fn catalog(&self) -> InEveryTab<tokio::sync::MutexGuard<'_, ()>> {
        let here = self.catalog.lock().await;
        InEveryTab {
            _others: self.only_here("catalog").await,
            _here: here,
        }
    }

    /// Like `storage_of`, for what opens an Account. All tabs of a browser share that, so the others
    /// wait too.
    pub(super) async fn sign_in_of(
        &self,
        account_id: &AccountId,
    ) -> Result<InEveryTab<tokio::sync::OwnedMutexGuard<()>>, RuntimeError> {
        let here = self.storage_of(account_id).await?;
        Ok(self.in_every_tab(account_id, here).await)
    }

    pub(super) async fn in_every_tab(
        &self,
        account_id: &AccountId,
        here: tokio::sync::OwnedMutexGuard<()>,
    ) -> InEveryTab<tokio::sync::OwnedMutexGuard<()>> {
        let at = format!("sign-in:{}", account_id.as_str());
        InEveryTab {
            _others: self.only_here(&at).await,
            _here: here,
        }
    }

    async fn only_here(&self, at: &str) -> Option<Turn> {
        self.local_databases()?.turn(at).await
    }

    /// Held while what is stored about an Account changes. Nobody waits for the network with it.
    pub(super) async fn storage_of(
        &self,
        account_id: &AccountId,
    ) -> Result<tokio::sync::OwnedMutexGuard<()>, RuntimeError> {
        let guard = self.storage.lock(account_id).await;
        self.ensure_not_closed()?;
        require_staying(&self.access(), Some(account_id))?;
        Ok(guard)
    }

    /// Opens an Account. `alive` is from before the unlock began.
    pub(super) fn open_session(
        &self,
        alive: Alive,
        state: &Arc<AccountState>,
        keys: VaultKeyMaterial,
    ) -> Result<(), RuntimeError> {
        let account_id = &state.account_id;
        let session = Session::new(AccountScope::from(state), keys, alive);
        // What is here already is readable at once, also without a connection.
        let _ = session.show(state);
        self.note_unlock(account_id);
        let mut access = self.access();
        if session.alive.is_over() || self.is_closed() || access.retired_local_account(account_id) {
            return Err(ended_meanwhile());
        }
        let account = access.account(account_id);
        // Local password and biometric checks say nothing about the Server key.
        if account.waiting_reason != Some(AccountWaitingReason::ServerKeyMismatch) {
            account.waiting_reason = None;
        }
        account.has_other_password = false;
        account.closed_as = AccountAccessState::Locked;
        // Somebody whose Session at the Server ended enters the password while the Account is open.
        // Then everything goes on, unless the credentials are new.
        let is_open = account
            .session
            .as_ref()
            .is_some_and(|open| open.scope == session.scope && open.keys.is_same(&session.keys));
        if !is_open {
            if let Some(replaced) = account.session.replace(Arc::new(session)) {
                let _ = replaced.end_transfers();
            }
            access.show_items_again(account_id);
        }
        access.touch();
        self.publish_in(&mut access);
        drop(access);
        if is_open {
            let _ = self.follow_stored(account_id);
            self.publish_all();
        }
        self.wake_workers();
        Ok(())
    }

    /// From here on a sign-in belongs to its Account. Whatever still works with an earlier sign-in
    /// ends.
    pub(super) fn sign_in_to(
        &self,
        sign_in: &SigningIn,
        account_id: &AccountId,
    ) -> Result<(Alive, Ended), RuntimeError> {
        let mut access = self.access();
        require_staying(&access, Some(account_id))?;
        if sign_in.is_over() || self.is_closed() {
            return Err(ended_meanwhile());
        }
        let ended = access.close(account_id, None);
        self.publish_in(&mut access);
        Ok((access.account(account_id).until_lock.alive(), ended))
    }

    pub(super) fn unlocked_accounts(&self) -> Vec<AccountId> {
        let access = self.access();
        let accounts = access.accounts.iter();
        let unlocked = accounts.filter(|(_, account)| account.session.is_some());
        unlocked.map(|(account_id, _)| account_id.clone()).collect()
    }

    /// Shows what is stored now, and locks this tab when another one has locked.
    ///
    /// The caller may be part of what ends here, so it decides whether to wait for it.
    pub(super) fn follow_stored(&self, account_id: &AccountId) -> Ended {
        let state = self.replica.snapshot(account_id);
        let mut access = self.access();
        let Some(session) = access.session(account_id).cloned() else {
            return Ended::default();
        };
        let Some(state) = state.filter(|state| session.scope.covers(state)) else {
            let ended = access.close(account_id, None);
            self.publish_in(&mut access);
            return ended;
        };
        drop(access);
        let Some(ended) = session.show(&state) else {
            return Ended::default();
        };
        self.access().show_items_again(account_id);
        ended
    }

    pub(crate) fn publish_all(&self) {
        self.work.wake.notify_waiters();
        self.publish_in(&mut self.access());
    }

    /// Something changed that every host may see.
    pub(super) fn publish_change(&self) {
        self.access().touch();
        self.publish_all();
    }

    pub(super) fn publish_in(&self, access: &mut Access) {
        if self.is_closed() {
            return;
        }
        let mut observers = std::mem::take(&mut access.observers);
        for observer in observers.values_mut() {
            let shows = observer.request.shows_items_of();
            if shows.is_some_and(|account_id| self.is_first_load(access, account_id)) {
                continue;
            }
            let revision = self.revision_of(access, &observer.request);
            if observer.seen.is_some_and(|seen| Some(seen) >= revision) {
                continue;
            }
            if observer.request == ObservationRequest::WritableVaultCatalog
                && observer.parts.has(&self.open_vaults(access))
            {
                continue;
            }
            if self.has_same_answer(access, &observer.request, &observer.parts) {
                observer.seen = revision;
                continue;
            }
            let parts = &mut observer.parts;
            if let Ok(projection) = self.projection(access, &observer.request, parts) {
                if !is_empty_update(&projection) {
                    observer.sink.publish(projection);
                }
                observer.seen = revision;
            }
        }
        access.observers = observers;
    }

    /// The Accounts whose report somebody observes.
    #[cfg(feature = "mobile")]
    pub(super) fn reported_accounts(&self) -> Vec<AccountId> {
        let access = self.access();
        let requests = access.observers.values().map(|observer| &observer.request);
        let reported = requests.filter_map(|request| match request {
            ObservationRequest::PasswordReport { account_id } => Some(account_id.clone()),
            _ => None,
        });
        reported.collect()
    }

    /// Something about the passwords is known now that no change of the Account says.
    #[cfg(feature = "mobile")]
    pub(super) fn report_again(&self, account_id: &AccountId) {
        let mut access = self.access();
        for observer in access.observers.values_mut() {
            let request = &observer.request;
            if matches!(request, ObservationRequest::PasswordReport { account_id: of } if of == account_id)
            {
                observer.seen = None;
            }
        }
        self.publish_in(&mut access);
    }

    fn revision_of(&self, access: &Access, request: &ObservationRequest) -> Option<u64> {
        if let Some(account_id) = request.shows_items_of() {
            let session = access.session(account_id)?;
            let shown = session.shown();
            return shown.state.as_ref().map(|state| state.revision);
        }
        match request {
            ObservationRequest::Operations { account_id } => {
                let state = self.replica.snapshot(account_id);
                state.map(|state| state.revision)
            }
            _ => Some(access.revision),
        }
    }

    #[cfg_attr(
        target_arch = "wasm32",
        allow(
            clippy::arc_with_non_send_sync,
            reason = "WASM is single-threaded, while Arc keeps the handle the same across bindings"
        )
    )]
    pub fn observe(
        self: &Arc<Self>,
        request: ObservationRequest,
        sink: Arc<dyn ObservationSink>,
    ) -> Result<Arc<ObservationHandle>, RuntimeError> {
        self.ensure_open()?;
        let mut access = self.access();
        require_staying(&access, request.account_id())?;
        let mut seen = self.revision_of(&access, &request);
        let mut parts = SeenParts::default();
        let first = self.projection(&access, &request, &mut parts)?;
        let shows = request.shows_items_of();
        if shows.is_some_and(|account_id| self.is_first_load(&access, account_id)) {
            // The first answer comes with the Items, or once it is clear that there is none.
            (seen, parts) = (None, SeenParts::default());
        } else {
            sink.publish(first);
        }
        access.next_observer += 1;
        let id = access.next_observer;
        let observer = Observer {
            request,
            sink,
            seen,
            parts,
        };
        access.observers.insert(id, observer);
        drop(access);
        // The first look at a report is the reason to rate the passwords.
        self.work.wake.notify_waiters();
        Ok(Arc::new(ObservationHandle {
            id,
            runtime: Arc::downgrade(self),
        }))
    }

    /// Hands an answer to the host in one step with the last look at the Session it belongs to.
    pub(super) fn hand_over<T>(
        &self,
        answer: Answer,
        file: Option<RequestFile>,
        deliver: impl FnOnce(Result<RuntimeResponse, RuntimeError>) -> T,
    ) -> T {
        let Answer {
            mut outcome,
            belongs_to,
        } = answer;
        let _access = self.access();
        if belongs_to.iter().any(Alive::is_over) {
            outcome = Err(ended_meanwhile());
        }
        if let (Ok(_), Some(RequestFile::Target(target))) = (&outcome, file) {
            if let Err(error) = target.finish() {
                outcome = Err(error);
            }
        }
        deliver(outcome)
    }

    pub async fn close(&self) {
        // Whoever closes as well waits until the first one is done.
        let _closing = self.closing.lock().await;
        if self.closed.swap(true, Ordering::SeqCst) {
            return;
        }
        let ended = self.access().end_everything();
        self.wake_workers();
        ended.gone().await;
        // What still changes the storage may finish. Nothing new begins.
        let _catalog = self.catalog.lock().await;
        self.storage.lock_all().await;
    }
}

pub(super) fn require_staying(
    access: &Access,
    account_id: Option<&AccountId>,
) -> Result<(), RuntimeError> {
    if access.is_leaving(account_id) {
        return Err(RuntimeError::new(
            RuntimeErrorCode::AccountMissing,
            "the Account is being removed",
        ));
    }
    Ok(())
}

pub(super) fn ended_meanwhile() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::Cancelled,
        "the caller gave up, or the Account was locked meanwhile",
    )
}

pub struct ObservationHandle {
    id: u64,
    runtime: Weak<Runtime>,
}

impl ObservationHandle {
    pub fn close(&self) {
        if let Some(runtime) = self.runtime.upgrade() {
            let closed = runtime.access().observers.remove(&self.id);
            drop(closed);
        }
    }
}

impl Drop for ObservationHandle {
    fn drop(&mut self) {
        self.close();
    }
}

/// Something that neither this Runtime nor another tab does at the same time. The others go first,
/// because this Runtime would only wait for them again.
pub(super) struct InEveryTab<Here> {
    _others: Option<Turn>,
    _here: Here,
}

/// One lock for each key. It is never held while a request runs, unless its user says so.
pub(super) struct Locks<K>(Mutex<HashMap<K, Arc<tokio::sync::Mutex<()>>>>);

impl<K> Default for Locks<K> {
    fn default() -> Self {
        Self(Mutex::default())
    }
}

impl<K: Clone + Eq + std::hash::Hash> Locks<K> {
    pub(super) async fn lock(&self, key: &K) -> tokio::sync::OwnedMutexGuard<()> {
        let lock = {
            let mut locks = self.0.lock().expect("lock map poisoned");
            Arc::clone(locks.entry(key.clone()).or_default())
        };
        lock.lock_owned().await
    }

    /// Waits until each of them was free once.
    async fn lock_all(&self) {
        let locks: Vec<_> = {
            let locks = self.0.lock().expect("lock map poisoned");
            locks.values().cloned().collect()
        };
        for lock in locks {
            drop(lock.lock().await);
        }
    }
}
