//! One loop for each Account talks to the Server: it sends what waits, in order, fetches what
//! changed, and then waits for a hint, a local change or the next attempt.
//!
//! No lock is held while a request runs, so a save, an online page and a Lock never wait for the
//! network. What came back is checked again in the change that stores it. A Lock, a removal and the
//! end of the Runtime cancel the requests, and one Account never waits for another.
use super::changes::AccountScope;
use super::failure::{react, About, Reaction};
use super::foreground_attachment_lifecycle::ForegroundAttachmentGuard;
use super::hints::Hints;
use super::sync::Fetched;
use super::*;
use crate::{auth_http::Failure, server_contract::ErrorCode, AccountId, SecretString};
use std::{
    collections::HashMap,
    future::{poll_fn, Future},
    pin::Pin,
    task::Poll,
};
use tokio::sync::oneshot;

const FIRST_DELAY_MS: u64 = 1_000;
const LONGEST_DELAY_MS: u64 = 5 * 60 * 1_000;

/// A Server that never comes to an end is asked less and less often.
const MAX_PAGES: u32 = 100;
const MAX_REFRESHES: u32 = 3;
/// After so many attempts in a row an Item without an answer is fetched together with all others.
const MAX_ATTEMPTS_FOR_AN_ITEM: u32 = 3;

/// Doubles with every failure in a row.
pub(super) fn backoff_ms(failures: u32) -> u64 {
    (FIRST_DELAY_MS << failures.saturating_sub(1).min(20)).min(LONGEST_DELAY_MS)
}

type Answer = oneshot::Sender<Result<(), RuntimeError>>;

/// What the rest of the Runtime says to the workers.
#[derive(Default)]
pub(crate) struct ServerWork {
    /// Something changed that a worker may care about.
    pub(super) wake: tokio::sync::Notify,
    is_running: AtomicBool,
    /// How often the network came back.
    returns: AtomicU64,
    asked: Mutex<HashMap<AccountId, Vec<Answer>>>,
    pauses: Mutex<HashMap<AccountId, usize>>,
    sign_ins: AccountLocks,
    renewals: AccountLocks,
}

type AccountLocks = Mutex<HashMap<AccountId, Arc<tokio::sync::Mutex<()>>>>;

fn lock_of(locks: &AccountLocks, account_id: &AccountId) -> Arc<tokio::sync::Mutex<()>> {
    let mut locks = locks.lock().expect("Account lock map poisoned");
    locks.entry(account_id.clone()).or_default().clone()
}

impl ServerWork {
    /// Held while the Session of this Account is renewed. Only a request that was refused waits.
    pub(super) fn renewal(&self, account_id: &AccountId) -> Arc<tokio::sync::Mutex<()>> {
        lock_of(&self.renewals, account_id)
    }

    fn take_asked(&self, account_id: &AccountId) -> Vec<Answer> {
        let mut asked = self.asked.lock().expect("asked work lock poisoned");
        asked.remove(account_id).unwrap_or_default()
    }

    fn is_paused(&self, account_id: &AccountId) -> bool {
        let pauses = self.pauses.lock().expect("pause lock poisoned");
        pauses.get(account_id).is_some_and(|count| *count > 0)
    }
}

/// Somebody proves the master password of this Account, which replaces its Session. Meanwhile the
/// worker rests, and nobody else does the same. Everything local goes on.
pub(crate) struct SigningIn<'a> {
    work: &'a ServerWork,
    account_id: AccountId,
    _only_one: tokio::sync::OwnedMutexGuard<()>,
}

impl Drop for SigningIn<'_> {
    fn drop(&mut self) {
        let mut pauses = self.work.pauses.lock().expect("pause lock poisoned");
        if let Some(count) = pauses.get_mut(&self.account_id) {
            *count -= 1;
        }
        drop(pauses);
        self.work.wake.notify_waiters();
    }
}

/// What every request of an Account needs. It ends with the next Lock.
pub(super) struct Link<'a> {
    pub(super) scope: AccountScope,
    pub(super) http: AuthHttpClient<'a>,
    pub(super) cancellation: RequestCancellation,
    /// The token of the last request.
    used: Mutex<Option<SecretString>>,
    _lifetime: ForegroundAttachmentGuard,
}

/// When something may be tried again, in the time of `DeviceTimer::elapsed_ms`.
#[derive(Clone, Copy, Default)]
struct Retry {
    failures: u32,
    at_ms: u64,
}

impl Retry {
    fn later(&mut self, now_ms: u64) {
        self.failures += 1;
        self.at_ms = now_ms.saturating_add(backoff_ms(self.failures));
    }

    fn wait_ms(&self, now_ms: u64) -> u64 {
        self.at_ms.saturating_sub(now_ms)
    }
}

/// What one worker remembers. It is never stored, so a new start tries everything at once.
#[derive(Default)]
struct Plan {
    /// Nobody answered the last change, so the others wait as well. Any answer ends this.
    silence: Retry,
    /// The last change that has to wait. Whoever just saved something does not wait for an old delay.
    silent_up_to: u64,
    /// Changes that did not go through, by Operation ID.
    tries: HashMap<String, Retry>,
    /// There may be something to fetch.
    fetch: Option<Retry>,
    /// Steps of a fetch that has not come to an end.
    pages: u32,
    refreshes: u32,
    attempts_for_an_item: u32,
    asked: Vec<Answer>,
    /// When the Session is to be renewed, by the clock.
    renew_at_ms: u64,
    renewal: Retry,
    returns: u64,
}

impl Plan {
    /// Somebody is there again, so what waited because of the silence goes now. One failure alone is no
    /// silence: something on the way may swallow just that one change.
    fn note_answer(&mut self) {
        if std::mem::take(&mut self.silence).failures > 1 {
            self.tries.values_mut().for_each(|retry| retry.at_ms = 0);
        }
    }

    /// The network is back, so nothing waits for its delay any more.
    fn try_everything_now(&mut self) {
        self.note_answer();
        self.tries.clear();
        self.renewal.at_ms = 0;
        self.fetch.get_or_insert_default().at_ms = 0;
    }

    fn answer(&mut self, result: &Result<(), RuntimeError>) {
        for asked in self.asked.drain(..) {
            let _ = asked.send(result.clone());
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
type Worker<'a> = Pin<Box<dyn Future<Output = ()> + Send + 'a>>;
#[cfg(target_arch = "wasm32")]
type Worker<'a> = Pin<Box<dyn Future<Output = ()> + 'a>>;

impl Runtime {
    /// Everything that happens without a request of the host. The host only polls this, so it owns
    /// how long it runs. It ends with the Runtime.
    #[doc(hidden)]
    pub async fn run_background_work(self: Arc<Self>) {
        if self.auth_client_config.is_none() {
            // Nobody can sign in here.
            return;
        }
        tokio::join!(
            self.run_workers(),
            self.run_inactivity(),
            self.run_native_authority_retirements()
        );
        self.work.is_running.store(false, Ordering::SeqCst);
        self.work
            .asked
            .lock()
            .expect("asked work lock poisoned")
            .clear();
    }

    async fn run_workers(&self) {
        self.work.is_running.store(true, Ordering::SeqCst);
        let mut workers: Vec<(AccountId, Worker<'_>)> = Vec::new();
        loop {
            let mut wake = std::pin::pin!(self.work.wake.notified());
            wake.as_mut().enable();
            if self.is_closed() {
                return;
            }
            for state in self.replica.snapshots() {
                let account_id = &state.account_id;
                if workers.iter().all(|(known, _)| known != account_id) {
                    let worker = Box::pin(self.work_for(account_id.clone()));
                    workers.push((account_id.clone(), worker));
                }
            }
            tokio::select! {
                () = wake => {}
                index = poll_fn(|context| {
                    let is_done = |(_, worker): &mut (_, Worker<'_>)| {
                        worker.as_mut().poll(context).is_ready()
                    };
                    workers.iter_mut().position(is_done).map_or(Poll::Pending, Poll::Ready)
                }) => drop(workers.swap_remove(index)),
            }
        }
    }

    /// Something happened that may give a worker something to do.
    pub(super) fn wake_workers(&self) {
        self.inactivity.wake.notify_waiters();
        self.work.wake.notify_waiters();
    }

    pub(super) fn note_network_returned(&self) {
        self.work.returns.fetch_add(1, Ordering::SeqCst);
        self.wake_workers();
    }

    /// Waits for the next attempt, or for the network.
    pub(super) async fn rest(&self, milliseconds: u64) {
        let returns = || self.work.returns.load(Ordering::SeqCst);
        let known = returns();
        let network_returned = async {
            loop {
                let mut wake = std::pin::pin!(self.work.wake.notified());
                wake.as_mut().enable();
                if returns() != known {
                    return;
                }
                wake.await;
            }
        };
        tokio::select! {
            () = network_returned => {}
            () = self.device_timer.sleep_ms(milliseconds) => {}
        }
    }

    /// A usable Session exists again.
    pub(super) fn note_session_available(&self, account_id: &AccountId) {
        self.clear_waiting_reason(account_id);
        self.device_revision.fetch_add(1, Ordering::SeqCst);
        self.wake_workers();
        self.publish_all_unless_closed();
    }

    pub(crate) async fn begin_signing_in(
        &self,
        account_id: &AccountId,
        cancellation: &RequestCancellation,
    ) -> Result<SigningIn<'_>, RuntimeError> {
        let only_one = tokio::select! {
            biased;
            () = cancellation.cancelled() => return Err(Failure::Cancelled.into()),
            guard = lock_of(&self.work.sign_ins, account_id).lock_owned() => guard,
        };
        let mut pauses = self.work.pauses.lock().expect("pause lock poisoned");
        *pauses.entry(account_id.clone()).or_default() += 1;
        drop(pauses);
        self.work.wake.notify_waiters();
        Ok(SigningIn {
            work: &self.work,
            account_id: account_id.clone(),
            _only_one: only_one,
        })
    }

    /// Has the worker look at the Server now and waits until everything is here. The caller holds no
    /// lock of the Account. It fails at once when no worker runs, such as in a closed Runtime.
    pub(super) async fn fetch_now(
        &self,
        account_id: &AccountId,
        cancellation: &RequestCancellation,
    ) -> Result<(), RuntimeError> {
        if !self.work.is_running.load(Ordering::SeqCst) {
            // Older tests run no background work and still expect what a sign-in brings.
            #[cfg(test)]
            return self.fetch_here(account_id).await;
            #[cfg(not(test))]
            return Err(Failure::NoAnswer.into());
        }
        let (answer, answered) = oneshot::channel();
        {
            let mut asked = self.work.asked.lock().expect("asked work lock poisoned");
            asked.entry(account_id.clone()).or_default().push(answer);
        }
        self.work.wake.notify_waiters();
        tokio::select! {
            biased;
            () = cancellation.cancelled() => Err(Failure::Cancelled.into()),
            answer = answered => answer.unwrap_or(Err(Failure::Cancelled.into())),
        }
    }

    /// The clock only decides when the Session is renewed. Without one that happens at once.
    pub(super) fn now(&self) -> u64 {
        self.clock.now_ms().unwrap_or(0)
    }

    pub(super) fn elapsed(&self) -> u64 {
        self.device_timer.elapsed_ms()
    }

    /// The Session every request of this Account uses now.
    pub(super) async fn token(&self, link: &Link<'_>) -> Result<SecretString, Failure> {
        let scope = &link.scope;
        let session = self
            .effective_session(&scope.account_id, &scope.incarnation)
            .await?;
        let token = session.map(|session| session.token.clone());
        *link.used.lock().expect("used token lock poisoned") = token.clone();
        token.ok_or(Failure::Refused {
            status: 401,
            code: ErrorCode::Unauthorized,
        })
    }

    async fn work_for(&self, account_id: AccountId) {
        loop {
            let mut wake = std::pin::pin!(self.work.wake.notified());
            wake.as_mut().enable();
            if self.is_closed() || self.replica.snapshot(&account_id).is_none() {
                return;
            }
            let link = self.link(&account_id).await;
            if matches!(&link, Err(Failure::Refused { .. })) && self.is_unlocked(&account_id) {
                self.mark_reauthentication_required(&account_id);
            }
            let Ok(link) = link else {
                // A pause ends by itself. Everything else needs the person.
                if !self.work.is_paused(&account_id) {
                    for asked in self.work.take_asked(&account_id) {
                        let _ = asked.send(Err(session_required()));
                    }
                }
                wake.await;
                continue;
            };
            let hints = Hints::default();
            tokio::select! {
                biased;
                () = link.cancellation.cancelled() => {}
                () = self.until_paused(&account_id) => {}
                () = self.send_and_fetch(&link, &hints) => {}
                () = self.listen(&link, &hints) => {}
            }
        }
    }

    async fn until_paused(&self, account_id: &AccountId) {
        loop {
            let mut wake = std::pin::pin!(self.work.wake.notified());
            wake.as_mut().enable();
            if self.work.is_paused(account_id) {
                return;
            }
            wake.await;
        }
    }

    /// Fails while nothing may be sent for this Account.
    async fn link(&self, account_id: &AccountId) -> Result<Link<'_>, Failure> {
        let scope = AccountScope::from(&self.require_snapshot(account_id)?);
        if !self.may_work(&scope) {
            return Err(session_required().into());
        }
        let cancellation = RequestCancellation::new();
        let lifetime = self.foreground_attachments.register(
            account_id,
            &scope.incarnation,
            cancellation.clone(),
        )?;
        let metadata = self
            .platform_storage
            .load_account_metadata(account_id, &scope.incarnation)
            .await?
            .ok_or_else(session_required)?;
        let http = AuthHttpClient::new(
            &self.http_transport,
            &metadata.normalized_server_url,
            metadata.insecure_transport_confirmed,
            self.auth_client_config
                .clone()
                .ok_or_else(session_required)?,
        )?;
        let link = Link {
            scope,
            http,
            cancellation,
            used: Mutex::default(),
            _lifetime: lifetime,
        };
        self.token(&link).await?;
        Ok(link)
    }

    fn may_work(&self, scope: &AccountScope) -> bool {
        let account_id = &scope.account_id;
        let waits_for_sign_in = || {
            let reasons = self.waiting_reasons.lock();
            let reasons = reasons.expect("waiting reason lock poisoned");
            reasons.contains_key(account_id)
        };
        let is_locking = || {
            let pending = self.lock_epoch_pending.lock();
            let pending = pending.expect("pending lock epoch lock poisoned");
            pending.contains_key(account_id)
        };
        !self.is_closed()
            && self
                .replica
                .snapshot(account_id)
                .is_some_and(|state| scope.covers(&state))
            && !self.work.is_paused(account_id)
            && !self.account_teardown_is_pending(account_id)
            && !self.account_access_retirement_is_pending(account_id)
            && !is_locking()
            && !waits_for_sign_in()
    }

    async fn send_and_fetch(&self, link: &Link<'_>, hints: &Hints) {
        let mut plan = Plan::default();
        loop {
            let mut wake = std::pin::pin!(self.work.wake.notified());
            wake.as_mut().enable();
            let mut hint = std::pin::pin!(hints.heard.notified());
            hint.as_mut().enable();
            if !self.may_work(&link.scope) {
                return;
            }
            let returns = self.work.returns.load(Ordering::SeqCst);
            if std::mem::replace(&mut plan.returns, returns) != returns {
                plan.try_everything_now();
            }
            if hints.is_connected() {
                plan.note_answer();
            }
            if hints.take() {
                // After a failure it waits all the same. News do not mean that the Server can answer.
                plan.fetch.get_or_insert_default();
            }
            let pause_ms = self.round(link, &mut plan).await;
            let next_attempt = async {
                match pause_ms {
                    Some(milliseconds) => self.device_timer.sleep_ms(milliseconds).await,
                    None => std::future::pending().await,
                }
            };
            tokio::select! {
                () = wake => {}
                () = hint => {}
                () = next_attempt => {}
            }
        }
    }

    /// Does everything that is due and answers how long nothing else will be.
    async fn round(&self, link: &Link<'_>, plan: &mut Plan) -> Option<u64> {
        let account_id = &link.scope.account_id;
        if self.renewal_in(plan) == 0 && self.needs_session(account_id, plan) {
            match self.renew_session(link).await {
                Ok(at_ms) => (plan.renew_at_ms, plan.renewal) = (at_ms, Retry::default()),
                Err(failure) => {
                    plan.renewal.later(self.elapsed());
                    self.note_failure(link, &failure).await;
                }
            }
        }
        // One tab at a time sends and fetches, and it starts with what the one before it stored.
        let mut turn = None;
        while self.next_to_send(account_id, plan).is_some() {
            if turn.is_none() {
                turn = Some(self.take_turn(account_id).await);
            }
            let Some(operation) = self.next_to_send(account_id, plan) else {
                break;
            };
            if !self.may_work(&link.scope) {
                return None;
            }
            let id = &operation.operation_id;
            let Err(failure) = self.send(link, &operation).await else {
                plan.tries.remove(id);
                plan.note_answer();
                continue;
            };
            plan.tries
                .entry(id.clone())
                .or_default()
                .later(self.elapsed());
            self.note_failure(link, &failure).await;
            if matches!(failure, Failure::NoAnswer) {
                let state = self.replica.snapshot(account_id)?;
                let positions = state.waiting().map(|operation| operation.position);
                plan.silent_up_to = positions.max().unwrap_or(0);
                plan.silence.later(self.elapsed());
                break;
            }
            plan.note_answer();
        }
        self.fetch_if_due(link, plan, &mut turn).await;
        drop(turn);
        self.next_attempt_in(account_id, plan)
    }

    fn renewal_in(&self, plan: &Plan) -> u64 {
        let by_the_clock = plan.renew_at_ms.saturating_sub(self.now());
        by_the_clock.max(plan.renewal.wait_ms(self.elapsed()))
    }

    /// A locked Account with nothing to send lets its Session end.
    fn needs_session(&self, account_id: &AccountId, plan: &Plan) -> bool {
        self.is_unlocked(account_id) || self.next_to_send(account_id, plan).is_some()
    }

    /// The first change that may be sent now. One that the Server could not take lets the others go
    /// first, so that it cannot hold them up.
    fn next_to_send(&self, account_id: &AccountId, plan: &Plan) -> Option<Arc<OperationRecord>> {
        let state = self.replica.snapshot(account_id)?;
        let failures = |operation: &OperationRecord| {
            let retry = plan.tries.get(&operation.operation_id);
            retry.map_or(0, |retry| retry.failures)
        };
        state
            .waiting()
            .filter(|operation| self.send_in(&state, operation, plan) == Some(0))
            .min_by_key(|operation| (failures(operation), operation.position))
            .cloned()
    }

    /// How long this change still waits. `None` while something else has to happen first.
    fn send_in(
        &self,
        state: &AccountState,
        operation: &OperationRecord,
        plan: &Plan,
    ) -> Option<u64> {
        if !self.can_be_sent(state, operation) {
            return None;
        }
        let now_ms = self.elapsed();
        let own = plan.tries.get(&operation.operation_id);
        let own = own.map_or(0, |retry| retry.wait_ms(now_ms));
        let is_new = operation.position > plan.silent_up_to;
        Some(if is_new {
            own
        } else {
            own.max(plan.silence.wait_ms(now_ms))
        })
    }

    fn can_be_sent(&self, state: &AccountState, operation: &OperationRecord) -> bool {
        // Refused work waits for the keys of an unlocked Account, for the refresh with the new one, and
        // until that one is confirmed.
        let vault = state.vault(operation.vault_id());
        let can_be_sealed = || {
            !state.needs_refresh
                && self.is_unlocked(&state.account_id)
                && vault.is_none_or(|vault| state.is_key_confirmed(vault))
        };
        !operation.applied
            && !state.waits_for_another(operation)
            && (!operation.superseded || can_be_sealed())
    }

    async fn fetch_if_due(
        &self,
        link: &Link<'_>,
        plan: &mut Plan,
        turn: &mut Option<Option<Turn>>,
    ) {
        let account_id = &link.scope.account_id;
        let asked = self.work.take_asked(account_id);
        if !self.is_unlocked(account_id) {
            for asked in asked {
                let _ = asked.send(Err(session_required()));
            }
            return;
        }
        if !asked.is_empty() {
            plan.asked.extend(asked);
            plan.fetch = Some(Retry::default());
        }
        if self
            .replica
            .snapshot(account_id)
            .is_some_and(|state| state.needs_refresh)
        {
            plan.fetch.get_or_insert_default();
        }
        while plan
            .fetch
            .is_some_and(|fetch| fetch.wait_ms(self.elapsed()) == 0)
        {
            if !self.may_work(&link.scope) {
                return;
            }
            if turn.is_none() {
                *turn = Some(self.take_turn(account_id).await);
            }
            let result = self.fetch(link).await;
            if result.is_ok() {
                plan.note_answer();
            }
            let is_endless = match &result {
                Ok(Fetched::Page) => {
                    plan.pages += 1;
                    plan.pages >= MAX_PAGES
                }
                Ok(Fetched::StartAgain) => {
                    plan.refreshes += 1;
                    plan.refreshes >= MAX_REFRESHES
                }
                _ => false,
            };
            if !matches!(result, Err(_) | Ok(Fetched::WithoutItem(_))) {
                plan.attempts_for_an_item = 0;
            }
            match result {
                Ok(Fetched::WithoutItem(failure)) => {
                    plan.attempts_for_an_item += 1;
                    let waits = plan.attempts_for_an_item < MAX_ATTEMPTS_FOR_AN_ITEM
                        || self.require_authority_refresh(account_id).await.is_err();
                    if waits {
                        self.fetch_later(plan, failure);
                    }
                }
                Ok(Fetched::Everything) => {
                    (plan.fetch, plan.pages, plan.refreshes) = (None, 0, 0);
                    plan.answer(&Ok(()));
                    return;
                }
                // What was accepted meanwhile goes first.
                Ok(_) if !is_endless && self.next_to_send(account_id, plan).is_some() => return,
                Ok(_) if !is_endless => {}
                Ok(_) => {
                    (plan.pages, plan.refreshes) = (0, 0);
                    self.fetch_later(plan, Failure::NoAnswer);
                }
                Err(failure) => {
                    self.note_failure(link, &failure).await;
                    self.fetch_later(plan, failure);
                }
            }
        }
    }

    fn fetch_later(&self, plan: &mut Plan, failure: Failure) {
        plan.fetch.get_or_insert_default().later(self.elapsed());
        plan.answer(&Err(failure.into()));
    }

    fn next_attempt_in(&self, account_id: &AccountId, plan: &Plan) -> Option<u64> {
        let state = self.replica.snapshot(account_id)?;
        let now_ms = self.elapsed();
        let sends = state
            .waiting()
            .filter_map(|operation| self.send_in(&state, operation, plan));
        let is_unlocked = self.is_unlocked(account_id);
        let fetch = plan.fetch.map(|fetch| fetch.wait_ms(now_ms));
        sends
            .chain(fetch.filter(|_| is_unlocked))
            .chain(is_unlocked.then(|| self.renewal_in(plan)))
            .min()
    }

    /// The one reaction that concerns the whole Account. The caller decides when to try again.
    async fn note_failure(&self, link: &Link<'_>, failure: &Failure) {
        if react(failure, About::Everything) != Reaction::SignIn {
            return;
        }
        // It says nothing when another Session is in use by now.
        let used = link.used.lock().expect("used token lock poisoned").clone();
        if self.token(link).await.ok() == used {
            self.mark_reauthentication_required(&link.scope.account_id);
        }
    }
}

pub(super) fn session_required() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthenticationRequired,
        "this Account needs a Session",
    )
}

#[cfg(test)]
impl Runtime {
    /// For a test that runs no background work.
    pub(crate) async fn fetch_here(&self, account_id: &AccountId) -> Result<(), RuntimeError> {
        let link = self.link(account_id).await?;
        for _ in 0..MAX_PAGES {
            match self.fetch(&link).await {
                Ok(Fetched::Everything) => return Ok(()),
                Ok(Fetched::WithoutItem(failure)) => return Err(failure.into()),
                Ok(_) => {}
                Err(failure) => {
                    self.note_failure(&link, &failure).await;
                    return Err(failure.into());
                }
            }
        }
        Err(Failure::NoAnswer.into())
    }

    /// One round of the worker, for a test that runs no background work.
    pub(crate) async fn work_once(&self, account_id: &AccountId) -> Option<u64> {
        let link = self.link(account_id).await.ok()?;
        self.round(&link, &mut Plan::default()).await
    }
}
